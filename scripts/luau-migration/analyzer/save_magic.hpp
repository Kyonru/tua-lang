#pragma once

// Trusted Save domain schema transforms. All payload values are actual
// upstream TypeIds. No authored Lua or C declarations are executed.
#include <Luau/GlobalTypes.h>
#include <Luau/Instantiation2.h>
#include <Luau/TypeUtils.h>
#include <Luau/ToString.h>
#include <Luau/MagicFunctionOrderedArguments.h>
#include <Luau/TableLiteralInference.h>
#include <Luau/Subtyping.h>

#include "ecs_magic.hpp"
#include "pool_magic.hpp"

#include <cmath>
#include <set>
#include <string_view>
#include <tuple>

namespace tua_save
{
using namespace Luau;
inline constexpr const char* kSchema = "tua/save-schema";
inline constexpr const char* kSnapshot = "tua/save-snapshot";
inline constexpr const char* kDefaultsDocumentation = "tua/save-defaults-documentation";
inline constexpr const char* kKind = "tua/save-kind/";
inline constexpr const char* kMissing = "tua/save-missing/";
inline constexpr size_t kMaxFields = 4096;
inline constexpr size_t kMaxMissing = 64;

enum class Builder { Number, String, Boolean, Optional, Array, Record, Enum, Shape, Contract };

inline const char* kindName(Builder value)
{
    switch (value)
    {
    case Builder::Number: return "number";
    case Builder::String: return "string";
    case Builder::Boolean: return "boolean";
    case Builder::Optional: return "optional";
    case Builder::Array: return "array";
    case Builder::Record: return "record";
    case Builder::Enum: return "enum";
    case Builder::Shape: return "shape";
    case Builder::Contract: return "contract";
    }
    return "unknown";
}

struct Schema
{
    TypeId payload;
    std::string kind;
    std::vector<std::string> missing;
};

inline std::optional<Schema> schema(TypeId type)
{
    type = follow(type);
    const auto table = get<TableType>(type);
    if (!table || !hasTag(type, kSchema) || table->instantiatedTypeParams.size() != 1)
        return std::nullopt;
    Schema result{follow(table->instantiatedTypeParams.front()), "", {}};
    for (const auto& tag : table->tags)
    {
        if (tag.rfind(kKind, 0) == 0)
            result.kind = tag.substr(std::string_view(kKind).size());
        else if (tag.rfind(kMissing, 0) == 0)
            result.missing.push_back(tag.substr(std::string_view(kMissing).size()));
    }
    return result;
}

inline std::optional<TypeId> snapshot(TypeId type)
{
    type = follow(type);
    const auto table = get<TableType>(type);
    if (!table || !hasTag(type, kSnapshot) || table->instantiatedTypeParams.size() != 1)
        return std::nullopt;
    return follow(table->instantiatedTypeParams.front());
}

inline std::optional<TypeId> property(TypeId type, const char* name)
{
    return tua_pool::property(type, name);
}

inline TypeId nullable(TypeArena& arena, NotNull<BuiltinTypes> builtins, TypeId value)
{
    return tua_pool::nullable(arena, builtins, value);
}


inline TypeId descriptor(
    const MagicFunctionCallContext& context, Builder builder, TypeId payload, const std::vector<std::string>& missing
)
{
    auto& arena = *context.solver->arena;
    auto builtins = context.solver->builtinTypes;
    const auto kind = arena.addType(SingletonType{StringSingleton{kindName(builder)}});
    TableType record{
        {{"kind", Property::readonly(kind)},
         {"hasDefault", Property::readonly(builtins->booleanType)},
         {"default", Property::readonly(nullable(arena, builtins, payload))}},
        std::nullopt, TypeLevel{}, TableState::Sealed};
    record.name = "SaveSchema";
    record.instantiatedTypeParams = {payload};
    record.definitionLocation = context.callSite->location;
    record.definitionModuleName = context.solver->module->name;
    const auto type = arena.addType(std::move(record));
    attachTag(type, kSchema);
    attachTag(type, std::string(kKind) + kindName(builder));
    for (const auto& path : missing)
        attachTag(type, std::string(kMissing) + path);
    return type;
}

inline TypeId arrayType(TypeArena& arena, NotNull<BuiltinTypes> builtins, TypeId element)
{
    return arena.addType(TableType{{}, TableIndexer{builtins->numberType, element}, TypeLevel{}, TableState::Sealed});
}

inline std::optional<TypeId> specialize(
    TypeArena& arena, const TypeFun& alias, TypeId payload
)
{
    if (alias.typeParams.size() != 1 || !alias.typePackParams.empty())
        return std::nullopt;
    DenseHashMap<TypeId, TypeId> replacements{nullptr};
    replacements[alias.typeParams.front().ty] = payload;
    Replacer replace{NotNull{&arena}, std::move(replacements), DenseHashMap<TypePackId, TypePackId>{nullptr}};
    return replace.substitute(alias.type);
}

inline AstExpr* namedField(AstExpr* expression, const char* name)
{
    if (!expression)
        return nullptr;
    const auto table = unwrapGroup(expression)->as<AstExprTable>();
    if (!table)
        return nullptr;
    AstExpr* result = nullptr;
    for (const auto& item : table->items)
        if (item.key && tua_ecs_spike::literal(item.key) == std::optional<std::string>{name})
            result = item.value;
    return result;
}

inline std::optional<double> numericLiteral(const AstExpr* expression)
{
    if (!expression)
        return std::nullopt;
    if (const auto number = expression->as<AstExprConstantNumber>())
        return number->value;
    if (const auto unary = expression->as<AstExprUnary>(); unary && unary->op == AstExprUnary::Minus)
        if (const auto number = unary->expr->as<AstExprConstantNumber>())
            return -number->value;
    return std::nullopt;
}

inline bool validVersion(double value, double maximum)
{
    return std::isfinite(value) && value >= 1 && value < maximum && std::floor(value) == value;
}

inline std::optional<std::vector<std::string>> literalEnum(AstExpr* expression)
{
    if (!expression)
        return std::nullopt;
    const auto table = unwrapGroup(expression)->as<AstExprTable>();
    if (!table || table->items.size > kMaxFields)
        return std::nullopt;
    std::vector<std::string> values;
    for (const auto& item : table->items)
    {
        if (item.kind != AstExprTable::Item::List)
            return std::nullopt;
        const auto value = tua_ecs_spike::literal(item.value);
        if (!value)
            return std::nullopt;
        values.push_back(*value);
    }
    return values;
}

inline TypeId enumPayload(TypeArena& arena, NotNull<BuiltinTypes> builtins, AstExpr* expression)
{
    const auto values = literalEnum(expression);
    if (!values || values->empty())
        return builtins->stringType; // mutable/computed lists are documented string-valued
    std::set<std::string> unique(values->begin(), values->end());
    std::vector<TypeId> types;
    for (const auto& value : unique)
        types.push_back(arena.addType(SingletonType{StringSingleton{value}}));
    if (types.size() == 1)
        return types.front();
    return arena.addType(UnionType{std::move(types)});
}

inline std::optional<Schema> actualSchema(TypeId type, NotNull<BuiltinTypes> builtins)
{
    if (auto value = schema(type))
        return value;
    type = follow(type);
    if (get<AnyType>(type) || get<ErrorType>(type))
        return Schema{type, "", {}}; // genuinely dynamic/error operand
    return std::nullopt;
}

inline std::optional<Schema> recordPayload(
    TypeId fields, TypeArena& arena, NotNull<BuiltinTypes> builtins
)
{
    fields = follow(fields);
    if (get<AnyType>(fields) || get<ErrorType>(fields))
        return Schema{fields, "record", {}};
    const auto table = get<TableType>(fields);
    if (!table || table->props.size() > kMaxFields)
        return std::nullopt;
    TableType::Props properties;
    std::vector<std::string> missing;
    for (const auto& [name, property] : table->props)
    {
        if (!property.readTy)
            continue;
        const auto child = actualSchema(*property.readTy, builtins);
        if (!child)
            return std::nullopt; // known invalid descriptor, diagnosed by typeCheck
        const auto value = child->kind == "optional" ? nullable(arena, builtins, child->payload) : child->payload;
        properties[name] = Property::rw(value);
        properties[name].location = property.location;
        properties[name].documentationSymbol = property.documentationSymbol;
        if (child->kind != "optional")
            for (const auto& path : child->missing)
            {
                if (missing.size() >= kMaxMissing)
                    break;
                missing.push_back("$." + name + path.substr(1));
            }
    }
    std::optional<TableIndexer> index;
    if (table->indexer)
    {
        const auto child = actualSchema(table->indexer->indexResultType, builtins);
        if (!child)
            return std::nullopt;
        const auto value = child->kind == "optional" ? nullable(arena, builtins, child->payload) : child->payload;
        index = TableIndexer{builtins->stringType, value};
    }
    TableType payload{std::move(properties), index, TypeLevel{}, TableState::Sealed};
    payload.definitionModuleName = table->definitionModuleName;
    payload.definitionLocation = table->definitionLocation;
    return Schema{arena.addType(std::move(payload)), "record", std::move(missing)};
}

struct ValueValidation
{
    const MagicFunctionTypeCheckContext& context;
    size_t budget = kMaxFields;

