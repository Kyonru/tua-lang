#pragma once

// Trusted source-static state/event names. The only expression facts read
// directly from syntax are configuration literals. Callback bodies and
// ordinary values are inferred and verified by upstream Luau.
#include <Luau/GlobalTypes.h>
#include <Luau/MagicFunctionOrderedArguments.h>
#include <Luau/TypeUtils.h>
#include <Luau/TableLiteralInference.h>
#include <Luau/Subtyping.h>

#include "pool_magic.hpp"

#include <set>
#include <map>
#include <functional>

namespace tua_state_machine
{
using namespace Luau;
inline constexpr size_t kMaxEntries = 512;
inline constexpr const char* kMachine = "tua/state-machine";
inline constexpr const char* kBaseMachine = "tua/state-machine-base";
inline constexpr const char* kCallbacks = "tua/state-machine-callbacks";

inline AstExprTable* tableExpr(AstExpr* expression)
{
    return expression ? unwrapGroup(expression)->as<AstExprTable>() : nullptr;
}

inline std::optional<std::string> literal(AstExpr* expression)
{
    return expression ? tua_ecs_spike::literal(unwrapGroup(expression)) : std::nullopt;
}

inline AstExpr* field(AstExprTable* table, const char* name)
{
    AstExpr* result = nullptr;
    if (table)
        for (const auto& item : table->items)
            if (literal(item.key) == std::optional<std::string>{name})
                result = item.value;
    return result;
}

inline AstExprTable* options(const AstExprCall& call)
{
    return !call.self && call.args.size == 1 ? tableExpr(call.args.data[0]) : nullptr;
}

struct Spec
{
    std::map<std::string, Location> states;
    std::map<std::string, Location> events;
    std::map<std::string, Location> callbacks;
    bool dynamicStates = false;
    bool dynamicEvents = false;
    bool exceeded = false;

