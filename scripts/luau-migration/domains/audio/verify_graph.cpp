#include <Luau/BuiltinDefinitions.h>
#include <Luau/FileResolver.h>
#include <Luau/Frontend.h>
#include <Luau/ToString.h>
#include "../../analyzer/audio_graph_index.hpp"

#include <fstream>
#include <iostream>
#include <sstream>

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

struct Resolver final : FileResolver
{
    std::string text;
    std::optional<SourceCode> readSource(const ModuleName& name) override
    {
        return name == "main.luau" ? std::optional<SourceCode>{{text, SourceCode::Module}} : std::nullopt;
    }
};

static tua_domain_spike::ProjectedSource projected(std::string authored)
{
    tua_domain_spike::ProjectedSource result;
    result.original = std::move(authored);
    // Prove that native facts use the actual original coordinates, even
    // when an independent trusted analysis-only projection adds a prelude.
    result.edits.push_back({0, 0, "local __TuaSyntheticGraphSentinel = true\n"});
    result.finish();
    return result;
}

int main(int argc, char** argv)
{
    if (argc != 3)
        return 2;
    FFlag::LuauSolverV2.value = true;
    const auto authored = read(argv[2]);
    auto projection = projected(authored);
    Resolver resolver;
    resolver.text = projection.projected;
    NullConfigResolver config;
    config.defaultConfig.mode = Mode::Strict;
    FrontendOptions options;
    options.retainFullTypeGraphs = true;
    Frontend frontend(&resolver, &config, options);
    registerBuiltinGlobals(frontend, frontend.globals);
    unfreeze(frontend.globals.globalTypes);
    const auto loaded = frontend.loadDefinitionFile(frontend.globals, frontend.globals.globalScope, read(argv[1]), "@host", true);
    if (!loaded.success)
        return 3;
    unfreeze(frontend.globals.globalTypes);
    tua_audio::registerHooks(frontend.globals, frontend.builtinTypes);
    tua_assets::registerHooks(frontend.globals);
    freeze(frontend.globals.globalTypes);

    tua_audio::GraphIndex index;
    options.customModuleCheck = [&](const SourceModule& source, const Module&) {
        index.invalidate(source.name);
    };
    auto check = [&] {
        const auto result = frontend.check("main.luau", options);
        for (const auto& error : result.errors)
            std::cerr << toString(error) << "\n";
        if (!result.errors.empty())
            return false;
        tua_domain_spike::ProjectionMapping mapping;
        mapping.applied = true;
        mapping.modules.emplace("main.luau", projection);
        const std::map<ModuleName, std::string> sources{{"main.luau", projection.projected},
            {"unrelated.luau", "return 1"}, {"alias.luau", "return make"}, {"provider.luau", "return audioSystem"}};
        const std::map<std::pair<ModuleName, std::string>, ModuleName> edges{{{"alias.luau", "provider"}, "provider.luau"}};
        const tua_audio::Json roles = tua_audio::Json::object();
        index.synchronize(sources, roles, {"main.luau"}, mapping);
        const auto targets = index.targets(edges, roles);
        if (targets != std::set<ModuleName>{"main.luau", "provider.luau", "alias.luau"})
            return false;
        // Actual checked module capture is lazy and owned. A second query
        // reuses the cached facts without another AST traversal or check.
        std::set<ModuleName> captured;
        const auto graph = index.graph(frontend, {"main.luau"}, sources, roles, mapping, nullptr, captured);
        if (captured != std::set<ModuleName>{"main.luau"})
            return false;
        captured.clear();
        const auto warm = index.graph(frontend, {"main.luau"}, sources, roles, mapping, nullptr, captured);
        if (!captured.empty() || graph != warm)
            return false;
        std::cout << graph.at("main.luau").dump() << "\n";
        return true;
    };
    if (!check())
        return 1;

    auto edited = std::string("-- unrelated edit above the graph\n") + authored;
    const auto asset = edited.find("assets/jump.wav");
    if (asset == std::string::npos)
        return 4;
    edited.replace(asset, std::string("assets/jump.wav").size(), "assets/jump2.wav");
    projection = projected(std::move(edited));
    resolver.text = projection.projected;
    frontend.markDirty("main.luau");
    return check() ? 0 : 1;
}
