#pragma once

// Isolated M5 research: trusted Signal payload contracts from actual checked
// upstream TypePacks. No synthetic dependency or second type engine.
#include "signal_index.hpp"
#include "../analyzer/ecs_magic.hpp"
#include <Luau/Clone.h>
#include <Luau/Module.h>
#include <Luau/Normalize.h>
#include <Luau/Subtyping.h>
#include <Luau/ToString.h>
#include <Luau/TypeFunctionRuntime.h>
#include <Luau/TypeUtils.h>
#include <Luau/Unifier.h>
#include <Luau/VisitType.h>
#include <memory>
#include <tuple>

namespace tua_signal_contract_spike
{
using namespace Luau;
using EventKey = std::pair<std::string, std::string>;
using SiteKey = std::tuple<std::string, unsigned, unsigned, unsigned, unsigned>;
using Json = nlohmann::json;

inline SiteKey siteKey(const std::string& module, const Location& call)
{
    return {module, call.begin.line, call.begin.column, call.end.line, call.end.column};
}

// Guard graph ownership; no general type inference. The first proof rejects
// pending, unresolved and unowned polymorphic payloads, not guesses.
struct ClosedPack : TypeOnceVisitor
{
    size_t remaining = 4096;
    bool closed = true;
    ClosedPack() : TypeOnceVisitor{"SignalContractClosedPack", true} {}

    bool visit(TypeId ty) override
    {
        if (!closed || remaining-- == 0)
            return closed = false;
        ty = follow(ty, FollowOption::DisableLazyTypeThunks);
        if (get<FreeType>(ty) || get<GenericType>(ty) || get<BlockedType>(ty) || get<PendingExpansionType>(ty) ||
            get<ErrorType>(ty) || get<AnyType>(ty) || get<UnknownType>(ty) || get<LazyType>(ty) || get<TypeFunctionInstanceType>(ty))
            return closed = false;
        if (auto table = get<TableType>(ty))
            if (table->state == TableState::Free || table->state == TableState::Generic)
                return closed = false;
        if (auto fn = get<FunctionType>(ty))
            if (!fn->generics.empty() || !fn->genericPacks.empty())
                return closed = false;
        return true;
    }

