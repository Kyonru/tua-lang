#pragma once

// Research-only trusted domain rules. These specialize resolved native API
// function types in upstream Luau, not raw authored call spellings. No game
// source is executed and no general-language inference is implemented here.
#include <Luau/BuiltinDefinitions.h>
#include <Luau/ConstraintSolver.h>
#include <Luau/TypeChecker2.h>
#include <Luau/TypePack.h>

namespace tua_ecs_spike
{
using namespace Luau;

inline constexpr const char* kComponentTag = "tua-spike/ecs-component";
inline constexpr const char* definitions = R"(
export type EcsComponent<P> = {
  read name: string,
  read schema: { [string]: string },
  read __tuaEcsComponent: number,
}
export type EcsWorld = {
  create: (self: EcsWorld) -> number,
  get: (self: EcsWorld, entity: number, component: EcsComponent<unknown>) -> unknown,
  add: (self: EcsWorld, entity: number, component: EcsComponent<unknown>, value: unknown) -> unknown,
  remove: (self: EcsWorld, entity: number, component: EcsComponent<unknown>) -> unknown,
  reader: (self: EcsWorld, component: EcsComponent<unknown>) -> (number) -> unknown,
}
declare ECS: {
  component: (name: string, schema: { [string]: string }?) -> EcsComponent<unknown>,
  world: () -> EcsWorld,
}
)";

std::optional<std::string> literal(const AstExpr* expr)
{
    if (auto string = expr->as<AstExprConstantString>())
        return std::string(string->value.data, string->value.size);
    return std::nullopt;
}

std::optional<TypeId> schemaType(NotNull<Scope> scope, const std::string& spelling)
{
    auto separator = spelling.find('.');
    auto type = separator == std::string::npos
        ? scope->lookupType(spelling)
        : scope->lookupImportedType(spelling.substr(0, separator), spelling.substr(separator + 1));
    if (!type || !type->typeParams.empty() || !type->typePackParams.empty())
        return std::nullopt;
    return follow(type->type);
}

void bindResult(const MagicFunctionCallContext& context, TypeId type)
{
    asMutable(context.result)->ty.emplace<BoundTypePack>(context.solver->arena->addTypePack({type}));
}

std::optional<TypeId> componentPayload(TypeId type)
{
    type = follow(type);
    const auto table = get<TableType>(type);
    // A nominal adapter tag is attached to the specialized TypeId by trusted
    // native code. Authored tables with a coincidentally named field or type
    // alias cannot gain the metadata. Luau clones these type parameters and
    // the table's tag with module interfaces.
    if (!table || !hasTag(type, kComponentTag) || table->instantiatedTypeParams.size() != 1)
        return std::nullopt;
    return table->instantiatedTypeParams.front();
}

struct NewSolverMagic : MagicFunction
{
    std::optional<WithPredicate<TypePackId>> handleOldSolver(
        TypeChecker&, const ScopePtr&, const AstExprCall&, WithPredicate<TypePackId>) override
    {
        // The research build pins the new solver. No old-solver fallback.
        return std::nullopt;
    }
};

