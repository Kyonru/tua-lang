#pragma once

// Trusted game-library refinements, attached to actual generated TypeIds.
// No second checker or inference from arbitrary source expressions.
#include <Luau/GlobalTypes.h>
#include <Luau/MagicFunctionContextualAssignment.h>
#include "authored_expression.hpp"
#include "ecs_magic.hpp"

#include <Luau/Normalize.h>
#include <Luau/ToString.h>
#include <Luau/UnifierSharedState.h>

namespace tua_game
{
using namespace Luau;

// A pinned Luau structural table indexer accepts some named properties
// whose actual typed values do not match the indexer's result type. Flux's
// numeric-value record contract must not silently accept those fields.
struct TweenValues final : tua_ecs_spike::NewSolverMagic
{
    bool infer(const MagicFunctionCallContext&) override
    {
        return false;
    }
};

// Both world constructors infer World<Layer, Owner>. Check Layer after
// inference so a mutable array of string literals keeps its exact element
// type. Requiring {Layer & string} would reject such arrays by invariance.
struct WorldLayers final : tua_ecs_spike::NewSolverMagic
{
    bool infer(const MagicFunctionCallContext&) override
    {
        return false;
    }

    bool typeCheck(const MagicFunctionTypeCheckContext& context) override
    {
        const auto call = context.callSite;
        const auto pack = context.typechecker->module->astTypePacks.find(call);
        if (!pack || call->self || call->args.size != 1)
            return false;
        const auto result = first(*pack);
        const auto world = result ? get<TableType>(follow(*result)) : nullptr;
        if (world && world->instantiatedTypeParams.size() == 2)
            context.typechecker->testIsSubtype(world->instantiatedTypeParams.front(), context.builtinTypes->stringType, call->args.data[0]->location);
        return false;
    }
};

// Luau accepts record-only tables as structurally compatible with arrays.
// Rot consumes the sequence part of its operand and requires array input.
struct RotArray final : tua_ecs_spike::NewSolverMagic
{
    bool infer(const MagicFunctionCallContext& context) override
    {
        const size_t index = context.callSite->self ? 0 : 1;
        if (context.callSite->args.size != index + 1)
            return false;
        const auto [args, tail] = flatten(context.arguments);
        if (tail || args.size() != 2)
            return false;
        const auto operand = context.callSite->args.data[index];
        size_t budget = 4096;
        if (recordLiteral(operand) || hasRecordOnlyAlternative(args[1], budget))
            context.solver->reportError(GenericError{"Rot RNG expects an array of values"}, operand->location);
        return false;
    }

    static bool recordLiteral(const AstExpr* operand)
    {
        const auto literal = tua_source::ungroup(operand)->as<AstExprTable>();
        if (!literal || literal->items.size == 0 || literal->items.size > 4096)
            return false;
        return std::all_of(literal->items.begin(), literal->items.end(), [](const AstExprTable::Item& item) {
            return item.kind == AstExprTable::Item::Record ||
                (item.kind == AstExprTable::Item::General && item.key && tua_source::ungroup(item.key)->is<AstExprConstantString>());
        });
    }

    static bool hasRecordOnlyAlternative(TypeId type, size_t& budget, size_t depth = 0)
    {
        if (!budget || depth >= 32)
            return false;
        --budget;
        type = follow(type);
        if (const auto table = get<TableType>(type))
            return !table->indexer && !table->props.empty();
        if (const auto metatable = get<MetatableType>(type))
            return hasRecordOnlyAlternative(metatable->table, budget, depth + 1);
        if (const auto alternatives = get<UnionType>(type))
            for (auto alternative : alternatives->options)
            {
                if (!budget)
                    break;
                if (hasRecordOnlyAlternative(alternative, budget, depth + 1))
                    return true;
            }
        return false;
    }
};

// The runtime callback is an optional property rather than a call slot.
// Its actual resolved property write FunctionType supplies the context to
// the assignment gate; unrelated properties with the same name do not.
struct ShaderCompiled final : tua_ecs_spike::NewSolverMagic, MagicFunctionContextualAssignment
{
    bool infer(const MagicFunctionCallContext&) override
    {
        return false;
    }
};

// The stock preload declaration has two optional callbacks. The pinned
// solver loses contextual lambda argument information in a function|nil
// expected type. Only inline lambdas at these trusted API slots receive
// the exact declared callback TypeId; all other checking stays upstream.
struct ShaderPreload final : tua_ecs_spike::NewSolverMagic, MagicFunctionExpectedArguments
{
    TypeId callback;

