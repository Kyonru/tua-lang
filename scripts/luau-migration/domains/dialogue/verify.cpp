#include <Luau/BuiltinDefinitions.h>
#include <Luau/FileResolver.h>
#include <Luau/Frontend.h>
#include <Luau/ToString.h>

#include "../../analyzer/dialogue_document.hpp"

#include <fstream>
#include <iostream>
#include <map>
#include <sstream>

LUAU_FASTFLAG(LuauSolverV2)
LUAU_FASTFLAG(LuauSubtypingMissingPropertiesAsNil)
using namespace Luau;

static std::string read(const char* path)
{
    std::ifstream file(path);
    if (!file)
        throw std::runtime_error("Missing inert fixture");
    std::stringstream source;
    source << file.rdbuf();
    return source.str();
}

struct Resolver final : FileResolver
{
    std::map<ModuleName, std::string> sources;

    std::optional<SourceCode> readSource(const ModuleName& name) override
    {
        const auto it = sources.find(name);
        return it == sources.end() ? std::nullopt : std::optional<SourceCode>{{it->second, SourceCode::Module}};
    }

    std::optional<ModuleInfo> resolveModule(const ModuleInfo*, AstExpr* expression, const TypeCheckLimits&) override
    {
        const auto name = tua_ecs_spike::literal(expression);
        if (name && sources.count(*name + ".luau"))
            return ModuleInfo{*name + ".luau"};
        return std::nullopt;
    }
};

static size_t check(Frontend& frontend, const FrontendOptions& options)
{
    const auto result = frontend.check("main.luau", options);
    for (const auto& error : result.errors)
        std::cout << "diagnostic " << error.moduleName << ":" << error.location.begin.line + 1 << ":"
                  << error.location.begin.column + 1 << " " << toString(error) << "\n";
    const auto module = frontend.moduleResolver.getModule("main.luau");
    const auto source = frontend.getSourceModule("main.luau");


    struct Types final : AstVisitor
    {
        const Module& module;
        explicit Types(const Module& module): module(module) {}

        bool visit(AstExprFunction* expression) override
        {
            if (auto type = module.astExpectedTypes.find(expression))
                std::cout << "expected " << toString(*type) << "\n";
            return true;
        }

        bool visit(AstExprLocal* expression) override
        {
            const std::string name = expression->local->name.value;
            if (name == "event" || name == "payload" || name == "reward" || name == "facts" || name == "locals" ||
                name == "request" || name == "checkpoint")
                if (auto type = module.astTypes.find(expression))
                    std::cout << "local " << name << ": " << toString(*type) << "\n";
            return true;
        }
    } types(*module);

    source->root->visit(&types);
    const auto readonlyErrors = tua_dialogue::readOnlyWrites(*source, *module, frontend.globals);
    for (const auto& error : readonlyErrors)
        std::cout << "diagnostic " << error.moduleName << ":" << error.location.begin.line + 1 << ":"
                  << error.location.begin.column + 1 << " " << toString(error) << "\n";
    const auto programmatic = tua_dialogue::programmaticDocumentDiagnostics(*source, *module, frontend.builtinTypes);
    for (const auto& error : programmatic)
        std::cout << "diagnostic " << error.moduleName << ":" << error.location.begin.line + 1 << ":"
                  << error.location.begin.column + 1 << " " << toString(error) << "\n";
    const auto facts = tua_dialogue::documentContractFacts(*source, *module, frontend.builtinTypes);
    for (const auto& error : facts.errors)
        std::cout << "diagnostic " << error.moduleName << ":" << error.location.begin.line + 1 << ":"
                  << error.location.begin.column + 1 << " " << toString(error) << "\n";
    if (!facts.origins.empty())
        std::cout << "document " << tua_dialogue::Json{{"contextFields", facts.contextFields},
            {"events", facts.events}, {"actions", facts.actions}, {"origins", facts.origins}}.dump() << "\n";
    std::cout << "errors=" << result.errors.size() + readonlyErrors.size() + facts.errors.size() + programmatic.size() << "\n";
    return result.errors.size() + readonlyErrors.size() + facts.errors.size() + programmatic.size();
}

int main(int argc, char** argv)
{
    if (argc < 3 || argc > 5)
        return 2;
    FFlag::LuauSolverV2.value = true;
    FFlag::LuauSubtypingMissingPropertiesAsNil.value = true;
    Resolver resolver;
    resolver.sources["main.luau"] = read(argv[2]);
    if (argc >= 4)
        resolver.sources["factory.luau"] = read(argv[3]);
    NullConfigResolver config;
    config.defaultConfig.mode = Mode::Strict;
    FrontendOptions options;
    options.retainFullTypeGraphs = true;
    Frontend frontend(&resolver, &config, options);
    registerBuiltinGlobals(frontend, frontend.globals);
    unfreeze(frontend.globals.globalTypes);
    tua_readonly::registerTypeFunction(frontend.globals);
    const auto loaded = frontend.loadDefinitionFile(frontend.globals, frontend.globals.globalScope, read(argv[1]), "@host", true);
    if (!loaded.success)
    {
        if (loaded.module)
            for (const auto& error : loaded.module->errors)
                std::cerr << toString(error) << "\n";
        return 3;
    }
    unfreeze(frontend.globals.globalTypes);
    tua_readonly::registerIteratorHooks(frontend.globals);
    tua_save::registerHooks(frontend.globals);
    tua_dialogue::registerHooks(frontend.globals);
    freeze(frontend.globals.globalTypes);
    auto errors = check(frontend, options);
    if (argc == 5)
    {
        resolver.sources["factory.luau"] = read(argv[4]);
        frontend.markDirty("factory.luau");
        errors = check(frontend, options);
    }
    return errors ? 1 : 0;
}