    void report(std::string message, const Location& location)
    {
        context.typechecker->reportError(tua_domain_diagnostics::error("TL5011", message), location);
    }

    TypeId actual(AstExpr* expression, TypeId fallback)
    {
        if (expression)
            if (const auto type = context.typechecker->module->astTypes.find(unwrapGroup(expression)))
                return *type;
        return fallback;
    }

    // Save's JSON shape is closed: a known extra field is not a permissible
    // structural-width subtype. Literal values are checked against the
    // exact schema's upstream field/element TypeIds, including literal
    // enum membership and the explicitly valid empty-array default.
    void value(TypeId actualType, TypeId expectedType, AstExpr* expression, Location location, size_t depth = 0)
    {
        if (depth >= 32 || budget == 0)
        {
            report("Save static schema validation exceeds its qualification bound", location);
            return;
        }
        --budget;
        expectedType = follow(expectedType);
        actualType = follow(actualType);
        if (isNil(actualType))
        {
            context.typechecker->testIsSubtype(actualType, expectedType, location);
            return;
        }
        // Optional record/array fields have one non-nil schema branch.
        if (const auto alternatives = get<UnionType>(expectedType))
        {
            TypeId nonNil = nullptr;
            bool unique = true;
            for (auto alternative : alternatives->options)
                if (!isNil(alternative))
                {
                    if (nonNil)
                        unique = false;
                    nonNil = alternative;
                }
            if (unique && nonNil && !isOptional(actualType))
                expectedType = follow(nonNil);
        }
        if (expression)
            expression = unwrapGroup(expression);
        if (expression)
            if (const auto text = tua_ecs_spike::literal(expression))
            {
                // Exact authored enum value (the pinned solver normally
                // widens literals without an expected singleton context).
                auto& arena = context.typechecker->module->internalTypes;
                const auto singleton = arena.addType(SingletonType{StringSingleton{*text}});
                context.typechecker->testIsSubtype(singleton, expectedType, location);
                return;
            }
        const auto expected = get<TableType>(expectedType);
        const auto literal = expression ? expression->as<AstExprTable>() : nullptr;
        const auto actualRecord = get<TableType>(actualType);
        if (!expected || get<AnyType>(actualType) || get<ErrorType>(actualType))
        {
            context.typechecker->testIsSubtype(actualType, expectedType, location);
            return;
        }
        const bool array = expected->indexer && expected->props.empty() &&
            get<PrimitiveType>(follow(expected->indexer->indexType)) &&
            get<PrimitiveType>(follow(expected->indexer->indexType))->type == PrimitiveType::Number;
        if (literal)
        {
            if (literal->items.size > budget)
            {
                report("Save static value exceeds its qualification bound", literal->location);
                return;
            }
            if (array)
            {
                size_t listIndex = 0;
                bool allKnown = true;
                std::set<double> keys;
                for (const auto& item : literal->items)
                {
                    std::optional<double> key;
                    if (item.kind == AstExprTable::Item::List)
                        key = double(++listIndex);
                    else
                        key = numericLiteral(item.key);
                    if (!key)
                    {
                        allKnown = false;
                        if (item.key)
                            if (const auto type = context.typechecker->module->astTypes.find(item.key))
                                context.typechecker->testIsSubtype(*type, context.builtinTypes->numberType, item.key->location);
                    }
                    else if (!std::isfinite(*key) || *key < 1 || std::floor(*key) != *key)
                        report("Save array keys must be positive consecutive integers", item.key ? item.key->location : item.value->location);
                    else
                        keys.insert(*key);
                    if (const auto itemType = context.typechecker->module->astTypes.find(item.value))
                        value(*itemType, expected->indexer->indexResultType, item.value, item.value->location, depth + 1);
                }
                if (allKnown && !keys.empty() && *keys.rbegin() != double(keys.size()))
                    report("Save array must be dense", literal->location);
                return;
            }
            std::set<std::string> present;
            bool allKnown = true;
            for (const auto& item : literal->items)
            {
                const auto name = item.key ? tua_ecs_spike::literal(item.key) : std::nullopt;
                if (!name)
                {
                    allKnown = false;
                    if (item.kind == AstExprTable::Item::List)
                        report("Save record fields must have string keys", item.value->location);
                    else if (item.key)
                        if (const auto key = context.typechecker->module->astTypes.find(item.key))
                            context.typechecker->testIsSubtype(*key, context.builtinTypes->stringType, item.key->location);
                    if (expected->indexer)
                        if (const auto itemType = context.typechecker->module->astTypes.find(item.value))
                            value(*itemType, expected->indexer->indexResultType, item.value, item.value->location, depth + 1);
                    continue;
                }
                present.insert(*name);
                const auto field = expected->props.find(*name);
                const auto fieldType = field == expected->props.end()
                    ? (expected->indexer ? std::optional<TypeId>{expected->indexer->indexResultType} : std::nullopt)
                    : field->second.readTy;
                if (!fieldType)
                    report("Unknown Save record field '" + *name + "'", item.key->location);
                else if (const auto itemType = context.typechecker->module->astTypes.find(item.value))
                    value(*itemType, *fieldType, item.value, item.value->location, depth + 1);
            }
            if (allKnown)
                for (const auto& [name, property] : expected->props)
                    if (property.readTy && !isOptional(*property.readTy) && !present.count(name))
                        report("Missing required Save record field '" + name + "'", literal->location);
            return;
        }
        if (array && actualRecord && actualRecord->props.empty() && !actualRecord->indexer)
            return; // a statically empty Lua table is a valid empty array
        context.typechecker->testIsSubtype(actualType, expectedType, location);
        if (!actualRecord)
            return;
        if (actualRecord->props.size() > budget)
        {
            report("Save static record exceeds its qualification bound", location);
            return;
        }
        // Known record fields carried across a local/module remain closed.
        for (const auto& [name, property] : actualRecord->props)
        {
            if (!property.readTy)
                continue;
            const auto field = expected->props.find(name);
            if (field == expected->props.end() && !expected->indexer)
                report("Unknown Save record field '" + name + "'", location);
            else if (field != expected->props.end() && field->second.readTy &&
                get<TableType>(follow(*field->second.readTy)))
                value(*property.readTy, *field->second.readTy, nullptr, location, depth + 1);
        }
    }
};

struct SnapshotValue final : tua_ecs_spike::NewSolverMagic
{
    bool method;
    explicit SnapshotValue(bool method): method(method) {}
    bool infer(const MagicFunctionCallContext&) override { return false; }

