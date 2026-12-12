#pragma once
// Actual upstream actor context is carried through trusted runtime node
// types, not a separate ordinary expression or project inference engine.
#include <Luau/GlobalTypes.h>
#include <Luau/Instantiation2.h>
#include <Luau/MagicFunctionOrderedArguments.h>
#include <Luau/TableLiteralInference.h>
#include <Luau/Subtyping.h>
#include <Luau/TypeUtils.h>

#include "pool_magic.hpp"

#include <functional>
#include <cmath>
#include <set>

namespace tua_behavior
{
using namespace Luau;
inline constexpr const char* kNode = "tua/behavior-node";
inline constexpr const char* kDefinition = "tua/behavior-definition";
inline constexpr size_t kMaxNodes = 1000;

enum class Kind { Action, Condition, Wait, Sequence, Selector, ReactiveSequence, ReactiveSelector,
    ParallelAll, ParallelAny, Invert, Repeat, Definition };

inline const char* kindName(Kind kind)
{
    switch (kind)
    {
    case Kind::Action: return "action";
    case Kind::Condition: return "condition";
    case Kind::Wait: return "wait";
    case Kind::Sequence: return "sequence";
    case Kind::Selector: return "selector";
    case Kind::ReactiveSequence: return "reactiveSequence";
    case Kind::ReactiveSelector: return "reactiveSelector";
    case Kind::ParallelAll: return "parallelAll";
    case Kind::ParallelAny: return "parallelAny";
    case Kind::Invert: return "invert";
    case Kind::Repeat: return "repeat";
    case Kind::Definition: return "definition";
    }
    return "unknown";
}

inline bool composite(Kind kind)
{
    return kind >= Kind::Sequence && kind <= Kind::ParallelAny;
}

inline std::optional<double> numericLiteral(AstExpr* expression)
{
    if (!expression)
        return std::nullopt;
    expression = unwrapGroup(expression);
    if (auto number = expression->as<AstExprConstantNumber>())
        return number->value;
    if (auto unary = expression->as<AstExprUnary>(); unary && unary->op == AstExprUnary::Minus)
        if (auto number = unwrapGroup(unary->expr)->as<AstExprConstantNumber>())
            return -number->value;
    return std::nullopt;
}

inline bool dynamicContext(TypeId type)
{
    type = follow(type);
    return get<AnyType>(type) || get<ErrorType>(type) || get<UnknownType>(type) ||
        get<GenericType>(type) || get<FreeType>(type);
}

inline const FunctionType* rawFunction(TypeId type)
{
    type = follow(type);
    if (const auto raw = tua_pool::rawLambda(type))
        type = follow(raw->sourceType);
    return get<FunctionType>(type);
}

inline std::optional<TypeId> actorParameter(TypeId function)
{
    if (const auto cb = rawFunction(function))
    {
        const auto params = flatten(cb->argTypes).first;
        if (!params.empty() && !dynamicContext(params.front()) && !isBlocked(follow(params.front())))
            return follow(params.front());
    }
    return std::nullopt;
}

inline std::optional<TypeId> taggedContext(TypeId type, const char* tag)
{
    type = follow(type);
    if (const auto node = get<TableType>(type); node && hasTag(type, tag) && !node->instantiatedTypeParams.empty())
        return follow(node->instantiatedTypeParams.front());
    return std::nullopt;
}

inline std::optional<TypeId> specialize(TypeArena& arena, const TypeFun& alias, TypeId actor)
{
    if (alias.typeParams.size() != 1 || !alias.typePackParams.empty())
        return std::nullopt;
    DenseHashMap<TypeId, TypeId> replacements{nullptr};
    replacements[alias.typeParams.front().ty] = actor;
    Replacer replacer{NotNull{&arena}, std::move(replacements), DenseHashMap<TypePackId, TypePackId>{nullptr}};
    return replacer.substitute(alias.type);
}

inline void collectContexts(TypeId type, std::vector<TypeId>& contexts, size_t& budget)
{
    if (!budget)
        return;
    --budget;
    type = follow(type);
    if (auto actor = taggedContext(type, kNode))
    {
        if (!dynamicContext(*actor))
            contexts.push_back(*actor);
        return;
    }
    if (const auto alternatives = get<UnionType>(type))
        for (auto option : alternatives->options)
            collectContexts(option, contexts, budget);
}

inline TypeId nodeType(TypeArena& arena, Kind kind, TypeId actor, TypePack args, Location location, ModuleName module)
{
    TableType::Props properties{{"kind", Property::readonly(arena.addType(SingletonType{StringSingleton{kindName(kind)}}))}};
    // These are real immutable runtime node fields, not fake witnesses.
    // Carry actual callback/child types so ordinary collection inference
    // keeps heterogeneous nodes distinct even when only one has an actor.
    auto add = [&](const char* name, size_t index) {
        if (index < args.head.size() && !isNil(args.head[index]))
            properties.emplace(name, Property::readonly(args.head[index]));
    };
    if (kind == Kind::Action)
    {
        add("tick", 0);
        add("enter", 1);
        add("exit", 2);
    }
    else if (kind == Kind::Condition)
        add("test", 0);
    else if (kind == Kind::Wait)
        add("seconds", 0);
    else if (composite(kind))
        add("children", 0);
    else if (kind == Kind::Invert)
        add("child", 0);
    else if (kind == Kind::Repeat)
    {
        add("count", 0);
        add("child", 1);
    }
    auto node = arena.addType(TableType{std::move(properties), std::nullopt, TypeLevel{}, TableState::Sealed});
    auto record = getMutable<TableType>(node);
    record->instantiatedTypeParams = {actor};
    record->definitionLocation = location;
    record->definitionModuleName = std::move(module);
    attachTag(node, kNode);
    return node;
}

inline TypeId firstOrDynamic(std::vector<TypeId> known, NotNull<BuiltinTypes> builtins)
{
    for (auto type : known)
        if (!dynamicContext(type))
            return follow(type);
    return builtins->anyType; // documented context-free/dynamic tree
}

template<typename Types>
inline std::vector<TypeId> childContexts(Kind kind, const AstExprCall& call, const Types& types, const std::vector<TypeId>& args)
{
    std::vector<TypeId> contexts;
    size_t budget = kMaxNodes;
    if (composite(kind) && !args.empty() && call.args.size)
    {
        if (auto literal = unwrapGroup(call.args.data[0])->as<AstExprTable>())
        {
            for (const auto& child : literal->items)
                if (auto type = types.find(unwrapGroup(child.value)))
                    collectContexts(*type, contexts, budget);
        }
        else if (const auto table = get<TableType>(follow(args.front())); table && table->indexer)
            collectContexts(table->indexer->indexResultType, contexts, budget);
    }
    else if (kind != Kind::Wait && !args.empty())
    {
        const size_t index = kind == Kind::Repeat ? 1 : 0;
        if (index < args.size())
            collectContexts(args[index], contexts, budget);
    }
    return contexts;
}

struct RootMethod final : tua_ecs_spike::NewSolverMagic
{
    bool infer(const MagicFunctionCallContext&) override { return false; }
    bool typeCheck(const MagicFunctionTypeCheckContext& context) override
    {
        const auto [args, tail] = flatten(context.arguments);
        if (tail || args.size() != 2)
            return false;
        const auto actor = taggedContext(args[0], kDefinition);
        const auto& types = context.typechecker->module->astTypes;
        const size_t sourceIndex = context.callSite->self ? 0 : 1;
        if (sourceIndex >= context.callSite->args.size)
            return false;
        const auto source = context.callSite->args.data[sourceIndex];
        const auto actual = types.find(unwrapGroup(source));
        const auto node = taggedContext(actual ? *actual : args[1], kNode);
        if (actor && node && !dynamicContext(*actor) && !dynamicContext(*node))
        {
            context.typechecker->testIsSubtype(*actor, *node, source->location);
            context.typechecker->testIsSubtype(*node, *actor, source->location);
        }
        return false;
    }
};

struct InstanceMethod final : tua_ecs_spike::NewSolverMagic
{
    TypeFun runner;
    explicit InstanceMethod(TypeFun runner): runner(std::move(runner)) {}
    bool infer(const MagicFunctionCallContext& context) override
    {
        const auto args = flatten(context.arguments).first;
        if (args.size() != 2)
            return false;
        const auto actor = taggedContext(args[0], kDefinition);
        if (!actor || !dynamicContext(*actor))
            return false; // ordinary exact actor/runner signature
        const auto result = specialize(*context.solver->arena, runner, args[1]);
        if (!result)
            return false;
        tua_ecs_spike::bindResult(context, *result);
        return true;
    }
};

struct Builder final : tua_ecs_spike::NewSolverMagic, MagicFunctionExpectedArguments, MagicFunctionOrderedArguments
{
    Kind kind;
    TypeFun definition;
    TypeId status;
    Builder(Kind kind, TypeFun definition, TypeId status): kind(kind), definition(std::move(definition)), status(status) {}