    explicit ShaderPreload(TypeId callback): callback(callback) {}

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
        const size_t receiver = call.callSite->self ? 1 : 0;
        for (size_t index = 0; index < call.callSite->args.size && index + receiver < expected.size(); ++index)
            if ((index + receiver == 2 || index + receiver == 3) && call.callSite->args.data[index]->is<AstExprFunction>())
                expected[index + receiver] = callback;
    }
};

inline bool tweenHook(TypeId type)
{
    type = follow(type);
    if (const auto fn = get<FunctionType>(type))
        return fn->magic && dynamic_cast<const TweenValues*>(fn->magic.get());
    if (const auto overloads = get<IntersectionType>(type))
        for (auto overload : overloads->parts)
            if (tweenHook(overload))
                return true;
    return false;
}

inline void attachTween(TypeId type)
{
    type = follow(type);
    if (const auto overloads = get<IntersectionType>(type))
    {
        for (auto overload : overloads->parts)
            attachTween(overload);
        return;
    }
    const auto fn = get<FunctionType>(type);
    if (!fn)
        throw std::runtime_error("Missing trusted Tween function");
    if (tweenHook(type))
        return;
    if (fn->magic)
        throw std::runtime_error("Conflicting Tween numeric-values hook");
    attachMagicFunction(type, std::make_shared<TweenValues>());
}

inline TypeId requiredCallableMember(TypeId type, const char* name)
{
    const auto table = get<TableType>(follow(type));
    if (!table)
        throw std::runtime_error("Expected trusted game-library record");
    const auto property = table->props.find(name);
    if (property == table->props.end() || !property->second.readTy)
        throw std::runtime_error(std::string("Missing trusted game-library method ") + name);
    const auto member = follow(*property->second.readTy);
    if (!get<FunctionType>(member) && !get<IntersectionType>(member))
        throw std::runtime_error(std::string("Expected trusted game-library callable ") + name);
    return member;
}

inline const std::string sceneModuleDocumentation = "tua/scene3d-module";
inline const std::string sceneWorldDocumentation = "tua/scene3d-world";
inline const std::string sceneAddBoxDocumentation = "tua/scene3d-add-box";
inline const std::string sceneRaycastDocumentation = "tua/scene3d-raycast";

inline void attachSceneDocumentation(TypeId type, const std::string& tag)
{
    type = follow(type);
    if (const auto overloads = get<IntersectionType>(type))
        for (auto part : overloads->parts)
            attachSceneDocumentation(part, tag);
    else if (get<FunctionType>(type))
        attachTag(type, tag);
}

inline const char* sceneFunctionDocumentation(TypeId type)
{
    type = follow(type);
    const auto function = get<FunctionType>(type);
    if (!function || function->tags.empty())
        return nullptr;
    if (hasTag(type, sceneWorldDocumentation))
        return "scene3d-world";
    if (hasTag(type, sceneAddBoxDocumentation))
        return "scene3d-add-box";
    return hasTag(type, sceneRaycastDocumentation) ? "scene3d-raycast" : nullptr;
}

inline const char* editorDocumentation(TypeId type)
{
    type = follow(type);
    if (get<TableType>(type) && hasTag(type, sceneModuleDocumentation))
        return "scene3d-module";
    const auto overloads = get<IntersectionType>(type);
    if (!overloads)
        return sceneFunctionDocumentation(type);
    const char* result = nullptr;
    for (auto part : overloads->parts)
    {
        const auto candidate = sceneFunctionDocumentation(part);
        if (!candidate || (result && std::string_view(result) != candidate))
            return nullptr;
        result = candidate;
    }
    return result;
}

