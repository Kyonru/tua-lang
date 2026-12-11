// Actual host constructor identity for non-shader asset operations. This
// attaches metadata only: ordinary upstream argument/return checking owns
// the complete LÖVE signature, including overload and generic resolution.
#pragma once

#include "ecs_magic.hpp"
#include <Luau/Frontend.h>
#include <nlohmann/json.hpp>

namespace tua_assets
{
using namespace Luau;
using Json = nlohmann::json;

inline const AstExpr* staticExpression(const AstExpr* expression)
{
    while (expression)
    {
        if (auto group = expression->as<AstExprGroup>())
            expression = group->expr;
        else if (auto assertion = expression->as<AstExprTypeAssertion>())
            expression = assertion->expr;
        else
            break;
    }
    return expression;
}

inline Json span(const Location& location)
{
    return {{"start", {location.begin.line, location.begin.column}},
        {"end", {location.end.line, location.end.column}}};
}

struct Loader final : tua_ecs_spike::NewSolverMagic
{
    std::string kind;
    bool soundMode;

    Loader(std::string kind, bool soundMode = false)
        : kind(std::move(kind))
        , soundMode(soundMode)
    {
    }

    bool infer(const MagicFunctionCallContext&) override
    {
        return false;
    }
};

inline std::optional<TypeId> member(TypeId owner, const char* name)
{
    const auto* table = get<TableType>(follow(owner));
    if (!table)
        return std::nullopt;
    auto it = table->props.find(name);
    if (it == table->props.end() || !it->second.readTy)
        return std::nullopt;
    return follow(*it->second.readTy);
}

inline void attach(TypeId type, const char* kind, bool soundMode = false)
{
    type = follow(type);
    if (const auto* intersection = get<IntersectionType>(type))
    {
        for (TypeId part : intersection->parts)
            attach(part, kind, soundMode);
        return;
    }
    const auto* fn = get<FunctionType>(type);
    if (!fn)
        throw std::runtime_error("Expected trusted asset constructor function");
    if (fn->magic)
        throw std::runtime_error("Conflicting trusted asset constructor hook");
    attachMagicFunction(type, std::make_shared<Loader>(kind, soundMode));
}

inline void registerHooks(GlobalTypes& globals)
{
    // Real generated stock constructors and implicit wrapper signatures are
    // the only admission points. A shadowed/user-authored newImage or
    // image has no marker, even if its spelling/return type is identical.
    auto love = tua_ecs_spike::lookupHostBinding(globals, "love");
    if (!love)
        return;
    struct Stock
    {
        const char* module;
        const char* method;
        const char* kind;
        bool soundMode;
    };
    constexpr Stock stock[] = {
        {"graphics", "newImage", "image", false},
        {"graphics", "newImageFont", "imageFont", false},
        {"graphics", "newFont", "font", false},
        {"image", "newImageData", "imageData", false},
        {"audio", "newSource", "sound", true},
        {"sound", "newSoundData", "soundData", false},
        {"graphics", "newVideo", "video", false},
        {"video", "newVideoStream", "videoStream", false},
    };
    for (const auto& item : stock)
        if (auto owner = member(*love, item.module))
            if (auto fn = member(*owner, item.method))
                attach(*fn, item.kind, item.soundMode);
    // These definitions are generated using AssetLoaderKind. Shaders have
    // their own native type-contract hook, and non-path constructors such
    // as canvas/quad are deliberately not admitted here.
    for (const char* kind : {"image", "sound", "music", "font", "imageData"})
        if (auto fn = tua_ecs_spike::lookupHostBinding(globals, kind))
            attach(*fn, kind);
}

inline const Loader* marker(TypeId type)
{
    type = follow(type);
    if (const auto* fn = get<FunctionType>(type))
        return fn->magic ? dynamic_cast<const Loader*>(fn->magic.get()) : nullptr;
    if (const auto* intersection = get<IntersectionType>(type))
    {
        // An unresolved overload is still a qualifying loader only if every
        // alternative belongs to the same genuine constructor contract.
        const Loader* first = nullptr;
        for (TypeId part : intersection->parts)
        {
            const Loader* next = marker(part);
            if (!next || (first && (first->kind != next->kind || first->soundMode != next->soundMode)))
                return nullptr;
            first = next;
        }
        return first;
    }
    return nullptr;
}

inline Json capture(const SourceModule& source, const Module& module)
{
    struct Visitor final : AstVisitor
    {
        const Module& module;
        Json facts = Json::array();
        explicit Visitor(const Module& module)
            : module(module)
        {
        }

        bool visit(AstType*) override { return false; } // erased type expressions are not runtime references
        bool visit(AstExprCall* call) override
        {
            if (call->self)
                return true;
            const auto original = module.astOriginalCallTypes.find(call->func);
            const Loader* loader = original ? marker(*original) : nullptr;
            if (!loader)
                return true;
            AstExpr* argument = call->args.size ? call->args.data[0] : nullptr;
            const auto* value = staticExpression(argument);
            const auto* path = value ? value->as<AstExprConstantString>() : nullptr;
            if (value && !path && !value->is<AstExprError>())
                return true; // actual non-string constructor overload
            Json literal = nullptr;
            bool invalidUtf8 = false;
            if (path)
            {
                if (path->value.size > 1024 * 1024)
                    throw std::runtime_error("Asset path literal exceeds owned fact bound");
                literal = std::string(path->value.data, path->value.size);
                try
                {
                    (void)literal.dump();
                }
                catch (const Json::type_error&)
                {
                    // Keep the exact diagnostic site but never place binary
                    // Lua bytes in a JSON string or corrupt the authored path.
                    literal = nullptr;
                    invalidUtf8 = true;
                }
            }
            std::string kind = loader->kind;
            if (loader->soundMode && call->args.size > 1)
                if (const auto* mode = staticExpression(call->args.data[1])->as<AstExprConstantString>())
                    if (std::string_view(mode->value.data, mode->value.size) == "stream")
                        kind = "music";
            if (facts.size() >= 131072)
                throw std::runtime_error("Asset loader fact limit exceeded");
            facts.push_back({{"kind", kind}, {"literal", std::move(literal)},
                {"span", span(path ? path->location : argument ? argument->location : call->argLocation)},
                {"callSpan", span(call->location)}, {"invalidUtf8", invalidUtf8}});
            return true;
        }
    };
    Visitor visitor(module);
    source.root->visit(&visitor);
    return std::move(visitor.facts);
}
} // namespace tua_assets
