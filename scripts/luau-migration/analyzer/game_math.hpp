#pragma once

// Ordinary generated game-math signatures augment the actual host math
// tables. Native facts use real checked Property provenance, not a table
// or field spelling alone. All calling, assignment and return semantics
// are ordinary Luau; this extension never executes source expressions.
#include <Luau/Frontend.h>
#include <Luau/BuiltinDefinitions.h>
#include <tuple>
#include "asset_magic.hpp"

namespace tua_game_math
{
using namespace Luau;
using tua_assets::Json;
using tua_assets::span;
using tua_assets::staticExpression;
inline constexpr std::string_view kPrefix = "@tua/game-math/";
inline const std::set<std::string> kNames = {
    "tau", "clamp", "lerp", "inverseLerp", "remap", "sign", "round", "smoothstep", "damp", "rgb", "rgba",
    "hsvToRgb", "rgbToHsv"};

inline bool registerBindings(GlobalTypes& globals)
{
    const auto alias = globals.globalScope->lookupType("__TuaGameMath");
    if (!alias)
        return false; // M1 and earlier inert fixtures do not opt in.
    const auto* declaration = get<TableType>(follow(alias->type));
    if (!declaration || declaration->props.size() != kNames.size())
        throw std::runtime_error("Unexpected trusted game-math declaration");
    for (const auto& name : kNames)
        if (!declaration->props.count(name))
            throw std::runtime_error("Missing trusted game-math declaration " + name);
    const auto install = [&](TypeId owner, std::string_view ns) {
        auto* table = getMutable<TableType>(follow(owner));
        if (!table)
            throw std::runtime_error("Expected actual host math table");
        for (const auto& [name, property] : declaration->props)
        {
            auto marked = property;
            marked.documentationSymbol = std::string(kPrefix) + std::string(ns) + "/" + name;
            // Replace only the exact existing Tua helpers. In particular,
            // upstream Luau math.round has no decimal-places argument.
            table->props.insert_or_assign(name, std::move(marked));
        }
    };
    if (auto math = tua_ecs_spike::lookupHostBinding(globals, "math"))
        install(*math, "math");
    if (auto love = tua_ecs_spike::lookupHostBinding(globals, "love"))
        if (auto math = tua_assets::member(*love, "math"))
            install(*math, "love.math");
    return true;
}

inline void propertyNamespaces(TypeId type, std::string_view name, std::set<std::string>& namespaces,
    std::set<TypeId>& seen, size_t depth = 0)
{
    type = follow(type);
    if (depth > 32 || seen.size() >= 1024 || !seen.insert(type).second)
        return;
    if (const auto* table = get<TableType>(type))
    {
        const auto prop = table->props.find(std::string(name));
        if (prop == table->props.end() || !prop->second.documentationSymbol)
            return;
        const auto& marker = *prop->second.documentationSymbol;
        for (const auto* ns : {"math", "love.math"})
            if (marker == std::string(kPrefix) + ns + "/" + std::string(name))
                namespaces.insert(ns);
    }
    else if (const auto* unionType = get<UnionType>(type))
        for (TypeId option : unionType->options)
            propertyNamespaces(option, name, namespaces, seen, depth + 1);
    else if (const auto* intersection = get<IntersectionType>(type))
        for (TypeId part : intersection->parts)
            propertyNamespaces(part, name, namespaces, seen, depth + 1);
}

inline bool readableProperty(TypeId type, const std::string& name, std::set<TypeId>& seen, size_t depth = 0)
{
    type = follow(type);
    if (depth > 32 || seen.size() >= 1024 || !seen.insert(type).second)
        return false;
    if (const auto* table = get<TableType>(type))
    {
        const auto property = table->props.find(name);
        return property != table->props.end() && property->second.readTy.has_value();
    }
    if (const auto* unionType = get<UnionType>(type))
        for (TypeId option : unionType->options)
            if (readableProperty(option, name, seen, depth + 1)) return true;
    if (const auto* intersection = get<IntersectionType>(type))
        for (TypeId part : intersection->parts)
            if (readableProperty(part, name, seen, depth + 1)) return true;
    return false;
}

inline void singletonNames(TypeId type, std::set<std::string>& names, std::set<TypeId>& seen, size_t depth = 0)
{
    type = follow(type);
    if (depth > 32 || seen.size() >= 1024 || !seen.insert(type).second)
        return;
    if (auto singleton = get<SingletonType>(type))
        if (auto value = get<StringSingleton>(singleton); value && kNames.count(value->value))
            names.insert(value->value);
    if (auto unionType = get<UnionType>(type))
        for (TypeId option : unionType->options)
            singletonNames(option, names, seen, depth + 1);
}

inline Json capture(const SourceModule& source, const Module& module)
{
    struct Visitor final : AstVisitor
    {
        const Module& module;
        Json facts = Json::array();
        std::set<const AstExpr*> writeOnly;
        std::set<std::tuple<std::string, std::string, Position, Position>> seenUses;
        explicit Visitor(const Module& module): module(module) {}
        bool visit(AstType*) override { return false; }
        bool visit(AstStatAssign* node) override
        {
            for (auto target : node->vars) writeOnly.insert(staticExpression(target));
            return true;
        }
        bool visit(AstStatFunction* node) override
        {
            writeOnly.insert(staticExpression(node->name));
            return true;
        }
        // A checked namespace can cross an explicit narrower structural
        // interface, which legitimately forgets Property documentation.
        // Installation at that boundary guarantees precisely the readable
        // helper fields the interface promises, never all namespace members.
        void add(const std::string& ns, const std::string& name, const Location& location)
        {
            if (seenUses.emplace(ns, name, location.begin, location.end).second)
                facts.push_back({{"namespace", ns}, {"name", name}, {"span", span(location)}});
        }
        void inspectExposure(AstExpr* expression)
        {
            if (writeOnly.count(expression)) return;
            auto expected = module.astExpectedTypes.find(expression);
            auto actual = module.astTypes.find(staticExpression(expression));
            if (!expected || !actual || follow(*expected) == follow(*actual)) return;
            const auto domainRecord = [](TypeId type) {
                type = follow(type);
                return get<TableType>(type) || get<UnionType>(type) || get<IntersectionType>(type);
            };
            if (!domainRecord(*actual) || !domainRecord(*expected)) return;
            for (const auto& name : kNames)
            {
                std::set<TypeId> seen;
                if (!readableProperty(*expected, name, seen)) continue;
                std::set<std::string> exposed;
                seen.clear();
                propertyNamespaces(*actual, name, exposed, seen);
                if (exposed.empty()) continue;
                std::set<std::string> retained;
                seen.clear();
                propertyNamespaces(*expected, name, retained, seen);
                for (const auto& ns : exposed)
                    if (!retained.count(ns))
                        add(ns, name, expression->location);
            }
        }
        bool visit(AstExpr* expression) override
        {
            inspectExposure(expression);
            return true;
        }
        void inspect(AstExpr* expression, AstExpr* receiver, const Location& location, const std::set<std::string>& names)
        {
            if (writeOnly.count(expression) || names.empty())
                return;
            auto type = module.astTypes.find(staticExpression(receiver));
            if (!type) type = module.astTypes.find(receiver);
            if (!type)
                return;
            for (const auto& name : names)
            {
                std::set<std::string> namespaces;
                std::set<TypeId> seen;
                propertyNamespaces(*type, name, namespaces, seen);
                for (const auto& ns : namespaces)
                    add(ns, name, location);
            }
        }
        bool visit(AstExprIndexName* node) override
        {
            inspectExposure(node);
            const std::string name = node->index.value;
            if (kNames.count(name)) inspect(node, node->expr, node->indexLocation, {name});
            return true;
        }
        bool visit(AstExprIndexExpr* node) override
        {
            inspectExposure(node);
            std::set<std::string> names;
            const auto expression = staticExpression(node->index);
            if (auto literal = expression->as<AstExprConstantString>())
            {
                std::string name(literal->value.data, literal->value.size);
                if (kNames.count(name)) names.insert(std::move(name));
            }
            else if (auto type = module.astTypes.find(expression))
            {
                std::set<TypeId> seen;
                singletonNames(*type, names, seen);
            }
            inspect(node, node->expr, node->index->location, names);
            return true;
        }
    } visitor(module);
    source.root->visit(&visitor);
    return visitor.facts;
}
} // namespace tua_game_math