inline void registerHooks(GlobalTypes& globals)
{
    using tua_ecs_spike::lookupHostBinding;
    for (const auto name : {"Collision", "Physics"})
        if (const auto world = lookupHostBinding(globals, name))
            attachMagicFunction(requiredCallableMember(*world, "new"), std::make_shared<WorldLayers>());
    if (const auto scene = lookupHostBinding(globals, "Scene3D"))
    {
        const auto world = globals.globalScope->lookupType("SceneWorld");
        if (!world)
            throw std::runtime_error("Missing trusted Scene3D world contract");
        const auto factory = requiredCallableMember(*scene, "world");
        attachTag(follow(*scene), sceneModuleDocumentation);
        attachSceneDocumentation(factory, sceneWorldDocumentation);
        attachSceneDocumentation(requiredCallableMember(world->type, "addBox"), sceneAddBoxDocumentation);
        attachSceneDocumentation(requiredCallableMember(world->type, "raycast"), sceneRaycastDocumentation);
    }
    if (const auto tween = lookupHostBinding(globals, "Tween"))
    {
        attachTween(requiredCallableMember(*tween, "to"));
        if (const auto alias = lookupHostBinding(globals, "tween"))
            attachTween(requiredCallableMember(*alias, "to"));
        const auto item = globals.globalScope->lookupType("Tween");
        const auto group = globals.globalScope->lookupType("TweenGroup");
        if (!item || !group)
            throw std::runtime_error("Missing trusted Tween instance/group contracts");
        attachTween(requiredCallableMember(item->type, "after"));
        attachTween(requiredCallableMember(group->type, "to"));
    }
    if (lookupHostBinding(globals, "Rot"))
    {
        const auto rng = globals.globalScope->lookupType("RotRng");
        if (!rng)
            throw std::runtime_error("Missing trusted Rot RNG contract");
        for (const auto method : {"choice", "shuffle"})
            attachMagicFunction(requiredCallableMember(rng->type, method), std::make_shared<RotArray>());
    }
    if (const auto shader = lookupHostBinding(globals, "ShaderScan"))
    {
        const auto scanner = globals.globalScope->lookupType("ShaderScanInstance");
        const auto job = globals.globalScope->lookupType("ShaderScanPreloadJob");
        if (!scanner || !job)
            throw std::runtime_error("Missing trusted ShaderScan preload contracts");
        const auto table = get<TableType>(follow(scanner->type));
        if (!table)
            throw std::runtime_error("Missing trusted ShaderScan instance record");
        const auto compiled = table->props.find("on_compiled");
        if (compiled == table->props.end() || !compiled->second.writeTy)
            throw std::runtime_error("Missing trusted ShaderScan compile callback");
        const auto optionalCompiled = get<UnionType>(follow(*compiled->second.writeTy));
        if (!optionalCompiled || optionalCompiled->options.size() != 2)
            throw std::runtime_error("Invalid trusted ShaderScan optional compile callback");
        size_t markers = 0;
        for (auto part : optionalCompiled->options)
            if (const auto callback = get<FunctionType>(follow(part)))
            {
                if (callback->magic || flatten(callback->argTypes).first.size() != 4)
                    throw std::runtime_error("Invalid trusted ShaderScan compile callback signature");
                attachMagicFunction(follow(part), std::make_shared<ShaderCompiled>());
                ++markers;
            }
            else if (!isNil(follow(part)))
                throw std::runtime_error("Invalid trusted ShaderScan compile callback alternative");
        if (markers != 1)
            throw std::runtime_error("Missing trusted ShaderScan compile callback signature");

        const auto method = requiredCallableMember(scanner->type, "preload");
        const auto fn = get<FunctionType>(follow(method));
        if (!fn || fn->magic)
            throw std::runtime_error("Invalid trusted ShaderScan preload function");
        const auto args = flatten(fn->argTypes).first;
        if (args.size() != 4)
            throw std::runtime_error("Unexpected trusted ShaderScan preload parameters");
        const auto optional = get<UnionType>(follow(args[2]));
        if (!optional)
            throw std::runtime_error("Missing trusted optional ShaderScan progress callback");
        std::optional<TypeId> callback;
        for (auto part : optional->options)
            if (get<FunctionType>(follow(part)))
                callback = follow(part);
        if (!callback)
            throw std::runtime_error("Missing trusted ShaderScan progress callback");
        attachMagicFunction(follow(method), std::make_shared<ShaderPreload>(*callback));
    }
}

enum class ScalarResult
{
    Match,
    Mismatch,
    TooComplex
};

