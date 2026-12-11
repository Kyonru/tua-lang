#include <Luau/BuiltinDefinitions.h>
#include <Luau/FileResolver.h>
#include <Luau/Frontend.h>
#include <Luau/ToString.h>
#include "../../analyzer/love_magic.hpp"
#include <iostream>

LUAU_FASTFLAG(LuauSolverV2)
using namespace Luau;

struct Resolver : FileResolver
{
    std::string code;
    std::optional<SourceCode> readSource(const ModuleName& name) override
    {
        return name == "main" ? std::optional<SourceCode>{{code, SourceCode::Module}} : std::nullopt;
    }
};

int main()
{
    FFlag::LuauSolverV2.value = true;
    Resolver resolver;
    std::getline(std::cin, resolver.code, '\0');
    NullConfigResolver config;
    config.defaultConfig.mode = Mode::Strict;
    FrontendOptions options;
    options.retainFullTypeGraphs = true;
    Frontend frontend(&resolver, &config, options);
    registerBuiltinGlobals(frontend, frontend.globals);
    unfreeze(frontend.globals.globalTypes);
    const auto loaded = frontend.loadDefinitionFile(frontend.globals, frontend.globals.globalScope, R"(
        declare love: {
            update: ((dt: number) -> ())?,
            keypressed: ((key: "a" | "b", scan: string, repeated: boolean) -> ())?
        }
        declare ordinary: { update: ((dt: number) -> ())? }
    )", "@host", true);
    if (!loaded.success)
        return 3;
    unfreeze(frontend.globals.globalTypes);
    auto love = tua_ecs_spike::lookupHostBinding(frontend.globals, "love");
    if (!love || tua_love::registerCallbackAssignments(*love) != 2)
        return 4;
    freeze(frontend.globals.globalTypes);
    const auto result = frontend.check("main", options);
    for (const auto& error : result.errors)
        std::cout << error.location.begin.line + 1 << ":" << error.location.begin.column + 1 << " " << toString(error) << "\n";
    struct V : AstVisitor
    {
        const Module& module;
        explicit V(const Module& module): module(module) {}
        bool visit(AstExprLocal* expr) override
        {
            if (const auto type = module.astTypes.find(expr))
                if (std::string(expr->local->name.value) == "dt" || std::string(expr->local->name.value) == "key")
                    std::cout << expr->location.begin.line + 1 << ":" << expr->local->name.value << " " << toString(*type) << "\n";
            return true;
        }
    } visitor(*frontend.moduleResolver.getModule("main"));
    frontend.getSourceModule("main")->root->visit(&visitor);
    std::cout << "errors=" << result.errors.size() << "\n";
}
