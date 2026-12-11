#pragma once

// Trusted Store watcher context: state inference belongs to the upstream
// generic constructor; only its key-dependent callback relationship is host
// knowledge.
#include "ecs_magic.hpp"

namespace tua_store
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

void registerHooks(GlobalTypes& globals)
{
    auto storeType = globals.globalScope->lookupType("Store");
    auto constructor = tua_ecs_spike::lookupHostBinding(globals, "store");
    if (!storeType || !constructor)
        throw std::runtime_error("Missing resolved Store type/constructor");
    auto registerType = [](TypeId type) {
        attachMagicFunction(tua_ecs_spike::requiredMember(type, "watch"), std::make_shared<Watch>());
    };
    registerType(storeType->type);
    registerType(tua_ecs_spike::requiredReturn(*constructor));
}
} // namespace tua_store
