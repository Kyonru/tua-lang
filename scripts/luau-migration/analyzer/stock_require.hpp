#pragma once

#include "authored_expression.hpp"
#include "ecs_magic.hpp"
#include <Luau/AstQuery.h>
#include <Luau/TypeChecker2.h>
#include <set>

namespace tua_stock_require
{
using namespace Luau;

// The stock loader accepts computed paths. A path with no static identity
// has an unknown value, and ordinary Luau refinements still apply to it.
// A literal call keeps the upstream magic and the exact resolver graph.
struct Require final : MagicFunction
{
    const Frontend& frontend;
    const std::set<ModuleName>& associatedLuaModules;
    const std::set<std::pair<ModuleName, std::string>>& runtimeRequireEdges;
    std::shared_ptr<MagicFunction> upstream;

    Require(const Frontend& frontend, const std::set<ModuleName>& associatedLuaModules,
        const std::set<std::pair<ModuleName, std::string>>& runtimeRequireEdges,
        std::shared_ptr<MagicFunction> upstream)
        : frontend(frontend), associatedLuaModules(associatedLuaModules),
          runtimeRequireEdges(runtimeRequireEdges), upstream(std::move(upstream)) {}

    static bool dynamic(const AstExprCall& call)
    {
        return !call.self && call.args.size == 1 &&
            !tua_source::ungroup(call.args.data[0])->is<AstExprConstantString>();
    }

    bool discardedStockResult(const MagicFunctionCallContext& context) const
    {
        const auto& call = *context.callSite;
        auto& solver = *context.solver;
        if (call.self || call.args.size != 1 || !solver.requireCycles.empty())
            return false;
        const auto literal = call.args.data[0]->as<AstExprConstantString>();
        if (!literal)
            return false;
        const auto target = solver.moduleResolver->resolveModuleInfo(solver.module->name, call);
        if (!target)
            return false;
        const bool hasRuntime = runtimeRequireEdges.count({solver.module->name, std::string(literal->value.data, literal->value.size)});
        if (!hasRuntime && !tua_source::stockLuaPath(target->name) && !associatedLuaModules.count(target->name))
            return false;
        const auto loaded = solver.moduleResolver->getModule(target->name);
        if (!loaded || loaded->type != SourceCode::Type::Module || !loaded->returnType || !isEmpty(loaded->returnType))
            return false;
        const auto source = frontend.getSourceModule(solver.module->name);
        if (!source)
            return false;
        // A stock module can run without a return value. A statement
        // discards the loader result, regardless of package.loaded.
        for (const auto node : findAstAncestryOfPosition(*source, call.location.begin, true))
            if (const auto statement = node->as<AstStatExpr>(); statement && statement->expr == &call)
                return true;
        return false;
    }

    std::optional<WithPredicate<TypePackId>> handleOldSolver(
        TypeChecker& checker, const ScopePtr& scope, const AstExprCall& call, WithPredicate<TypePackId> arguments) override
    {
        return upstream->handleOldSolver(checker, scope, call, std::move(arguments));
    }

    bool infer(const MagicFunctionCallContext& context) override
    {
        if (!dynamic(*context.callSite) && !discardedStockResult(context))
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

inline void registerHook(Frontend& frontend, const std::set<ModuleName>& associatedLuaModules,
    const std::set<std::pair<ModuleName, std::string>>& runtimeRequireEdges)
{
    const auto binding = follow(getGlobalBinding(frontend.globals, "require"));
    const auto function = get<FunctionType>(binding);
    if (!function || !function->magic)
        throw std::runtime_error("Expected upstream stock require magic");
    attachMagicFunction(binding, std::make_shared<Require>(frontend, associatedLuaModules, runtimeRequireEdges, function->magic));
}
}