    static Spec read(AstExprTable& config)
    {
        Spec result;
        if (auto initial = field(&config, "initial"))
        {
            if (auto name = literal(initial))
                result.states.emplace(*name, initial->location);
            else if (unwrapGroup(initial)->is<AstExprConstantNil>())
                result.states.emplace("none", initial->location);
            else
                result.dynamicStates = true;
        }
        else
            result.states.emplace("none", config.location);
        auto events = tableExpr(field(&config, "events"));
        if (!events)
            result.dynamicStates = result.dynamicEvents = true;
        else if (events->items.size > kMaxEntries)
            result.exceeded = true;
        else
            for (const auto& item : events->items)
            {
                auto event = tableExpr(item.value);
                auto nameExpr = field(event, "name");
                auto fromExpr = field(event, "from");
                auto toExpr = field(event, "to");
                const auto name = literal(nameExpr);
                const auto to = literal(toExpr);
                if (name)
                    result.events.emplace(*name, nameExpr->location);
                else
                    result.dynamicEvents = true;
                if (to)
                    result.states.emplace(*to, toExpr->location);
                else
                    result.dynamicStates = true;
                if (auto from = literal(fromExpr))
                {
                    if (*from != "*")
                        result.states.emplace(*from, fromExpr->location);
                }
                else if (auto list = tableExpr(fromExpr))
                {
                    if (list->items.size > kMaxEntries)
                        result.exceeded = true;
                    else
                        for (const auto& entry : list->items)
                            if (auto name = literal(entry.value))
                            {
                                if (*name != "*")
                                    result.states.emplace(*name, entry.value->location);
                            }
                            else
                                result.dynamicStates = true;
                }
                else
                    result.dynamicStates = true;
            }
        if (result.states.size() + result.events.size() > kMaxEntries)
            result.exceeded = true;
        if (!result.exceeded)
        {
            result.callbacks.emplace("onstatechange", config.location);
            for (const auto& [name, location] : result.states)
                for (const auto* prefix : {"onleave", "onenter", "on"})
                    result.callbacks.emplace(std::string(prefix) + name, location);
            for (const auto& [name, location] : result.events)
                for (const auto* prefix : {"onbefore", "onafter", "on"})
                    result.callbacks.emplace(std::string(prefix) + name, location);
        }
        return result;
    }
};

inline TypeId literalUnion(TypeArena& arena, NotNull<BuiltinTypes> builtins,
                           const std::map<std::string, Location>& values, bool dynamic)
{
    if (dynamic || values.empty())
        return builtins->stringType;
    std::vector<TypeId> result;
    for (const auto& [name, _] : values)
        result.push_back(arena.addType(SingletonType{StringSingleton{name}}));
    return result.size() == 1 ? result.front() : arena.addType(UnionType{std::move(result)});
}

inline TypeId callbackFunction(TypeArena& arena, NotNull<BuiltinTypes> builtins,
                               TypeId self, TypeId events, TypeId states)
{
    const auto result = arena.addType(UnionType{{builtins->booleanType,
        arena.addType(SingletonType{StringSingleton{"async"}}), builtins->nilType}});
    auto function = FunctionType{
        arena.addTypePack(TypePack{{self, events, states, states}, arena.addTypePack(VariadicTypePack{builtins->anyType})}),
        arena.addTypePack(VariadicTypePack{result})};
    for (const auto* name : {"self", "event", "from", "to"})
        function.argNames.push_back(FunctionArgument{name, {}});
    return arena.addType(std::move(function));
}

inline TypeId callbackResult(TypeId callback)
{
    const auto function = get<FunctionType>(follow(callback));
    return get<VariadicTypePack>(follow(function->retTypes))->ty;
}

struct Machine
{
    TypeId type;
    TypeId states;
    TypeId events;
    TypeId callback;
    TypeId callbacks;
};

inline Machine makeMachine(TypeArena& arena, NotNull<BuiltinTypes> builtins,
                           const Spec& spec, TypeId optionsType, const ModuleName& module, const Location& location)
{
    const auto states = literalUnion(arena, builtins, spec.states, spec.dynamicStates);
    const auto events = literalUnion(arena, builtins, spec.events, spec.dynamicEvents);
    auto type = arena.addType(TableType{{}, std::nullopt, TypeLevel{}, TableState::Sealed});
    auto table = getMutable<TableType>(type);
    table->definitionModuleName = module;
    table->definitionLocation = location;
    attachTag(type, kMachine);
    const auto callback = callbackFunction(arena, builtins, type, events, states);
    auto add = [&](std::string name, TypeId fieldType, std::optional<Location> origin = std::nullopt) {
        auto prop = Property::rw(fieldType);
        prop.location = origin;
        table->props.emplace(std::move(name), std::move(prop));
    };
    const auto none = arena.addType(SingletonType{StringSingleton{"none"}});
    const auto async = arena.addType(SingletonType{StringSingleton{"async"}});
    const auto stateMap = arena.addType(TableType{{}, TableIndexer{builtins->stringType, tua_pool::nullable(arena, builtins, states)}, TypeLevel{}, TableState::Sealed});
    const auto eventRecord = arena.addType(TableType{{{"map", Property::rw(stateMap)}}, std::nullopt, TypeLevel{}, TableState::Sealed});
    add("current", states);
    add("currentTransitioningEvent", tua_pool::nullable(arena, builtins, events));
    add("asyncState", builtins->stringType);
    add("events", arena.addType(TableType{{}, TableIndexer{events, spec.dynamicEvents ? tua_pool::nullable(arena, builtins, eventRecord) : eventRecord}, TypeLevel{}, TableState::Sealed}));
    add("options", optionsType);
    add("NONE", none);
    add("ASYNC", async);
    add("is", makeFunction(arena, type, {states}, {"state"}, {builtins->booleanType}));
    add("can", makeFunction(arena, type, {events}, {"event"}, {builtins->booleanType, tua_pool::nullable(arena, builtins, states)}));
    add("cannot", makeFunction(arena, type, {events}, {"event"}, {builtins->booleanType}));
    add("todot", makeFunction(arena, type, {builtins->stringType}, {"filename"}, {}));
    add("transition", makeFunction(arena, type, {events}, {"event"}, {tua_pool::nullable(arena, builtins, builtins->booleanType)}));
    add("cancelTransition", makeFunction(arena, type, {events}, {"event"}, {}));
    for (const auto& [name, origin] : spec.events)
    {
        auto method = FunctionType{
            arena.addTypePack(TypePack{{type}, arena.addTypePack(VariadicTypePack{builtins->anyType})}),
            arena.addTypePack({builtins->booleanType}), std::nullopt, true};
        auto methodType = arena.addType(std::move(method));
        add(name, methodType, origin);
    }
    TableType::Props callbackFields;
    for (const auto& [name, origin] : spec.callbacks)
    {
        const auto optional = tua_pool::nullable(arena, builtins, callback);
        add(name, optional, origin);
        auto property = Property::rw(optional);
        property.location = origin;
        callbackFields.emplace(name, std::move(property));
    }
    const auto callbacks = arena.addType(TableType{
        std::move(callbackFields), (spec.dynamicStates || spec.dynamicEvents)
            ? std::optional<TableIndexer>{TableIndexer{builtins->stringType, callback}}
            : std::nullopt, TypeLevel{}, TableState::Sealed});
    attachTag(callbacks, kCallbacks);
    // Checker-only projection metadata, cloned with the actual native type
    // across modules. No runtime fields or analysis-source rewriting.
    table->instantiatedTypeParams = {callbacks};
    return Machine{type, states, events, callback, callbacks};
}

struct Constructor final : tua_ecs_spike::NewSolverMagic, MagicFunctionExpectedArguments, MagicFunctionOrderedArguments
{
    TypeId optionsType;
    TypeId baseType;
    TypeId eventType;