    bool typeCheck(const MagicFunctionTypeCheckContext& context) override
    {
        const auto [args, tail] = flatten(context.arguments);
        const size_t index = method ? 1 : 0;
        if (tail || args.size() != index + 1 || context.callSite->args.size == 0 || (!method && context.callSite->self))
            return false;
        const auto original = context.typechecker->module->astOriginalCallTypes.find(context.callSite->func);
        const auto callable = original ? get<FunctionType>(follow(*original)) : nullptr;
        if (!callable)
            return false;
        const auto expected = flatten(callable->argTypes).first;
        if (expected.size() <= index)
            return false;
        const auto sourceIndex = index - (context.callSite->self ? 1 : 0);
        if (sourceIndex >= context.callSite->args.size)
            return false;
        auto expression = context.callSite->args.data[sourceIndex];
        ValueValidation validator{context};
        if (method)
        {
            AstExpr* receiver = context.callSite->self
                ? (context.callSite->func->as<AstExprIndexName>() ? context.callSite->func->as<AstExprIndexName>()->expr : nullptr)
                : context.callSite->args.data[0];
            context.typechecker->testIsSubtype(validator.actual(receiver, args[0]), expected[0],
                receiver ? receiver->location : context.callSite->location);
        }
        validator.value(validator.actual(expression, args[index]), expected[index], expression, expression->location);
        return true;
    }
};

inline void attachSnapshot(TypeId result, bool contract)
{
    auto type = tua_ecs_spike::requiredMember(result, contract ? "save" : "copy");
    const auto function = get<FunctionType>(follow(type));
    if (!function->magic)
        attachMagicFunction(type, std::make_shared<SnapshotValue>(contract));
    if (contract)
    {
        const auto defaults = tua_ecs_spike::requiredMember(result, "defaults");
        if (!hasTag(defaults, kDefaultsDocumentation))
            attachTag(defaults, kDefaultsDocumentation);
    }
}

// Contextualize only the actual deferred inline lambda signature. Its body
// is still checked by upstream constraints. Exact expected return types are
// pushed into authored return literals using upstream's existing pusher.
inline void contextualLambda(
    NotNull<ConstraintSolver> solver, NotNull<const Constraint> constraint,
    const FunctionCheckConstraint& call, AstExpr* expression, TypeId input, TypeId output
)
{
    if (!expression)
        return;
    expression = unwrapGroup(expression);
    const auto lambda = expression->as<AstExprFunction>();
    const auto actual = call.astTypes->find(expression);
    if (!lambda || !actual)
        return;
    auto type = follow(*actual);
    if (const auto raw = tua_pool::rawLambda(type))
        type = follow(raw->sourceType);
    const auto fn = get<FunctionType>(type);
    if (!fn)
        return;
    const auto parameters = flatten(fn->argTypes).first;
    if (!parameters.empty() && lambda->args.size && !lambda->args.data[0]->annotation)
    {
        auto parameter = follow(parameters.front());
        if (get<FreeType>(parameter) && parameter != follow(input))
            solver->bind(constraint, parameter, input);
    }
    const auto expected = makeFunction(*solver->arena, std::nullopt, {input}, {output});
    (*call.astExpectedTypes)[expression] = expected;
    if (!lambda->returnAnnotation)
    {
        const auto ret = follow(fn->retTypes);
        if (get<FreeTypePack>(ret))
            solver->bind(constraint, ret, solver->arena->addTypePack({output}));
        Unifier2 unifier{solver->arena, solver->builtinTypes, constraint->scope, NotNull{&solver->iceReporter}};
        Subtyping subtyping{solver->builtinTypes, solver->arena, solver->normalizer,
            solver->typeFunctionRuntime, NotNull{&solver->iceReporter}};
        struct Returns final : AstVisitor
        {
            NotNull<ConstraintSolver> solver;
            NotNull<const Constraint> constraint;
            const FunctionCheckConstraint& call;
            TypeId output;
            Unifier2& unifier;
            Subtyping& subtyping;
            size_t count = 0;
            Returns(NotNull<ConstraintSolver> solver, NotNull<const Constraint> constraint,
                    const FunctionCheckConstraint& call, TypeId output, Unifier2& unifier, Subtyping& subtyping)
                : solver(solver), constraint(constraint), call(call), output(output), unifier(unifier), subtyping(subtyping) {}
            bool visit(AstExprFunction*) override { return false; }
            bool visit(AstStatReturn* statement) override
            {
                if (statement->list.size && count++ < 256)
                    if (call.astTypes->find(statement->list.data[0]))
                    {
                        auto result = pushTypeInto_DEPRECATED(call.astTypes, call.astExpectedTypes,
                            solver, constraint, NotNull{&unifier}, NotNull{&subtyping}, output, statement->list.data[0]);
                        for (const auto& [expected, target, expression] : result.incompleteTypes)
                        {
                            auto addition = solver->pushConstraint(constraint->scope, constraint->location,
                                PushTypeConstraint{expected, target, call.astTypes, call.astExpectedTypes, NotNull{expression}});
                            solver->inheritBlocks(constraint, addition);
                        }
                    }
                return false;
            }
        } returns{solver, constraint, call, output, unifier, subtyping};
        lambda->body->visit(&returns);
        if (returns.count > 256)
            solver->reportError(GenericError{"Save callback return context exceeds its qualification bound"}, lambda->location);
    }
}

inline bool deferLambda(
    const FunctionCheckConstraint& call, AstExpr* expression, OrderedArgumentHints& hints
)
{
    if (!expression)
        return false;
    auto lambda = unwrapGroup(expression)->as<AstExprFunction>();
    if (!lambda)
        return false;
    const auto actual = call.astTypes->find(lambda);
    if (!actual || !tua_pool::rawLambda(*actual))
        return false;
    hints.contextual.push_back(follow(*actual));
    return true;
}

struct VersionEntry
{
    AstExpr* key;
    AstExpr* value;
    std::optional<double> version;
};

inline std::vector<VersionEntry> versions(AstExpr* expression)
{
    std::vector<VersionEntry> result;
    const auto table = expression ? unwrapGroup(expression)->as<AstExprTable>() : nullptr;
    if (!table)
        return result;
    for (const auto& item : table->items)
        result.push_back({item.key, item.value, item.kind == AstExprTable::Item::General
             ? numericLiteral(item.key) : std::nullopt});
    return result;
}

template<typename Types>
inline std::optional<Schema> expressionSchema(AstExpr* expression, const Types& types, NotNull<BuiltinTypes> builtins)
{
    if (expression)
        if (const auto type = types.find(unwrapGroup(expression)))
            return actualSchema(*type, builtins);
    return std::nullopt;
}

template<typename Types>
inline std::optional<Schema> migrationSchema(
    double version, const std::vector<VersionEntry>& historical, const Types& types, NotNull<BuiltinTypes> builtins
)
{
    for (const auto& entry : historical)
        if (entry.version && *entry.version == version)
        {
            if (auto descriptor = expressionSchema(entry.value, types, builtins))
                return descriptor;
            // Authored historical entries with invalid descriptors are
            // diagnosed explicitly; they are never the documented old:any
            // boundary for absent history.
            return Schema{builtins->unknownType, "", {}};
        }
    return std::nullopt;
}

inline std::optional<TypeId> memberResult(TypeId type, const char* method)
{
    const auto field = property(type, method);
    const auto fn = field ? get<FunctionType>(follow(*field)) : nullptr;
    if (!fn)
        return std::nullopt;
    const auto returns = flatten(fn->retTypes).first;
    return returns.empty() ? std::nullopt : std::optional<TypeId>{follow(returns.front())};
}

inline std::optional<TypeId> snapshotResult(TypeId type)
{
    if (auto payload = snapshot(type))
        return payload;
    return memberResult(type, "defaults");
}

inline void checkCallback(
    const MagicFunctionTypeCheckContext& context, TypeId actual, AstExpr* expression,
    TypeId input, TypeId output, Location location
)
{
    auto& arena = context.typechecker->module->internalTypes;
    auto expected = makeFunction(arena, std::nullopt, {input}, {output});
    context.typechecker->testIsSubtype(actual, expected, location);
    // Check the actual result shape as a Save value as well. A structurally
    // wider returned record is not a valid serialized snapshot.
    const auto fn = get<FunctionType>(follow(actual));
    if (!fn)
        return;
    ValueValidation validator{context};
    if (expression)
        if (const auto lambda = unwrapGroup(expression)->as<AstExprFunction>())
        {
            struct Returns final : AstVisitor
            {
                ValueValidation& validator;
                TypeId expected;
                size_t count = 0;
                Returns(ValueValidation& validator, TypeId expected): validator(validator), expected(expected) {}
                bool visit(AstExprFunction*) override { return false; }
                bool visit(AstStatReturn* statement) override
                {
                    if (statement->list.size && count++ < 256)
                        if (const auto type = validator.context.typechecker->module->astTypes.find(statement->list.data[0]))
                            validator.value(*type, expected, statement->list.data[0], statement->location);
                    return false;
                }
            } returns{validator, output};
            lambda->body->visit(&returns);
            if (returns.count > 256)
                validator.report("Save callback exceeds its static return validation bound", lambda->location);
            return;
        }
    const auto returned = flatten(fn->retTypes).first;
    if (!returned.empty())
        validator.value(returned.front(), output, nullptr, location);
}

struct SaveBind final : tua_ecs_spike::NewSolverMagic, MagicFunctionExpectedArguments, MagicFunctionOrderedArguments
{
    bool infer(const MagicFunctionCallContext&) override { return false; }