    bool leaf() const { return kind == Kind::Action || kind == Kind::Condition; }

    OrderedArgumentHints orderedArguments(const FunctionCheckConstraint& call) const override
    {
        OrderedArgumentHints hints;
        if (call.callSite->self)
            return hints;
        for (auto argument : call.callSite->args)
        {
            auto expression = unwrapGroup(argument);
            const auto actual = call.astTypes->find(expression);
            if (leaf() && expression->is<AstExprFunction>())
            {
                auto lambda = expression->as<AstExprFunction>();
                if (actual && tua_pool::rawLambda(*actual))
                {
                    hints.contextual.push_back(follow(*actual));
                    const auto raw = rawFunction(*actual);
                    const auto params = flatten(raw->argTypes).first;
                    if (!params.empty() && lambda->args.size && lambda->args.data[0]->annotation)
                    {
                        hints.required.push_back(params.front());
                        hints.independent.push_back(lambda->args.data[0]->annotation->location);
                    }
                }
            }
            else
            {
                hints.independent.push_back(argument->location);
                if (actual)
                    hints.required.push_back(*actual);
            }
        }
        return hints;
    }

    TypeId callback(TypeArena& arena, NotNull<BuiltinTypes> builtins, TypeId actor, size_t index) const
    {
        if (kind == Kind::Condition)
            return makeFunction(arena, std::nullopt, {actor, builtins->numberType}, {"context", "dt"}, {builtins->booleanType});
        if (index == 0)
            return makeFunction(arena, std::nullopt, {actor, builtins->numberType}, {"context", "dt"}, {status});
        if (index == 1)
            return makeFunction(arena, std::nullopt, {actor}, {"context"}, {});
        return makeFunction(arena, std::nullopt, {actor, builtins->stringType}, {"context", "reason"}, {});
    }