    Constructor(TypeId optionsType, TypeId baseType, TypeId eventType)
        : optionsType(optionsType), baseType(baseType), eventType(eventType) {}

    OrderedArgumentHints orderedArguments(const FunctionCheckConstraint& call) const override
    {
        OrderedArgumentHints hints;
        const auto config = options(*call.callSite);
        const auto callbacks = tableExpr(field(config, "callbacks"));
        if (!callbacks)
            return hints;
        for (const auto& item : callbacks->items)
            if (auto expr = unwrapGroup(item.value); expr->is<AstExprFunction>())
                if (const auto type = call.astTypes->find(expr); type && tua_pool::rawLambda(*type))
                    hints.contextual.push_back(follow(*type));
        if (!hints.contextual.empty())
        {
            // All names are already source-static: the containing option
            // and callback record types need not solve before inline
            // callback context. Their ordinary constraints still run.
            for (const auto* table : {config, callbacks})
                if (const auto type = call.astTypes->find(table); type && get<BlockedType>(follow(*type)))
                    hints.contextual.push_back(follow(*type));
            for (const auto& item : config->items)
                if (unwrapGroup(item.value) != callbacks)
                    hints.independent.push_back(item.value->location);
        }
        return hints;
    }

    void expectedArguments(NotNull<ConstraintSolver> solver, NotNull<const Constraint> constraint,
                           const FunctionCheckConstraint& call, std::vector<TypeId>& expected) const override
    {
        const auto config = options(*call.callSite);
        if (!config)
            return;
        if (!expected.empty())
            expected.front() = optionsType;
        auto callbacks = tableExpr(field(config, "callbacks"));
        if (!callbacks || callbacks->items.size > 64)
            return;
        const auto spec = Spec::read(*config);
        if (spec.exceeded)
            return;
        auto builtins = solver->builtinTypes;
        auto& arena = *solver->arena;
        const auto machine = makeMachine(arena, builtins, spec, optionsType, solver->module->name, call.callSite->location);
        // Give upstream expected-type queries the source-derived callback
        // record, not merely a handcrafted list of completion labels.
        if (!expected.empty())
            if (const auto ordinary = get<TableType>(follow(expected.front())))
            {
                auto fields = ordinary->props;
                fields["callbacks"] = Property::rw(tua_pool::nullable(arena, builtins, machine.callbacks));
                expected.front() = arena.addType(TableType{std::move(fields), ordinary->indexer, TypeLevel{}, TableState::Sealed});
            }
        (*call.astExpectedTypes)[callbacks] = machine.callbacks;
        const auto expectedTypes = flatten(get<FunctionType>(machine.callback)->argTypes).first;
        for (const auto& item : callbacks->items)
        {
            auto expr = unwrapGroup(item.value);
            const auto lambda = expr->as<AstExprFunction>();
            const auto actual = call.astTypes->find(expr);
            if (!lambda || !actual)
                continue;
            auto type = follow(*actual);
            if (const auto raw = tua_pool::rawLambda(type))
                type = follow(raw->sourceType);
            auto function = get<FunctionType>(type);
            if (!function)
                continue;
            const auto parameters = flatten(function->argTypes).first;
            for (size_t i = 0; i < parameters.size() && i < lambda->args.size; ++i)
            {
                auto target = follow(parameters[i]);
                const auto resolved = i < expectedTypes.size() ? expectedTypes[i] : builtins->anyType;
                if (!lambda->args.data[i]->annotation && get<FreeType>(target) && target != follow(resolved))
                    solver->bind(constraint, target, resolved);
            }
            (*call.astExpectedTypes)[expr] = machine.callback;
            // The first return controls cancellation/deferred transitions.
            // Supply its exact upstream union context only when there
            // is an authored value return; no-result callbacks are valid.
            if (!lambda->returnAnnotation)
            {
                struct Returns final : AstVisitor
                {
                    std::vector<AstExpr*> values;
                    bool hasExtraReturns = false;
                    bool visit(AstExprFunction*) override { return false; }
                    bool visit(AstStatReturn* statement) override
                    {
                        if (statement->list.size > 1)
                            hasExtraReturns = true;
                        if (statement->list.size && values.size() <= 256)
                            values.push_back(statement->list.data[0]);
                        return false;
                    }
                } returns;
                lambda->body->visit(&returns);
                if (returns.values.size() > 256)
                {
                    solver->reportError(GenericError{"State-machine callback return context exceeds its qualification bound"}, lambda->location);
                    continue;
                }
                if (!returns.values.empty())
                {
                    const auto output = callbackResult(machine.callback);
                    // Optional first callback result: a zero-or-more pack
                    // permits the runtime's legal implicit no-value return.
                    // A one-element T? pack is still a required return
                    // value under the pinned V2 checker.
                    const auto ret = follow(function->retTypes);
                    if (!returns.hasExtraReturns && get<FreeTypePack>(ret))
                        solver->bind(constraint, ret, arena.addTypePack(VariadicTypePack{output}));
                    Unifier2 unifier{solver->arena, builtins, constraint->scope, NotNull{&solver->iceReporter}};
                    Subtyping subtyping{builtins, solver->arena, solver->normalizer,
                        solver->typeFunctionRuntime, NotNull{&solver->iceReporter}};
                    for (auto value : returns.values)
                        if (call.astTypes->find(value))
                        {
                            auto result = pushTypeInto_DEPRECATED(call.astTypes, call.astExpectedTypes,
                                solver, constraint, NotNull{&unifier}, NotNull{&subtyping}, output, value);
                            for (const auto& [expectedType, target, expression] : result.incompleteTypes)
                            {
                                auto addition = solver->pushConstraint(constraint->scope, constraint->location,
                                    PushTypeConstraint{expectedType, target, call.astTypes, call.astExpectedTypes, NotNull{expression}});
                                solver->inheritBlocks(constraint, addition);
                            }
                        }
                }
            }
        }
    }