    static AstExpr* receiver(const AstExprCall& call)
    {
        if (call.self)
        {
            const auto name = call.func->as<AstExprIndexName>();
            return name ? name->expr : nullptr;
        }
        return call.args.size ? call.args.data[0] : nullptr;
    }

    static AstExpr* sourceArgument(const AstExprCall& call, size_t index)
    {
        const auto offset = call.self ? index - 1 : index;
        return offset < call.args.size ? call.args.data[offset] : nullptr;
    }

    OrderedArgumentHints orderedArguments(const FunctionCheckConstraint& call) const override
    {
        OrderedArgumentHints hints;
        auto options = sourceArgument(*call.callSite, 2);
        auto store = sourceArgument(*call.callSite, 1);
        auto select = namedField(options, "select");
        const bool deferred = store && select && deferLambda(call, select, hints);
        if (!deferred)
            return {};
        hints.independent.push_back(store->location);
        if (const auto type = call.astTypes->find(unwrapGroup(store)))
            hints.required.push_back(*type);
        if (auto table = unwrapGroup(options)->as<AstExprTable>())
            for (const auto& field : table->items)
                if (field.value != select)
                    hints.independent.push_back(field.value->location);
        return hints;
    }

    void expectedArguments(
        NotNull<ConstraintSolver> solver, NotNull<const Constraint> constraint,
        const FunctionCheckConstraint& call, std::vector<TypeId>& expected
    ) const override
    {
        auto contract = receiver(*call.callSite);
        auto store = sourceArgument(*call.callSite, 1);
        auto options = sourceArgument(*call.callSite, 2);
        if (!contract || !store || !options || expected.size() < 3)
            return;
        const auto contractType = call.astTypes->find(unwrapGroup(contract));
        const auto storeType = call.astTypes->find(unwrapGroup(store));
        const auto output = contractType ? snapshotResult(*contractType) : std::nullopt;
        const auto input = storeType && get<AnyType>(follow(*storeType))
            ? std::optional<TypeId>{solver->builtinTypes->anyType}
            : storeType ? memberResult(*storeType, "get") : std::nullopt;
        if (!input || !output)
            return;
        contextualLambda(solver, constraint, call, namedField(options, "select"), *input, *output);
        auto& arena = *solver->arena;
        auto builtins = solver->builtinTypes;
        const auto selectType = makeFunction(arena, std::nullopt, {*input}, {*output});
        TableType::Props fields;
        fields.emplace("select", Property::rw(selectType));
        fields.emplace("debounce", Property::rw(nullable(arena, builtins, builtins->numberType)));
        fields.emplace("max_interval", Property::rw(nullable(arena, builtins, builtins->numberType)));
        expected[2] = arena.addType(TableType{std::move(fields), std::nullopt, TypeLevel{}, TableState::Sealed});
    }