    void expectedArguments(NotNull<ConstraintSolver> solver, NotNull<const Constraint> constraint,
                           const FunctionCheckConstraint& call, std::vector<TypeId>& expected) const override
    {
        if (!leaf() || call.callSite->self)
            return;
        std::vector<TypeId> actors;
        for (auto argument : call.callSite->args)
            if (const auto actual = call.astTypes->find(unwrapGroup(argument)))
                if (auto actor = actorParameter(*actual))
                    actors.push_back(*actor);
        auto& arena = *solver->arena;
        auto builtins = solver->builtinTypes;
        auto actor = firstOrDynamic(std::move(actors), builtins);
        for (size_t i = 0; i < call.callSite->args.size && i < expected.size(); ++i)
        {
            auto expression = unwrapGroup(call.callSite->args.data[i]);
            auto lambda = expression->as<AstExprFunction>();
            const auto actual = call.astTypes->find(expression);
            if (!lambda || !actual)
                continue;
            const auto type = callback(arena, builtins, actor, i);
            expected[i] = type;
            (*call.astExpectedTypes)[expression] = type;
            const auto function = rawFunction(*actual);
            if (!function)
                continue;
            const auto params = flatten(function->argTypes).first;
            const auto expectedFn = get<FunctionType>(type);
            const auto parameters = flatten(expectedFn->argTypes).first;
            for (size_t p = 0; p < params.size() && p < parameters.size() && p < lambda->args.size; ++p)
            {
                auto target = follow(params[p]);
                if (!lambda->args.data[p]->annotation && get<FreeType>(target) && target != follow(parameters[p]))
                    solver->bind(constraint, target, parameters[p]);
            }
            if (i == 0 && !lambda->returnAnnotation)
            {
                const auto ret = follow(function->retTypes);
                if (get<FreeTypePack>(ret))
                    solver->bind(constraint, ret, expectedFn->retTypes);
                const auto output = flatten(expectedFn->retTypes).first.front();
                Unifier2 unifier{solver->arena, builtins, constraint->scope, NotNull{&solver->iceReporter}};
                Subtyping subtyping{builtins, solver->arena, solver->normalizer, solver->typeFunctionRuntime, NotNull{&solver->iceReporter}};
                struct Returns final : AstVisitor
                {
                    std::vector<AstExpr*> values;
                    bool visit(AstExprFunction*) override { return false; }
                    bool visit(AstStatReturn* node) override
                    {
                        if (node->list.size && values.size() <= 256)
                            values.push_back(node->list.data[0]);
                        return false;
                    }
                } returns;
                lambda->body->visit(&returns);
                if (returns.values.size() > 256)
                {
                    solver->reportError(GenericError{"BehaviorTree callback return context exceeds its qualification bound"}, expression->location);
                    continue;
                }
                for (auto value : returns.values)
                    if (call.astTypes->find(value))
                    {
                        auto result = pushTypeInto_DEPRECATED(call.astTypes, call.astExpectedTypes,
                            solver, constraint, NotNull{&unifier}, NotNull{&subtyping}, output, value);
                        for (const auto& [expectedType, target, literal] : result.incompleteTypes)
                        {
                            auto addition = solver->pushConstraint(constraint->scope, constraint->location,
                                PushTypeConstraint{expectedType, target, call.astTypes, call.astExpectedTypes, NotNull{literal}});
                            solver->inheritBlocks(constraint, addition);
                        }
                    }
            }
        }
    }

