#include <Luau/BuiltinDefinitions.h>
#include <Luau/FileResolver.h>
#include <Luau/Frontend.h>
#include <Luau/ToString.h>
#include "../../analyzer/readonly_library.hpp"

#include <filesystem>
#include <fstream>
#include <iostream>
#include <sstream>

LUAU_FASTFLAG(LuauSolverV2)
LUAU_FASTFLAG(LuauSubtypingMissingPropertiesAsNil)
using namespace Luau;

struct Resolver final : FileResolver
{
    std::map<ModuleName, std::string> sources;
    std::optional<SourceCode> readSource(const ModuleName& module) override
    {
        auto found = sources.find(module);
        if (found == sources.end())
            return std::nullopt;
        return SourceCode{found->second, SourceCode::Module};
    }
    std::optional<ModuleInfo> resolveModule(const ModuleInfo*, AstExpr* expr, const TypeCheckLimits&) override
    {
        if (auto value = expr->as<AstExprConstantString>())
        {
            std::string name(value->value.data, value->value.size);
            if (sources.count(name + ".luau"))
                return ModuleInfo{name + ".luau"};
        }
        return std::nullopt;
    }
};

int main(int argc, char** argv)
{
    if (argc < 2)
        return 2;
    FFlag::LuauSolverV2.value = true;
    FFlag::LuauSubtypingMissingPropertiesAsNil.value = true;
    NullConfigResolver config;
    config.defaultConfig.mode = Mode::Strict;
    Resolver resolver;
    for (int index = 1; index < argc; ++index)
    {
        std::ifstream file(argv[index]);
        if (!file)
            return 2;
        std::stringstream stream;
        stream << file.rdbuf();
        resolver.sources[index == 1 ? "main.luau" : std::filesystem::path(argv[index]).filename().string()] = stream.str();
    }
    FrontendOptions options;
    options.retainFullTypeGraphs = true;
    Frontend frontend(&resolver, &config, options);
    registerBuiltinGlobals(frontend, frontend.globals);
    unfreeze(frontend.globals.globalTypes);
    tua_readonly::registerTypeFunction(frontend.globals);
    tua_readonly::registerIteratorHooks(frontend.globals);
    tua_readonly::registerReaderHooks(frontend.globals);
    freeze(frontend.globals.globalTypes);
    auto result = frontend.check("main.luau", options);
    for (const auto& [name, _] : resolver.sources)
        if (auto module = frontend.moduleResolver.getModule(name))
            if (auto source = frontend.getSourceModule(name))
            {
                auto writes = tua_readonly::writes(*source, *module, frontend.globals);
                result.errors.insert(result.errors.end(), writes.begin(), writes.end());
            }
    for (const auto& error : result.errors)
        std::cout << error.moduleName << ":" << error.location.begin.line + 1 << ":" << error.location.begin.column + 1
                  << " " << toString(error) << "\n";
    std::cout << "errors=" << result.errors.size() << "\n";
    return result.errors.empty() ? 0 : 1;
}