    bool typeCheck(const MagicFunctionTypeCheckContext& context) override
    {
        const auto [args, tail] = flatten(context.arguments);
        if (tail || args.size() != 3)
            return false;
        auto rec = receiver(*context.callSite);
        auto store = sourceArgument(*context.callSite, 1);
        auto options = sourceArgument(*context.callSite, 2);
        if (!rec || !store || !options)
            return false;
        ValueValidation validator{context};
        const auto contractType = validator.actual(rec, args[0]);
        const auto storeType = validator.actual(store, args[1]);
        const auto optionsType = validator.actual(options, args[2]);
        const auto output = snapshotResult(contractType);
        const bool dynamicStore = get<AnyType>(follow(storeType));
        const auto input = dynamicStore ? std::optional<TypeId>{context.builtinTypes->anyType} : memberResult(storeType, "get");
        const auto revision = dynamicStore ? std::optional<TypeId>{context.builtinTypes->anyType} : memberResult(storeType, "revision");
        if (!output)
            return false; // ordinary contract receiver check
        if (!input || !revision)
        {
            validator.report("Save.bind expects a store with get and revision", store->location);
            return false;
        }
        context.typechecker->testIsSubtype(*revision, context.builtinTypes->numberType, store->location);
        auto select = namedField(options, "select");
        auto selectType = get<AnyType>(follow(optionsType))
            ? std::optional<TypeId>{context.builtinTypes->anyType} : property(optionsType, "select");
        if (select)
            if (auto actual = context.typechecker->module->astTypes.find(unwrapGroup(select)))
                selectType = *actual;
        if (!selectType)
            validator.report("Save.bind needs a select(state) projection", options->location);
        else
            checkCallback(context, *selectType, select, *input, *output,
                select ? select->location : options->location);
        for (const auto& [name, allowZero] : {std::pair{"debounce", true}, {"max_interval", false}})
            if (const auto expression = namedField(options, name))
                if (auto number = numericLiteral(expression); number &&
                    (!std::isfinite(*number) || *number < 0 || (!allowZero && *number == 0)))
                    validator.report(std::string("Invalid Save.bind ") + name, expression->location);
        return false; // ordinary options and receiver signature checks
    }
};

inline void attachBind(TypeId result)
{
    const auto type = tua_ecs_spike::requiredMember(result, "bind");
    const auto fn = get<FunctionType>(follow(type));
    if (!fn->magic)
        attachMagicFunction(type, std::make_shared<SaveBind>());
}

struct SaveBuilder final : tua_ecs_spike::NewSolverMagic, MagicFunctionExpectedArguments, MagicFunctionOrderedArguments
{
    Builder builder;
    std::optional<TypeFun> resultAlias;

