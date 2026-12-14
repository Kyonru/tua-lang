#pragma once

// Checked Signal contracts for source sites whose exact payload cannot be
// represented by the ordinary M2 source projection. This owns only domain
// topology and cloned upstream TypePacks, never a second general solver.
#include "signal_index.hpp"
#include "../analyzer/ecs_magic.hpp"
#include <Luau/Cancellation.h>
#include <Luau/Clone.h>
#include <Luau/Frontend.h>
#include <Luau/Module.h>
#include <Luau/Normalize.h>
#include <Luau/Subtyping.h>
#include <Luau/TxnLog.h>
#include <Luau/TypeFunctionRuntime.h>
#include <Luau/TypeUtils.h>
#include <Luau/Unifier.h>
#include <Luau/VisitType.h>
#include <tuple>

namespace tua_domain_spike
{
namespace signal_contract
{
using namespace Luau;
using EventKey = SignalIndexCache::EventIdentity;
using SiteKey = std::tuple<std::string, unsigned, unsigned, unsigned, unsigned>;
using Edges = std::map<std::pair<std::string, std::string>, std::string>;
using EventGraph = std::map<EventKey, std::set<EventKey>>;

inline SiteKey siteKey(const std::string& module, const Location& call)
{
    return {module, call.begin.line, call.begin.column, call.end.line, call.end.column};
}

// Guard graph ownership; no general type inference. The contract rejects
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
        if (ty->persistent && !get<AnyType>(ty) && !get<UnknownType>(ty) && !get<ErrorType>(ty))
            return false; // host/global graph owns this stable type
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

inline Pack ownPack(std::vector<TypeId> head, std::optional<TypePackId> tail, NotNull<BuiltinTypes> builtins)
{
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

inline Pack captureCallback(const Module& module, const AstExprFunction& callback, NotNull<BuiltinTypes> builtins)
{
    auto actual = module.astTypes.find(&callback);
    auto function = actual ? get<FunctionType>(follow(*actual)) : nullptr;
    if (!function)
        return {};
    auto [head, tail] = flatten(function->argTypes);
    if (head.size() != callback.args.size)
        return {};
    if (!callback.vararg)
        tail.reset(); // omit upstream's hidden variadic acceptance tail
    else if (tail && get<VariadicTypePack>(follow(*tail)) && get<VariadicTypePack>(follow(*tail))->hidden)
        return {};
    return ownPack(std::move(head), tail, builtins);
}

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
            // Non-final expressions are adjusted to exactly one value.
            head.push_back(first(*actualPack).value_or(builtins->nilType));
        }
        else
            return {};
    }
    return ownPack(std::move(head), tail, builtins);
}

// Complete checked packs use upstream mutual subtyping, never printed types.
// Arity and variadic-tail presence are part of the domain contract.
inline std::optional<bool> equivalent(const Pack& left, const Pack& right, NotNull<BuiltinTypes> builtins, const ScopePtr& scope, const std::shared_ptr<FrontendCancellationToken>& cancellation)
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
    limits.cancellationToken = cancellation;
    limits.unifierIterationLimit = 10000;
    TypeFunctionRuntime runtime{NotNull{&ice}, NotNull{&limits}};
    Subtyping subtyping{builtins, NotNull{&comparison}, NotNull{&normalizer}, NotNull{&runtime}, NotNull{&ice}};
    const auto forward = subtyping.isSubtype(left->pack, right->pack, NotNull{scope.get()}, {}, {});
    const auto reverse = subtyping.isSubtype(right->pack, left->pack, NotNull{scope.get()}, {}, {});
    if (forward.normalizationTooComplex || reverse.normalizationTooComplex ||
        !forward.assumedConstraints.empty() || !reverse.assumedConstraints.empty())
        return std::nullopt; // never mislabel resource exhaustion as a conflict
    return forward.isSubtype && reverse.isSubtype;
}

struct EmitMarker : tua_ecs_spike::NewSolverMagic
{
    bool infer(const MagicFunctionCallContext&) override { return false; }
};

struct Event
{
    bool explicitSchema = false;
    std::map<SiteKey, Location> schemaSpans;
    std::vector<SiteKey> producers;
    std::set<std::string> consumers;
    std::set<std::string> modules;
    std::string anchorModule;
    Location anchor{Position{0, 0}, Position{0, 0}};
};

inline Json eventLocation(const EventKey& key, const Event& event)
{
    return {{"bus", key.first}, {"event", signal_index::eventLabel(key.second)}, {"module", event.anchorModule},
        {"span", {{"start", {event.anchor.begin.line, event.anchor.begin.column}}, {"end", {event.anchor.end.line, event.anchor.end.column}}}}};
}

} // namespace signal_contract