    bool visit(TypePackId pack) override
    {
        if (!closed || remaining-- == 0)
            return closed = false;
        pack = follow(pack);
        if (get<FreeTypePack>(pack) || get<GenericTypePack>(pack) || get<BlockedTypePack>(pack) ||
            get<ErrorTypePack>(pack) || get<TypeFunctionInstanceTypePack>(pack))
            return closed = false;
        return true;
    }
};

struct OwnedPack
{
    TypeArena arena;
    TypePackId pack = nullptr;
    ~OwnedPack() { unfreeze(arena); }
};
using Pack = std::shared_ptr<OwnedPack>;

inline Pack capturePack(const Module& module, const AstExprCall& call, NotNull<BuiltinTypes> builtins)
{
    if (!call.self || call.args.size == 0)
        return {};
    std::vector<TypeId> head;
    std::optional<TypePackId> tail;
    for (size_t index = 1; index < call.args.size; ++index)
    {
        const auto* expression = call.args.data[index];
        const auto actualPack = module.astTypePacks.find(expression);
        const auto actualType = module.astTypes.find(expression);
        if (index + 1 == call.args.size && actualPack)
        {
            auto [types, rest] = flatten(*actualPack);
            head.insert(head.end(), types.begin(), types.end());
            tail = rest;
        }
        else if (actualType)
        {
            TypeId actual = *actualType;
            if (expression->is<AstExprConstantString>())
                actual = builtins->stringType;
            else if (expression->is<AstExprConstantBool>())
                actual = builtins->booleanType;
            head.push_back(actual);
        }
        else if (actualPack)
        {
            auto [types, rest] = flatten(*actualPack);
            if (types.empty())
                return {};
            head.push_back(types.front());
        }
        else
            return {};
    }
    if (head.size() > 64)
        return {};
    ClosedPack guard;
    for (auto type : head)
        guard.traverse(type);
    if (tail)
        guard.traverse(*tail);
    if (!guard.closed)
        return {};
    auto owned = std::make_shared<OwnedPack>();
    CloneState cloneState{builtins, {}, {}};
    for (auto& type : head)
        type = clone(type, owned->arena, cloneState);
    if (tail)
        tail = clone(*tail, owned->arena, cloneState);
    owned->pack = owned->arena.addTypePack(std::move(head), tail);
    ClosedPack clonedGuard;
    clonedGuard.traverse(owned->pack);
    if (!clonedGuard.closed)
        return {};
    freeze(owned->arena);
    return owned;
}

// Complete checked packs use upstream mutual subtyping, never printed types.
// Arity and variadic-tail presence are part of the domain contract.
inline bool equivalent(const Pack& left, const Pack& right, NotNull<BuiltinTypes> builtins, const ScopePtr& scope)
{
    if (!left || !right)
        return left == right;
    if (left == right)
        return true;
    const auto [leftHead, leftTail] = flatten(left->pack);
    const auto [rightHead, rightTail] = flatten(right->pack);
    if (leftHead.size() != rightHead.size() || bool(leftTail) != bool(rightTail))
        return false;
    TypeArena comparison;
    InternalErrorReporter ice;
    UnifierSharedState shared{&ice};
    Normalizer normalizer{&comparison, builtins, NotNull{&shared}, SolverMode::New};
    TypeCheckLimits limits;
    TypeFunctionRuntime runtime{NotNull{&ice}, NotNull{&limits}};
    Subtyping subtyping{builtins, NotNull{&comparison}, NotNull{&normalizer}, NotNull{&runtime}, NotNull{&ice}};
    return subtyping.isSubtype(left->pack, right->pack, NotNull{scope.get()}, {}, {}).isSubtype &&
        subtyping.isSubtype(right->pack, left->pack, NotNull{scope.get()}, {}, {}).isSubtype;
}

struct EmitMarker final : tua_ecs_spike::NewSolverMagic
{
    bool infer(const MagicFunctionCallContext&) override { return false; }
};

// Marker is distinct from method spelling. Verified listeners are allowed
// a private, concrete upstream pack binding before constraint generation.
struct ListenerMarker
{
    virtual ~ListenerMarker() = default;
};

struct VarargSite
{
    Position annotationAt{0, 0};
    size_t fixedParameters = 0;
};

struct VarargAlias
{
    Pack contract;
    size_t fixedParameters;
};

struct Event
{
    std::vector<SiteKey> producers;
    std::set<std::string> consumers;
    bool explicitSchema = false;
};

struct State
{
    tua_domain_spike::SignalIndexCache index;
    std::map<SiteKey, EventKey> emitterSites;
    std::map<SiteKey, EventKey> listenerSites;
    std::map<EventKey, Event> events;
    std::map<SiteKey, Pack> captured;
    std::map<EventKey, Pack> contracts;
    std::map<SiteKey, VarargSite> verifiedVarargs;
    std::map<std::string, tua_domain_spike::ProjectedSource> projections;
    std::map<std::string, std::map<std::string, VarargAlias>> aliases;
    std::set<EventKey> conflicts;
    std::set<EventKey> completeContracts;
    std::set<EventKey> resetContracts;
    using EventGraph = std::map<EventKey, std::set<EventKey>>;
    EventGraph eventGraph;
    std::vector<std::string> checked;
    std::vector<std::string> contextApplied;
    Json captureTrace = Json::array();
    std::map<std::string, std::string> priorSources;
    size_t changes = 0;

    void topology(const Json& request)
    {
        index.update(request);
        std::map<SiteKey, EventKey> nextEmitters, nextListeners;
        std::map<EventKey, Event> nextEvents;
        for (const auto& [module, record] : index.facts())
            for (const auto& operation : record.facts.operations)
            {
                EventKey event{operation.bus, operation.event};
                SiteKey key = siteKey(module, operation.call);
                auto& group = nextEvents[event];
                group.explicitSchema |= operation.annotatedCallback || bool(operation.explicitPayload);
                if (operation.method == "emit")
                {
                    group.producers.push_back(key);
                    nextEmitters[key] = event;
                }
                else if ((operation.method == "on" || operation.method == "once") && operation.inlineCallback)
                {
                    group.consumers.insert(module);
                    nextListeners[key] = event;
                }
            }
        for (auto it = captured.begin(); it != captured.end();)
        {
            const auto& module = std::get<0>(it->first);
            auto next = nextEmitters.find(it->first);
            auto previous = emitterSites.find(it->first);
            if (next == nextEmitters.end() || previous == emitterSites.end() || next->second != previous->second ||
                !priorSources.count(module) || priorSources.at(module) != index.facts().at(module).source)
                it = captured.erase(it);
            else
                ++it;
        }
        for (auto it = verifiedVarargs.begin(); it != verifiedVarargs.end();)
        {
            const auto& module = std::get<0>(it->first);
            if (!nextListeners.count(it->first) || !listenerSites.count(it->first) ||
                nextListeners.at(it->first) != listenerSites.at(it->first) ||
                !priorSources.count(module) || priorSources.at(module) != index.facts().at(module).source)
                it = verifiedVarargs.erase(it);
            else
                ++it;
        }
        emitterSites = std::move(nextEmitters);
        listenerSites = std::move(nextListeners);
        events = std::move(nextEvents);
        priorSources.clear();
        for (const auto& [module, record] : index.facts())
            priorSources[module] = record.source;
        checked.clear();
        contextApplied.clear();
        captureTrace = Json::array();
        changes = 0;
        resetContracts.clear();
    }

