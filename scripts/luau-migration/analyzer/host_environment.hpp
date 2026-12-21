#pragma once

// Install only measured stock host bindings using trusted generated type
// aliases. Existing precise Luau signatures are retained where the actual
// stock runtime supports the same API.
#include "ecs_magic.hpp"
#include <Luau/Simplify.h>

namespace tua_host
{
using namespace Luau;
using Json = nlohmann::json;

struct StockAssertion final : tua_ecs_spike::NewSolverMagic
{
    bool infer(const MagicFunctionCallContext& context) override
    {
        auto [arguments, tail] = flatten(context.arguments);
        if (arguments.empty())
            return false;
        auto& solver = *context.solver;
        const auto first = simplifyIntersection(solver.builtinTypes, solver.arena, arguments.front(), solver.builtinTypes->truthyType);
        if (!first.blockedTypes.empty())
            return false;
        arguments.front() = first.result;
        asMutable(context.result)->ty.emplace<BoundTypePack>(solver.arena->addTypePack(std::move(arguments), tail));
        return true;
    }
};

// Upstream's normal pcall pack is (boolean, R...). A stock Lua callback
// with zero results still yields the thrown value on failure, so the
// common local ok, problem = pcall(render) idiom is valid. Preserve
// upstream inference for every nonempty or unresolved success pack; the
// additional slot is unknown because Lua can throw any value.
struct ZeroResultProtectedCall final : tua_ecs_spike::NewSolverMagic
{
    bool infer(const MagicFunctionCallContext& context) override
    {
        const auto [arguments, tail] = flatten(context.arguments);
        if (arguments.empty())
            return false;
        const auto callback = get<FunctionType>(follow(arguments.front()));
        if (!callback)
            return false;
        const auto [returns, rest] = flatten(callback->retTypes);
        if (!returns.empty() || rest)
            return false;
        auto& arena = *context.solver->arena;
        auto builtins = context.solver->builtinTypes;
        asMutable(context.result)->ty.emplace<BoundTypePack>(
            arena.addTypePack({builtins->booleanType, builtins->unknownType}));
        return true;
    }
};

struct FreshTable final : tua_ecs_spike::NewSolverMagic
{
    bool infer(const MagicFunctionCallContext& context) override
    {
        // Match Lua's table literal inference, not a sealed empty record.
        // Normal upstream argument/arity validation is still performed.
        auto scope = context.constraint->scope;
        auto table = context.solver->arena->addType(TableType{TableState::Unsealed, scope->level, scope.get()});
        getMutable<TableType>(table)->definitionLocation = context.callSite->location;
        tua_ecs_spike::bindResult(context, table);
        return true;
    }
};

// Stock string.buffer.get() returns a single string when no lengths are
// passed and exactly one string for each length otherwise. Upstream packs
// already encode whether an authored final argument expands to a static or
// dynamic pack, so there is no source-level inference or duplicated checker.
struct BufferGet final : tua_ecs_spike::NewSolverMagic
{
    bool infer(const MagicFunctionCallContext& context) override
    {
        const auto [arguments, tail] = flatten(context.arguments);
        if (arguments.empty())
            return false; // ordinary checking diagnoses a missing receiver
        const size_t explicitLengths = arguments.size() - 1;
        const auto string = context.solver->builtinTypes->stringType;
        auto& arena = *context.solver->arena;
        if (tail)
            return false; // genuinely dynamic cardinality uses declared string pack
        std::vector<TypeId> returns(std::max(size_t{1}, explicitLengths), string);
        asMutable(context.result)->ty.emplace<BoundTypePack>(arena.addTypePack(std::move(returns)));
        return true;
    }
};

// The constructor accepts either capacity or options first. Luau's
// expected-argument context for the union does not propagate the nested
// singleton false dictionary entries into table literals. Supply the exact
// resolved Options type for a literal table argument; upstream alone checks
// its fields/elements and the original function signature.
struct BufferNew final : tua_ecs_spike::NewSolverMagic, MagicFunctionExpectedArguments
{
    TypeId options;

    explicit BufferNew(TypeId options): options(options) {}

    bool infer(const MagicFunctionCallContext&) override
    {
        return false;
    }

