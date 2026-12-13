#pragma once

#include "authored_expression.hpp"
#include "ecs_magic.hpp"
#include <Luau/TypeChecker2.h>

namespace tua_stock_require
{
using namespace Luau;

// The stock loader accepts computed paths. A path with no static identity
// has an unknown value, and ordinary Luau refinements still apply to it.
// A literal call keeps the upstream magic and the exact resolver graph.
struct DynamicPath final : MagicFunction
{
    std::shared_ptr<MagicFunction> upstream;

    explicit DynamicPath(std::shared_ptr<MagicFunction> upstream): upstream(std::move(upstream)) {}

    static bool dynamic(const AstExprCall& call)
    {
        return !call.self && call.args.size == 1 &&
            !tua_source::ungroup(call.args.data[0])->is<AstExprConstantString>();
    }

    std::optional<WithPredicate<TypePackId>> handleOldSolver(
        TypeChecker& checker, const ScopePtr& scope, const AstExprCall& call, WithPredicate<TypePackId> arguments) override
    {
        return upstream->handleOldSolver(checker, scope, call, std::move(arguments));
    }

    bool infer(const MagicFunctionCallContext& context) override
    {
        if (!dynamic(*context.callSite))
            return upstream->infer(context);
        tua_ecs_spike::bindResult(context, context.solver->builtinTypes->unknownType);
        return true;
    }

    bool typeCheck(const MagicFunctionTypeCheckContext& context) override
    {
        if (!dynamic(*context.callSite))
            return upstream->typeCheck(context);
        if (auto argument = first(context.arguments))
        {
            const auto builtins = context.builtinTypes;
            auto& arena = context.typechecker->module->internalTypes;
            const auto path = arena.addType(UnionType{{builtins->stringType, builtins->numberType}});
            context.typechecker->testIsSubtype(*argument, path, context.callSite->args.data[0]->location);
        }
        return false;
    }

    void refine(const MagicRefinementContext& context) override
    {
        upstream->refine(context);
    }
};

inline void registerHook(GlobalTypes& globals)
{
    const auto binding = follow(getGlobalBinding(globals, "require"));
    const auto function = get<FunctionType>(binding);
    if (!function || !function->magic)
        throw std::runtime_error("Expected upstream stock require magic");
    attachMagicFunction(binding, std::make_shared<DynamicPath>(function->magic));
}
}