    // Domain dependency graph: a module whose checked types depend on a
    // subscriber may emit another contract; use ordinary resolver reachability
    // (not lexical nesting guesses). This conservatively includes same-module
    // assignments and function calls outside a callback. Compute a bounded
    // transitive closure and reset only affected cycles, including a prior
    // cycle broken by this edit. No changes to actual require edges.
    std::set<std::string> invalidateCycles(const std::set<std::string>& changedModules,
        const std::map<std::pair<std::string, std::string>, std::string>& edges)
    {
        std::map<std::string, std::set<std::string>> imports;
        for (const auto& [module, _] : priorSources)
            imports[module].insert(module);
        for (const auto& [edge, target] : edges)
            imports[edge.first].insert(target);
        for (const auto& [middle, _] : imports)
            for (auto& [module, targets] : imports)
                if (targets.count(middle))
                    targets.insert(imports.at(middle).begin(), imports.at(middle).end());

        EventGraph next;
        std::set<EventKey> affected;
        for (const auto& [key, event] : events)
        {
            next[key];
            for (const auto& producer : event.producers)
            {
                const auto& reachable = imports[std::get<0>(producer)];
                for (const auto& dirty : changedModules)
                    if (reachable.count(dirty))
                        affected.insert(key);
                for (const auto& [influencer, other] : events)
                    for (const auto& consumer : other.consumers)
                        if (reachable.count(consumer))
                            next[influencer].insert(key);
            }
            for (const auto& consumer : event.consumers)
                if (changedModules.count(consumer))
                    affected.insert(key);
        }
        // Include edges that existed before the edit so deleted topology
        // cannot self-sustain a stale contract.
        EventGraph unionGraph = next;
        for (const auto& [key, targets] : eventGraph)
            unionGraph[key].insert(targets.begin(), targets.end());
        eventGraph = std::move(next);
        for (const auto& [middle, _] : unionGraph)
            for (auto& [key, targets] : unionGraph)
                if (targets.count(middle))
                    targets.insert(unionGraph.at(middle).begin(), unionGraph.at(middle).end());
        std::set<EventKey> reach = affected;
        for (const auto& key : affected)
            if (unionGraph.count(key))
                reach.insert(unionGraph.at(key).begin(), unionGraph.at(key).end());
        std::set<std::string> dirty;
        for (const auto& key : reach)
        {
            if (!events.count(key) || !unionGraph[key].count(key))
                continue;
            // No previous contracts on cold start: no stale SCC to clear.
            if (!contracts.count(key))
                continue;
            contracts.erase(key);
            completeContracts.erase(key);
            conflicts.erase(key);
            resetContracts.insert(key);
            const auto& event = events.at(key);
            dirty.insert(event.consumers.begin(), event.consumers.end());
            for (const auto& producer : event.producers)
            {
                captured.erase(producer);
                dirty.insert(std::get<0>(producer));
            }
        }
        return dirty;
    }

    Position originalPosition(const std::string& module, Position position, bool end = false) const
    {
        auto projected = projections.find(module);
        if (projected == projections.end())
            return position;
        const auto& map = projected->second;
        return tua_domain_spike::positionAt(map.original,
            map.toOriginal(tua_domain_spike::offset(map.projected, position), end));
    }

    SiteKey originalSite(const std::string& module, const Location& span) const
    {
        return siteKey(module, Location{originalPosition(module, span.begin), originalPosition(module, span.end, true)});
    }

    // Source-backed analysis-only annotation. The authored callback remains
    // annotation-free. Luau's existing private pack binding accepts a
    // concrete finite heterogeneous pack or variadic tail, not merely a
    // stringified type. Every generated identifier is reserved by preflight.
    std::map<std::string, std::string> project()
    {
        projections.clear();
        aliases.clear();
        for (const auto& [site, vararg] : verifiedVarargs)
        {
            auto found = listenerSites.find(site);
            if (found == listenerSites.end() || !contracts.count(found->second))
                continue;
            const auto& module = std::get<0>(site);
            const auto name = "__TuaSignalContractPack" + std::to_string(std::get<1>(site)) + "_" + std::to_string(std::get<2>(site));
            auto& source = projections[module];
            source.original = priorSources.at(module);
            source.replace(Location{vararg.annotationAt, vararg.annotationAt}, ": " + name + "...");
            aliases[module][name] = {contracts.at(found->second), vararg.fixedParameters};
        }
        auto result = priorSources;
        for (auto& [module, source] : projections)
        {
            source.finish();
            result[module] = source.projected;
        }
        return result;
    }