    explicit SaveBuilder(Builder builder, std::optional<TypeFun> alias = std::nullopt)
        : builder(builder), resultAlias(std::move(alias)) {}

    OrderedArgumentHints orderedArguments(const FunctionCheckConstraint& call) const override
    {
        OrderedArgumentHints hints;
        if (call.callSite->self)
            return hints;
        if (builder != Builder::Contract)
        {
            // Schema builders derive their result only after the actual
            // descriptor/default arguments solve. Their ordinary expected
            // types do not provide any nested callback context.
            for (auto argument : call.callSite->args)
            {
                hints.independent.push_back(argument->location);
                if (auto type = call.astTypes->find(unwrapGroup(argument)))
                    hints.required.push_back(*type);
            }
            return hints;
        }
        if (call.callSite->args.size != 1)
            return hints;
        auto options = unwrapGroup(call.callSite->args.data[0])->as<AstExprTable>();
        auto migrations = namedField(call.callSite->args.data[0], "migrations");
        if (!options)
            return hints;
        if (!migrations)
        {
            hints.independent.push_back(options->location);
            return hints;
        }
        std::set<const AstExpr*> deferred;
        for (const auto& entry : versions(migrations))
            if (deferLambda(call, entry.value, hints))
                deferred.insert(entry.value);
        // Named/imported migrations require no deferred lambda context,
        // but the schema builder still needs its actual independent facts.
        for (const auto& field : options->items)
        {
            if (field.value != migrations)
                hints.independent.push_back(field.value->location);
            else
                for (const auto& entry : versions(migrations))
                {
                    if (!deferred.count(entry.value))
                        hints.independent.push_back(entry.value->location);
                    if (entry.key)
                        hints.independent.push_back(entry.key->location);
                }
        }
        return hints;
    }

    void expectedArguments(
        NotNull<ConstraintSolver> solver, NotNull<const Constraint> constraint,
        const FunctionCheckConstraint& call, std::vector<TypeId>& expected
    ) const override
    {
        if (builder != Builder::Contract || call.callSite->self || call.callSite->args.size != 1)
            return;
        auto options = call.callSite->args.data[0];
        auto builtins = solver->builtinTypes;
        const auto current = expressionSchema(namedField(options, "schema"), *call.astTypes, builtins);
        if (!current)
            return;
        const auto historical = versions(namedField(options, "migration_schemas"));
        for (const auto& entry : versions(namedField(options, "migrations")))
        {
            // No historical schema: the documented old payload is dynamic.
            auto input = builtins->anyType;
            if (entry.version)
                if (const auto previous = migrationSchema(*entry.version, historical, *call.astTypes, builtins))
                    input = previous->payload;
            contextualLambda(solver, constraint, call, entry.value, input, current->payload);
        }
    }