    void expectedArguments(
        NotNull<ConstraintSolver>,
        NotNull<const Constraint>,
        const FunctionCheckConstraint& call,
        std::vector<TypeId>& expected
    ) const override
    {
        if (call.callSite->self)
            return;
        const auto& args = call.callSite->args;
        for (size_t index = 0; index < std::min({size_t{2}, args.size, expected.size()}); ++index)
            if (args.data[index]->is<AstExprTable>())
                expected[index] = options;
    }
};

inline void restrictStockGlobals(GlobalTypes& globals, const Json& environment)
{
    if (environment.is_null())
        return;
    const auto available = environment.at("globals").get<std::set<std::string>>();
    const auto members = environment.at("members").get<std::map<std::string, std::set<std::string>>>();
    unfreeze(globals.globalTypes);
    // Called immediately after upstream builtin registration, before host
    // declarations. Tua's opt-in domain globals are never filtered here.
    for (auto it = globals.globalScope->bindings.begin(); it != globals.globalScope->bindings.end();)
    {
        if (it->first.global.value && !available.count(it->first.global.value))
            it = globals.globalScope->bindings.erase(it);
        else
            ++it;
    }
    for (const auto& [name, fields] : members)
    {
        if (auto binding = tryGetGlobalBindingRef(globals, name))
            if (auto table = getMutable<TableType>(follow(binding->typeId)))
            {
                for (auto it = table->props.begin(); it != table->props.end();)
                {
                    if (!fields.count(it->first))
                        it = table->props.erase(it);
                    else
                        ++it;
                }
            }
    }
}

// A name that the project defines is the project's value in every file. Its
// type is dynamic: neither the built-in's members nor an exact cross-file type
// is implied, and load order stays the project's responsibility.
inline void releaseOwnedHelpers(GlobalTypes& globals, NotNull<BuiltinTypes> builtins, const std::set<std::string>& names)
{
    for (const auto& name : names)
        globals.globalScope->bindings[Symbol(globals.globalNames.names->getOrAdd(name.c_str()))] =
            Binding{builtins->anyType};
}

inline void registerAugmentations(GlobalTypes& globals, const Json& environment)
{
    if (environment.is_null())
        return;
    unfreeze(globals.globalTypes);
    if (const auto binding = tryGetGlobalBindingRef(globals, "assert");
        binding && binding->documentationSymbol == "@luau/global/assert")
    {
        // Both stock hosts return every argument after a successful assertion.
        // Preserve Luau's existing truthy result for the first value.
        auto function = getMutable<FunctionType>(follow(binding->typeId));
        if (!function || function->generics.size() != 1 || !function->genericPacks.empty())
            throw std::runtime_error("Unexpected upstream assertion binding");
        const auto result = get<TypePack>(follow(function->retTypes));
        if (!result || result->head.size() != 1 || result->tail)
            throw std::runtime_error("Unexpected upstream assertion result");
        auto& arena = globals.globalTypes;
        const auto rest = arena.addTypePack(GenericTypePack{globals.globalScope.get(), "Rest", Polarity::Mixed});
        function->genericPacks.push_back(rest);
        function->argTypes = arena.addTypePack({function->generics.front()}, rest);
        function->retTypes = arena.addTypePack({result->head.front()}, rest);
        attachMagicFunction(follow(binding->typeId), std::make_shared<StockAssertion>());
    }
    if (const auto binding = tryGetGlobalBindingRef(globals, "pcall"))
    {
        const auto function = get<FunctionType>(follow(binding->typeId));
        if (!function || function->magic)
            throw std::runtime_error("Unexpected upstream protected call binding");
        attachMagicFunction(follow(binding->typeId), std::make_shared<ZeroResultProtectedCall>());
    }
    const auto augmentations = environment.at("augmentations").get<std::map<std::string, std::string>>();
    for (const auto& [global, alias] : augmentations)
    {
        const auto definition = globals.globalScope->lookupType(alias);
        if (!definition)
            throw std::runtime_error("Missing trusted stock host alias " + alias);
        const auto type = follow(definition->type);
        const auto binding = tryGetGlobalBindingRef(globals, global);
        if (!binding)
            addGlobalBinding(globals, global, type, "@host");
        else if (const auto additions = get<TableType>(type))
        {
            auto existing = getMutable<TableType>(follow(binding->typeId));
            if (!existing)
                throw std::runtime_error("Expected upstream library table for augmentation " + global);
            for (const auto& [name, property] : additions->props)
                existing->props.try_emplace(name, property);
        }
    }
    if (const auto definition = globals.globalScope->lookupType("__TuaHostStringBuffer"))
    {
        const auto buffer = get<ExternType>(follow(definition->type));
        if (!buffer)
            throw std::runtime_error("Missing trusted stock string.buffer class");
        const auto property = buffer->props.find("get");
        if (property == buffer->props.end() || !property->second.readTy
            || !get<FunctionType>(follow(*property->second.readTy)))
            throw std::runtime_error("Missing trusted string.buffer.get function");
        attachMagicFunction(follow(*property->second.readTy), std::make_shared<BufferGet>());
        const auto moduleAlias = globals.globalScope->lookupType("__TuaHostStringBufferModule");
        const auto optionsAlias = globals.globalScope->lookupType("__TuaHostStringBufferOptions");
        const auto module = moduleAlias ? get<TableType>(follow(moduleAlias->type)) : nullptr;
        if (!module || !optionsAlias || !get<TableType>(follow(optionsAlias->type)))
            throw std::runtime_error("Missing trusted string.buffer constructor/options types");
        const auto constructor = module->props.find("new");
        if (constructor == module->props.end() || !constructor->second.readTy
            || !get<FunctionType>(follow(*constructor->second.readTy)))
            throw std::runtime_error("Missing trusted string.buffer.new function");
        attachMagicFunction(follow(*constructor->second.readTy), std::make_shared<BufferNew>(follow(optionsAlias->type)));
    }
    if (const auto& fresh = environment.at("freshTableAlias"); !fresh.is_null())
    {
        const auto definition = globals.globalScope->lookupType(fresh.get<std::string>());
        if (!definition || !get<FunctionType>(follow(definition->type)))
            throw std::runtime_error("Missing trusted table.new host function alias");
        attachMagicFunction(follow(definition->type), std::make_shared<FreshTable>());
    }
    freeze(globals.globalTypes);
}
} // namespace tua_host
