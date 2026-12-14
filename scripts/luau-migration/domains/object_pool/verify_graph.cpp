#include "../../analyzer/ecs_graph.hpp"
#include "../../analyzer/pool_editor.hpp"
#include "../../analyzer/game_graph_index.hpp"
#include "../../analyzer/asset_magic.hpp"
#include "../../analyzer/love_magic.hpp"
#include <Luau/Parser.h>
#include <Luau/ToString.h>
#include <fstream>
#include <iostream>
#include <sstream>

LUAU_FASTFLAG(LuauSolverV2)
LUAU_FASTFLAG(LuauSubtypingMissingPropertiesAsNil)
using namespace Luau;
using tua_pool::Json;

struct Resolver final : FileResolver
{
    std::map<ModuleName, std::string> sources;
    std::map<std::pair<ModuleName, std::string>, ModuleName> edges;
    std::optional<SourceCode> readSource(const ModuleName& name) override
    {
        auto source = sources.find(name);
        return source == sources.end() ? std::nullopt : std::optional<SourceCode>{{source->second, SourceCode::Module}};
    }
    std::optional<ModuleInfo> resolveModule(const ModuleInfo* context, AstExpr* expr, const TypeCheckLimits&) override
    {
        if (!context)
            return std::nullopt;
        auto literal = tua_assets::staticExpression(expr)->as<AstExprConstantString>();
        if (!literal)
            return std::nullopt;
        auto target = edges.find({context->name, std::string(literal->value.data, literal->value.size)});
        return target == edges.end() ? std::nullopt : std::optional<ModuleInfo>{{target->second}};
    }
};

int main(int argc, char** argv)
{
    if (argc != 2)
        return 2;
    FFlag::LuauSolverV2.value = true;
    FFlag::LuauSubtypingMissingPropertiesAsNil.value = true;
    Resolver resolver;
    NullConfigResolver config;
    config.defaultConfig.mode = Mode::Strict;
    FrontendOptions options;
    options.retainFullTypeGraphs = true;
    Frontend frontend(&resolver, &config, options);
    registerBuiltinGlobals(frontend, frontend.globals);
    unfreeze(frontend.globals.globalTypes);
    tua_love::registerCatalogTypes(frontend.globals, frontend.builtinTypes);
    std::ifstream file(argv[1]);
    std::stringstream definitions;
    definitions << file.rdbuf();
    if (!frontend.loadDefinitionFile(frontend.globals, frontend.globals.globalScope, definitions.str(), "@host", true).success)
        return 3;
    unfreeze(frontend.globals.globalTypes);
    tua_ecs_spike::registerHooks(frontend.globals);
    tua_pool::registerHook(frontend.globals);
    tua_pool::registerLifecycle(frontend.globals);
    tua_assets::registerHooks(frontend.globals);
    freeze(frontend.globals.globalTypes);

    std::string line;
    while (std::getline(std::cin, line))
    {
        try
        {
            auto request = Json::parse(line);
            Resolver next;
            for (const auto& [name, text] : request.at("sources").items())
            {
                const auto source = text.get<std::string>();
                if (source.size() > 16384 || next.sources.size() >= 32)
                    throw std::runtime_error("bounded inert fixture");
                Allocator allocator;
                AstNameTable names(allocator);
                const auto parsed = Parser::parse(source.data(), source.size(), names, allocator);
                struct Safe : AstVisitor
                {
                    bool safe = true;
                    bool visit(AstStatTypeFunction*) override { safe = false; return false; }
                } safe;
                parsed.root->visit(&safe);
                if (!safe.safe || !parsed.errors.empty())
                    throw std::runtime_error("invalid inert fixture");
                next.sources.emplace(name, source);
            }
            for (const auto& edge : request.at("edges"))
                next.edges[{edge.at("from"), edge.at("literal")}] = edge.at("to");
            std::set<ModuleName> changed;
            for (const auto& [name, source] : next.sources)
                if (!resolver.sources.count(name) || resolver.sources.at(name) != source)
                    changed.insert(name);
            for (const auto& [name, _] : resolver.sources)
                if (!next.sources.count(name))
                    changed.insert(name);
            for (const auto& [edge, target] : next.edges)
                if (!resolver.edges.count(edge) || resolver.edges.at(edge) != target)
                    changed.insert(edge.first);
            for (const auto& [edge, _] : resolver.edges)
                if (!next.edges.count(edge))
                    changed.insert(edge.first);
            resolver.sources = std::move(next.sources);
            resolver.edges = std::move(next.edges);
            for (const auto& name : changed)
                frontend.markDirty(name);
            Json result{{"checked", Json::array()}, {"diagnostics", Json::array()}};
            options.customModuleCheck = [&](const SourceModule& source, const Module&) { result["checked"].push_back(source.name); };
            const ModuleName entry = request.at("entry");
            const auto checked = frontend.check(entry, options);
            for (const auto& error : checked.errors)
                result["diagnostics"].push_back({{"module", error.moduleName}, {"span", tua_assets::span(error.location)}, {"message", toString(error)}});
            result["graphs"] = Json::object();
            result["ecsGraphs"] = Json::object();
            for (const auto& [name, _] : resolver.sources)
                if (auto checkedModule = frontend.moduleResolver.getModule(name))
                    if (auto checkedSource = frontend.getSourceModule(name))
                    {
                        result["graphs"][name] = tua_pool::captureLifecycle(*checkedSource, *checkedModule, resolver.sources.at(name), nullptr, nullptr);
                        result["ecsGraphs"][name] = tua_ecs_graph::capture(*checkedSource, *checkedModule, resolver.sources.at(name), nullptr, nullptr);
                    }
            if (request.contains("editor"))
            {
                const auto checkedModule = frontend.moduleResolver.getModule(entry);
                const auto checkedSource = frontend.getSourceModule(entry);
                auto cancellation = std::make_shared<FrontendCancellationToken>();
                result["wraps"] = tua_pool::wrapActions(frontend, *checkedSource, *checkedModule, resolver.sources.at(entry), nullptr, cancellation);
                result["schemas"] = Json::array();
                for (const auto& position : request.at("editor"))
                    result["schemas"].push_back(tua_pool::schemaField(*checkedSource, *checkedModule,
                        Position(position[0], position[1]), resolver.sources.at(entry), nullptr, cancellation));
            }
            std::cout << result.dump() << '\n';
        }
        catch (const std::exception& error)
        {
            std::cout << Json{{"error", error.what()}}.dump() << '\n';
        }
    }
}