class SignalContracts
{
    using EventKey = signal_contract::EventKey;
    using SiteKey = signal_contract::SiteKey;
    using Pack = signal_contract::Pack;
    using Event = signal_contract::Event;
    using Edges = signal_contract::Edges;
    using EventGraph = signal_contract::EventGraph;

    // Only immutable source maps in the owning adapter Session. No checked
    // Module pointer or AstNode survives capture.
    const ProjectionMapping* mapping = nullptr;
    size_t generation = 0;
    std::map<SiteKey, EventKey> emitterSites, consumerSites, schemaSites;
    std::map<SiteKey, std::set<EventKey>> producerContexts;
    std::map<EventKey, Event> events;
    std::map<SiteKey, Pack> captured;
    std::map<EventKey, Pack> contracts;
    std::set<EventKey> complete, conflicts, pendingEvents;
    std::set<std::string> influenceModules;
    std::map<std::string, std::set<EventKey>> moduleEvents;
    std::map<std::string, std::vector<SignalIndexCache::PackBinding>> bindings;
    std::map<std::string, std::vector<SignalIndexCache::ParameterBinding>> parameterBindings;
    std::map<std::string, std::pair<std::string, std::string>> busDefinitions;
    std::map<std::string, std::set<std::string>> imports;
    EventGraph graph;
    std::set<EventKey> resetEvents;
    size_t contractChanges = 0;
    size_t captures = 0;

    // Each traversal visits only an actual authored dependency closure.
    // Budget is shared by all graph operations for one request, preventing
    // an accidental dense event/module product on an adversarial snapshot.
    static constexpr size_t graphLimit = 1000000;
    size_t work = 0;

    void step()
    {
        if (++work > graphLimit)
            throw std::runtime_error("Signal contract dependency work exceeds bound");
    }

    std::set<std::string> dependencies(const std::string& module)
    {
        std::set<std::string> result;
        std::vector<std::string> pending{module};
        while (!pending.empty())
        {
            auto next = std::move(pending.back());
            pending.pop_back();
            step();
            if (!result.insert(next).second)
                continue;
            auto found = imports.find(next);
            if (found != imports.end())
                pending.insert(pending.end(), found->second.begin(), found->second.end());
        }
        return result;
    }

    std::set<EventKey> reachable(const EventGraph& g, const EventKey& key)
    {
        std::set<EventKey> result;
        std::vector<EventKey> pending;
        if (auto found = g.find(key); found != g.end())
            pending.assign(found->second.begin(), found->second.end());
        while (!pending.empty())
        {
            auto next = std::move(pending.back());
            pending.pop_back();
            step();
            if (!result.insert(next).second)
                continue;
            auto found = g.find(next);
            if (found != g.end())
                pending.insert(pending.end(), found->second.begin(), found->second.end());
        }
        return result;
    }

    Position originalPosition(const std::string& module, Position position, bool end = false) const
    {
        if (mapping)
            if (auto projected = mapping->modules.find(module); projected != mapping->modules.end() && mapping->applied)
            {
                const auto& source = projected->second;
                return positionAt(source.original, source.toOriginal(offset(source.projected, position), end));
            }
        return position;
    }

    SiteKey originalSite(const std::string& module, const Location& span) const
    {
        return signal_contract::siteKey(module,
            Location{originalPosition(module, span.begin), originalPosition(module, span.end, true)});
    }

    Pack contract(const ModuleName& module, const AstExprCall& call) const
    {
        auto site = consumerSites.find(originalSite(module, call.location));
        if (site == consumerSites.end())
            return {};
        auto found = contracts.find(site->second);
        return found == contracts.end() ? Pack{} : found->second;
    }

    struct Consumer final : tua_ecs_spike::NewSolverMagic, MagicFunctionExpectedArguments
    {
        SignalContracts& owner;
        std::string method;
        Consumer(SignalContracts& owner, std::string method)
            : owner(owner), method(std::move(method)) {}

        TypeId handler(TypeArena& arena, NotNull<BuiltinTypes> builtins, const Pack& actual,
            const AstExprFunction* callback = nullptr) const
        {
            CloneState cloneState{builtins, {}, {}};
            TypePackId pack = clone(actual->pack, arena, cloneState);
            if (callback)
            {
                auto extended = extendTypePack(arena, builtins, pack, callback->args.size);
                pack = arena.addTypePack(std::move(extended.head), extended.tail);
            }
            return arena.addType(FunctionType{pack, arena.addTypePack({})});
        }

        bool infer(const MagicFunctionCallContext& context) override
        {
            auto actual = owner.contract(context.solver->module->name, *context.callSite);
            if (!actual || method != "listeners")
                return false;
            auto& arena = *context.solver->arena;
            TypeId callback = handler(arena, context.solver->builtinTypes, actual);
            TableType list{TableState::Sealed, TypeLevel{}};
            list.indexer = TableIndexer{context.solver->builtinTypes->numberType, callback};
            tua_ecs_spike::bindResult(context, arena.addType(std::move(list)));
            return true;
        }

