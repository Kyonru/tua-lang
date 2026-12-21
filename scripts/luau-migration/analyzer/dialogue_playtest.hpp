// The playtest boundary accepts only tool-owned runtime code plus compiler-emitted
// dialogue data. No package loader, filesystem, host callbacks or project Lua.
#pragma once

#include <Luau/Cancellation.h>
#include <Luau/Compiler.h>
#include <lua.h>
#include <lualib.h>
#include <nlohmann/json.hpp>
#include <chrono>
#include <cmath>
#include <cstdlib>
#include <cstring>
#include <memory>
#include <stdexcept>

namespace tua_dialogue_playtest
{
using Json = nlohmann::json;

struct Budget
{
    size_t memory = 0;
    size_t values = 0;
    size_t bytes = 0;
    std::chrono::steady_clock::time_point deadline;
    std::shared_ptr<Luau::FrontendCancellationToken> cancellation;
};

inline void* allocate(void* userdata, void* pointer, size_t oldSize, size_t newSize)
{
    auto& budget = *static_cast<Budget*>(userdata);
    if (!pointer)
        oldSize = 0;
    if (newSize == 0)
    {
        std::free(pointer);
        budget.memory -= oldSize;
        return nullptr;
    }
    constexpr size_t cap = 64 * 1024 * 1024;
    if (newSize > oldSize && newSize - oldSize > cap - budget.memory)
        return nullptr;
    void* resized = std::realloc(pointer, newSize);
    if (resized)
        budget.memory = budget.memory - oldSize + newSize;
    return resized;
}

inline void interrupt(lua_State* state, int gc)
{
    if (gc >= 0)
        return; // Do not raise an error inside the collector.
    auto& budget = *static_cast<Budget*>(lua_callbacks(state)->userdata);
    if (budget.cancellation->requested() || std::chrono::steady_clock::now() > budget.deadline)
        luaL_error(state, "Dialogue playtest cancelled or time limit exceeded");
}

inline Json value(lua_State* state, int index, Budget& budget, size_t depth = 0)
{
    if (++budget.values > 65536 || depth > 48)
        throw std::runtime_error("Dialogue playtest result exceeds its structure limit");
    index = lua_absindex(state, index);
    switch (lua_type(state, index))
    {
    case LUA_TNIL:
        return nullptr;
    case LUA_TBOOLEAN:
        return lua_toboolean(state, index) != 0;
    case LUA_TNUMBER:
    {
        const double number = lua_tonumber(state, index);
        if (!std::isfinite(number))
            throw std::runtime_error("Nonfinite playtest result");
        return number;
    }
    case LUA_TSTRING:
    {
        size_t length = 0;
        const char* text = lua_tolstring(state, index, &length);
        budget.bytes += length;
        if (budget.bytes > 1024 * 1024)
            throw std::runtime_error("Dialogue playtest result exceeds its text limit");
        return std::string(text, length);
    }
    case LUA_TTABLE:
    {
        const int length = lua_objlen(state, index);
        Json array = Json::array();
        Json object = Json::object();
        bool numeric = false;
        bool named = false;
        lua_pushnil(state);
        while (lua_next(state, index))
        {
            if (lua_type(state, -2) == LUA_TSTRING)
            {
                named = true;
                size_t keyLength = 0;
                const char* key = lua_tolstring(state, -2, &keyLength);
                budget.bytes += keyLength;
                if (budget.bytes > 1024 * 1024)
                    throw std::runtime_error("Dialogue playtest result exceeds its text limit");
                object[std::string(key, keyLength)] = value(state, -1, budget, depth + 1);
            }
            else if (lua_type(state, -2) == LUA_TNUMBER)
            {
                numeric = true;
                double key = lua_tonumber(state, -2);
                if (key < 1 || key > length || std::floor(key) != key || length > 65536)
                    throw std::runtime_error("Invalid playtest array");
            }
            else
                throw std::runtime_error("Invalid playtest record key");
            lua_pop(state, 1);
        }
        if (numeric && named)
            throw std::runtime_error("Mixed playtest record");
        if (numeric)
        {
            for (int i = 1; i <= length; ++i)
            {
                lua_rawgeti(state, index, i);
                array.push_back(value(state, -1, budget, depth + 1));
                lua_pop(state, 1);
            }
            return array;
        }
        return object;
    }
    default:
        throw std::runtime_error("Unsupported value in playtest result");
    }
}

inline Json run(const char* source, size_t length, const std::shared_ptr<Luau::FrontendCancellationToken>& cancellation)
{
    if (!source || length > 4 * 1024 * 1024)
        throw std::runtime_error("Dialogue playtest input exceeds 4 MiB");
    Budget budget{0, 0, 0, std::chrono::steady_clock::now() + std::chrono::seconds(2), cancellation};
    std::unique_ptr<lua_State, decltype(&lua_close)> state(lua_newstate(allocate, &budget), lua_close);
    if (!state)
        throw std::runtime_error("Could not allocate dialogue playtest VM");
    auto* vm = state.get();
    luaL_openlibs(vm);
    for (const char* name : {"os", "debug", "loadstring", "load", "getfenv", "setfenv", "require", "print"})
    {
        lua_pushnil(vm);
        lua_setglobal(vm, name);
    }
    luaL_sandbox(vm);
    lua_callbacks(vm)->userdata = &budget;
    lua_callbacks(vm)->interrupt = interrupt;

    std::string bytecode = Luau::compile(std::string(source, length));
    if (luau_load(vm, "=dialogue playtest", bytecode.data(), bytecode.size(), 0) != 0
        || lua_pcall(vm, 0, 1, 0) != 0)
    {
        const char* error = lua_tostring(vm, -1);
        throw std::runtime_error(error ? error : "Dialogue playtest failed");
    }
    if (cancellation->requested())
        throw std::runtime_error("Dialogue playtest cancelled");
    return value(vm, -1, budget);
}
} // namespace tua_dialogue_playtest

extern "C" char* tua_luau_dialogue_playtest(const char* source, size_t length, void* handle)
{
    try
    {
        if (!handle)
            return nullptr;
        auto cancellation = *static_cast<std::shared_ptr<Luau::FrontendCancellationToken>*>(handle);
        std::string response;
        try
        {
            response = tua_dialogue_playtest::Json{{"result", tua_dialogue_playtest::run(source, length, cancellation)}}.dump();
        }
        catch (const std::exception& error)
        {
            response = tua_dialogue_playtest::Json{{"error", error.what()}}.dump();
        }
        auto output = std::make_unique<char[]>(response.size() + 1);
        std::memcpy(output.get(), response.c_str(), response.size() + 1);
        return output.release();
    }
    catch (...)
    {
        return nullptr;
    }
}
