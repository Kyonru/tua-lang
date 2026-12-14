// Trusted domain reduction over actual upstream types. No user type function
// evaluation. The legacy Signal contract keeps inconsistent inferred payloads
// unknown, rather than treating one arbitrary producer as an explicit schema.
#pragma once

#include <Luau/GlobalTypes.h>
#include <Luau/Scope.h>
#include <Luau/Subtyping.h>
#include <Luau/TypeArena.h>
#include <Luau/TypeFunction.h>

namespace tua_domain_spike
{
inline constexpr const char* signalConsensusName = "__TuaM1DomainSignalConsistent";
inline constexpr const char* signalPayloadName = "__TuaM1DomainSignalPayload";

inline Luau::TypeFunctionReductionResult<Luau::TypeId> reduceSignalConsensus(
    Luau::TypeId,
    const std::vector<Luau::TypeId>& arguments,
    const std::vector<Luau::TypePackId>& packs,
    Luau::NotNull<Luau::TypeFunctionContext> context)
{
    using namespace Luau;
    if (arguments.size() != 2 || !packs.empty())
        return {std::nullopt, Reduction::Erroneous, {}, {}};
    TypeId left = follow(arguments[0]);
    TypeId right = follow(arguments[1]);
    std::vector<TypeId> pending;
    if (isPending(left, context->solver))
        pending.push_back(left);
    if (isPending(right, context->solver))
        pending.push_back(right);
    if (!pending.empty())
        return {std::nullopt, Reduction::MaybeOk, std::move(pending), {}};
    const auto* leftFields = get<TableType>(left);
    const auto* rightFields = get<TableType>(right);
    if (!leftFields || !rightFields)
        return {context->builtins->unknownType, Reduction::MaybeOk, {}, {}};
    bool unresolved = false;
    for (const TableType* table : {leftFields, rightFields})
        for (const auto& [_, property] : table->props)
        {
            if (!property.readTy)
                continue;
            TypeId field = follow(*property.readTy);
            if (isPending(field, context->solver))
                pending.push_back(field);
            if (get<AnyType>(field) || get<UnknownType>(field))
                unresolved = true;
        }
    if (!pending.empty())
        return {std::nullopt, Reduction::MaybeOk, std::move(pending), {}};
    Subtyping subtype{context->builtins, context->arena, context->normalizer, context->typeFunctionRuntime, context->ice};
    if (!unresolved && (left == right || (subtype.isSubtype(left, right, context->scope).isSubtype &&
                             subtype.isSubtype(right, left, context->scope).isSubtype)))
        return {left, Reduction::MaybeOk, {}, {}};
    // The legacy contract invalidates the complete inferred payload pack if
    // one member conflicts. Keep the synthetic tuple shape, but deliberately
    // expose no guessed field type, not even one that happened to agree.
    TableType::Props fields;
    for (const auto& [name, _] : leftFields->props)
        fields.emplace(name, Property::rw(context->builtins->unknownType));
    return {context->arena->addType(TableType{fields, std::nullopt, TypeLevel{}, TableState::Sealed}),
        Reduction::MaybeOk, {}, {}};
}

inline Luau::TypeFunctionReductionResult<Luau::TypeId> reduceSignalPayload(
    Luau::TypeId,
    const std::vector<Luau::TypeId>& arguments,
    const std::vector<Luau::TypePackId>& packs,
    Luau::NotNull<Luau::TypeFunctionContext> context)
{
    using namespace Luau;
    if (arguments.size() != 2 || !packs.empty())
        return {std::nullopt, Reduction::Erroneous, {}, {}};
    TypeId record = follow(arguments[0]);
    TypeId key = follow(arguments[1]);
    std::vector<TypeId> pending;
    if (isPending(record, context->solver))
        pending.push_back(record);
    if (isPending(key, context->solver))
        pending.push_back(key);
    if (!pending.empty())
        return {std::nullopt, Reduction::MaybeOk, std::move(pending), {}};
    if (auto table = get<TableType>(record))
        if (auto singleton = get<SingletonType>(key))
            if (auto name = get<StringSingleton>(singleton))
                if (auto field = table->props.find(name->value); field != table->props.end() && field->second.readTy)
                    return {*field->second.readTy, Reduction::MaybeOk, {}, {}};
    return {context->builtins->unknownType, Reduction::MaybeOk, {}, {}};
}

// Register before loading generated definitions, after unfreezing the
// upstream global arena. The reduction's lifetime is process-owned; all
// instantiated types remain within the frontend's normal arenas.
inline void registerSignalConsensus(Luau::GlobalTypes& globals)
{
    using namespace Luau;
    static const TypeFunction function{signalConsensusName, reduceSignalConsensus};
    static const TypeFunction field{signalPayloadName, reduceSignalPayload};
    auto& arena = globals.globalTypes;
    for (const auto* reducer : {&function, &field})
    {
        TypeId left = arena.addType(GenericType{"A", Polarity::Negative});
        TypeId right = arena.addType(GenericType{"B", Polarity::Negative});
        globals.globalScope->exportedTypeBindings[reducer->name] =
            TypeFun{{GenericTypeDefinition{left}, GenericTypeDefinition{right}},
                arena.addType(TypeFunctionInstanceType{NotNull{reducer}, {left, right}, {}})};
    }
}
} // namespace tua_domain_spike