    void prepareScope(const std::string& module, const ScopePtr& scope, NotNull<BuiltinTypes> builtins)
    {
        auto found = aliases.find(module);
        if (found == aliases.end())
            return;
        TypeArena* arena = scope->returnType->owningArena;
        if (!arena || !arena->owningModule || arena->owningModule->name != module)
            throw std::runtime_error("Signal scope did not own module type arena");
        for (const auto& [name, alias] : found->second)
        {
            CloneState cloneState{builtins, {}, {}};
            auto actual = clone(alias.contract->pack, *arena, cloneState);
            auto extended = extendTypePack(*arena, builtins, actual, alias.fixedParameters);
            scope->privateTypePackBindings[name] = extended.tail.value_or(arena->addTypePack({}));
        }
    }

    Pack listenerContract(const std::string& module, const AstExprCall& call) const
    {
        auto found = listenerSites.find(originalSite(module, call.location));
        if (found == listenerSites.end())
            return {};
        auto contract = contracts.find(found->second);
        return contract == contracts.end() ? Pack{} : contract->second;
    }

    // Called by upstream FrontendOptions::customModuleCheck for each actual
    // dirty checked module. Pointers never outlive the callback.
    void capture(const SourceModule& source, const Module& module, NotNull<BuiltinTypes> builtins)
    {
        checked.push_back(source.name);
        for (auto it = captured.begin(); it != captured.end();)
        {
            if (std::get<0>(it->first) == source.name)
                it = captured.erase(it);
            else
                ++it;
        }
        struct Capture : AstVisitor
        {
            State& state;
            const Module& module;
            NotNull<BuiltinTypes> builtins;
            Capture(State& state, const Module& module, NotNull<BuiltinTypes> builtins)
                : state(state), module(module), builtins(builtins) {}
            bool visit(AstExprCall* call) override
            {
                const auto key = state.originalSite(module.name, call->location);
                if (state.listenerSites.count(key) && call->args.size == 2)
                {
                    const auto resolved = module.astOriginalCallTypes.find(call->func);
                    const auto* fn = resolved ? get<FunctionType>(follow(*resolved)) : nullptr;
                    const auto* callback = call->args.data[1]->as<AstExprFunction>();
                    if (fn && fn->magic && dynamic_cast<ListenerMarker*>(fn->magic.get()) && callback && callback->vararg)
                    {
                        if (!callback->varargAnnotation)
                            state.verifiedVarargs[key] = {state.originalPosition(module.name, callback->varargLocation.end, true),
                                callback->args.size};
                    }
                    else
                        state.verifiedVarargs.erase(key);
                }
                if (state.emitterSites.count(key))
                {
                    // Actual resolved host function type, not raw method
                    // spelling or a coincidentally similar authored table.
                    const auto resolved = module.astOriginalCallTypes.find(call->func);
                    const auto* fn = resolved ? get<FunctionType>(follow(*resolved)) : nullptr;
                    Json trace{{"module", module.name}, {"resolved", bool(fn)}, {"magic", bool(fn && fn->magic)},
                        {"marker", bool(fn && fn->magic && dynamic_cast<EmitMarker*>(fn->magic.get()))}, {"arguments", Json::array()}};
                    for (auto arg : call->args)
                    {
                        auto type = module.astTypes.find(arg);
                        auto pack = module.astTypePacks.find(arg);
                        trace["arguments"].push_back({{"type", type ? Json(toString(*type)) : Json(nullptr)},
                            {"pack", pack ? Json(toString(*pack)) : Json(nullptr)}});
                    }
                    if (fn && fn->magic && dynamic_cast<EmitMarker*>(fn->magic.get()))
                        state.captured[key] = capturePack(module, *call, builtins);
                    else
                        state.captured[key] = {};
                    trace["captured"] = bool(state.captured[key]);
                    state.captureTrace.push_back(std::move(trace));
                }
                return true;
            }
            bool visit(AstType*) override { return false; }
        } visitor{*this, module, builtins};
        source.root->visit(&visitor);
    }

