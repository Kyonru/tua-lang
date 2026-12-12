#pragma once

// Trusted Store watcher context: state inference belongs to the upstream
// generic constructor; only its key-dependent callback relationship is host
// knowledge.
#include "ecs_magic.hpp"

#include <unordered_map>

namespace tua_store
{
using namespace Luau;

inline constexpr size_t maxWatchKeys = 64;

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

    static std::optional<TypeId> stateType(TypeId receiver)
    {
        const auto store = get<TableType>(follow(receiver));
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

    static std::optional<TypeId> stateType(TypePackId arguments)
    {
        const auto args = flatten(arguments).first;
        return args.empty() ? std::nullopt : stateType(args.front());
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

    static std::optional<TypeId> keyType(TypeArena& arena, TypeId state)
    {
        const auto table = get<TableType>(follow(state));
        if (!table || table->props.size() > maxWatchKeys)
            return std::nullopt;
        std::vector<TypeId> keys;
        for (const auto& [name, property] : table->props)
            if (property.readTy)
                keys.push_back(arena.addType(SingletonType{StringSingleton{name}}));
        if (keys.empty())
            return std::nullopt;
        return keys.size() == 1 ? keys.front() : arena.addType(UnionType{std::move(keys)});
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
            if (auto keys = keyType(*solver->arena, *state))
                expected[1] = *keys;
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

inline const Watch* watchHook(TypeId type)
{
    const auto function = get<FunctionType>(follow(type));
    return function ? dynamic_cast<const Watch*>(function->magic.get()) : nullptr;
}

struct CheckedWatch
{
    TypeId receiver;
    TypeId state;
    const AstExpr* key;
};

inline std::optional<CheckedWatch> checkedWatch(const Module& module, const AstExprCall& call)
{
    auto callee = module.astOriginalCallTypes.find(call.func);
    if (!callee)
        callee = module.astTypes.find(call.func);
    if (!callee || !watchHook(*callee))
        return std::nullopt;
    const AstExpr* receiver = nullptr;
    if (call.self)
    {
        if (const auto method = call.func->as<AstExprIndexName>())
            receiver = method->expr;
    }
    else if (call.args.size)
        receiver = call.args.data[0];
    if (!receiver)
        return std::nullopt;
    const auto type = module.astTypes.find(receiver);
    const auto state = type ? Watch::stateType(*type) : std::nullopt;
    if (!state)
        return std::nullopt;
    const size_t index = Watch::keyIndex(call);
    const AstExpr* key = index < call.args.size ? call.args.data[index] : nullptr;
    while (auto group = key ? key->as<AstExprGroup>() : nullptr)
        key = group->expr;
    return CheckedWatch{*type, *state, key};
}

inline void restoreExpectedTypes(const SourceModule& source, Module& module)
{
    if (std::none_of(module.astOriginalCallTypes.begin(), module.astOriginalCallTypes.end(),
            [](const auto& item) { return watchHook(item.second); }))
        return;

    // The pinned solver keeps the callback's checked type, but drops the
    // early key expectation before autocomplete. Restore it from the same
    // checked state identities, once per state in each freshly checked module.
    struct Thaw
    {
        TypeArena& arena;
        explicit Thaw(TypeArena& arena) : arena(arena) { unfreeze(arena); }
        ~Thaw() { freeze(arena); }
    } thaw(module.internalTypes);
    struct Visitor final : AstVisitor
    {
        Module& module;
        std::unordered_map<TypeId, std::optional<TypeId>> keys;
        explicit Visitor(Module& module) : module(module) {}
        bool visit(AstType*) override { return true; }
        bool visit(AstExprCall* call) override
        {
            const auto watch = checkedWatch(module, *call);
            if (!watch || !watch->key)
                return true;
            auto [expected, inserted] = keys.try_emplace(watch->state);
            if (inserted)
                expected->second = Watch::keyType(module.internalTypes, watch->state);
            if (expected->second)
                module.astExpectedTypes[watch->key] = *expected->second;
            return true;
        }
    } visitor(module);
    source.root->visit(&visitor);
}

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
