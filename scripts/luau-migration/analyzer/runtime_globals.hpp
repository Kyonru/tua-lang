#pragma once

#include "authored_expression.hpp"
#include <Luau/Frontend.h>
#include <Luau/Lexer.h>
#include <Luau/Type.h>
#include <algorithm>
#include <map>
#include <set>
#include <vector>

namespace tua_runtime_globals
{
using namespace Luau;
using RequireKey = std::pair<ModuleName, std::string>;

struct RequireSite
{
    std::string literal;
    Position end;
};

struct SourceFacts
{
    struct DirectWrites
    {
        Position first;
        size_t count = 0;
    };

    std::map<std::string, Position> firstReads;
    std::map<std::string, size_t> writes;
    std::map<std::string, DirectWrites> topLevelWrites;
    std::set<std::string> declaredFunctions;
    std::set<std::string> requireLiterals;
    std::vector<RequireSite> topLevelRequires;
    bool unknownGlobalWrite = false;

    void recordRead(const AstExprGlobal& node)
    {
        const auto [first, _] = firstReads.try_emplace(node.name.value, node.location.begin);
        first->second = std::min(first->second, node.location.begin);
    }

    void collectTopLevel(const AstStatBlock& source)
    {
        const auto addWrite = [&](const AstExpr* target) {
            if (const auto global = target->as<AstExprGlobal>())
            {
                const auto [writes, _] = topLevelWrites.try_emplace(global->name.value, DirectWrites{global->location.begin});
                ++writes->second.count;
            }
        };
        const auto addRequire = [&](const AstExpr* expression) {
            const auto call = tua_source::ungroup(expression)->as<AstExprCall>();
            if (!call || call->self || call->args.size != 1)
                return;
            const auto callee = tua_source::ungroup(call->func)->as<AstExprGlobal>();
            const auto literal = call->args.data[0]->as<AstExprConstantString>();
            if (callee && callee->name == "require" && literal && literal->value.size > 0)
                topLevelRequires.push_back({std::string(literal->value.data, literal->value.size), call->location.end});
        };
        for (const auto statement : source.body)
        {
            if (const auto call = statement->as<AstStatExpr>())
                addRequire(call->expr);
            else if (const auto locals = statement->as<AstStatLocal>())
                for (const auto value : locals->values)
                    addRequire(value);
            else if (const auto returned = statement->as<AstStatReturn>())
                for (const auto value : returned->list)
                    addRequire(value);
            else if (const auto assignment = statement->as<AstStatAssign>())
            {
                for (const auto target : assignment->vars)
                    addWrite(target);
                for (const auto value : assignment->values)
                    addRequire(value);
            }
            else if (const auto function = statement->as<AstStatFunction>())
            {
                addWrite(function->name);
                if (const auto global = function->name->as<AstExprGlobal>())
                    declaredFunctions.emplace(global->name.value);
            }
        }
    }

    bool canImportAtFirstRead(const std::string& name, Position firstRead) const
    {
        const auto total = writes.find(name);
        if (total == writes.end())
            return true;
        // Luau's dataflow owns later ordinary assignments. Seeding this
        // binding must not precede a caller's own definition at the use.
        const auto direct = topLevelWrites.find(name);
        return direct != topLevelWrites.end() && direct->second.count == total->second &&
            firstRead < direct->second.first;
    }
};

using Edges = std::map<RequireKey, ModuleName>;
using RuntimeEdges = std::set<RequireKey>;

inline const ModuleName* runtimeTarget(const ModuleName& from, const std::string& literal,
    const Edges& edges, const RuntimeEdges& runtimeEdges)
{
    const RequireKey key{from, literal};
    if (!runtimeEdges.count(key))
        return nullptr;
    const auto target = edges.find(key);
    return target == edges.end() ? nullptr : &target->second;
}

inline bool hasOpaqueLoader(const ModuleName& module, const SourceFacts& facts, const Edges& edges)
{
    return std::any_of(facts.requireLiterals.begin(), facts.requireLiterals.end(), [&](const std::string& literal) {
        const auto target = edges.find({module, literal});
        return target == edges.end() || target->second == "@tua-host-modules/optional-runtime-require.luau";
    });
}

inline std::set<ModuleName> reachableModules(const ModuleName& module, const Edges& edges,
    const RuntimeEdges& runtimeEdges, FrontendCancellationToken& cancellation)
{
    std::set<ModuleName> reachable;
    std::vector<ModuleName> pending{module};
    while (!pending.empty() && !cancellation.requested())
    {
        auto name = std::move(pending.back());
        pending.pop_back();
        if (!reachable.insert(name).second)
            continue;
        for (auto edge = runtimeEdges.lower_bound({name, {}});
            edge != runtimeEdges.end() && edge->first == name; ++edge)
            pending.push_back(edges.at(*edge));
    }
    return reachable;
}

// The earliest unconditional loader call in this consumer that makes a
// module available. Transitive requirements are guaranteed only through
// top-level calls in each dependency.
template<typename Lookup>
std::map<ModuleName, Position> activationSites(const ModuleName& module, const SourceFacts& source,
    const Edges& edges, const RuntimeEdges& runtimeEdges, const Lookup& facts,
    FrontendCancellationToken& cancellation)
{
    std::map<ModuleName, Position> sites;
    for (const auto& require : source.topLevelRequires)
    {
        if (cancellation.requested())
            return {};
        const auto target = runtimeTarget(module, require.literal, edges, runtimeEdges);
        if (!target)
            continue;
        std::vector<ModuleName> pending{*target};
        while (!pending.empty() && !cancellation.requested())
        {
            auto name = std::move(pending.back());
            pending.pop_back();
            if (name == module)
                return {};
            if (!sites.emplace(name, require.end).second)
                continue;
            if (const auto qualified = facts(name))
                for (const auto& dependency : qualified->topLevelRequires)
                    if (const auto imported = runtimeTarget(name, dependency.literal, edges, runtimeEdges))
                        pending.push_back(*imported);
        }
    }
    return sites;
}

// Binding types point into modules already checked by this Frontend. Keep
// their owners alive for the lifetime of each consumer scope.
struct ScopeImports
{
    std::map<ModuleName, std::vector<ModulePtr>> owners;

