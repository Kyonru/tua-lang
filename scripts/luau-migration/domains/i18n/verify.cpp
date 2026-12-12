#include <Luau/BuiltinDefinitions.h>
#include <Luau/FileResolver.h>
#include <Luau/Frontend.h>
#include <Luau/ToString.h>
#include "../../analyzer/i18n_magic.hpp"

#include <fstream>
#include <iostream>
#include <sstream>

LUAU_FASTFLAG(LuauSolverV2)
using namespace Luau;
using tua_i18n::Json;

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
        const auto name = tua_i18n::literal(expression);
        if (name && sources.count(*name))
            return ModuleInfo{*name};
        return std::nullopt;
    }
};

static Json check(Frontend& frontend, FrontendOptions options, tua_i18n::Catalog& catalog)
{
    Json report = {{"checkedModules", Json::array()}, {"errors", Json::array()}, {"uses", Json::object()}, {"domainDiagnostics", Json::array()}};
    options.customModuleCheck = [&](const SourceModule& source, const Module& module) {
        report["checkedModules"].push_back(source.name);
        catalog.captureModule(source, module);
    };
    const auto result = frontend.check("main", options);
    for (const auto& error : result.errors)
        report["errors"].push_back({{"module", error.moduleName}, {"message", toString(error)}, {"span", tua_i18n::span(error.location)}});
    for (const auto& [module, facts] : catalog.retained)
    {
        report["uses"][module] = facts.uses;
        for (const auto& diagnostic : facts.diagnostics)
            report["domainDiagnostics"].push_back(diagnostic);
    }
    return report;
}

int main(int argc, char** argv)
{
    if (argc != 5 && argc != 6)
        return 2;
    FFlag::LuauSolverV2.value = true;
    Resolver resolver;
    resolver.sources["main"] = read(argv[2]);
    resolver.sources["translate"] = read(argv[3]);
    resolver.sources["ordinary"] = "return { n = 3 }\n";
    NullConfigResolver config;
    config.defaultConfig.mode = Mode::Strict;
    FrontendOptions options;
    options.retainFullTypeGraphs = true;
    Frontend frontend(&resolver, &config, options);
    registerBuiltinGlobals(frontend, frontend.globals);
    unfreeze(frontend.globals.globalTypes);
    const auto loaded = frontend.loadDefinitionFile(frontend.globals, frontend.globals.globalScope, read(argv[1]), "@host", true);
    if (!loaded.success)
    {
        if (loaded.module)
            for (const auto& error : loaded.module->errors)
                std::cerr << toString(error) << "\n";
        return 3;
    }
    tua_i18n::Catalog catalog;
    catalog.synchronize(Json::parse(read(argv[4])));
    catalog.synchronizeSources(resolver.sources, Json::object(),
        {{{"main", "translate"}, "translate"}, {{"main", "ordinary"}, "ordinary"}},
        {"main", "translate", "ordinary"}, tua_domain_spike::ProjectionMapping{});
    unfreeze(frontend.globals.globalTypes);
    catalog.attach(frontend);
    freeze(frontend.globals.globalTypes);
    Json report = Json::array();
    report.push_back(check(frontend, options, catalog));
    report.push_back(check(frontend, options, catalog));
    if (argc == 6)
    {
        const auto dirty = catalog.synchronize(Json::parse(read(argv[5])));
        for (const auto& module : dirty)
            frontend.markDirty(module);
        auto edited = check(frontend, options, catalog);
        edited["dirtyModules"] = dirty;
        report.push_back(std::move(edited));
    }
    std::cout << report.dump(2) << "\n";
}
