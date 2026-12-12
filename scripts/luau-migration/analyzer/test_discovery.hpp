#pragma once

#include "source_text_gate.hpp"

// Static Busted registration discovery from the exact authoring grammar.
// Only literal names and upstream lexical global bindings are recognized.
#include <Luau/Allocator.h>
#include <Luau/Ast.h>
#include <Luau/Parser.h>
#include <nlohmann/json.hpp>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

namespace tua_test_discovery
{
using namespace Luau;
using Json = nlohmann::json;

inline Json position(const Position& value)
{
    return Json::array({value.line, value.column});
}

class Finder final: public AstVisitor
{
public:
    Json cases = Json::array();
    Json suites = Json::array();

    bool visit(AstType*) override { return false; }
    bool visit(AstTypePack*) override { return false; }

    bool visit(AstExprCall* call) override
    {
        const auto global = call->func->as<AstExprGlobal>();
        if (call->self || !global)
            return true;
        const std::string_view kind = global->name.value;
        const bool suite = kind == "describe" || kind == "context" || kind == "insulate";
        const bool test = kind == "it" || kind == "pending" || kind == "spec" || kind == "test";
        if ((!suite && !test) || call->args.size == 0)
            return true;
        const auto literal = call->args.data[0]->as<AstExprConstantString>();
        std::optional<std::string> name;
        if (literal)
        {
            std::string value(literal->value.data, literal->value.size);
            // Reject only invalid UTF-8 JSON names, never guess a dynamic
            // registration. Escaped whitespace is the decoded runtime name.
            try { (void)Json(value).dump(); name = std::move(value); }
            catch (const Json::exception&) {}
        }
        const auto parent = parents.empty() ? std::optional<std::string>("") : parents.back();
        std::optional<std::string> full;
        if (name && parent)
            full = parent->empty() ? *name : *parent + " " + *name;
        if (full)
        {
            Json record{{"name", *name}, {"fullName", *full}, {"position", position(call->location.begin)}};
            const Json enclosing = parent->empty() ? Json(nullptr) : Json(*parent);
            if (suite)
            {
                record["parent"] = enclosing;
                suites.push_back(std::move(record));
            }
            else
            {
                record["suite"] = enclosing;
                record["pending"] = kind == "pending";
                cases.push_back(std::move(record));
            }
        }
        if (suite)
        {
            parents.push_back(std::move(full));
            for (size_t i = 1; i < call->args.size; ++i)
                call->args.data[i]->visit(this);
            parents.pop_back();
        }
        return false;
    }

private:
    std::vector<std::optional<std::string>> parents;
};

inline Json discover(const char* input, size_t length)
{
    if (!input || length > 1024 * 1024)
        throw std::runtime_error("Test discovery source exceeds bound");
    if (auto where = tua_source_text::rawZero({input, length}))
        return {{"version", 1}, {"diagnostics", Json::array({{{"message", tua_source_text::rawZeroMessage},
            {"position", position(where->begin)}}})}, {"cases", Json::array()}, {"suites", Json::array()}};
    Allocator allocator;
    AstNameTable names(allocator);
    auto parsed = Parser::parse(input, length, names, allocator);
    Json diagnostics = Json::array();
    for (const auto& error : parsed.errors)
        diagnostics.push_back({{"message", error.getMessage()}, {"position", position(error.getLocation().begin)}});
    if (!diagnostics.empty())
        return {{"version", 1}, {"diagnostics", std::move(diagnostics)}, {"cases", Json::array()}, {"suites", Json::array()}};
    Finder finder;
    parsed.root->visit(&finder);
    return {{"version", 1}, {"diagnostics", std::move(diagnostics)}, {"cases", std::move(finder.cases)}, {"suites", std::move(finder.suites)}};
}
} // namespace tua_test_discovery