        void expectedArguments(NotNull<ConstraintSolver> solver, NotNull<const Constraint>,
            const FunctionCheckConstraint& call, std::vector<TypeId>& expected) const override
        {
            if (method == "listeners" || expected.size() < 3 || !call.callSite || call.callSite->args.size != 2)
                return;
            auto actual = owner.contract(solver->module->name, *call.callSite);
            if (!actual)
                return;
            auto callback = call.callSite->args.data[1]->as<AstExprFunction>();
            expected[2] = handler(*solver->arena, solver->builtinTypes, actual, callback);
            // off/remove accept nil, as do the ordinary host declarations.
            if ((method == "off" || method == "remove") && !callback)
                expected[2] = solver->arena->addType(UnionType{{expected[2], solver->builtinTypes->nilType}});
        }

        bool typeCheck(const MagicFunctionTypeCheckContext& context) override
        {
            if (method == "listeners" || context.callSite->args.size != 2)
                return false;
            auto actual = owner.contract(context.typechecker->module->name, *context.callSite);
            if (!actual)
                return false;
            auto& arena = context.typechecker->module->internalTypes;
            const auto* callback = context.callSite->args.data[1];
            if (auto checked = context.typechecker->module->astTypes.find(callback))
            {
                TypeId expected = handler(arena, context.builtinTypes, actual);
                if (method == "off" || method == "remove")
                    expected = arena.addType(UnionType{{expected, context.builtinTypes->nilType}});
                context.typechecker->testIsSubtype(*checked, expected, callback->location);
                // The resolved method and literal event already establish
                // receiver/name; for exactly one callback argument, this
                // is the complete specialized call check. Do not duplicate
                // the same ordinary overload diagnostic afterward.
                const auto [head, tail] = flatten(context.arguments);
                if (head.size() == 3 && !tail)
                    return true;
            }
            return false;
        }
    };

    // Explicit schemas are establishing callback packs, not consensus of
    // emitted values. The actual resolved emitter's ordinary variadic host
    // declaration receives this exact checked schema in both phases.
    struct Emitter final : signal_contract::EmitMarker, MagicFunctionExpectedArguments
    {
        SignalContracts& owner;
        explicit Emitter(SignalContracts& owner) : owner(owner) {}
        Pack contract(const ModuleName& module, const AstExprCall& call) const
        {
            auto site = owner.emitterSites.find(owner.originalSite(module, call.location));
            if (site == owner.emitterSites.end() || !owner.events.at(site->second).explicitSchema)
                return {};
            auto actual = owner.contracts.find(site->second);
            return actual == owner.contracts.end() ? Pack{} : actual->second;
        }
        void expectedArguments(NotNull<ConstraintSolver> solver, NotNull<const Constraint>,
            const FunctionCheckConstraint& call, std::vector<TypeId>& expected) const override
        {
            if (!call.callSite || !call.callSite->self || call.callSite->args.size < 2 || expected.size() < 2 || call.callSite->args.size > 65)
                return;
            auto actual = contract(solver->module->name, *call.callSite);
            if (!actual)
                return;
            CloneState cloneState{solver->builtinTypes, {}, {}};
            auto pack = clone(actual->pack, *solver->arena, cloneState);
            auto extended = extendTypePack(*solver->arena, solver->builtinTypes, pack, call.callSite->args.size - 1);
            expected.resize(2);
            for (size_t i = 0; i < extended.head.size(); ++i)
            {
                TypeId type = extended.head[i];
                const AstExpr* expression = call.callSite->args.data[i + 1];
                while (const auto* group = expression->as<AstExprGroup>())
                    expression = group->expr;
                if (expression->is<AstExprFunction>())
                    if (const auto* optional = get<UnionType>(follow(type)))
                    {
                        // A literal lambda is non-nil. Select only an exact
                        // optional function, retaining the whole union for
                        // the actual specialized subtype validation below.
                        TypeId nonNil = nullptr;
                        for (auto part : optional->options)
                            if (follow(part) != solver->builtinTypes->nilType)
                            {
                                if (nonNil)
                                {
                                    nonNil = nullptr;
                                    break;
                                }
                                nonNil = part;
                            }
                        if (nonNil && get<FunctionType>(follow(nonNil)))
                            type = nonNil;
                    }
                expected.push_back(type);
            }
        }
        bool typeCheck(const MagicFunctionTypeCheckContext& context) override
        {
            auto actual = contract(context.typechecker->module->name, *context.callSite);
            if (!actual)
                return false;
            auto& arena = context.typechecker->module->internalTypes;
            CloneState cloneState{context.builtinTypes, {}, {}};
            auto expected = clone(actual->pack, arena, cloneState);
            auto [head, tail] = flatten(context.arguments);
            if (head.size() < 2)
                return false;
            head.erase(head.begin(), head.begin() + 2);
            const auto [minimum, maximum] = getParameterExtents(TxnLog::empty(), expected);
            if (!tail && (head.size() < minimum || (maximum && head.size() > *maximum)))
                context.typechecker->reportError(CountMismatch{minimum, maximum, head.size(), CountMismatch::Arg}, context.callSite->location);
            else
            {
                if (!tail)
                {
                    const auto [fixed, _tail] = flatten(expected);
                    while (head.size() < fixed.size())
                        head.push_back(context.builtinTypes->nilType);
                }
                context.typechecker->testIsSubtype(arena.addTypePack(head, tail), expected, context.callSite->location);
            }
            return true;
        }
    };