    void checkContract(const MagicFunctionTypeCheckContext& context, const Schema& current) const
    {
        if (context.callSite->args.size != 1)
            return;
        auto options = context.callSite->args.data[0];
        const auto actual = &context.typechecker->module->astTypes;
        auto builtins = context.builtinTypes;
        auto report = [&](std::string message, Location location) {
            context.typechecker->reportError(tua_domain_diagnostics::error("TL5011", message), location);
        };
        if (const auto slot = namedField(options, "slot"))
            if (const auto value = tua_ecs_spike::literal(unwrapGroup(slot)))
            {
                const auto alphaNumeric = [](unsigned char byte) {
                    return (byte >= 'a' && byte <= 'z') || (byte >= 'A' && byte <= 'Z') ||
                        (byte >= '0' && byte <= '9');
                };
                if (value->empty() || value->size() > 64 || !alphaNumeric(value->front()) ||
                    !std::all_of(value->begin(), value->end(), [&](unsigned char byte) {
                        return alphaNumeric(byte) || byte == '_' || byte == '-';
                    }))
                    report("save slot must be a 1–64 character ASCII identifier without path separators", slot->location);
            }
        auto version = numericLiteral(namedField(options, "version"));
        if (version && !validVersion(*version, 1'000'000))
            report("save version must be a positive integer below 1,000,000", namedField(options, "version")->location);
        if (auto limit = numericLiteral(namedField(options, "max_bytes")); limit &&
            (!std::isfinite(*limit) || *limit < 1024 || *limit > 4194304 || std::floor(*limit) != *limit))
            report("save max_bytes must be an integer from 1 KiB to 4 MiB", namedField(options, "max_bytes")->location);

        auto historicalExpression = namedField(options, "migration_schemas");
        auto migrationsExpression = namedField(options, "migrations");
        const auto historical = versions(historicalExpression);
        const auto migrations = versions(migrationsExpression);
        if (historical.size() > kMaxFields || migrations.size() > kMaxFields)
        {
            report("Save migration map exceeds its static qualification bound", options->location);
            return;
        }
        std::set<double> migrationVersions;
        std::set<double> historicalVersions;
        for (const auto& entry : migrations)
        {
            const auto location = entry.key ? entry.key->location : entry.value->location;
            if (!entry.version)
            {
                if (!entry.key || entry.key->is<AstExprConstantString>())
                    report("migration entries must use numeric old-version keys", location);
            }
            else if (!validVersion(*entry.version, version.value_or(1'000'000)) ||
                !migrationVersions.insert(*entry.version).second)
                report("migration key must be unique and below the current version", location);
            TypeId input = builtins->anyType;
            if (entry.version)
                if (const auto previous = migrationSchema(*entry.version, historical, *actual, builtins))
                    input = previous->payload;
            if (const auto function = actual->find(unwrapGroup(entry.value)))
                checkCallback(context, *function, entry.value, input, current.payload, entry.value->location);
        }
        for (const auto& entry : historical)
        {
            const auto location = entry.key ? entry.key->location : entry.value->location;
            if (!entry.version)
            {
                if (!entry.key || entry.key->is<AstExprConstantString>())
                    report("historical schemas must use numeric old-version keys", location);
            }
            else
            {
                if (!validVersion(*entry.version, version.value_or(1'000'000)) ||
                    !historicalVersions.insert(*entry.version).second)
                    report("historical schema key must be unique and below the current version", location);
                if ((!migrationsExpression || unwrapGroup(migrationsExpression)->is<AstExprTable>()) &&
                    !migrationVersions.count(*entry.version))
                    report("historical schema needs a matching migration", location);
            }
            const auto previous = expressionSchema(entry.value, *actual, builtins);
            if (!previous || (!previous->kind.empty() && previous->kind != "record"))
                report("historical save root schema must use Save.record", entry.value->location);
            else
                for (const auto& path : previous->missing)
                    report("save field '" + path + "' needs a default value", entry.value->location);
        }
        // Computed maps have no source-static per-version association.
        // Their actual numeric indexer and known callable/schema types
        // are still checked; an ordinary non-table is never a dynamic map.
        const auto optionsType = actual->find(unwrapGroup(options));
        for (const auto& [name, expression, isMigration] : {
            std::tuple{"migrations", migrationsExpression, true},
            {"migration_schemas", historicalExpression, false}})
        {
            if (expression && unwrapGroup(expression)->is<AstExprTable>())
                continue; // literal entries checked above
            auto type = expression ? actual->find(unwrapGroup(expression)) : nullptr;
            auto field = type ? std::optional<TypeId>{*type}
                : optionsType ? property(*optionsType, name) : std::nullopt;
            if (!field)
                continue;
            auto value = follow(*field);
            if (isNil(value) || get<AnyType>(value) || get<ErrorType>(value))
                continue;
            const auto location = expression ? expression->location : options->location;
            const auto table = get<TableType>(value);
            if (!table)
            {
                report(std::string("Save.") + name + " must be a numeric-keyed table", location);
                continue;
            }
            if (!table->props.empty())
                report(std::string("Save.") + name + " must use numeric old-version keys", location);
            if (table->indexer)
            {
                context.typechecker->testIsSubtype(table->indexer->indexType, builtins->numberType, location);
                if (isMigration)
                    checkCallback(context, table->indexer->indexResultType, nullptr,
                        builtins->anyType, current.payload, location);
                else if (const auto kind = actualSchema(table->indexer->indexResultType, builtins);
                         !kind || (!kind->kind.empty() && kind->kind != "record"))
                    report("historical save root schema must use Save.record", location);
            }
        }
    }

    bool infer(const MagicFunctionCallContext& context) override
    {
        const auto args = flatten(context.arguments).first;
        auto& arena = *context.solver->arena;
        auto builtins = context.solver->builtinTypes;
        TypeId payload = nullptr;
        std::vector<std::string> missing;
        const auto missingDefault = [&](size_t index) {
            if (args.size() <= index || isNil(args[index]))
                missing.push_back("$");
        };
        switch (builder)
        {
        case Builder::Number: payload = builtins->numberType; missingDefault(0); break;
        case Builder::String: payload = builtins->stringType; missingDefault(0); break;
        case Builder::Boolean: payload = builtins->booleanType; missingDefault(0); break;
        case Builder::Enum:
            payload = enumPayload(arena, builtins, context.callSite->args.size ? context.callSite->args.data[0] : nullptr);
            missingDefault(1);
            break;
        case Builder::Optional:
        case Builder::Array:
        {
            if (args.empty())
                return false;
            const auto child = actualSchema(args.front(), builtins);
            if (!child)
                return false;
            payload = child->payload;
            if (builder == Builder::Array)
            {
                payload = arrayType(arena, builtins, payload);
                missingDefault(1);
            }
            break;
        }
        case Builder::Record:
        {
            if (args.empty())
                return false;
            const auto result = recordPayload(args.front(), arena, builtins);
            if (!result)
                return false;
            payload = result->payload;
            missing = result->missing;
            break;
        }
        case Builder::Shape:
        case Builder::Contract:
        {
            if (args.empty() || !resultAlias)
                return false;
            const auto descriptor = builder == Builder::Shape ? std::optional<TypeId>{args.front()} : property(args.front(), "schema");
            const auto value = descriptor ? actualSchema(*descriptor, builtins) : std::nullopt;
            if (!value)
                return false;
            const auto result = specialize(arena, *resultAlias, value->payload);
            if (!result)
                return false;
            const auto table = getMutable<TableType>(follow(*result));
            if (!table)
                return false;
            table->instantiatedTypeParams = {value->payload};
            attachTag(*result, kSnapshot);
            attachSnapshot(*result, builder == Builder::Contract);
            if (builder == Builder::Contract)
                attachBind(*result);
            tua_ecs_spike::bindResult(context, *result);
            return true;
        }
        }
        tua_ecs_spike::bindResult(context, descriptor(context, builder, payload, missing));
        return true;
    }