    bool infer(const MagicFunctionCallContext& context) override
    {
        const auto [args, tail] = flatten(context.arguments);
        if (context.callSite->self || tail)
            return false;
        auto& arena = *context.solver->arena;
        auto builtins = context.solver->builtinTypes;
        std::vector<TypeId> contexts;
        if (leaf())
        {
            for (auto arg : args)
                if (auto actor = actorParameter(arg))
                    contexts.push_back(*actor);
        }
        else
            contexts = childContexts(kind, *context.callSite, context.solver->module->astTypes, args);
        const auto actor = firstOrDynamic(std::move(contexts), builtins);
        if (kind == Kind::Definition)
        {
            const auto type = specialize(arena, definition, actor);
            if (!type)
                return false;
            if (auto table = getMutable<TableType>(follow(*type)))
                table->instantiatedTypeParams = {actor};
            attachTag(*type, kDefinition);
            tua_ecs_spike::bindResult(context, *type);
        }
        else
        {
            const auto type = nodeType(arena, kind, actor, TypePack{args, tail}, context.callSite->location, context.solver->module->name);
            if (leaf())
            {
                auto table = getMutable<TableType>(follow(type));
                for (size_t i = 0; i < (kind == Kind::Action ? 3 : 1); ++i)
                    table->instantiatedTypeParams.push_back(callback(arena, builtins, actor, i));
            }
            tua_ecs_spike::bindResult(context, type);
        }
        return true;
    }

