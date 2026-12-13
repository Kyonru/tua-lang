#pragma once

// Lint reachability over checked upstream alias scopes, including the
// literal type uses supplied by the native ECS constructor.
#include "editor_intelligence.hpp"
#include <Luau/Linter.h>

namespace tua_editor
{
struct TypeUsageFacts
{
    std::set<Position> usedImports;
    std::vector<std::pair<Location, Name>> unusedAliases;
};

struct TypeUsage : AstVisitor
{
    struct Alias
    {
        Location location;
        Name name;
        std::vector<Position> dependencies;
    };

    const Module& module;
    FrontendCancellationToken& cancellation;
    std::map<Position, Alias> aliases;
    std::set<Name> aliasNames;
    std::map<std::pair<const Scope*, Name>, Position> warnedImports;
    std::optional<Position> enclosing;
    std::vector<Position> roots;
    TypeUsageFacts facts;
    size_t visited = 0;

    TypeUsage(const Module& module, FrontendCancellationToken& cancellation)
        : module(module), cancellation(cancellation) {}

    bool visit(AstNode*) override
    {
        return ++visited <= 500000 && !cancellation.requested();
    }

    bool visit(AstType* node) override { return visit(static_cast<AstNode*>(node)); }
    bool visit(AstTypePack* node) override { return visit(static_cast<AstNode*>(node)); }

    void rememberWarnings(const SourceModule& source, const std::vector<LintWarning>& warnings)
    {
        for (const auto& warning : warnings)
        {
            if (warning.code != LintWarning::Code_ImportUnused)
                continue;
            const auto scope = findScopeAtPosition(module, warning.location.begin);
            auto expression = findExprOrLocalAtPosition(source, warning.location.begin);
            const auto local = expression.getLocal();
            if (!scope || !local || local->location != warning.location || !scope->importedModules.count(local->name.value))
                continue;
            // Scope namespace maps are keyed by spelling. Suppress only a
            // warning whose authored local is unique in the resolved scope.
            size_t definitions = 0;
            for (const auto& [symbol, _] : scope->bindings)
                if (symbol.local && symbol.local->name == local->name)
                    ++definitions;
            if (definitions == 1)
                warnedImports.emplace(std::pair{scope.get(), Name(local->name.value)}, warning.location.begin);
        }
    }

    void useAlias(const Name& name, Position position)
    {
        if (!aliasNames.count(name))
            return;
        const auto scope = findScopeAtPosition(module, position);
        for (auto owner = scope.get(); owner; owner = owner->parent.get())
            if (owner->privateTypeBindings.count(name) || owner->exportedTypeBindings.count(name))
            {
                const auto found = owner->typeAliasNameLocations.find(name);
                if (found != owner->typeAliasNameLocations.end() && aliases.count(found->second.begin))
                {
                    auto& edges = enclosing ? aliases.at(*enclosing).dependencies : roots;
                    edges.push_back(found->second.begin);
                }
                break;
            }
    }

    bool visit(AstStatTypeAlias* alias) override
    {
        if (!visit(static_cast<AstNode*>(alias)))
            return false;
        const auto previous = enclosing;
        enclosing = aliases.count(alias->nameLocation.begin) ? std::optional{alias->nameLocation.begin} : std::nullopt;
        for (auto* generic : alias->generics)
            generic->visit(this);
        for (auto* generic : alias->genericPacks)
            generic->visit(this);
        alias->type->visit(this);
        enclosing = previous;
        return false;
    }

    bool visit(AstTypeReference* reference) override
    {
        if (!visit(static_cast<AstNode*>(reference)))
            return false;
        if (!reference->prefix && reference->name.value && module.astResolvedTypes.find(reference))
            useAlias(reference->name.value, reference->nameLocation.begin);
        return true;
    }

    bool visit(AstExprCall* call) override
    {
        if (!visit(static_cast<AstNode*>(call)))
            return false;
        const auto schema = tua_ecs_spike::checkedSchema(module, *call);
        if (!schema)
            return true;
        const auto scope = findScopeAtPosition(module, schema->location.begin);
        if (!scope)
            return true;
        for (const auto& field : schema->items)
        {
            const auto value = field.value->as<AstExprConstantString>();
            if (!value || !field.key || !field.key->is<AstExprConstantString>())
                continue;
            const auto name = tua_ecs_spike::schemaTypeName({value->value.data, value->value.size});
            if (!tua_ecs_spike::schemaType(*scope, name))
                continue;
            if (name.prefix)
            {
                const auto owner = tua_ecs_spike::importedSchemaScope(*scope, name);
                const auto warning = warnedImports.find({owner, *name.prefix});
                if (warning != warnedImports.end())
                    facts.usedImports.insert(warning->second);
            }
            else
                useAlias(name.alias, value->location.begin);
        }
        return true;
    }

    TypeUsageFacts finish()
    {
        if (visited > 500000 || cancellation.requested())
            return {};
        std::set<Position> live(roots.begin(), roots.end());
        roots.assign(live.begin(), live.end());
        for (size_t index = 0; index < roots.size(); ++index)
            for (const auto& use : aliases.at(roots[index]).dependencies)
                if (live.insert(use).second)
                    roots.push_back(use);
        for (const auto& [position, alias] : aliases)
            if (!alias.name.empty() && alias.name.front() != '_' && !live.count(position))
                facts.unusedAliases.emplace_back(alias.location, alias.name);
        return std::move(facts);
    }
};

inline TypeUsageFacts checkedTypeUsage(const SourceModule& source, const Module& module,
    bool checkAliases, FrontendCancellationToken& cancellation)
{
    TypeUsage usage{module, cancellation};
    if (checkAliases && LintWarning::parseMask(source.hotcomments) != uint64_t(-1))
        for (const auto& [_, scope] : module.scopes)
            for (const auto& [name, location] : scope->typeAliasNameLocations)
                if (scope->privateTypeBindings.count(name) && !scope->exportedTypeBindings.count(name))
                {
                    usage.aliases.try_emplace(location.begin, TypeUsage::Alias{location, name, {}});
                    usage.aliasNames.insert(name);
                }
    usage.rememberWarnings(source, module.lintResult.errors);
    usage.rememberWarnings(source, module.lintResult.warnings);
    if (usage.aliases.empty() && usage.warnedImports.empty())
        return {};
    source.root->visit(&usage);
    return usage.finish();
}
} // namespace tua_editor