    void prepareScope(Frontend& frontend, const ModuleName& module, const ScopePtr& scope)
    {
        auto found = bindings.find(module);
        auto parameters = parameterBindings.find(module);
        if (found == bindings.end() && parameters == parameterBindings.end())
            return;
        TypeArena* arena = scope->returnType->owningArena;
        if (!arena || !arena->owningModule || arena->owningModule->name != module)
            throw std::runtime_error("Signal pack scope does not own module arena");
        if (parameters != parameterBindings.end())
            for (const auto& binding : parameters->second)
            {
                TypeId actual = frontend.builtinTypes->unknownType;
                if (auto contract = contracts.find(binding.event); contract != contracts.end())
                {
                    CloneState cloneState{frontend.builtinTypes, {}, {}};
                    auto cloned = clone(contract->second->pack, *arena, cloneState);
                    auto pack = extendTypePack(*arena, frontend.builtinTypes, cloned, binding.parameter + 1);
                    actual = binding.parameter < pack.head.size() ? pack.head[binding.parameter] : frontend.builtinTypes->nilType;
                }
                scope->privateTypeBindings[binding.name] = TypeFun{actual};
            }
        if (found == bindings.end())
            return;
        for (const auto& binding : found->second)
        {
            TypePackId actual = nullptr;
            if (!binding.staticSchema.empty())
            {
                auto type = frontend.globals.globalScope->lookupType(binding.staticSchema);
                const auto* function = type ? get<FunctionType>(follow(type->type)) : nullptr;
                if (!function)
                    throw std::runtime_error("Missing exact static Signal schema");
                actual = function->argTypes;
            }
            else if (auto contract = contracts.find(binding.event); contract != contracts.end())
                actual = contract->second->pack;
            if (!actual)
            {
                // Only an internal convergence input: missing establishing
                // contracts are explicitly unqualified before response; a
                // contradictory inferred event is the legacy unknown case.
                scope->privateTypePackBindings[binding.name] = frontend.builtinTypes->unknownTypePack;
                continue;
            }
            CloneState cloneState{frontend.builtinTypes, {}, {}};
            auto cloned = clone(actual, *arena, cloneState);
            auto extended = extendTypePack(*arena, frontend.builtinTypes, cloned, binding.fixedParameters);
            scope->privateTypePackBindings[binding.name] = extended.tail.value_or(arena->addTypePack({}));
        }
    }

