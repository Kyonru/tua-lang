#pragma once

#include "ecs_magic.hpp"
#include <Luau/MagicFunctionExpectedArguments.h>

namespace tua_context_spike
{
using namespace Luau;

inline constexpr const char* definitions = R"(
export type Store<S> = {
  get: (self: Store<S>) -> S,
  update: (self: Store<S>, mutator: (S) -> ()) -> S,
  watch: (self: Store<S>, key: string, listener: unknown) -> (() -> ()),
}
declare function store<S>(initial: S): Store<S>
)";

struct Watch final : tua_ecs_spike::NewSolverMagic, MagicFunctionExpectedArguments
{
    bool infer(const MagicFunctionCallContext&) override
    {
        return false;
    }

    static std::optional<TypeId> stateType(TypePackId arguments)
    {
        const auto args = flatten(arguments).first;
        if (args.empty())
            return std::nullopt;
        const auto store = get<TableType>(follow(args[0]));
        if (!store)
            return std::nullopt;
        auto getProperty = store->props.find("get");
        if (getProperty == store->props.end() || !getProperty->second.readTy)
            return std::nullopt;
        const auto getter = get<FunctionType>(follow(*getProperty->second.readTy));
        if (!getter)
            return std::nullopt;
        const auto returns = flatten(getter->retTypes).first;
        if (returns.empty())
            return std::nullopt;
        return follow(returns[0]);
    }

    static std::optional<TypeId> fieldType(TypeId state, const std::string& key)
    {
        const auto table = get<TableType>(follow(state));
        if (!table)
            return std::nullopt;
        auto it = table->props.find(key);
        if (it == table->props.end() || !it->second.readTy)
            return std::nullopt;
        return follow(*it->second.readTy);
    }

    static size_t keyIndex(const AstExprCall& call)
    {
        return call.self ? 0 : 1;
    }

    void expectedArguments(
        NotNull<ConstraintSolver> solver,
        NotNull<const Constraint>,
        const FunctionCheckConstraint& call,
        std::vector<TypeId>& expected
    ) const override
    {
        const size_t index = keyIndex(*call.callSite);
        if (call.callSite->args.size <= index + 1 || expected.size() < 3)
            return;
        const auto state = stateType(call.argsPack);
        if (state)
        {
            if (const auto table = get<TableType>(follow(*state)); table && !table->props.empty() && table->props.size() <= 64)
            {
                std::vector<TypeId> keys;
                for (const auto& [name, prop] : table->props)
                    if (prop.readTy)
                        keys.push_back(solver->arena->addType(SingletonType{StringSingleton{name}}));
                if (keys.size() == 1)
                    expected[1] = keys[0];
                else if (!keys.empty())
                    expected[1] = solver->arena->addType(UnionType{std::move(keys)});
            }
        }
        const auto key = tua_ecs_spike::literal(call.callSite->args.data[index]);
        if (!state || !key)
            return;
        const auto field = fieldType(*state, *key);
        if (!field)
            return;
        expected[2] = makeFunction(*solver->arena, std::nullopt, {*field, *field, *state}, {});
    }

    bool typeCheck(const MagicFunctionTypeCheckContext& context) override
    {
        const size_t index = keyIndex(*context.callSite);
        if (context.callSite->args.size <= index + 1)
            return false;
        const auto state = stateType(context.arguments);
        const auto key = tua_ecs_spike::literal(context.callSite->args.data[index]);
        if (!state || !key)
            return false;
        const auto field = fieldType(*state, *key);
        if (!field)
        {
            if (get<TableType>(follow(*state)))
                context.typechecker->reportError(GenericError{"Unknown Store key '" + *key + "'"}, context.callSite->args.data[index]->location);
            return false;
        }
        const auto callback = context.callSite->args.data[index + 1];
        const auto actual = context.typechecker->module->astTypes.find(callback);
        if (actual)
        {
            auto expected = makeFunction(context.typechecker->module->internalTypes, std::nullopt, {*field, *field, *state}, {});
            context.typechecker->testIsSubtype(*actual, expected, callback->location);
        }
        return false;
    }
};

TypeId callbackType(TypeArena& arena, NotNull<BuiltinTypes> builtins, std::vector<TypeId> payloads, bool system)
{
    payloads.insert(payloads.begin(), builtins->numberType);
    if (system)
        payloads.push_back(builtins->numberType);
    return arena.addType(FunctionType{arena.addTypePack(payloads), arena.addTypePack(TypePack{})});
}