    bool infer(const MagicFunctionCallContext& context) override
    {
        const auto config = options(*context.callSite);
        if (!config)
        {
            // The dynamic-name boundary still has the precise ordinary
            // string-name machine surface and checked option fields.
            tua_ecs_spike::bindResult(context, baseType);
            return true;
        }
        const auto spec = Spec::read(*config);
        if (spec.exceeded)
        {
            context.solver->reportError(GenericError{"State-machine static configuration exceeds its qualification bound"}, config->location);
            return false;
        }
        const auto machine = makeMachine(*context.solver->arena, context.solver->builtinTypes, spec, optionsType, context.solver->module->name, context.callSite->location);
        tua_ecs_spike::bindResult(context, machine.type);
        return true;
    }

    bool typeCheck(const MagicFunctionTypeCheckContext& context) override
    {
        const auto [args, tail] = flatten(context.arguments);
        if (context.callSite->self || context.callSite->args.size != 1 || tail || args.size() != 1)
            return false;
        const auto config = options(*context.callSite);
        auto spec = config ? Spec::read(*config) : Spec{};
        if (!config)
            spec.dynamicStates = spec.dynamicEvents = true;
        if (spec.exceeded)
            return false; // already diagnosed by the bounded infer hook
        const auto& types = context.typechecker->module->astTypes;
        auto builtins = context.builtinTypes;
        auto& arena = context.typechecker->module->internalTypes;
        TypeId actualMachine = baseType;
        if (const auto pack = context.typechecker->module->astTypePacks.find(context.callSite))
        {
            const auto values = flatten(*pack).first;
            if (!values.empty() && hasTag(follow(values.front()), kMachine))
                actualMachine = follow(values.front());
        }
        auto report = [&](std::string message, Location location) {
            context.typechecker->reportError(GenericError{std::move(message)}, location);
        };
        // Read-only config consumption is covariant. The pinned ordinary
        // mutable array indexer subtyping is invariant, even for records
        // whose fields satisfy the runtime's documented read contract.
        // Check the actual option/entry fields through upstream subtype
        // operations instead of requiring a synthetic annotation.
        auto source = context.callSite->args.data[0];
        const auto actualType = [&](AstExpr* expression, TypeId fallback) {
            if (expression)
                if (const auto type = types.find(unwrapGroup(expression)))
                    return follow(*type);
            return follow(fallback);
        };
        const auto actual = actualType(source, args.front());
        const auto dynamic = [](TypeId type) {
            type = follow(type);
            return get<AnyType>(type) || get<ErrorType>(type);
        };
        size_t remaining = kMaxEntries;
        std::function<void(TypeId, AstExpr*, Location)> eventRecord;
        eventRecord = [&](TypeId type, AstExpr* expression, Location location) {
            if (!remaining)
            {
                report("State-machine static event validation exceeds its qualification bound", location);
                return;
            }
            --remaining;
            type = follow(type);
            if (dynamic(type))
                return;
            if (const auto alternatives = get<UnionType>(type))
            {
                for (auto option : alternatives->options)
                    eventRecord(option, nullptr, location);
                return;
            }
            const auto record = get<TableType>(type);
            if (!record)
            {
                report("State-machine event entry must be a table", location);
                return;
            }
            const auto eventAlias = get<TableType>(follow(eventType));
            for (const auto* name : {"name", "from", "to"})
            {
                auto fieldExpr = field(tableExpr(expression), name);
                const auto value = tua_pool::property(type, name);
                if (!value)
                    report(std::string("State-machine event needs field '") + name + "'", location);
                else if (eventAlias)
                {
                    const auto expected = eventAlias->props.find(name);
                    if (expected == eventAlias->props.end() || !expected->second.readTy)
                        throw std::runtime_error("Invalid trusted StateMachineEvent alias");
                    context.typechecker->testIsSubtype(actualType(fieldExpr, *value), *expected->second.readTy,
                        fieldExpr ? fieldExpr->location : location);
                }
            }
        };
        size_t optionBudget = 64;
        std::function<void(TypeId, AstExpr*, Location)> optionsRecord;
        optionsRecord = [&](TypeId type, AstExpr* expression, Location location) {
            if (!optionBudget)
            {
                report("State-machine configuration exceeds its qualification bound", location);
                return;
            }
            --optionBudget;
            type = follow(type);
            if (dynamic(type))
                return;
            if (const auto alternatives = get<UnionType>(type))
            {
                for (auto option : alternatives->options)
                    optionsRecord(option, nullptr, location);
                return;
            }
            const auto record = get<TableType>(type);
            if (!record)
            {
                report("stateMachine expects a configuration table", location);
                return;
            }
            const auto literal = tableExpr(expression);
            if (auto initial = tua_pool::property(type, "initial"))
            {
                const auto expected = tua_pool::property(optionsType, "initial");
                const auto initialExpr = field(literal, "initial");
                context.typechecker->testIsSubtype(actualType(initialExpr, *initial), *expected,
                    initialExpr ? initialExpr->location : location);
            }
            const auto events = tua_pool::property(type, "events");
            auto eventsExpr = field(literal, "events");
            const auto eventsLocation = eventsExpr ? eventsExpr->location : location;
            if (!events)
            {
                report("State-machine configuration needs events", location);
                return;
            }
            auto values = actualType(eventsExpr, *events);
            if (dynamic(values))
                return;
            if (auto array = tableExpr(eventsExpr))
            {
                for (const auto& item : array->items)
                {
                    if (item.kind != AstExprTable::Item::List)
                        report("State-machine events need an array", item.key ? item.key->location : item.value->location);
                    if (const auto type = types.find(unwrapGroup(item.value)))
                        eventRecord(*type, item.value, item.value->location);
                }
            }
            else if (const auto table = get<TableType>(values))
            {
                if (!table->props.empty())
                    report("State-machine events need an array", eventsLocation);
                if (table->indexer)
                {
                    context.typechecker->testIsSubtype(table->indexer->indexType, builtins->numberType, eventsLocation);
                    eventRecord(table->indexer->indexResultType, nullptr, eventsLocation);
                }
            }
            else
                report("State-machine events need an array", eventsLocation);
        };
        optionsRecord(actual, source, source->location);
        const auto base = get<TableType>(follow(baseType));
        for (const auto& [event, location] : spec.events)
            if (base->props.count(event))
                report("State-machine event '" + event + "' conflicts with a built-in member", location);
        const auto callbackType = callbackFunction(arena, builtins, actualMachine,
            literalUnion(arena, builtins, spec.events, spec.dynamicEvents),
            literalUnion(arena, builtins, spec.states, spec.dynamicStates));
        const auto expected = flatten(get<FunctionType>(callbackType)->argTypes).first;
        size_t callbackBudget = kMaxEntries;
        std::function<void(const std::optional<std::string>&, TypeId, AstExpr*, Location)> checkCallback;
        checkCallback = [&](const std::optional<std::string>& name, TypeId type, AstExpr* expression, Location location) {
            if (!callbackBudget)
            {
                report("State-machine callback validation exceeds its qualification bound", location);
                return;
            }
            --callbackBudget;
            if (name && !spec.dynamicStates && !spec.dynamicEvents && !spec.callbacks.count(*name))
                report("Unknown state-machine callback '" + *name + "'", location);
            const auto resolved = follow(type);
            if (get<AnyType>(resolved) || get<ErrorType>(resolved) || isNil(resolved))
                return;
            if (const auto alternatives = get<UnionType>(resolved))
            {
                for (auto option : alternatives->options)
                    checkCallback(std::nullopt, option, expression, location);
                return;
            }
            const auto fn = get<FunctionType>(resolved);
            if (!fn)
            {
                report("State-machine callback must be callable", location);
                return;
            }
            const auto params = flatten(fn->argTypes).first;
            const auto lambda = expression ? unwrapGroup(expression)->as<AstExprFunction>() : nullptr;
            for (size_t i = 0; i < params.size() && i < expected.size(); ++i)
            {
                // The documented broad StateMachine receiver annotation
                // is accepted; unannotated receiver is exact static type.
                if (i == 0 && hasTag(follow(params[i]), kBaseMachine))
                    continue;
                context.typechecker->testIsSubtype(expected[i], params[i],
                    lambda && i < lambda->args.size ? lambda->args.data[i]->location : location);
            }
            const auto [returns, tail] = flatten(fn->retTypes);
            if (!returns.empty())
                context.typechecker->testIsSubtype(returns.front(), callbackResult(callbackType), location);
            else if (tail)
                if (const auto variadic = get<VariadicTypePack>(follow(*tail)); variadic && !variadic->hidden)
                    context.typechecker->testIsSubtype(variadic->ty, callbackResult(callbackType), location);
        };
        const auto callbacksExpr = field(config, "callbacks");
        if (auto callbacks = tableExpr(callbacksExpr))
        {
            if (callbacks->items.size > 64)
            {
                report("State-machine callback context exceeds its qualification bound", callbacks->location);
                return false;
            }
            for (const auto& item : callbacks->items)
            {
                const auto name = literal(item.key);
                if (!name && item.key)
                {
                    if (const auto key = types.find(item.key))
                        context.typechecker->testIsSubtype(*key, builtins->stringType, item.key->location);
                }
                else if (!name)
                    report("State-machine callbacks need string names", item.value->location);
                if (const auto actual = types.find(unwrapGroup(item.value)))
                    checkCallback(name, *actual, item.value, item.value->location);
            }
        }
        else
        {
            // Computed configuration remains the documented string-name
            // boundary, but known actual callback map fields are checked.
            const auto location = callbacksExpr ? callbacksExpr->location : source->location;
            size_t mapBudget = 64;
            std::function<void(TypeId)> checkMap;
            checkMap = [&](TypeId type) {
                if (!mapBudget)
                {
                    report("State-machine callback map exceeds its qualification bound", location);
                    return;
                }
                --mapBudget;
                type = follow(type);
                // Explicit unknown in the public computed-options contract
                // is not a known callback map and cannot be guessed.
                if (isNil(type) || get<AnyType>(type) || get<UnknownType>(type) || get<ErrorType>(type))
                    return;
                if (const auto alternatives = get<UnionType>(type))
                {
                    for (auto option : alternatives->options)
                        checkMap(option);
                    return;
                }
                if (const auto table = get<TableType>(type))
                {
                    for (const auto& [name, property] : table->props)
                        if (property.readTy)
                            checkCallback(name, *property.readTy, nullptr, location);
                    if (table->indexer)
                    {
                        context.typechecker->testIsSubtype(table->indexer->indexType, builtins->stringType, location);
                        checkCallback(std::nullopt, table->indexer->indexResultType, nullptr, location);
                    }
                }
                else
                    report("State-machine callbacks must be a table", location);
            };
            if (callbacksExpr)
            {
                if (const auto map = types.find(unwrapGroup(callbacksExpr)))
                    checkMap(*map);
            }
            else
            {
                std::vector<TypeId> configs{actual};
                for (size_t i = 0; i < configs.size() && i < 64; ++i)
                {
                    const auto type = follow(configs[i]);
                    if (const auto alternatives = get<UnionType>(type))
                        configs.insert(configs.end(), alternatives->options.begin(), alternatives->options.end());
                    else if (auto callbacks = tua_pool::property(type, "callbacks"))
                        checkMap(*callbacks);
                }
                if (configs.size() > 64)
                    report("State-machine computed configuration exceeds its qualification bound", location);
            }
        }
        return true; // actual known read-only configuration checked above
    }
};

// The runtime exports its metatable methods as ordinary dot-call fields.
// Forward those through the actual instance method TypeId, preserving
// exact event/state argument and result packs without structural comparison
// against the deliberately broad dynamic StateMachine alias.
struct ModuleMethod final : tua_ecs_spike::NewSolverMagic, MagicFunctionExpectedArguments
{
    const char* member;
    explicit ModuleMethod(const char* member): member(member) {}