    void capture(const SourceModule& source, const Module& module, NotNull<BuiltinTypes> builtins)
    {
        auto relevant = moduleEvents.find(source.name);
        if (relevant == moduleEvents.end())
            return;
        // Update only this module's recorded producer sites.
        for (const auto& key : relevant->second)
            for (const auto& producer : events.at(key).producers)
                if (std::get<0>(producer) == source.name)
                {
                    captured.erase(producer);
                    pendingEvents.insert(key);
                }
        struct Capture : AstVisitor
        {
            SignalContracts& state;
            const Module& module;
            NotNull<BuiltinTypes> builtins;
            Capture(SignalContracts& state, const Module& module, NotNull<BuiltinTypes> builtins)
                : state(state), module(module), builtins(builtins) {}
            bool visit(AstExprCall* call) override
            {
                const auto key = state.originalSite(module.name, call->location);
                if (auto schema = state.schemaSites.find(key); schema != state.schemaSites.end())
                {
                    const auto resolved = module.astOriginalCallTypes.find(call->func);
                    auto* function = resolved ? get<FunctionType>(follow(*resolved)) : nullptr;
                    if (!function)
                        if (const auto selected = module.astOverloadResolvedTypes.find(call))
                            function = get<FunctionType>(follow(*selected));
                    auto callback = call->args.size == 2 ? call->args.data[1]->as<AstExprFunction>() : nullptr;
                    // Ordinary on/once is monomorphic; declare may resolve one intersection part.
                    const auto* method = call->self ? call->func->as<AstExprIndexName>() : nullptr;
                    auto matches = [&](const FunctionType* type) {
                        const auto* magic = type && type->magic ? dynamic_cast<Consumer*>(type->magic.get()) : nullptr;
                        return method && magic && magic->method == method->index.value;
                    };
                    bool resolvedConsumer = matches(function);
                    if (!resolvedConsumer && resolved)
                        if (auto intersection = get<IntersectionType>(follow(*resolved)))
                            resolvedConsumer = !intersection->parts.empty() && std::all_of(intersection->parts.begin(), intersection->parts.end(), [&](TypeId type) {
                                return matches(get<FunctionType>(follow(type)));
                            });
                    state.captured[key] = resolvedConsumer && callback ? signal_contract::captureCallback(module, *callback, builtins) : Pack{};
                    state.pendingEvents.insert(schema->second);
                    ++state.captures;
                }
                else if (state.emitterSites.count(key) && !state.events.at(state.emitterSites.at(key)).explicitSchema)
                {
                    // Actual upstream-resolved host method identity is a
                    // mandatory gate; no method spelling is trusted alone.
                    const auto resolved = module.astOriginalCallTypes.find(call->func);
                    const auto* function = resolved ? get<FunctionType>(follow(*resolved)) : nullptr;
                    Pack pack;
                    // A callback body can independently infer a structural
                    // shape for an unconstrained parameter. It is *not*
                    // an establishing event contract before the actual
                    // incoming domain context is known (e.g. a seeded
                    // imported Actor cycle with payload.hp in the body).
                    bool ready = true;
                    if (auto dependencies = state.producerContexts.find(key); dependencies != state.producerContexts.end())
                        for (const auto& dependency : dependencies->second)
                            ready &= state.contracts.count(dependency) != 0;
                    if (ready && function && function->magic && dynamic_cast<signal_contract::EmitMarker*>(function->magic.get()))
                        pack = signal_contract::capturePack(module, *call, builtins);
                    state.captured[key] = std::move(pack);
                    state.pendingEvents.insert(state.emitterSites.at(key));
                    ++state.captures;
                }
                return true;
            }
            bool visit(AstType*) override { return false; }
        } visitor{*this, module, builtins};
        source.root->visit(&visitor);
    }

    std::set<std::string> publish(Frontend& frontend, const std::set<EventKey>& active,
        const std::shared_ptr<FrontendCancellationToken>& cancellation)
    {
        std::set<std::string> dirty;
        for (const auto& key : active)
        {
            if (cancellation && cancellation->requested())
                break;
            if (!pendingEvents.erase(key))
                continue; // warm queries never compare unchanged TypeGraphs
            auto& event = events.at(key);
            complete.erase(key);
            conflicts.erase(key);
            Pack next;
            bool all = !event.producers.empty();
            for (const auto& producer : event.producers)
            {
                auto found = captured.find(producer);
                if (found == captured.end() || !found->second)
                {
                    all = false;
                    continue;
                }
                if (!next)
                    next = found->second;
                else
                {
                    auto same = signal_contract::equivalent(next, found->second, frontend.builtinTypes, frontend.globals.globalScope, cancellation);
                    if (same != true)
                    {
                        if (same == false)
                            conflicts.insert(key);
                        all = false;
                        next.reset();
                        break;
                    }
                }
            }
            if (all)
                complete.insert(key);
            // Known seed is provisional while other producers are pending.
            auto old = contracts.find(key);
            if (old == contracts.end() && !next)
                continue;
            if (old != contracts.end())
            {
                auto same = signal_contract::equivalent(old->second, next, frontend.builtinTypes, frontend.globals.globalScope, cancellation);
                if (same == true)
                    continue;
                if (!same)
                {
                    complete.erase(key);
                    conflicts.erase(key);
                    next.reset();
                }
            }
            if (next)
                contracts[key] = std::move(next);
            else
                contracts.erase(key);
            dirty.insert(event.consumers.begin(), event.consumers.end());
            ++contractChanges;
        }
        return dirty;
    }

public:
    Pack editorContract(const EventKey& event) const
    {
        auto found = contracts.find(event);
        return found != contracts.end() && complete.count(event) && !conflicts.count(event) ? found->second : Pack{};
    }
    bool editorConflict(const EventKey& event) const
    {
        auto found = events.find(event);
        return found != events.end() && found->second.explicitSchema && conflicts.count(event);
    }
    bool editorMethod(TypeId type, const std::string& method) const
    {
        auto matches = [&](const FunctionType* function) {
            if (!function || !function->magic) return false;
            if (method == "emit") return bool(dynamic_cast<signal_contract::EmitMarker*>(function->magic.get()));
            const auto* consumer = dynamic_cast<Consumer*>(function->magic.get());
            return consumer && consumer->method == method;
        };
        type = follow(type);
        if (auto function = get<FunctionType>(type)) return matches(function);
        if (auto intersection = get<IntersectionType>(type))
            return !intersection->parts.empty() && std::all_of(intersection->parts.begin(),intersection->parts.end(),[&](TypeId part){return matches(get<FunctionType>(follow(part)));});
        return false;
    }
    void reset()
    {
        // Must precede old Frontend destruction because persistent global
        // TypeIds can be shared by the owned contract graphs.
        *this = SignalContracts{};
    }

