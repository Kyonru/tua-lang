#pragma once

// Qualify authored generic binders using Luau's checked type and scope maps.
// A binder's occurrences are limited to the declaration that owns its scope.
#include <Luau/AstQuery.h>
#include <Luau/Frontend.h>
#include <Luau/Scope.h>
#include <Luau/TypePack.h>

#include <optional>
#include <string_view>
#include <variant>
#include <vector>

namespace tua_editor
{
using namespace Luau;

using GenericIdentity = std::variant<TypeId, TypePackId>;

struct GenericUse
{
    GenericIdentity identity;
    std::string_view name;
    Location selection;
};

struct GenericBinding
{
    GenericIdentity identity;
    std::string_view name;
    Location declaration;
    Location selection;
    AstNode* owner;
};

inline Location genericNameRange(const Location& location, std::string_view name)
{
    return {location.begin, Position(location.begin.line, location.begin.column + unsigned(name.size()))};
}

inline std::optional<GenericUse> checkedGenericUse(const Module& module, const AstNode& node)
{
    if (auto reference = node.as<AstTypeReference>(); reference && !reference->prefix && reference->name.value)
    {
        const auto resolved = module.astResolvedTypes.find(reference);
        if (resolved)
        {
            const auto type = follow(*resolved);
            if (const auto generic = get<GenericType>(type);
                generic && generic->explicitName && generic->name == reference->name.value)
                return GenericUse{type, reference->name.value, reference->nameLocation};
        }
    }
    if (auto reference = node.as<AstTypePackGeneric>(); reference && reference->genericName.value)
    {
        const auto resolved = module.astResolvedTypePacks.find(reference);
        if (resolved)
        {
            const auto pack = follow(*resolved);
            if (const auto generic = get<GenericTypePack>(pack);
                generic && generic->explicitName && generic->name == reference->genericName.value)
                return GenericUse{pack, reference->genericName.value, genericNameRange(reference->location, reference->genericName.value)};
        }
    }
    return std::nullopt;
}

struct GenericDeclarations
{
    AstArray<AstGenericType*> types;
    AstArray<AstGenericTypePack*> packs;
};

inline GenericDeclarations genericDeclarations(AstNode& owner)
{
    if (auto function = owner.as<AstExprFunction>())
        return {function->generics, function->genericPacks};
    if (auto function = owner.as<AstTypeFunction>())
        return {function->generics, function->genericPacks};
    if (auto alias = owner.as<AstStatTypeAlias>())
        return {alias->generics, alias->genericPacks};
    return {};
}

struct GenericUseAtPosition : AstVisitor
{
    const Module& module;
    Position position;
    std::optional<GenericUse> found;

    GenericUseAtPosition(const Module& module, Position position)
        : module(module), position(position)
    {
    }

    bool visit(AstNode* node) override
    {
        if (found || !node->location.containsClosed(position))
            return false;
        if (auto use = checkedGenericUse(module, *node); use && use->selection.containsClosed(position))
            found = use;
        return !found;
    }

    bool visit(AstType* node) override { return visit(static_cast<AstNode*>(node)); }
    bool visit(AstTypePack* node) override { return visit(static_cast<AstNode*>(node)); }
};

inline std::optional<GenericBinding> selectedGenericBinding(const Module& module, const std::vector<AstNode*>& chain, Position position)
{
    GenericUseAtPosition use{module, position};
    bool searchedUse = false;
    for (auto it = chain.rbegin(); it != chain.rend(); ++it)
    {
        AstNode& owner = **it;
        const auto declarations = genericDeclarations(owner);
        if (declarations.types.size == 0 && declarations.packs.size == 0)
            continue;
        const auto scope = module.astScopes.find(&owner);
        if (!scope)
            continue;
        if (!searchedUse)
        {
            // The upstream ancestry visitor includes types but skips
            // type packs. Continue through the innermost containing node.
            chain.back()->visit(&use);
            searchedUse = true;
        }
        const auto match = [&](auto* declaration, GenericIdentity identity) -> std::optional<GenericBinding> {
            const std::string_view name = declaration->name.value;
            const auto binding = genericNameRange(declaration->location, name);
            if (use.found)
            {
                if (use.found->name == name && use.found->identity == identity)
                    return GenericBinding{identity, name, binding, use.found->selection, &owner};
            }
            else if (binding.containsClosed(position))
                return GenericBinding{identity, name, binding, binding, &owner};
            return std::nullopt;
        };
        for (auto declaration : declarations.types)
        {
            if (!declaration->name.value)
                continue;
            const auto checked = (*scope)->privateTypeBindings.find(declaration->name.value);
            if (checked != (*scope)->privateTypeBindings.end())
            {
                const auto type = follow(checked->second.type);
                if (get<GenericType>(type))
                    if (auto selected = match(declaration, type))
                        return selected;
            }
        }
        for (auto declaration : declarations.packs)
        {
            if (!declaration->name.value)
                continue;
            const auto checked = (*scope)->privateTypePackBindings.find(declaration->name.value);
            if (checked != (*scope)->privateTypePackBindings.end())
            {
                const auto pack = follow(checked->second);
                if (get<GenericTypePack>(pack))
                    if (auto selected = match(declaration, pack))
                        return selected;
            }
        }
    }
    return std::nullopt;
}

inline std::optional<GenericBinding> selectedGenericBinding(const Module& module, const SourceModule& source, Position position)
{
    return selectedGenericBinding(module, findAstAncestryOfPosition(source, position, true), position);
}
} // namespace tua_editor