    const FunctionType* instanceMethod(TypeId receiver) const
    {
        receiver = follow(receiver);
        if (!hasTag(receiver, kMachine) && !hasTag(receiver, kBaseMachine))
            return nullptr;
        const auto method = tua_pool::property(receiver, member);
        return method ? get<FunctionType>(follow(*method)) : nullptr;
    }

    bool infer(const MagicFunctionCallContext& context) override
    {
        const auto [args, tail] = flatten(context.arguments);
        if (context.callSite->self || tail || args.size() != 2)
            return false;
        if (const auto method = instanceMethod(args.front()))
        {
            asMutable(context.result)->ty.emplace<BoundTypePack>(method->retTypes);
            return true;
        }
        return false;
    }

    void expectedArguments(NotNull<ConstraintSolver>, NotNull<const Constraint>,
                           const FunctionCheckConstraint& call, std::vector<TypeId>& expected) const override
    {
        if (call.callSite->self || call.callSite->args.size != 2 || expected.size() != 2)
            return;
        if (const auto receiver = call.astTypes->find(unwrapGroup(call.callSite->args.data[0])))
            if (const auto method = instanceMethod(*receiver))
            {
                const auto arguments = flatten(method->argTypes).first;
                if (arguments.size() == 2)
                    expected[1] = arguments[1];
            }
    }