    std::set<std::string> synchronize(const SignalIndexCache& index, const ProjectionMapping& projection,
        const Edges& authoredEdges, const std::set<std::string>& changed, bool rebuilt)
    {
        mapping = &projection;
        work = contractChanges = captures = 0;
        resetEvents.clear();
        if (!rebuilt && generation == index.projectionGeneration &&
            std::none_of(changed.begin(), changed.end(), [&](const std::string& module) { return influenceModules.count(module); }))
            return {};
        generation = index.projectionGeneration;
        bindings = index.packBindings;
        parameterBindings = index.parameterBindings;
        busDefinitions = index.busDefinitions;
        std::map<EventKey, Event> nextEvents;
        std::map<SiteKey, EventKey> nextEmitters, nextConsumers, nextSchemas;
        std::map<SiteKey, EventKey> nextProducers;
        std::map<std::string, std::set<EventKey>> nextModuleEvents;
        for (const auto& [module, cached] : index.facts())
            for (const auto& operation : cached.facts.operations)
            {
                EventKey event{operation.bus, operation.event};
                if (!index.capturedEvents.count(event))
                    continue;
                auto& group = nextEvents[event];
                group.explicitSchema = index.capturedExplicitEvents.count(event);
                const auto site = signal_contract::siteKey(module, operation.call);
                if (group.anchorModule.empty())
                {
                    group.anchorModule = module;
                    group.anchor = operation.eventSpan;
                }
                if (operation.method == "emit")
                {
                    if (group.explicitSchema || operation.incompleteArguments)
                        group.consumers.insert(module);
                    else
                    {
                        group.producers.push_back(site);
                        nextProducers[site] = event;
                    }
                    nextEmitters[site] = event;
                }
                else if (operation.method == "on" || operation.method == "once" || operation.method == "declare" ||
                    operation.method == "off" || operation.method == "listeners")
                {
                    group.consumers.insert(module);
                    nextConsumers[site] = event;
                    if (group.explicitSchema && operation.annotatedCallback)
                    {
                        group.producers.push_back(site);
                        group.schemaSpans[site] = operation.eventSpan;
                        nextSchemas[site] = event;
                        nextProducers[site] = event;
                    }
                }
                else
                    continue;
                group.modules.insert(module);
                nextModuleEvents[module].insert(event);
            }
        // Source-local lexical callback dependency intervals. AST call
        // ranges are nested/disjoint, so an interval stack avoids comparing
        // every producer with every listener in a large module. Only
        // nonliteral establishing expressions need incoming context;
        // explicit/literal payload seeds remain independent.
        producerContexts.clear();
        for (const auto& [module, cached] : index.facts())
        {
            using Operation = signal_index::Operation;
            std::vector<const Operation*> ordered;
            for (const auto& operation : cached.facts.operations)
                if (index.capturedEvents.count({operation.bus, operation.event}))
                    ordered.push_back(&operation);
            std::sort(ordered.begin(), ordered.end(), [](const Operation* left, const Operation* right) {
                return left->call.begin < right->call.begin ||
                    (left->call.begin == right->call.begin && right->call.end < left->call.end);
            });
            std::vector<const Operation*> listeners;
            for (const Operation* operation : ordered)
            {
                step();
                while (!listeners.empty() && !listeners.back()->call.encloses(operation->call))
                    listeners.pop_back();
                if (operation->method == "emit" && !operation->incompleteArguments && !operation->knownPayload)
                    for (const Operation* listener : listeners)
                    {
                        step();
                        producerContexts[signal_contract::siteKey(module, operation->call)].insert({listener->bus, listener->event});
                    }
                if (operation->inlineCallback &&
                    (operation->method == "on" || operation->method == "once" || operation->method == "declare"))
                    listeners.push_back(operation);
            }
        }
        std::set<std::string> dirty;
        std::set<EventKey> affected;
        for (auto it = captured.begin(); it != captured.end();)
        {
            auto next = nextProducers.find(it->first);
            auto prior = emitterSites.find(it->first);
            auto priorSchema = schemaSites.find(it->first);
            const auto previous = prior != emitterSites.end() ? &prior->second : priorSchema != schemaSites.end() ? &priorSchema->second : nullptr;
            if (next == nextProducers.end() || !previous || next->second != *previous ||
                changed.count(std::get<0>(it->first)))
            {
                if (previous)
                    affected.insert(*previous);
                it = captured.erase(it);
            }
            else
                ++it;
        }
        for (const auto& [key, previous] : events)
        {
            auto next = nextEvents.find(key);
            if (next == nextEvents.end())
            {
                contracts.erase(key);
                complete.erase(key);
                conflicts.erase(key);
                pendingEvents.erase(key);
                dirty.insert(previous.consumers.begin(), previous.consumers.end());
                affected.insert(key);
            }
            else if (next->second.producers != previous.producers || next->second.consumers != previous.consumers)
                affected.insert(key);
        }
        for (const auto& [key, event] : nextEvents)
            if (!events.count(key))
                affected.insert(key);
        events = std::move(nextEvents);
        emitterSites = std::move(nextEmitters);
        consumerSites = std::move(nextConsumers);
        schemaSites = std::move(nextSchemas);
        moduleEvents = std::move(nextModuleEvents);
        imports.clear();
        for (const auto& [edge, target] : authoredEdges)
            imports[edge.first].insert(target);

        // Compute event influence only for captured producer modules.
        // If a producer imports a subscriber (or shares a module), that
        // subscriber's context may influence the emitted expression.
        EventGraph nextGraph;
        influenceModules.clear();
        std::map<std::string, std::set<EventKey>> subscriptions;
        for (const auto& [key, event] : events)
            for (const auto& consumer : event.consumers)
            {
                subscriptions[consumer].insert(key);
                influenceModules.insert(consumer);
                if (changed.count(consumer))
                    affected.insert(key);
            }
        std::map<std::string, std::set<std::string>> memo;
        for (const auto& [key, event] : events)
            for (const auto& producer : event.producers)
            {
                const auto& module = std::get<0>(producer);
                if (!memo.count(module))
                    memo[module] = dependencies(module);
                for (const auto& dep : memo.at(module))
                {
                    step();
                    influenceModules.insert(dep);
                    if (changed.count(dep))
                        affected.insert(key);
                    if (auto found = subscriptions.find(dep); found != subscriptions.end())
                        for (const auto& influence : found->second)
                        {
                            step();
                            nextGraph[influence].insert(key);
                        }
                }
            }
        EventGraph unionGraph = nextGraph;
        for (const auto& [key, targets] : graph)
            unionGraph[key].insert(targets.begin(), targets.end());
        graph = std::move(nextGraph);
        std::set<EventKey> downstream = affected;
        for (const auto& key : affected)
        {
            auto reached = reachable(unionGraph, key);
            downstream.insert(reached.begin(), reached.end());
        }
        for (const auto& key : downstream)
        {
            if (events.count(key))
                pendingEvents.insert(key);
            // Clearing a cycle before an overlay is essential to prevent
            // old listener contexts self-sustaining a removed seed.
            if (!contracts.count(key) || !events.count(key) || !reachable(unionGraph, key).count(key))
                continue;
            contracts.erase(key);
            complete.erase(key);
            conflicts.erase(key);
            resetEvents.insert(key);
            auto& event = events.at(key);
            dirty.insert(event.consumers.begin(), event.consumers.end());
            for (const auto& site : event.producers)
            {
                captured.erase(site);
                dirty.insert(std::get<0>(site));
            }
        }
        return dirty;
    }