    std::set<std::string> publish(NotNull<BuiltinTypes> builtins, const ScopePtr& scope,
        const std::set<EventKey>& active)
    {
        std::set<std::string> dirty;
        for (const auto& key : active)
        {
            const auto& event = events.at(key);
            conflicts.erase(key);
            completeContracts.erase(key);
            Pack next;
            bool complete = !event.explicitSchema && !event.producers.empty();
            if (!event.explicitSchema)
                for (const auto& producer : event.producers)
                {
                    auto found = captured.find(producer);
                    if (found == captured.end() || !found->second)
                    {
                        complete = false;
                        continue;
                    }
                    if (!next)
                        next = found->second;
                    else if (!equivalent(next, found->second, builtins, scope))
                    {
                        conflicts.insert(key);
                        complete = false;
                        next.reset();
                        break;
                    }
                }
            if (complete)
                completeContracts.insert(key);
            // A known seed may bootstrap a cycle. It is provisional until
            // every producer is captured and mutually consistent; never
            // returned as a qualified contract to consumers of the API.
            auto old = contracts.find(key);
            if (old == contracts.end() && !next)
                continue;
            if (old != contracts.end() && equivalent(old->second, next, builtins, scope))
                continue;
            if (next)
                contracts[key] = std::move(next);
            else if (old != contracts.end())
                contracts.erase(old);
            dirty.insert(event.consumers.begin(), event.consumers.end());
            ++changes;
        }
        for (auto it = contracts.begin(); it != contracts.end();)
        {
            if (!events.count(it->first))
            {
                completeContracts.erase(it->first);
                it = contracts.erase(it);
            }
            else
                ++it;
        }
        return dirty;
    }
};

struct Listener final : tua_ecs_spike::NewSolverMagic, MagicFunctionExpectedArguments, ListenerMarker
{
    State& state;
    explicit Listener(State& state) : state(state) {}

    bool infer(const MagicFunctionCallContext&) override { return false; }

    void expectedArguments(NotNull<ConstraintSolver> solver, NotNull<const Constraint>,
        const FunctionCheckConstraint& call, std::vector<TypeId>& expected) const override
    {
        if (expected.size() < 3 || !call.callSite)
            return;
        auto contract = state.listenerContract(solver->module->name, *call.callSite);
        if (!contract)
            return;
        CloneState cloneState{solver->builtinTypes, {}, {}};
        TypePackId pack = clone(contract->pack, *solver->arena, cloneState);
        if (call.callSite->args.size == 2)
            if (const auto* callback = call.callSite->args.data[1]->as<AstExprFunction>())
            {
                auto extended = extendTypePack(*solver->arena, solver->builtinTypes, pack, callback->args.size);
                pack = solver->arena->addTypePack(std::move(extended.head), extended.tail);
            }
        expected[2] = solver->arena->addType(FunctionType{pack, solver->arena->addTypePack({})});
        state.contextApplied.push_back(solver->module->name);
    }

    bool typeCheck(const MagicFunctionTypeCheckContext& context) override
    {
        auto contract = state.listenerContract(context.typechecker->module->name, *context.callSite);
        if (!contract || context.callSite->args.size != 2)
            return false;
        auto& arena = context.typechecker->module->internalTypes;
        CloneState cloneState{context.builtinTypes, {}, {}};
        TypePackId pack = clone(contract->pack, arena, cloneState);
        auto callback = context.callSite->args.data[1];
        if (auto actual = context.typechecker->module->astTypes.find(callback))
        {
            TypeId expected = arena.addType(FunctionType{pack, arena.addTypePack({})});
            context.typechecker->testIsSubtype(*actual, expected, callback->location);
        }
        return false;
    }
};

inline constexpr const char* definitions = R"(
export type Signal = {
  emit: (self: Signal, event: string, ...unknown) -> (),
  on: <T...>(self: Signal, event: string, handler: (T...) -> ()) -> ((T...) -> ()),
  once: <T...>(self: Signal, event: string, handler: (T...) -> ()) -> ((T...) -> ()),
}
declare function signal(): Signal
)";

inline void attach(GlobalTypes& globals, State& state)
{
    auto signal = globals.globalScope->lookupType("Signal");
    auto constructor = tua_ecs_spike::lookupHostBinding(globals, "signal");
    if (!signal || !constructor)
        throw std::runtime_error("Missing actual Signal host definitions");
    auto registerType = [&](TypeId type) {
        attachMagicFunction(tua_ecs_spike::requiredMember(type, "emit"), std::make_shared<EmitMarker>());
        for (const char* method : {"on", "once"})
            attachMagicFunction(tua_ecs_spike::requiredMember(type, method), std::make_shared<Listener>(state));
    };
    registerType(signal->type);
    registerType(tua_ecs_spike::requiredReturn(*constructor));
}
} // namespace tua_signal_contract_spike