// Use upstream's normalized, resolved type facts. No syntax-derived
// approximate ordinary type inference, including unions/intersections.
inline ScalarResult scalar(const NormalizedType& type, bool number, size_t depth = 0)
{
    if (depth >= 32)
        return ScalarResult::TooComplex;
    if (type.hasTops())
        return get<AnyType>(follow(type.tops)) ? ScalarResult::Match : ScalarResult::Mismatch;
    if (type.hasBooleans() || type.hasNils() || type.hasTables() || type.hasExternTypes()
        || type.hasThreads() || type.hasBuffers() || type.hasFunctions()
        || (number ? type.hasStrings() : type.hasNumbers()))
        return ScalarResult::Mismatch;
    for (const auto& [_, bound] : type.tyvars)
    {
        const auto match = scalar(*bound, number, depth + 1);
        if (match != ScalarResult::Match)
            return match;
    }
    // Empty/unreachable or already-error-suppressed facts do not invent a
    // new error. All inhabited normalized components here are the scalar.
    return ScalarResult::Match;
}

inline ScalarResult scalar(TypeId type, bool number, Normalizer& normalizer)
{
    type = follow(type);
    if (get<AnyType>(type) || get<ErrorType>(type) || get<NeverType>(type))
        return ScalarResult::Match;
    if (const auto primitive = get<PrimitiveType>(type))
        return primitive->type == (number ? PrimitiveType::Number : PrimitiveType::String)
            ? ScalarResult::Match : ScalarResult::Mismatch;
    if (const auto normalized = normalizer.normalize(type))
        return scalar(*normalized, number);
    return ScalarResult::TooComplex;
}

struct TweenIssue
{
    Location location;
    std::string message;
};

inline std::optional<TweenIssue> checkScalar(
    TypeId type, bool number, Location location, const std::string& name, Normalizer& normalizer
)
{
    const auto result = scalar(type, number, normalizer);
    if (result == ScalarResult::Match)
        return std::nullopt;
    if (result == ScalarResult::TooComplex)
        return TweenIssue{location, "Tween values: static field type exceeds the qualification bound"};
    return TweenIssue{location,
        "Tween values: " + name + " must be " + (number ? "number" : "string") + "; got " + toString(type)};
}

inline std::optional<TweenIssue> checkTable(
    TypeId type, Location location, Normalizer& normalizer, size_t& budget, size_t depth = 0
)
{
    if (depth >= 32 || budget == 0)
        return TweenIssue{location, "Tween values: static record exceeds the qualification bound"};
    --budget;
    type = follow(type);
    if (get<AnyType>(type) || get<ErrorType>(type) || get<NeverType>(type))
        return std::nullopt;
    if (const auto alternatives = get<UnionType>(type))
    {
        for (auto alternative : alternatives->options)
            if (auto error = checkTable(alternative, location, normalizer, budget, depth + 1))
                return error;
        return std::nullopt;
    }
    if (const auto metatable = get<MetatableType>(type))
        return checkTable(metatable->table, location, normalizer, budget, depth + 1);
    if (const auto table = get<TableType>(type))
    {
        if (table->props.size() > budget)
            return TweenIssue{location, "Tween values: static record exceeds the qualification bound"};
        budget -= table->props.size();
        for (const auto& [name, prop] : table->props)
            if (prop.readTy)
                if (auto error = checkScalar(*prop.readTy, true, location, "field '" + name + "'", normalizer))
                    return error;
        if (table->indexer)
        {
            if (auto error = checkScalar(table->indexer->indexType, false, location, "key", normalizer))
                return error;
            return checkScalar(table->indexer->indexResultType, true, location, "indexed value", normalizer);
        }
    }
    // Other non-record operands are handled by the ordinary declaration;
    // do not manufacture record fields or duplicate general type errors.
    return std::nullopt;
}