    void attach(Frontend& frontend)
    {
        std::set<TypeId> installed;
        auto registerBus = [&](TypeId bus) {
            const auto* table = get<TableType>(follow(bus));
            if (!table)
                throw std::runtime_error("Missing generated Signal bus type");
            auto method = [&](const char* name) {
                auto found = table->props.find(name);
                if (found == table->props.end() || !found->second.readTy)
                    throw std::runtime_error("Missing generated Signal method");
                return follow(*found->second.readTy);
            };
            TypeId emitter = method("emit");
            if (installed.insert(emitter).second)
                attachMagicFunction(emitter, std::make_shared<Emitter>(*this));
            for (const char* name : {"on", "once", "register", "off", "remove", "listeners", "declare", "clear", "has"})
            {
                TypeId type = method(name);
                auto install = [&](TypeId function) {
                    function = follow(function);
                    if (get<FunctionType>(function) && installed.insert(function).second)
                        attachMagicFunction(function, std::make_shared<Consumer>(*this, name));
                };
                if (auto overload = get<IntersectionType>(type))
                    for (auto part : overload)
                        install(part);
                else
                    install(type);
            }
        };
        // Host generated aliases and wrapper return graphs are both checked;
        // cloning across imports retains native MagicFunction identities.
        for (const auto& [_, names] : busDefinitions)
        {
            auto alias = frontend.globals.globalScope->lookupType(names.first);
            auto factory = tua_ecs_spike::lookupHostBinding(frontend.globals, names.second.c_str());
            if (!alias || !factory)
                throw std::runtime_error("Missing generated Signal bus definitions");
            registerBus(alias->type);
            registerBus(tua_ecs_spike::requiredReturn(tua_ecs_spike::requiredReturn(*factory)));
        }
        auto previous = frontend.prepareModuleScope;
        frontend.prepareModuleScope = [this, &frontend, previous](const ModuleName& module, const ScopePtr& scope, bool autocomplete) {
            if (previous)
                previous(module, scope, autocomplete);
            prepareScope(frontend, module, scope);
        };
    }