    template<typename Lookup>
    void prepare(Frontend& frontend, const ModuleName& module, const ScopePtr& scope,
        const Edges& edges, const RuntimeEdges& runtimeEdges, const Lookup& facts,
        FrontendCancellationToken& cancellation)
    {
        owners.erase(module);
        const auto source = facts(module);
        const auto consumer = frontend.getSourceModule(module);
        if (!source || !consumer || source->unknownGlobalWrite || source->firstReads.empty() ||
            source->topLevelRequires.empty() || hasOpaqueLoader(module, *source, edges))
            return;
        const auto sites = activationSites(module, *source, edges, runtimeEdges, facts, cancellation);
        if (sites.empty() || cancellation.requested())
            return;

        struct Candidate
        {
            ModuleName provider;
            bool blocked = false;
        };
        std::map<std::string, Candidate> candidates;
        const auto reachable = reachableModules(module, edges, runtimeEdges, cancellation);
        for (const auto& dependency : reachable)
        {
            if (cancellation.requested())
                return;
            if (dependency == module)
                continue;
            const auto defined = facts(dependency);
            if (!defined || defined->unknownGlobalWrite || hasOpaqueLoader(dependency, *defined, edges))
                return;
            for (const auto& [name, writes] : defined->writes)
            {
                const auto read = source->firstReads.find(name);
                if (read == source->firstReads.end() || !source->canImportAtFirstRead(name, read->second))
                    continue;
                auto& candidate = candidates[name];
                const auto site = sites.find(dependency);
                if (writes != 1 || !defined->declaredFunctions.count(name) || !candidate.provider.empty() ||
                    site == sites.end() || read->second < site->second)
                    candidate.blocked = true;
                else
                    candidate.provider = dependency;
            }
        }
        std::vector<ModulePtr> retained;
        for (const auto& [name, candidate] : candidates)
        {
            if (cancellation.requested())
                break;
            if (candidate.blocked || candidate.provider.empty())
                continue;
            const auto useName = consumer->names->get(name.c_str());
            if (!useName.value)
                continue;
            const Symbol symbol(useName);
            if (scope->lookup(symbol))
                continue;
            const auto provider = frontend.moduleResolver.getModule(candidate.provider);
            const auto providerSource = frontend.getSourceModule(candidate.provider);
            if (!provider || !providerSource || !provider->errors.empty())
                continue;
            const auto declarationName = providerSource->names->get(name.c_str());
            if (!declarationName.value)
                continue;
            const auto type = provider->getModuleScope()->lookup(Symbol(declarationName));
            const auto function = type ? get<FunctionType>(follow(*type)) : nullptr;
            if (!function || !function->definition || function->definition->definitionModuleName != candidate.provider)
                continue;
            scope->bindings.emplace(symbol, Binding{*type, function->definition->originalNameLocation});
            retained.push_back(provider);
        }
        if (!retained.empty())
            owners.emplace(module, std::move(retained));
    }
};
}