    bool typeCheck(const MagicFunctionTypeCheckContext& context) override
    {
        const auto args = flatten(context.arguments).first;
        const auto& actual = context.typechecker->module->astTypes;
        auto argument = [&](size_t index) -> TypeId {
            if (index < context.callSite->args.size)
                if (const auto type = actual.find(unwrapGroup(context.callSite->args.data[index])))
                    return *type;
            return args[index];
        };
        auto& arena = context.typechecker->module->internalTypes;
        auto builtins = context.builtinTypes;
        if (args.empty() || context.callSite->self || context.callSite->args.size == 0)
            return false;
        auto report = [&](std::string message, Location location) {
            context.typechecker->reportError(tua_domain_diagnostics::error("TL5011", message), location);
        };
        if (builder == Builder::Optional || builder == Builder::Array)
        {
            const auto child = actualSchema(argument(0), builtins);
            if (!child)
                report("Save schema descriptor expected", context.callSite->args.data[0]->location);
            else if (builder == Builder::Array)
            {
                if (child->kind == "optional")
                    report("optional array elements would create sparse JSON arrays", context.callSite->args.data[0]->location);
                if (args.size() >= 2 && !isNil(argument(1)))
                {
                    const auto expression = context.callSite->args.size >= 2 ? context.callSite->args.data[1] : nullptr;
                    const auto location = expression ? expression->location : context.callSite->args.data[0]->location;
                    ValueValidation validator{context};
                    validator.value(argument(1), arrayType(arena, builtins, child->payload), expression, location);
                }
            }
        }
        if (builder == Builder::Record)
        {
            if (auto table = unwrapGroup(context.callSite->args.data[0])->as<AstExprTable>())
            {
                std::set<std::string> names;
                for (const auto& item : table->items)
                {
                    auto name = item.key ? tua_ecs_spike::literal(item.key) : std::nullopt;
                    if (item.kind != AstExprTable::Item::Record || !name)
                        report("Save.record fields must use named keys", item.value->location);
                    else if (!names.insert(*name).second)
                        report("duplicate save field '" + *name + "'", item.value->location);
                    if (auto type = context.typechecker->module->astTypes.find(item.value); type && !actualSchema(*type, builtins))
                        report("Save.record field needs a schema descriptor", item.value->location);
                }
            }
            else if (const auto fields = get<TableType>(follow(argument(0))))
                for (const auto& [name, property] : fields->props)
                    if (property.readTy && !actualSchema(*property.readTy, builtins))
                        report("Save.record field '" + name + "' needs a schema descriptor", context.callSite->args.data[0]->location);
        }
        if (builder == Builder::Enum)
        {
            if (auto values = literalEnum(context.callSite->args.data[0]))
            {
                std::set<std::string> unique(values->begin(), values->end());
                if (values->empty() || unique.size() != values->size())
                    report("Save.enum needs nonempty unique string choices", context.callSite->args.data[0]->location);
                if (context.callSite->args.size >= 2)
                    if (auto value = tua_ecs_spike::literal(context.callSite->args.data[1]); value && !unique.count(*value))
                        report("Save.enum default must be one of its declared values", context.callSite->args.data[1]->location);
            }
        }
        if (builder == Builder::Shape || builder == Builder::Contract)
        {
            auto source = builder == Builder::Shape ? context.callSite->args.data[0] : namedField(context.callSite->args.data[0], "schema");
            std::optional<TypeId> type;
            if (source)
                if (const auto resolved = actual.find(unwrapGroup(source)))
                    type = *resolved;
            if (!type)
                type = builder == Builder::Shape ? std::optional<TypeId>{argument(0)} : property(argument(0), "schema");
            const auto value = type ? actualSchema(*type, builtins) : std::nullopt;
            const auto loc = source ? source->location : context.callSite->location;
            if (!value)
                report("Save root schema needs a Save.record descriptor", loc);
            else
            {
                if (!value->kind.empty() && value->kind != "record")
                    report("Save root schema must use Save.record", loc);
                for (const auto& path : value->missing)
                    report("save field '" + path + "' needs a default value", loc);
                if (builder == Builder::Contract)
                    checkContract(context, *value);
            }
        }
        return false;
    }
};

inline bool isContractBuilder(TypeId type)
{
    const auto function = get<FunctionType>(follow(type));
    const auto hook = function && function->magic ? dynamic_cast<const SaveBuilder*>(function->magic.get()) : nullptr;
    return hook && hook->builder == Builder::Contract;
}

inline const char* editorDocumentation(TypeId type)
{
    const auto function = get<FunctionType>(follow(type));
    if (!function)
        return nullptr;
    if (hasTag(type, kDefaultsDocumentation))
        return "save-defaults";
    return isContractBuilder(type) ? "save-contract" : nullptr;
}

inline void registerHooks(GlobalTypes& globals)
{
    const auto module = tua_ecs_spike::lookupHostBinding(globals, "Save");
    if (!module)
        return;
    auto shape = globals.globalScope->lookupType("SaveShape");
    auto contract = globals.globalScope->lookupType("SaveContract");
    if (!shape || !contract)
        throw std::runtime_error("Missing trusted Save type aliases");
    for (const auto& [name, builder] : {
        std::pair{"number", Builder::Number}, {"string", Builder::String}, {"boolean", Builder::Boolean},
        {"optional", Builder::Optional}, {"array", Builder::Array}, {"record", Builder::Record},
        {"enum", Builder::Enum}, {"shape", Builder::Shape}, {"contract", Builder::Contract}})
    {
        auto type = tua_ecs_spike::requiredMember(*module, name);
        const auto alias = builder == Builder::Shape ? std::optional<TypeFun>{*shape}
            : builder == Builder::Contract ? std::optional<TypeFun>{*contract} : std::nullopt;
        attachMagicFunction(type, std::make_shared<SaveBuilder>(builder, alias));
    }
    attachSnapshot(shape->type, false);
    attachSnapshot(contract->type, true);
    attachBind(contract->type);
    // A genuine explicitly annotated SaveSchema<T> has known payload but
    // may be a computed kind/default. Native concrete builder results
    // carry stronger kind/default facts. No authored coincidental record
    // layout is treated as a schema.
    if (auto descriptor = globals.globalScope->lookupType("SaveSchema"))
    {
        auto table = getMutable<TableType>(follow(descriptor->type));
        if (!table || descriptor->typeParams.size() != 1)
            throw std::runtime_error("Invalid trusted SaveSchema type alias");
        table->instantiatedTypeParams = {descriptor->typeParams.front().ty};
        attachTag(descriptor->type, kSchema);
    }
}
} // namespace tua_save
