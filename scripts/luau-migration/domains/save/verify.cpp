#include <Luau/Frontend.h>
#include <Luau/BuiltinDefinitions.h>
#include <Luau/FileResolver.h>
#include <Luau/ToString.h>

#include "../../analyzer/save_magic.hpp"
#include "../../analyzer/store_magic.hpp"

#include <fstream>
#include <iostream>
#include <sstream>
#include <map>

LUAU_FASTFLAG(LuauSolverV2)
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

struct FixtureResolver final : FileResolver
{
    std::map<ModuleName, std::string> sources;
    std::optional<SourceCode> readSource(const ModuleName& name) override
    {
        const auto found = sources.find(name);
        if (found == sources.end())
            return std::nullopt;
        return SourceCode{found->second, SourceCode::Module};
    }
    std::optional<ModuleInfo> resolveModule(const ModuleInfo*, AstExpr* expression, const TypeCheckLimits&) override
    {
        if (const auto literal = expression->as<AstExprConstantString>())
            if (std::string(literal->value.data, literal->value.size) == "schema" && sources.count("schema.luau"))
                return ModuleInfo{"schema.luau"};
        return std::nullopt;
    }
};

static size_t check(Frontend& frontend, const FrontendOptions& options)
{
    const auto result = frontend.check("main.luau", options);
    for (const auto& diagnostic : result.errors)
        std::cout << "diagnostic " << diagnostic.moduleName << ":" << diagnostic.location.begin.line + 1 << ":"
                  << diagnostic.location.begin.column + 1 << " " << toString(diagnostic) << "\n";
    const auto module = frontend.moduleResolver.getModule("main.luau");
    const auto source = frontend.getSourceModule("main.luau");
    if (!module || !source)
        throw std::runtime_error("Missing actual upstream checked module");
    struct Fields final : AstVisitor
    {
        const Module& module;
        explicit Fields(const Module& module): module(module) {}
        bool visit(AstExprIndexName* expression) override
        {
            if (expression->index == "score" || expression->index == "mode" || expression->index == "note" || expression->index == "id" || expression->index == "count" || expression->index == "code" || expression->index == "points" || expression->index == "temp" || expression->index == "profile")
                if (const auto type = module.astTypes.find(expression))
                    std::cout << "field " << expression->location.begin.line + 1 << " "
                              << expression->index.value << ": " << toString(*type) << "\n";
            return true;
        }
    } fields{*module};
    source->root->visit(&fields);
    std::cout << "errors=" << result.errors.size() << "\n";
    return result.errors.size();
}

int main(int argc, char** argv)
{
    if (argc < 3 || argc > 5)
        return 3;
    FFlag::LuauSolverV2.value = true;
    FixtureResolver resolver;
    resolver.sources["main.luau"] = read(argv[2]);
    if (argc >= 4)
        resolver.sources["schema.luau"] = read(argv[3]);
    NullConfigResolver config;
    config.defaultConfig.mode = Mode::Strict;
    FrontendOptions options;
    options.retainFullTypeGraphs = true;
    Frontend frontend(&resolver, &config, options);
    registerBuiltinGlobals(frontend, frontend.globals);
    unfreeze(frontend.globals.globalTypes);
    // This fixture uses the same ordinary generic Store state and revision
    // signatures as the production generator, without unrelated methods.
    constexpr const char* store = R"(
export type Store<S> = {
  get: (self: Store<S>) -> S,
  revision: (self: Store<S>) -> number,
  watch: (self: Store<S>, key: string, listener: unknown) -> (() -> ()),
}
declare function store<S>(initial: S): Store<S>
)";
    const auto definitions = frontend.loadDefinitionFile(
        frontend.globals, frontend.globals.globalScope, read(argv[1]) + store, "@host", true);
    if (!definitions.success)
    {
        if (definitions.module)
            for (const auto& diagnostic : definitions.module->errors)
                std::cerr << toString(diagnostic) << "\n";
        return 3;
    }
    unfreeze(frontend.globals.globalTypes);
    tua_save::registerHooks(frontend.globals);
    tua_store::registerHooks(frontend.globals);
    freeze(frontend.globals.globalTypes);
    const size_t first = check(frontend, options);
    if (argc == 5)
    {
        if (first)
            return 2;
        resolver.sources["schema.luau"] = read(argv[4]);
        frontend.markDirty("schema.luau");
        const size_t edited = check(frontend, options);
        return edited ? 1 : 0;
    }
    return first ? 1 : 0;
}
