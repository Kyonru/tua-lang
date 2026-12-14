// Isolated exact-pin nominal shader metadata worker, never loads game Lua.
#include "shader_contract.hpp"
#include <Luau/AstQuery.h>
#include <Luau/Autocomplete.h>
#include <Luau/ConfigResolver.h>
#include <Luau/Parser.h>
#include <fstream>
#include <iostream>

LUAU_FASTFLAG(LuauSolverV2)

namespace
{
using namespace Luau;
using namespace tua_shader;

struct Resolver : FileResolver
{
    std::map<std::string, std::string> sources;
    std::map<std::pair<std::string, std::string>, std::string> edges;
    std::optional<SourceCode> readSource(const ModuleName& module) override
    {
        if (auto found = sources.find(module); found != sources.end())
            return SourceCode{found->second, SourceCode::Module};
        return std::nullopt;
    }
    std::optional<ModuleInfo> resolveModule(const ModuleInfo* context, AstExpr* expr, const TypeCheckLimits&) override
    {
        if (!context)
            return std::nullopt;
        auto literal = tua_ecs_spike::literal(expr);
        if (!literal)
            return std::nullopt;
        if (auto found = edges.find({context->name, *literal}); found != edges.end())
            if (sources.count(found->second))
                return ModuleInfo{found->second};
        return std::nullopt;
    }
};

struct Configs : ConfigResolver
{
    Config config;
    const Config& getConfig(const ModuleName&, const TypeCheckLimits&) const override { return config; }
};

struct Worker
{
    Resolver resolver;
    Configs configs;
    std::unique_ptr<Frontend> frontend;
    ShaderContracts state;
    tua_domain_spike::ProjectionMapping projection;

    explicit Worker(const std::string& definitions)
    {
        configs.config.mode = Mode::Strict;
        FrontendOptions options;
        options.retainFullTypeGraphs = true;
        options.moduleTimeLimitSec = 2;
        frontend = std::make_unique<Frontend>(&resolver, &configs, options);
        registerBuiltinGlobals(*frontend, frontend->globals);
        unfreeze(frontend->globals.globalTypes);
        tua_love::registerCatalogTypes(frontend->globals, frontend->builtinTypes);
        const auto loaded = frontend->loadDefinitionFile(frontend->globals, frontend->globals.globalScope, definitions, "@love", true);
        if (!loaded.success)
        {
            for (const auto& error : loaded.module->errors)
                std::cerr << toString(error) << "\n";
            throw std::runtime_error("Generated LOVE catalog failed");
        }
        unfreeze(frontend->globals.globalTypes);
        state.attach(*frontend);
        freeze(frontend->globals.globalTypes);

    }

    Json analyze(const Json& request)
    {
        auto dirty = state.synchronize(request.at("shaderAssets"), projection);
        auto next = request.at("sources").get<std::map<std::string, std::string>>();
        if (next.size() > 128)
            throw std::runtime_error("Shader proof source count exceeds bound");
        size_t bytes = 0;
        for (const auto& [module, authored] : next)
        {
            bytes += authored.size();
            if (bytes > 1024 * 1024)
                throw std::runtime_error("Shader proof source bytes exceeds bound");
            if (resolver.sources.count(module) && resolver.sources.at(module) == authored)
                continue;
            Allocator allocator;
            AstNameTable names(allocator);
            auto parsed = Parser::parse(authored.data(), authored.size(), names, allocator);
            struct SafeSource : AstVisitor
            {
                bool safe = true;
                bool visit(AstStatTypeFunction*) override { safe = false; return false; }
            } safety;
            parsed.root->visit(&safety);
            if (!safety.safe || !parsed.errors.empty())
                throw std::runtime_error("Shader proof requires parsed source without user type functions");
            dirty.insert(module);
        }
        std::map<std::pair<std::string, std::string>, std::string> edges;
        for (const auto& edge : request.at("edges"))
            edges[{edge.at("from"), edge.at("literal")}] = edge.at("to");
        for (const auto& [edge, target] : edges)
            if (!resolver.edges.count(edge) || resolver.edges.at(edge) != target)
                dirty.insert(edge.first);
        for (const auto& [edge, _] : resolver.edges)
            if (!edges.count(edge))
                dirty.insert(edge.first);
        resolver.sources = std::move(next);
        resolver.edges = std::move(edges);
        for (const auto& module : dirty)
            frontend->markDirty(module);
        auto options = frontend->options;
        Json checked = Json::array();
        options.customModuleCheck = [&](const SourceModule& source, const Module& module) {
            checked.push_back(source.name);
            state.capture(source, module);
        };
        const std::string entry = request.at("entry");
        const auto result = frontend->check(entry, options);
        if (!result.timeoutHits.empty())
            throw std::runtime_error("Shader proof timeout");
        Json response{{"status", "checked"}, {"dirtyModules", dirty}, {"checkedModules", checked},
            {"newHandles", state.created}, {"retainedHandles", state.handles.size()},
            {"checkedSends", state.calls}, {"diagnostics", Json::array()}, {"sends", state.sends(entry)}, {"loaders", state.loaders(entry)},
            {"queries", Json::array()}};
        if (auto errors = frontend->getCheckResult(entry, true))
            for (const auto& error : errors->errors)
                response["diagnostics"].push_back({{"module", error.moduleName}, {"span", span(error.location)},
                    {"code", "upstream"}, {"message", toString(error)}});
        for (const auto& error : state.diagnosticsFor({entry}))
            response["diagnostics"].push_back(error);
        auto module = frontend->moduleResolver.getModule(entry);
        auto* source = frontend->getSourceModule(entry);
        for (const auto& query : request.at("queries"))
        {
            Position position(query.at("line"), query.at("column"));
            Json item{{"id", query.at("id")}, {"type", nullptr}, {"assets", nullptr}, {"members", Json::object()}};
            if (auto actual = findTypeAtPosition(*module, *source, position))
            {
                item["type"] = toString(*actual);
                if (auto ids = state.identifier(*actual))
                    item["assets"] = *ids;
            }
            if (query.value("complete", false))
                for (const auto& [name, completion] : autocomplete(*frontend, entry, position, {}).entryMap)
                    item["members"][name] = completion.type ? Json(toString(*completion.type)) : Json(nullptr);
            response["queries"].push_back(std::move(item));
        }
        return response;
    }
};
} // namespace

int main(int argc, char** argv)
{
    FFlag::LuauSolverV2.value = true;
    try
    {
        if (argc != 2)
            throw std::runtime_error("Expected generated LOVE definitions path");
        std::ifstream file(argv[1]);
        if (!file)
            throw std::runtime_error("Generated LOVE definitions unavailable");
        std::string definitions{std::istreambuf_iterator<char>{file}, std::istreambuf_iterator<char>{}};
        Worker worker(definitions);
        std::string input;
        while (std::getline(std::cin, input))
            std::cout << worker.analyze(Json::parse(input)).dump() << std::endl;
    }
    catch (const std::exception& e)
    {
        std::cerr << e.what() << "\n";
        return 1;
    }
}
