#pragma once

// Trusted ECS domain rules migrated from the qualified M1 native hook. These specialize resolved native API
// function types in upstream Luau, not raw authored call spellings. No game
// source is executed and no general-language inference is implemented here.
#include <Luau/BuiltinDefinitions.h>
#include <Luau/ConstraintSolver.h>
#include <Luau/MagicFunctionExpectedArguments.h>
#include <Luau/TypeChecker2.h>
#include <Luau/TypePack.h>

#include "native_domain_diagnostics.hpp"

namespace tua_ecs_spike
{
using namespace Luau;

inline constexpr const char* kComponentTag = "tua-spike/ecs-component";
inline constexpr const char* kPartialPayloadTag = "tua/ecs/partial-payload";
inline constexpr const char* kComputedFieldTag = "tua/ecs/computed-field";
inline constexpr const char* definitions = R"(
export type EcsComponent<P> = {
  read name: string,
  read schema: { [string]: string },
  read __tuaEcsComponent: number,
}
export type EcsQuery = {
  each: (self: EcsQuery, visit: unknown) -> (),
  count: (self: EcsQuery) -> number,
}
export type EcsSystem = {
  query: EcsQuery,
  update: (self: EcsSystem, dt: number) -> (),
  enabled: boolean,
}
export type EcsWorld = {
  query: (self: EcsWorld, components: { EcsComponent<unknown> }) -> EcsQuery,
  destroy: (self: EcsWorld, entity: number) -> (),
  has: (self: EcsWorld, entity: number, component: EcsComponent<unknown>) -> boolean,
  clear: (self: EcsWorld) -> (),
  create: (self: EcsWorld) -> number,
  get: (self: EcsWorld, entity: number, component: EcsComponent<unknown>) -> unknown,
  add: (self: EcsWorld, entity: number, component: EcsComponent<unknown>, value: unknown) -> unknown,
  remove: (self: EcsWorld, entity: number, component: EcsComponent<unknown>) -> unknown,
  reader: (self: EcsWorld, component: EcsComponent<unknown>) -> (number) -> unknown,
}
export type EcsModule = {
  system: (world: EcsWorld, components: { EcsComponent<unknown> }, update: unknown) -> EcsSystem,
  component: (name: string, schema: { [string]: string }?) -> EcsComponent<unknown>,
  world: () -> EcsWorld,
}
declare ECS: EcsModule
declare ecs: EcsModule
)";

std::optional<std::string> literal(const AstExpr* expr)
{
    if (auto string = expr->as<AstExprConstantString>())
        return std::string(string->value.data, string->value.size);
    return std::nullopt;
}

struct SchemaTypeName
{
    std::optional<Name> prefix;
    Name alias;
};

inline SchemaTypeName schemaTypeName(std::string_view spelling)
{
    const auto separator = spelling.find('.');
    if (separator == std::string_view::npos)
        return {std::nullopt, Name(spelling)};
    return {Name(spelling.substr(0, separator)), Name(spelling.substr(separator + 1))};
}

inline std::optional<Location> schemaLabelContent(const AstExprConstantString& label)
{
    auto location = label.location;
    if (location.begin.line != location.end.line ||
        (label.quoteStyle != AstExprConstantString::QuotedSimple && label.quoteStyle != AstExprConstantString::QuotedSingle) ||
        location.end.column - location.begin.column != label.value.size + 2)
        return std::nullopt;
    ++location.begin.column;
    --location.end.column;
    return location;
}

inline std::optional<TypeId> schemaType(const Scope& scope, const SchemaTypeName& name)
{
    const auto type = name.prefix ? scope.lookupImportedType(*name.prefix, name.alias) : scope.lookupType(name.alias);
    if (!type || !type->typeParams.empty() || !type->typePackParams.empty())
        return std::nullopt;
    return follow(type->type);
}