    bool typeCheck(const MagicFunctionTypeCheckContext& context) override
    {
        const auto [args, tail] = flatten(context.arguments);
        if (context.callSite->self || context.callSite->args.size != 2 || tail || args.size() != 2)
            return false;
        const auto& actual = context.typechecker->module->astTypes;
        auto source = context.callSite->args.data[0];
        const auto receiver = actual.find(unwrapGroup(source));
        auto type = follow(receiver ? *receiver : args.front());
        if (get<AnyType>(type) || get<ErrorType>(type))
            return false;
        const auto method = instanceMethod(type);
        if (!method)
        {
            context.typechecker->reportError(GenericError{"State-machine runtime method needs a StateMachine receiver"}, source->location);
            return true;
        }
        const auto expected = flatten(method->argTypes).first;
        if (expected.size() != 2)
            throw std::runtime_error("Invalid trusted state-machine instance method");
        auto operand = context.callSite->args.data[1];
        const auto value = actual.find(unwrapGroup(operand));
        TypeId arg = value ? *value : args[1];
        if (auto name = literal(operand))
            arg = context.typechecker->module->internalTypes.addType(SingletonType{StringSingleton{*name}});
        context.typechecker->testIsSubtype(arg, expected[1], operand->location);
        return true;
    }
};

inline const ModuleMethod* moduleMethodHook(TypeId type)
{
    const auto fn = get<FunctionType>(follow(type));
    return fn && fn->magic ? dynamic_cast<const ModuleMethod*>(fn->magic.get()) : nullptr;
}

inline const Constructor* constructorHook(TypeId type)
{
    const auto fn = get<FunctionType>(follow(type));
    return fn && fn->magic ? dynamic_cast<const Constructor*>(fn->magic.get()) : nullptr;
}

inline size_t restoreExpectedTypes(const SourceModule& source, Module& module)
{
    bool hasConstructor = false;
    for (const auto& [_, type] : module.astOriginalCallTypes)
        if (constructorHook(type) || moduleMethodHook(type))
        {
            hasConstructor = true;
            break;
        }
    if (!hasConstructor)
        return 0;
    // The ordinary post-check pass resets the constructor argument's
    // expectation to its generic declaration. Restore the exact expected
    // callback record from the actual specialized machine TypeId used in
    // inference, without allocating new types or rechecking expressions.
    struct Visitor final : AstVisitor
    {
        Module& module;
        size_t restored = 0;
        explicit Visitor(Module& module): module(module) {}
        bool visit(AstType*) override { return true; }
        bool visit(AstExprCall* call) override
        {
            const auto original = module.astOriginalCallTypes.find(call->func);
            const auto hook = original ? constructorHook(*original) : nullptr;
            if (!hook)
            {
                if (const auto member = original ? moduleMethodHook(*original) : nullptr;
                    member && !call->self && call->args.size == 2)
                    if (const auto receiver = module.astTypes.find(unwrapGroup(call->args.data[0])))
                        if (const auto method = member->instanceMethod(*receiver))
                        {
                            const auto parameters = flatten(method->argTypes).first;
                            if (parameters.size() == 2)
                            {
                                module.astExpectedTypes[unwrapGroup(call->args.data[1])] = parameters[1];
                                ++restored;
                            }
                        }
                return true;
            }
            auto config = options(*call);
            if (!config)
                return true;
            module.astExpectedTypes[config] = hook->optionsType;
            if (auto events = tableExpr(field(config, "events")))
            {
                if (auto type = tua_pool::property(hook->optionsType, "events"))
                    module.astExpectedTypes[events] = *type;
                for (const auto& item : events->items)
                    if (tableExpr(item.value))
                        module.astExpectedTypes[unwrapGroup(item.value)] = hook->eventType;
            }
            auto callbacks = tableExpr(field(config, "callbacks"));
            if (!callbacks)
                return true;
            const auto pack = module.astTypePacks.find(call);
            if (!pack)
                return true;
            const auto values = flatten(*pack).first;
            if (values.empty())
                return true;
            const auto type = follow(values.front());
            const auto machine = get<TableType>(type);
            if (!machine || !hasTag(type, kMachine) || machine->instantiatedTypeParams.size() != 1)
                return true;
            const auto expected = machine->instantiatedTypeParams.front();
            const auto table = get<TableType>(follow(expected));
            if (!table)
                return true;
            module.astExpectedTypes[callbacks] = expected;
            ++restored;
            for (const auto& item : callbacks->items)
                if (const auto name = literal(item.key))
                    if (auto type = tua_pool::property(expected, name->c_str()))
                        if (const auto alternatives = get<UnionType>(follow(*type)))
                            for (auto option : alternatives->options)
                                if (get<FunctionType>(follow(option)))
                                    module.astExpectedTypes[unwrapGroup(item.value)] = option;
            return true;
        }
    } visitor(module);
    source.root->visit(&visitor);
    return visitor.restored;
}

inline void registerHooks(GlobalTypes& globals)
{
    const auto function = tua_ecs_spike::lookupHostBinding(globals, "stateMachine");
    if (!function)
        return;
    const auto options = globals.globalScope->lookupType("StateMachineOptions");
    const auto machine = globals.globalScope->lookupType("StateMachine");
    const auto event = globals.globalScope->lookupType("StateMachineEvent");
    if (!options || !machine || !event)
        throw std::runtime_error("Missing trusted stateMachine host definitions");
    attachTag(machine->type, kBaseMachine);
    attachMagicFunction(*function, std::make_shared<Constructor>(options->type, machine->type, event->type));
    const auto runtime = globals.globalScope->lookupType("StateMachineRuntime");
    if (!runtime)
        throw std::runtime_error("Missing trusted StateMachineRuntime alias");
    for (const auto* name : {"is", "can", "cannot", "todot", "transition", "cancelTransition"})
        attachMagicFunction(tua_ecs_spike::requiredMember(runtime->type, name), std::make_shared<ModuleMethod>(name));
}
} // namespace tua_state_machine