    bool typeCheck(const MagicFunctionTypeCheckContext& context) override
    {
        const auto flattened = flatten(context.arguments);
        const auto& args = flattened.first;
        if (context.callSite->self || flattened.second)
            return false;
        const auto& types = context.typechecker->module->astTypes;
        auto builtins = context.builtinTypes;
        auto& arena = context.typechecker->module->internalTypes;
        auto report = [&](std::string text, Location location) {
            context.typechecker->reportError(GenericError{std::move(text)}, location);
        };
        auto argument = [&](size_t i) {
            if (i < context.callSite->args.size)
                if (auto type = types.find(unwrapGroup(context.callSite->args.data[i])))
                    return *type;
            return args[i];
        };
        auto location = [&](size_t i) {
            return i < context.callSite->args.size ? context.callSite->args.data[i]->location : context.callSite->location;
        };
        if (leaf())
        {
            const size_t max = kind == Kind::Condition ? 1 : 3;
            if (args.empty() || args.size() > max)
                return false;
            std::vector<TypeId> actors;
            for (size_t i = 0; i < args.size(); ++i)
                if (auto actor = actorParameter(argument(i)))
                    actors.push_back(*actor);
            const auto actor = firstOrDynamic(actors, builtins);
            for (size_t i = 0; i < args.size(); ++i)
            {
                const auto type = follow(argument(i));
                if (get<AnyType>(type) || get<ErrorType>(type) || (i > 0 && isNil(type)))
                    continue;
                const auto function = get<FunctionType>(type);
                if (!function)
                {
                    report("BehaviorTree callback must be callable", location(i));
                    continue;
                }
                const auto expected = get<FunctionType>(callback(arena, builtins, actor, i));
                const auto params = flatten(function->argTypes).first;
                const auto want = flatten(expected->argTypes).first;
                for (size_t p = 0; p < params.size() && p < want.size(); ++p)
                    context.typechecker->testIsSubtype(want[p], params[p], location(i));
                if (!params.empty() && !dynamicContext(actor) && !dynamicContext(params.front()))
                    context.typechecker->testIsSubtype(params.front(), actor, location(i));
                for (size_t p = want.size(); p < params.size(); ++p)
                    context.typechecker->testIsSubtype(builtins->nilType, params[p], location(i));
                if (i == 0)
                {
                    const auto [returns, resultTail] = flatten(function->retTypes);
                    const auto wanted = kind == Kind::Condition ? builtins->booleanType : status;
                    if (!returns.empty())
                        context.typechecker->testIsSubtype(returns.front(), wanted, location(i));
                    else if (resultTail)
                    {
                        if (auto variadic = get<VariadicTypePack>(follow(*resultTail)))
                            context.typechecker->testIsSubtype(variadic->ty, wanted, location(i));
                    }
                    else
                        report("BehaviorTree tick callback must return a result", location(i));
                }
            }
            return true;
        }
        if (composite(kind))
        {
            if (args.size() != 1 || context.callSite->args.size != 1)
                return false;
            auto expression = context.callSite->args.data[0];
            const auto type = follow(argument(0));
            auto table = get<TableType>(type);
            if (!table)
            {
                if (!get<AnyType>(type) && !get<ErrorType>(type))
                    report("BehaviorTree children need a node array", expression->location);
                return true;
            }
            std::vector<std::pair<TypeId, Location>> nodes;
            if (auto literal = unwrapGroup(expression)->as<AstExprTable>())
            {
                if (!literal->items.size)
                    report("BehaviorTree composite needs at least one child", expression->location);
                if (literal->items.size > kMaxNodes)
                {
                    report("BehaviorTree child array exceeds its qualification bound", expression->location);
                    return true;
                }
                size_t listIndex = 0;
                bool allKnown = true;
                std::set<double> keys;
                for (const auto& item : literal->items)
                {
                    const auto key = item.kind == AstExprTable::Item::List
                        ? std::optional<double>{double(++listIndex)} : numericLiteral(item.key);
                    if (key)
                    {
                        if (!std::isfinite(*key) || *key < 1 || std::floor(*key) != *key)
                            report("BehaviorTree children need positive integer keys", item.key ? item.key->location : item.value->location);
                        else
                            keys.insert(*key);
                    }
                    else
                    {
                        allKnown = false;
                        if (item.key)
                            if (auto type = types.find(item.key))
                                context.typechecker->testIsSubtype(*type, builtins->numberType, item.key->location);
                    }
                    if (auto type = types.find(unwrapGroup(item.value)))
                        nodes.emplace_back(*type, item.value->location);
                }
                if (allKnown && !keys.empty() && *keys.rbegin() != double(keys.size()))
                    report("BehaviorTree children need a dense array", expression->location);
            }
            else if (table->indexer)
            {
                context.typechecker->testIsSubtype(table->indexer->indexType, builtins->numberType, expression->location);
                nodes.emplace_back(table->indexer->indexResultType, expression->location);
            }
            else if (!table->props.empty())
                report("BehaviorTree children need an array", expression->location);
            std::vector<std::pair<TypeId, Location>> actors;
            size_t remaining = kMaxNodes;
            for (const auto& child : nodes)
            {
                const auto node = child.first;
                const auto loc = child.second;
                std::function<void(TypeId)> validate;
                validate = [&](TypeId type) {
                    if (!remaining)
                    {
                        report("BehaviorTree child context exceeds its qualification bound", loc);
                        return;
                    }
                    --remaining;
                    type = follow(type);
                    if (auto actor = taggedContext(type, kNode))
                    {
                        if (!dynamicContext(*actor))
                            actors.emplace_back(*actor, loc);
                    }
                    else if (auto alternatives = get<UnionType>(type))
                    {
                        for (auto option : alternatives->options)
                            validate(option);
                    }
                    else if (!get<AnyType>(type) && !get<ErrorType>(type))
                        report("BehaviorTree child must be a node", loc);
                };
                validate(node);
            }
            if (!actors.empty())
                for (size_t i = 1; i < actors.size(); ++i)
                {
                    context.typechecker->testIsSubtype(actors[i].first, actors.front().first, actors[i].second);
                    context.typechecker->testIsSubtype(actors.front().first, actors[i].first, actors[i].second);
                }
            return true;
        }
        if ((kind == Kind::Wait || kind == Kind::Repeat) && context.callSite->args.size)
            if (const auto count = numericLiteral(context.callSite->args.data[0]); count &&
                (!std::isfinite(*count) || (kind == Kind::Wait ? *count < 0
                    : (*count < 1 || *count > 100000 || std::floor(*count) != *count))))
                report(kind == Kind::Wait ? "BehaviorTree wait seconds must be finite and nonnegative"
                    : "BehaviorTree repeat count must be a bounded positive integer", location(0));
        return false; // ordinary node and numeric contracts
    }
};

inline const Builder* builderHook(TypeId type)
{
    const auto function = get<FunctionType>(follow(type));
    return function && function->magic ? dynamic_cast<const Builder*>(function->magic.get()) : nullptr;
}

inline size_t restoreExpectedTypes(const SourceModule& source, Module& module)
{
    bool hasLeaf = false;
    for (const auto& [_, type] : module.astOriginalCallTypes)
        if (const auto hook = builderHook(type); hook && hook->leaf())
        {
            hasLeaf = true;
            break;
        }
    if (!hasLeaf)
        return 0;
    struct Visitor final : AstVisitor
    {
        Module& module;
        size_t restored = 0;
        explicit Visitor(Module& module): module(module) {}
        bool visit(AstType*) override { return true; }
        bool visit(AstExprCall* call) override
        {
            const auto original = module.astOriginalCallTypes.find(call->func);
            const auto hook = original ? builderHook(*original) : nullptr;
            if (!hook || !hook->leaf() || call->self)
                return true;
            std::optional<TypeId> value;
            if (const auto type = module.astTypes.find(call))
                value = *type;
            if (!value || !hasTag(follow(*value), kNode))
                if (const auto pack = module.astTypePacks.find(call))
                {
                    const auto values = flatten(*pack).first;
                    if (!values.empty())
                        value = values.front();
                }
            if (!value)
                return true;
            const auto type = follow(*value);
            const auto node = get<TableType>(type);
            if (!node || !hasTag(type, kNode))
                return true;
            for (size_t i = 0; i < call->args.size && i + 1 < node->instantiatedTypeParams.size(); ++i)
                if (unwrapGroup(call->args.data[i])->is<AstExprFunction>())
                {
                    module.astExpectedTypes[unwrapGroup(call->args.data[i])] = node->instantiatedTypeParams[i + 1];
                    ++restored;
                }
            return true;
        }
    } visitor(module);
    source.root->visit(&visitor);
    return visitor.restored;
}

inline void registerHooks(GlobalTypes& globals)
{
    const auto host = tua_ecs_spike::lookupHostBinding(globals, "BehaviorTree");
    if (!host)
        return;
    const auto node = globals.globalScope->lookupType("BehaviorNode");
    const auto definition = globals.globalScope->lookupType("BehaviorDefinition");
    const auto runner = globals.globalScope->lookupType("BehaviorRunner");
    const auto status = globals.globalScope->lookupType("BehaviorStatus");
    if (!node || !definition || !runner || !status || node->typeParams.size() != 1 || definition->typeParams.size() != 1)
        throw std::runtime_error("Invalid trusted BehaviorTree aliases");
    for (const auto& [alias, tag] : {std::pair{*node, kNode}, {*definition, kDefinition}})
    {
        const auto table = getMutable<TableType>(follow(alias.type));
        table->instantiatedTypeParams = {alias.typeParams.front().ty};
        attachTag(alias.type, tag);
    }
    attachMagicFunction(tua_ecs_spike::requiredMember(definition->type, "setRoot"), std::make_shared<RootMethod>());
    attachMagicFunction(tua_ecs_spike::requiredMember(definition->type, "instance"), std::make_shared<InstanceMethod>(*runner));
    for (const auto& [name, kind] : {std::pair{"action", Kind::Action}, {"condition", Kind::Condition},
        {"wait", Kind::Wait}, {"sequence", Kind::Sequence}, {"selector", Kind::Selector},
        {"reactiveSequence", Kind::ReactiveSequence}, {"reactiveSelector", Kind::ReactiveSelector},
        {"parallelAll", Kind::ParallelAll}, {"parallelAny", Kind::ParallelAny}, {"invert", Kind::Invert},
        {"repeatN", Kind::Repeat}, {"new", Kind::Definition}})
        attachMagicFunction(tua_ecs_spike::requiredMember(*host, name), std::make_shared<Builder>(kind, *definition, status->type));
}
} // namespace tua_behavior