    bool hasEvents() const
    {
        return !events.empty();
    }

    CheckResult check(Frontend& frontend, const ModuleName& entry, FrontendOptions options,
        ProjectionMapping& responseProjection, Json& metrics)
    {
        if (events.empty())
            return frontend.check(entry, options);
        const auto cancellation = options.cancellationToken;
        auto cancelled = [&] { return cancellation && cancellation->requested(); };
        std::set<std::string> activeModules, producers;
        std::set<EventKey> active;
        std::vector<std::string> pending{entry};
        while (!pending.empty())
        {
            if (cancelled())
                return {};
            auto module = std::move(pending.back());
            pending.pop_back();
            step();
            if (!activeModules.insert(module).second)
                continue;
            if (auto imported = imports.find(module); imported != imports.end())
                pending.insert(pending.end(), imported->second.begin(), imported->second.end());
            auto relevant = moduleEvents.find(module);
            if (relevant == moduleEvents.end())
                continue;
            for (const auto& key : relevant->second)
                if (active.insert(key).second)
                {
                    const auto& event = events.at(key);
                    pending.insert(pending.end(), event.modules.begin(), event.modules.end());
                    for (const auto& producer : event.producers)
                        producers.insert(std::get<0>(producer));
                }
        }
        if (active.empty())
            return frontend.check(entry, options);

        auto previous = options.customModuleCheck;
        options.customModuleCheck = [&](const SourceModule& source, const Module& module) {
            if (previous)
                previous(source, module);
            if (!cancelled())
                capture(source, module, frontend.builtinTypes);
        };
        auto mark = [&](const std::set<std::string>& dirty) {
            for (const auto& module : dirty)
                frontend.markDirty(module);
        };
        CheckResult result;
        bool converged = false;
        size_t rounds = 0;
        for (; rounds < 8 && !cancelled(); ++rounds)
        {
            for (const auto& producer : producers)
                if (frontend.isDirty(producer))
                {
                    result = frontend.check(producer, options);
                    if (cancelled() || !result.timeoutHits.empty())
                        return result;
                }
            mark(publish(frontend, active, cancellation));
            if (cancelled())
                return {};
            result = frontend.check(entry, options);
            if (cancelled() || !result.timeoutHits.empty())
                return result;
            auto changed = publish(frontend, active, cancellation);
            mark(changed);
            const bool producerDirty = std::any_of(producers.begin(), producers.end(),
                [&](const auto& module) { return frontend.isDirty(module); });
            if (changed.empty() && !producerDirty && !frontend.isDirty(entry))
            {
                converged = true;
                ++rounds;
                break;
            }
        }
        metrics["signalContractRounds"] = rounds;
        metrics["signalContractCaptures"] = captures;
        metrics["signalContractChanges"] = contractChanges;
        metrics["signalContractResets"] = resetEvents.size();
        metrics["signalContractModules"] = activeModules;
        metrics["signalContractProducerModules"] = producers;
        for (const auto& key : active)
        {
            const auto& event = events.at(key);
            if (conflicts.count(key) && converged)
            {
                if (event.explicitSchema)
                    for (const auto& [site, span] : event.schemaSpans)
                        responseProjection.diagnostics.push_back({{"module", std::get<0>(site)}, {"origin", "domain"}, {"code", "TL5005"},
                            {"span", {{"start", {span.begin.line, span.begin.column}}, {"end", {span.end.line, span.end.column}}}},
                            {"message", "Conflicting static signal payload schema for " + signal_index::eventLabel(key.second)}});
                else
                    responseProjection.stats["inferredConflicts"].push_back(signal_contract::eventLocation(key, event));
            }
            else if (!complete.count(key) || !converged)
            {
                auto issue = signal_contract::eventLocation(key, event);
                issue["reason"] = converged ? "Signal payload pack could not be established by upstream analysis" :
                    "Signal contract dependency convergence exceeded the bound";
                responseProjection.stats["unqualifiedEvents"].push_back(std::move(issue));
            }
        }
        // The shared adapter attributes and merges final producer diagnostics
        // from signalContractProducerModules after post-check validation.
        return result;
    }
};

} // namespace tua_domain_spike