inline std::optional<TweenIssue> validateTween(
    const AstExprCall& call, TypeId resolved, const Module& module, Normalizer& normalizer
)
{
    const auto function = get<FunctionType>(follow(resolved));
    // The original resolved call type already proved the trusted hook. A
    // selected overload instance may have a copied FunctionType without its
    // magic pointer; it still supplies the actual checked arity.
    if (!function)
        return std::nullopt;
    const auto expected = flatten(function->argTypes).first;
    if (expected.empty())
        return std::nullopt;
    size_t valuesIndex = expected.size() - 1;
    struct Operand
    {
        TypeId type;
        const AstExpr* expression;
    };
    std::vector<Operand> actual;
    if (call.self)
    {
        const auto index = call.func->as<AstExprIndexName>();
        if (!index)
            return std::nullopt;
        if (const auto type = module.astTypes.find(index->expr))
            actual.push_back({*type, index->expr});
        else
            return std::nullopt;
    }
    for (size_t i = 0; i < call.args.size; ++i)
    {
        const auto expr = call.args.data[i];
        if (i + 1 == call.args.size)
            if (const auto pack = module.astTypePacks.find(expr))
            {
                const auto [head, tail] = flatten(*pack);
                for (auto type : head)
                    actual.push_back({type, expr});
                // A genuinely dynamic remaining pack does not define a
                // particular record. The declared argument checker owns it.
                if (valuesIndex >= actual.size() && tail)
                    return std::nullopt;
                continue;
            }
        if (const auto type = module.astTypes.find(expr))
            actual.push_back({*type, expr});
        else
            return std::nullopt;
    }
    if (valuesIndex >= actual.size())
        return std::nullopt;
    const auto& value = actual[valuesIndex];
    // For an authored literal, the checked field operand gives the exact
    // diagnostic span. No body inference or key/value expression parsing.
    if (const auto literal = value.expression->as<AstExprTable>())
    {
        if (literal->items.size > 4096)
            return TweenIssue{literal->location, "Tween values: static record exceeds the qualification bound"};
        for (const auto& item : literal->items)
        {
            if (item.kind == AstExprTable::Item::List)
                return TweenIssue{item.value->location, "Tween values: numeric list keys are not field names"};
            if (item.kind == AstExprTable::Item::General)
                if (item.key)
                    if (const auto key = module.astTypes.find(item.key))
                        if (auto error = checkScalar(*key, false, item.key->location, "key", normalizer))
                            return error;
            if (const auto type = module.astTypes.find(item.value))
                if (auto error = checkScalar(*type, true, item.value->location, "field value", normalizer))
                    return error;
        }
    }
    size_t budget = 4096;
    return checkTable(value.type, value.expression->location, normalizer, budget);
}

// The pinned TypeChecker2 does not invoke MagicFunction::typeCheck on
// intersections. For both direct and overloaded Tween operations, use
// resolved call/operand facts from newly checked upstream modules. Unrelated
// modules pay only the existing call-map marker test, not another AST pass.
inline size_t checkNativeCalls(const SourceModule& source, Module& module, NotNull<BuiltinTypes> builtins)
{
    bool hasTween = false;
    for (const auto& [_, type] : module.astOriginalCallTypes)
        if (tweenHook(type))
        {
            hasTween = true;
            break;
        }
    if (!hasTween)
        return 0;
    TypeArena scratch;
    InternalErrorReporter ice;
    UnifierSharedState state{&ice};
    state.counters.recursionLimit = 128;
    state.counters.iterationLimit = 10000;
    Normalizer normalizer{&scratch, builtins, NotNull{&state}, SolverMode::New};
    struct Visitor final : AstVisitor
    {
        Module& module;
        Normalizer& normalizer;
        size_t calls = 0;
        Visitor(Module& module, Normalizer& normalizer): module(module), normalizer(normalizer) {}

        bool visit(AstType*) override { return true; }
        bool visit(AstExprCall* call) override
        {
            const auto original = module.astOriginalCallTypes.find(call->func);
            if (!original || !tweenHook(*original))
                return true;
            auto selected = *original;
            if (get<IntersectionType>(follow(selected)))
            {
                const auto overload = module.astOverloadResolvedTypes.find(call);
                if (!overload)
                    return true; // ordinary overload checker owns this failure
                selected = *overload;
            }
            ++calls;
            if (auto issue = validateTween(*call, selected, module, normalizer))
            {
                const bool already = std::any_of(module.errors.begin(), module.errors.end(),
                    [&](const TypeError& error) { return error.location.encloses(issue->location); });
                if (!already)
                    module.errors.emplace_back(issue->location, module.name, GenericError{issue->message});
            }
            return true;
        }
    };
    Visitor visitor{module, normalizer};
    source.root->visit(&visitor);
    return visitor.calls;
}
} // namespace tua_game