struct Component final : NewSolverMagic
{
    bool infer(const MagicFunctionCallContext& context) override
    {
        if (context.callSite->args.size != 2)
            return false;
        const auto schema = context.callSite->args.data[1]->as<AstExprTable>();
        // The static facet is available only for known literal schemas. A
        // dynamically chosen name doesn't prevent a literal schema from being
        // precise, and a genuinely dynamic schema keeps its declared boundary.
        if (!schema || schema->items.size > 64)
            return false;
        const auto& scope = context.constraint->scope;
        auto& arena = *context.solver->arena;
        auto builtins = context.solver->builtinTypes;
        TableType::Props fields;
        for (const auto& item : schema->items)
        {
            if (!item.key)
                return false;
            auto field = literal(item.key);
            auto label = literal(item.value);
            if (!field || !label)
                return false;
            auto ty = schemaType(scope, *label);
            if (!ty)
            {
                context.solver->reportError(GenericError{"Unknown ECS schema type '" + *label + "'"}, item.value->location);
                return false;
            }
            Property property = Property::rw(*ty);
            property.location = item.key->location;
            fields.insert_or_assign(*field, std::move(property));
        }
        TypeId payload = arena.addType(TableType{fields, std::nullopt, TypeLevel{}, TableState::Sealed});
        TypeId schemaTable = arena.addType(TableType{{}, TableIndexer{builtins->stringType, builtins->stringType}, TypeLevel{}, TableState::Sealed});
        TypeId name = builtins->stringType;
        if (auto value = literal(context.callSite->args.data[0]))
            name = arena.addType(SingletonType{StringSingleton{*value}});
        TableType handle{
            {{"name", Property::readonly(name)},
             {"schema", Property::readonly(schemaTable)},
             {"__tuaEcsComponent", Property::readonly(builtins->numberType)}},
            std::nullopt, TypeLevel{}, TableState::Sealed};
        // Internal generic metadata, not invented runtime properties. Actual
        // runtime handle fields above match vendor/runtime/tuaecs.lua.
        handle.name = "EcsComponent";
        handle.instantiatedTypeParams = {payload};
        handle.definitionLocation = context.callSite->location;
        TypeId result = arena.addType(std::move(handle));
        attachTag(result, kComponentTag);
        bindResult(context, result);
        return true;
    }
};

struct PayloadAccess final : NewSolverMagic
{
    enum class Operation { Get, Add, Remove, Reader };
    Operation operation;
    explicit PayloadAccess(Operation operation) : operation(operation) {}

    size_t componentIndex() const
    {
        return operation == Operation::Reader ? 1 : 2;
    }

    bool infer(const MagicFunctionCallContext& context) override
    {
        const auto args = flatten(context.arguments).first;
        const size_t index = componentIndex();
        if (args.size() <= index)
            return false;
        auto payload = componentPayload(args[index]);
        if (!payload)
            return false;
        auto& arena = *context.solver->arena;
        auto builtins = context.solver->builtinTypes;
        TypeId result = *payload;
        if (operation != Operation::Add)
            result = makeOption(builtins, arena, result);
        if (operation == Operation::Reader)
            result = makeFunction(arena, std::nullopt, {builtins->numberType}, {result});
        bindResult(context, result);
        return true;
    }

    bool typeCheck(const MagicFunctionTypeCheckContext& context) override
    {
        if (operation != Operation::Add)
            return false;
        size_t component = context.callSite->self ? 1 : 2;
        size_t value = component + 1;
        if (context.callSite->args.size <= value)
            return false;
        // Use actual finalized upstream AST operand types rather than the
        // generic declared expected type. Ask Luau itself for subtyping.
        auto& astTypes = context.typechecker->module->astTypes;
        const auto componentTy = astTypes.find(context.callSite->args.data[component]);
        const auto valueTy = astTypes.find(context.callSite->args.data[value]);
        if (!componentTy || !valueTy)
            return false;
        if (auto payload = componentPayload(*componentTy))
            context.typechecker->testIsSubtype(*valueTy, *payload, context.callSite->args.data[value]->location);
        // Retain the normal upstream function argument/arity checks too.
        return false;
    }
};

void registerHooks(GlobalTypes& globals)
{
    const auto ecs = get<TableType>(follow(getGlobalBinding(globals, "ECS")));
    if (!ecs || !ecs->props.at("component").readTy)
        throw std::runtime_error("missing resolved ECS.component declaration");
    attachMagicFunction(*ecs->props.at("component").readTy, std::make_shared<Component>());
    auto worldType = globals.globalScope->lookupType("EcsWorld");
    const auto world = worldType ? get<TableType>(follow(worldType->type)) : nullptr;
    if (!world)
        throw std::runtime_error("missing resolved EcsWorld declaration");
    using Op = PayloadAccess::Operation;
    for (const auto& [name, operation] : {std::pair{"get", Op::Get}, {"add", Op::Add}, {"remove", Op::Remove}, {"reader", Op::Reader}})
    {
        const auto property = world->props.at(name).readTy;
        if (!property)
            throw std::runtime_error(std::string("missing resolved ECS world member ") + name);
        attachMagicFunction(*property, std::make_shared<PayloadAccess>(operation));
    }
}
} // namespace tua_ecs_spike