TypeId queryType(TypeArena& arena, NotNull<BuiltinTypes> builtins, const std::vector<TypeId>& payloads)
{
    TypeId query = arena.addType(TableType{{}, std::nullopt, TypeLevel{}, TableState::Sealed});
    auto table = getMutable<TableType>(query);
    table->name = "EcsQuery";
    table->props.emplace("each", Property::rw(makeFunction(arena, query, {callbackType(arena, builtins, payloads, false)}, {})));
    table->props.emplace("count", Property::rw(makeFunction(arena, query, {}, {builtins->numberType})));
    return query;
}

struct OrderedQuery final : tua_ecs_spike::NewSolverMagic, MagicFunctionExpectedArguments
{
    bool system;
    explicit OrderedQuery(bool system) : system(system) {}

    static const AstExprTable* componentList(const AstExprCall& call)
    {
        size_t index = call.self ? 0 : 1;
        if (call.args.size <= index)
            return nullptr;
        return call.args.data[index]->as<AstExprTable>();
    }

    static std::optional<std::vector<TypeId>> payloads(
        const AstExprCall& call, const DenseHashMap<const AstExpr*, TypeId>& astTypes)
    {
        const auto list = componentList(call);
        if (!list || list->items.size == 0 || list->items.size > 64)
            return std::nullopt;
        std::vector<TypeId> result;
        for (const auto& item : list->items)
        {
            if (item.kind != AstExprTable::Item::List)
                return std::nullopt;
            auto field = astTypes.find(item.value);
            auto payload = field ? tua_ecs_spike::componentPayload(*field) : std::nullopt;
            if (!payload)
                return std::nullopt;
            result.push_back(*payload);
        }
        return result;
    }

    void expectedArguments(
        NotNull<ConstraintSolver> solver,
        NotNull<const Constraint>,
        const FunctionCheckConstraint& call,
        std::vector<TypeId>& expected
    ) const override
    {
        if (!system || expected.size() < 3)
            return;
        auto types = payloads(*call.callSite, *call.astTypes);
        if (types)
            expected[2] = callbackType(*solver->arena, solver->builtinTypes, std::move(*types), true);
    }

    bool infer(const MagicFunctionCallContext& context) override
    {
        auto types = payloads(*context.callSite, context.solver->module->astTypes);
        if (!types)
            return false;
        auto& arena = *context.solver->arena;
        auto builtins = context.solver->builtinTypes;
        TypeId query = queryType(arena, builtins, *types);
        TypeId result = query;
        if (system)
        {
            result = arena.addType(TableType{{}, std::nullopt, TypeLevel{}, TableState::Sealed});
            auto table = getMutable<TableType>(result);
            table->name = "EcsSystem";
            table->props.emplace("query", Property::rw(query));
            table->props.emplace("update", Property::rw(makeFunction(arena, result, {builtins->numberType}, {})));
            table->props.emplace("enabled", Property::rw(builtins->booleanType));
        }
        tua_ecs_spike::bindResult(context, result);
        return true;
    }

    bool typeCheck(const MagicFunctionTypeCheckContext& context) override
    {
        auto types = payloads(*context.callSite, context.typechecker->module->astTypes);
        if (system && types && context.callSite->args.size >= 3)
        {
            auto callback = context.callSite->args.data[2];
            auto actual = context.typechecker->module->astTypes.find(callback);
            if (actual)
                context.typechecker->testIsSubtype(*actual,
                    callbackType(context.typechecker->module->internalTypes, context.builtinTypes, std::move(*types), true), callback->location);
        }
        return false;
    }
};

void registerHooks(GlobalTypes& globals)
{
    auto storeType = globals.globalScope->lookupType("Store");
    const auto ctor = get<FunctionType>(follow(getGlobalBinding(globals, "store")));
    if (!storeType || !ctor)
        throw std::runtime_error("missing Store type/constructor");
    auto registerType = [](TypeId type) {
        const auto store = get<TableType>(follow(type));
        if (!store)
            throw std::runtime_error("missing resolved Store declaration");
        const auto watch = store->props.at("watch").readTy;
        if (!watch)
            throw std::runtime_error("missing resolved Store.watch method");
        attachMagicFunction(*watch, std::make_shared<Watch>());
    };
    registerType(storeType->type);
    registerType(flatten(ctor->retTypes).first.at(0));
    auto ecs = get<TableType>(follow(getGlobalBinding(globals, "ECS")));
    auto world = get<TableType>(follow(globals.globalScope->lookupType("EcsWorld")->type));
    attachMagicFunction(*ecs->props.at("system").readTy, std::make_shared<OrderedQuery>(true));
    attachMagicFunction(*world->props.at("query").readTy, std::make_shared<OrderedQuery>(false));
}
} // namespace tua_context_spike