std::optional<TypeId> schemaType(NotNull<Scope> scope, const std::string& spelling)
{
    return schemaType(*scope, schemaTypeName(spelling));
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

TypeId componentInput(TypeArena& arena, TypeId payload)
{
    if (!hasTag(payload, kPartialPayloadTag))
        return payload;
    // A computed field is available as unknown on reads. At add(), its
    // runtime value can be any type or the field can be absent altogether.
    TableType::Props required;
    for (const auto& [name, property] : get<TableType>(follow(payload))->props)
        if (!hasTag(property, kComputedFieldTag))
            required.emplace(name, property);
    return arena.addType(TableType{std::move(required), std::nullopt, TypeLevel{}, TableState::Sealed});
}

struct NewSolverMagic : MagicFunction
{
    std::optional<WithPredicate<TypePackId>> handleOldSolver(
        TypeChecker&, const ScopePtr&, const AstExprCall&, WithPredicate<TypePackId>) override
    {
        // All native sessions pin SolverV2. No old-solver fallback.
        return std::nullopt;
    }
};

struct Component final : NewSolverMagic
{
    bool infer(const MagicFunctionCallContext& context) override
    {
        if (context.callSite->self || context.callSite->args.size < 1 || context.callSite->args.size > 2)
            return false;
        const auto schema = context.callSite->args.size == 2
            ? context.callSite->args.data[1]->as<AstExprTable>() : nullptr;
        // Known keys own their field types independently. A computed label
        // leaves that field unknown, while a computed key can overwrite any
        // declared field. Every successful constructor keeps its identity.
        bool knownKeys = schema && schema->items.size <= 64;
        const auto& scope = context.constraint->scope;
        auto& arena = *context.solver->arena;
        auto builtins = context.solver->builtinTypes;
        TableType::Props fields;
        bool computedFields = false;
        if (knownKeys)
        {
            for (const auto& item : schema->items)
            {
                auto field = item.key ? literal(item.key) : std::nullopt;
                if (!field)
                {
                    knownKeys = false;
                    continue;
                }
                TypeId fieldType = builtins->unknownType;
                const auto label = literal(item.value);
                if (label)
                {
                    auto resolved = schemaType(scope, *label);
                    if (!resolved)
                    {
                        context.solver->reportError(GenericError{"Unknown ECS schema type '" + *label + "'"}, item.value->location);
                        return false;
                    }
                    fieldType = *resolved;
                }
                Property property = Property::rw(fieldType);
                property.location = item.key->location;
                if (!label)
                {
                    attachTag(property, kComputedFieldTag);
                    computedFields = true;
                }
                fields.insert_or_assign(*field, std::move(property));
            }
        }
        TypeId payload = knownKeys
            ? arena.addType(TableType{std::move(fields), std::nullopt, TypeLevel{}, TableState::Sealed})
            : builtins->unknownType;
        if (knownKeys && computedFields)
            attachTag(payload, kPartialPayloadTag);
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
        handle.definitionModuleName = context.solver->module->name;
        TypeId result = arena.addType(std::move(handle));
        attachTag(result, kComponentTag);
        bindResult(context, result);
        return true;
    }
};

inline const AstExprTable* checkedSchema(const Module& module, const AstExprCall& call)
{
    if (call.self || call.args.size != 2)
        return nullptr;
    const auto schema = call.args.data[1]->as<AstExprTable>();
    if (!schema || schema->items.size > 64)
        return nullptr;
    auto callee = module.astOriginalCallTypes.find(call.func);
    if (!callee)
        callee = module.astTypes.find(call.func);
    const auto function = callee ? get<FunctionType>(follow(*callee)) : nullptr;
    return function && dynamic_cast<const Component*>(function->magic.get()) ? schema : nullptr;
}

inline const Scope* importedSchemaScope(const Scope& scope, const SchemaTypeName& name)
{
    if (!name.prefix)
        return nullptr;
    for (auto owner = &scope; owner; owner = owner->parent.get())
    {
        const auto names = owner->importedTypeBindings.find(*name.prefix);
        if (names != owner->importedTypeBindings.end() && names->second.count(name.alias))
            return owner;
    }
    return nullptr;
}

struct PayloadAccess final : NewSolverMagic, MagicFunctionExpectedArguments
{
    enum class Operation { Get, Add, Remove, Reader };
    Operation operation;
    explicit PayloadAccess(Operation operation) : operation(operation) {}

    size_t componentIndex() const
    {
        return operation == Operation::Reader ? 1 : 2;
    }

    void expectedArguments(
        NotNull<ConstraintSolver> solver,
        NotNull<const Constraint>,
        const FunctionCheckConstraint& call,
        std::vector<TypeId>& expected
    ) const override
    {
        if (operation != Operation::Add || expected.size() <= 3)
            return;
        const auto args = flatten(call.argsPack).first;
        if (args.size() <= componentIndex())
            return;
        if (auto payload = componentPayload(args[componentIndex()]))
            expected[3] = componentInput(*solver->arena, *payload);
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

    struct AddExpectation
    {
        AstExpr* value;
        TypeId payload;
    };

    static std::optional<AddExpectation> addExpectation(
        const AstExprCall& call, const DenseHashMap<const AstExpr*, TypeId>& astTypes)
    {
        const size_t component = call.self ? 1 : 2;
        const size_t value = component + 1;
        if (call.args.size <= value)
            return std::nullopt;
        auto componentTy = astTypes.find(call.args.data[component]);
        auto payload = componentTy ? componentPayload(*componentTy) : std::nullopt;
        if (!payload)
            return std::nullopt;
        return AddExpectation{call.args.data[value], *payload};
    }

    bool typeCheck(const MagicFunctionTypeCheckContext& context) override
    {
        if (operation != Operation::Add)
            return false;
        auto& module = *context.typechecker->module;
        const auto& astTypes = module.astTypes;
        const auto expected = addExpectation(*context.callSite, astTypes);
        if (!expected)
            return false;
        if (const auto actual = astTypes.find(expected->value))
        {
            const auto input = componentInput(module.internalTypes, expected->payload);
            const auto first = module.errors.size();
            context.typechecker->testIsSubtype(*actual, input, expected->value->location);
            for (size_t i = first; i < module.errors.size(); ++i)
            {
                auto& error = module.errors[i];
                if (get<TypeMismatch>(error) || get<MissingProperties>(error))
                    error.data = tua_domain_diagnostics::error("TL5002", toString(error));
            }
        }

        // Inline named fields are checked against the full schema. Existing
        // tables may carry additional data, and computed schema fields may be
        // provided even when they are optional in the input type.
        const auto schema = get<TableType>(follow(expected->payload));
        auto value = expected->value;
        while (const auto group = value->as<AstExprGroup>())
            value = group->expr;
        if (const auto table = value->as<AstExprTable>(); schema && table)
        {
            for (const auto& item : table->items)
            {
                if (item.kind != AstExprTable::Item::Record)
                    continue;
                const auto name = literal(item.key);
                if (name && !schema->props.count(*name))
                    context.typechecker->reportError(
                        tua_domain_diagnostics::error("TL5002", "ECS component value includes unknown field `" + *name + "`"),
                        item.key->location);
            }
        }
        // Retain the normal upstream function argument/arity checks too.
        return false;
    }

};

struct DestroyEntity final : NewSolverMagic
{
    bool infer(const MagicFunctionCallContext&) override { return false; }
};

inline TypeId callbackType(TypeArena& arena, NotNull<BuiltinTypes> builtins, std::vector<TypeId> payloads, bool system)
{
    payloads.insert(payloads.begin(), builtins->numberType);
    if (system)
        payloads.push_back(builtins->numberType);
    return arena.addType(FunctionType{arena.addTypePack(payloads), arena.addTypePack(TypePack{})});
}

inline TypeId queryType(TypeArena& arena, NotNull<BuiltinTypes> builtins, const std::vector<TypeId>& payloads)
{
    TypeId query = arena.addType(TableType{{}, std::nullopt, TypeLevel{}, TableState::Sealed});
    auto table = getMutable<TableType>(query);
    table->name = "EcsQuery";
    table->props.emplace("each", Property::rw(makeFunction(arena, query, {callbackType(arena, builtins, payloads, false)}, {})));
    table->props.emplace("count", Property::rw(makeFunction(arena, query, {}, {builtins->numberType})));
    return query;
}

struct OrderedQuery final : NewSolverMagic, MagicFunctionExpectedArguments
{
    bool system;
    explicit OrderedQuery(bool system) : system(system) {}

    static const AstExprTable* componentList(const AstExprCall& call)
    {
        size_t index = call.self ? 0 : 1;
        if (call.args.size <= index)
            return nullptr;
        const AstExpr* expression = call.args.data[index];
        while (const auto group = expression->as<AstExprGroup>())
            expression = group->expr;
        return expression->as<AstExprTable>();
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
            auto payload = field ? componentPayload(*field) : std::nullopt;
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
        bindResult(context, result);
        return true;
    }

    bool typeCheck(const MagicFunctionTypeCheckContext& context) override
    {
        const auto list = componentList(*context.callSite);
        if (list && list->items.size == 0)
        {
            context.typechecker->reportError(
                tua_domain_diagnostics::error("TL5003", "ECS system/query requires at least one component"), list->location);
            return false;
        }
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

// The pinned upstream ExpectedTypeVisitor runs after native magic typeCheck
// and re-applies unspecialized declaration parameters. Restore precisely the
// actual payload expectation used by checking, once for each freshly checked
// module. This is a bounded AST occurrence pass, not another analysis, and
// allocates no new types in the frozen upstream arenas.
inline size_t restoreExpectedTypes(const SourceModule& source, Module& module)
{
    // Most ordinary modules contain no attached add operation at all. Avoid
    // traversing their ASTs just because ECS is enabled for the project.
    bool hasAdd = false;
    for (const auto& [_, type] : module.astOriginalCallTypes)
    {
        const auto function = get<FunctionType>(follow(type));
        const auto hook = function && function->magic
            ? dynamic_cast<const PayloadAccess*>(function->magic.get()) : nullptr;
        if (hook && hook->operation == PayloadAccess::Operation::Add)
        {
            hasAdd = true;
            break;
        }
    }
    if (!hasAdd)
        return 0;

    struct Visitor : AstVisitor
    {
        Module& module;
        size_t restored = 0;
        explicit Visitor(Module& module) : module(module) {}

        bool visit(AstType*) override { return true; }

        bool visit(AstExprCall* call) override
        {
            const auto original = module.astOriginalCallTypes.find(call->func);
            const auto function = original ? get<FunctionType>(follow(*original)) : nullptr;
            const auto hook = function && function->magic
                ? dynamic_cast<const PayloadAccess*>(function->magic.get()) : nullptr;
            if (hook && hook->operation == PayloadAccess::Operation::Add)
            {
                const auto expected = PayloadAccess::addExpectation(*call, module.astTypes);
                if (expected && module.astTypes.find(expected->value))
                {
                    module.astExpectedTypes[expected->value] = expected->payload;
                    ++restored;
                }
            }
            return true;
        }
    };
    Visitor visitor{module};
    source.root->visit(&visitor);
    return visitor.restored;
}

// Resolve only host declarations, never a call's spelled name. Validate
// the generated declaration ABI rather than silently attaching a partial hook.
inline std::optional<TypeId> lookupHostBinding(GlobalTypes& globals, const char* name)
{
    if (const auto binding = tryGetGlobalBindingRef(globals, name))
        return binding->typeId;
    return std::nullopt;
}

inline TypeId requiredMember(TypeId type, const char* name)
{
    const auto table = get<TableType>(follow(type));
    if (!table)
        throw std::runtime_error("Expected host declaration table");
    const auto property = table->props.find(name);
    if (property == table->props.end() || !property->second.readTy ||
        !get<FunctionType>(follow(*property->second.readTy)))
        throw std::runtime_error(std::string("Missing resolved host method ") + name);
    return follow(*property->second.readTy);
}

inline TypeId requiredReturn(TypeId function)
{
    auto type = get<FunctionType>(follow(function));
    if (!type)
        throw std::runtime_error("Expected resolved host constructor");
    auto returns = flatten(type->retTypes).first;
    if (returns.size() != 1)
        throw std::runtime_error("Expected one resolved host constructor result");
    return follow(returns.front());
}

void registerHooks(GlobalTypes& globals)
{
    const auto ecs = lookupHostBinding(globals, "ECS");
    if (!ecs)
        throw std::runtime_error("Missing resolved ECS declaration");

    auto registerModule = [&](TypeId module) {
        attachMagicFunction(requiredMember(module, "component"), std::make_shared<Component>());
        attachMagicFunction(requiredMember(module, "system"), std::make_shared<OrderedQuery>(true));
    };
    auto registerWorld = [&](TypeId world) {
        using Op = PayloadAccess::Operation;
        for (const auto& [name, operation] : {std::pair{"get", Op::Get}, {"add", Op::Add}, {"remove", Op::Remove}, {"reader", Op::Reader}})
            attachMagicFunction(requiredMember(world, name), std::make_shared<PayloadAccess>(operation));
        attachMagicFunction(requiredMember(world, "query"), std::make_shared<OrderedQuery>(false));
        attachMagicFunction(requiredMember(world, "destroy"), std::make_shared<DestroyEntity>());
    };

    const auto world = globals.globalScope->lookupType("EcsWorld");
    if (!world)
        throw std::runtime_error("Missing resolved EcsWorld declaration");
    registerWorld(world->type);
    registerModule(*ecs);
    registerWorld(requiredReturn(requiredMember(*ecs, "world")));
    if (auto alias = lookupHostBinding(globals, "ecs"))
    {
        registerModule(*alias);
        registerWorld(requiredReturn(requiredMember(*alias, "world")));
    }
}
} // namespace tua_ecs_spike
