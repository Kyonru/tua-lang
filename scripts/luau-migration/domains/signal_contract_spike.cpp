// Isolated exact-pinned Frontend/contract convergence harness. No project
// filesystem reads, authored code execution, or production adapter mutation.
#include "signal_contract_spike.hpp"
#include <Luau/AstQuery.h>
#include <Luau/Autocomplete.h>
#include <Luau/ConfigResolver.h>
#include <Luau/Frontend.h>
#include <Luau/ToString.h>
#include <iostream>

LUAU_FASTFLAG(LuauSolverV2)

namespace
{
using namespace Luau;
using namespace tua_signal_contract_spike;

struct Resolver : FileResolver
{
    std::map<std::string, std::string> sources;
    std::map<std::pair<std::string, std::string>, std::string> edges;

    std::optional<SourceCode> readSource(const ModuleName& name) override
    {
        auto found = sources.find(name);
        if (found == sources.end())
            return std::nullopt;
        return SourceCode{found->second, SourceCode::Module};
    }

    std::optional<ModuleInfo> resolveModule(const ModuleInfo* context, AstExpr* expr, const TypeCheckLimits&) override
    {
        if (!context)
            return std::nullopt;
        auto literal = tua_ecs_spike::literal(expr);
        if (!literal)
            return std::nullopt;
        auto found = edges.find({context->name, *literal});
        if (found == edges.end() || !sources.count(found->second))
            return std::nullopt;
        return ModuleInfo{found->second};
    }
};

struct Configs : ConfigResolver
{
    Config config;
    const Config& getConfig(const ModuleName&, const TypeCheckLimits&) const override { return config; }
};

struct Engine
{
    Resolver resolver;
    Configs configs;
    State state;
    std::unique_ptr<Frontend> frontend;

    Engine()
    {
        configs.config.mode = Mode::Strict;
        FrontendOptions options;
        options.retainFullTypeGraphs = true;
        frontend = std::make_unique<Frontend>(&resolver, &configs, options);
        registerBuiltinGlobals(*frontend, frontend->globals);
        unfreeze(frontend->globals.globalTypes);
        auto loaded = frontend->loadDefinitionFile(frontend->globals, frontend->globals.globalScope, definitions, "@signal-contract", true);
        if (!loaded.success)
            throw std::runtime_error("Signal contract host definition load failed");
        unfreeze(frontend->globals.globalTypes);
        attach(frontend->globals, state);
        frontend->prepareModuleScope = [&](const ModuleName& module, const ScopePtr& scope, bool) {
            state.prepareScope(module, scope, frontend->builtinTypes);
        };
    }

    // Finite connected domain closure, not a whole-project analysis pass.
    // Include authored imports and the producer/consumer relationship of
    // event sites. No synthetic resolver edge is introduced.
    std::pair<std::set<std::string>, std::set<EventKey>> closure(const std::string& entry)
    {
        std::set<std::string> modules{entry};
        std::set<EventKey> events;
        bool changed = true;
        while (changed)
        {
            size_t previous = modules.size() + events.size();
            for (const auto& [source, target] : resolver.edges)
                if (modules.count(source.first))
                    modules.insert(target);
            for (const auto& [key, event] : state.events)
            {
                bool touches = events.count(key) != 0;
                for (const auto& producer : event.producers)
                    touches |= modules.count(std::get<0>(producer)) != 0;
                for (const auto& consumer : event.consumers)
                    touches |= modules.count(consumer) != 0;
                if (!touches)
                    continue;
                events.insert(key);
                for (const auto& producer : event.producers)
                    modules.insert(std::get<0>(producer));
                modules.insert(event.consumers.begin(), event.consumers.end());
            }
            changed = previous != modules.size() + events.size();
            if (modules.size() > 128 || events.size() > 256)
                throw std::runtime_error("Signal connected contract closure exceeds research bound");
        }
        return {modules, events};
    }

    void markConsumers(const std::set<std::string>& dirty)
    {
        for (const auto& module : dirty)
            if (resolver.sources.count(module))
                frontend->markDirty(module);
    }

    void updateProjection()
    {
        auto projected = state.project();
        for (const auto& [module, source] : projected)
            if (!resolver.sources.count(module) || resolver.sources.at(module) != source)
                frontend->markDirty(module);
        resolver.sources = std::move(projected);
    }

    void check(const std::string& module)
    {
        FrontendOptions options = frontend->options;
        options.customModuleCheck = [&](const SourceModule& source, const Module& checked) {
            state.capture(source, checked, frontend->builtinTypes);
        };
        auto result = frontend->check(module, options);
        if (!result.timeoutHits.empty())
            throw std::runtime_error("Signal proof check timed out");
    }

    Json analyze(const Json& request)
    {
        std::map<std::string, std::string> sources;
        std::map<std::pair<std::string, std::string>, std::string> edges;
        if (request.at("sources").size() > 128 || request.at("edges").size() > 4096 ||
            request.at("queries").size() > 64)
            throw std::runtime_error("Signal proof input exceeds bound");
        size_t bytes = 0;
        for (const auto& [module, text] : request.at("sources").items())
        {
            sources[module] = text.get<std::string>();
            bytes += sources[module].size();
            if (bytes > 1024 * 1024)
                throw std::runtime_error("Signal proof source exceeds bound");
            if (state.priorSources.count(module) && state.priorSources.at(module) == sources.at(module))
                continue;
            if (sources.at(module).find("__TuaSignalContractPack") != std::string::npos)
                throw std::runtime_error("Signal proof reserved generated identifier");
            // No untrusted analysis-time type-function execution, even in
            // the isolated fixture worker.
            Allocator allocator;
            AstNameTable names(allocator);
            auto parsed = Parser::parse(sources[module].data(), sources[module].size(), names, allocator);
            struct SafeSource : AstVisitor
            {
                bool safe = true;
                bool visit(AstStatTypeFunction*) override { safe = false; return false; }
            } preflight;
            parsed.root->visit(&preflight);
            if (!parsed.errors.empty() || !preflight.safe)
                throw std::runtime_error("Signal proof requires parsed source without user type functions");
        }
        for (const auto& edge : request.at("edges"))
            edges[{edge.at("from"), edge.at("literal")}] = edge.at("to");
        std::set<std::string> dirty;
        for (const auto& [module, text] : sources)
            if (!state.priorSources.count(module) || state.priorSources.at(module) != text)
                dirty.insert(module);
        for (const auto& [module, _] : state.priorSources)
            if (!sources.count(module))
                dirty.insert(module);
        for (const auto& [edge, target] : edges)
            if (!resolver.edges.count(edge) || resolver.edges.at(edge) != target)
                dirty.insert(edge.first);
        for (const auto& [edge, _] : resolver.edges)
            if (!edges.count(edge))
                dirty.insert(edge.first);
        state.topology(request);
        resolver.edges = std::move(edges);
        markConsumers(state.invalidateCycles(dirty, resolver.edges));
        updateProjection();
        markConsumers(dirty);
        const std::string entry = request.at("entry");
        auto [activeModules, activeEvents] = closure(entry);
        std::set<std::string> producers;
        for (const auto& key : activeEvents)
            for (const auto& producer : state.events.at(key).producers)
                producers.insert(std::get<0>(producer));
        size_t rounds = 0;
        bool converged = false;
        for (; rounds < 8; ++rounds)
        {
            for (const auto& producer : producers)
                if (frontend->isDirty(producer))
                    check(producer);
            markConsumers(state.publish(frontend->builtinTypes, frontend->globals.globalScope, activeEvents));
            updateProjection();
            check(entry);
            auto changes = state.publish(frontend->builtinTypes, frontend->globals.globalScope, activeEvents);
            markConsumers(changes);
            updateProjection();
            bool producerDirty = std::any_of(producers.begin(), producers.end(), [&](const auto& module) {
                return frontend->isDirty(module);
            });
            if (changes.empty() && !producerDirty && !frontend->isDirty(entry))
            {
                converged = true;
                ++rounds;
                break;
            }
        }
        Json result{{"status", converged ? "checked" : "domain-unqualified"}, {"rounds", rounds},
            {"checkedModules", state.checked}, {"contextApplied", state.contextApplied}, {"contractChanges", state.changes},
            {"captureTrace", state.captureTrace},
            {"scannedModules", state.index.scannedModules}, {"activeModules", activeModules}, {"diagnostics", Json::array()},
            {"queries", Json::array()}, {"contracts", Json::array()}, {"conflicts", Json::array()}};
        result["resetContracts"] = Json::array();
        for (const auto& key : state.resetContracts)
            result["resetContracts"].push_back({{"bus", key.first}, {"event", key.second}});
        for (const auto& key : activeEvents)
        {
            if (auto found = state.contracts.find(key); found != state.contracts.end() && state.completeContracts.count(key))
                result["contracts"].push_back({{"bus", key.first}, {"event", key.second}, {"payload", toString(found->second->pack)}});
            else if (state.conflicts.count(key))
                result["conflicts"].push_back({{"bus", key.first}, {"event", key.second}});
            else if (!state.events.at(key).producers.empty() && !state.events.at(key).explicitSchema)
                result["status"] = "domain-unqualified";
        }
        if (result["status"] != "checked")
            return result;
        auto module = frontend->moduleResolver.getModule(entry);
        auto* source = frontend->getSourceModule(entry);
        if (!module || !source)
            throw std::runtime_error("Missing checked entry");
        if (auto accumulated = frontend->getCheckResult(entry, true))
            for (const auto& error : accumulated->errors)
            {
                const auto begin = state.originalPosition(error.moduleName, error.location.begin);
                const auto end = state.originalPosition(error.moduleName, error.location.end, true);
                result["diagnostics"].push_back({{"module", error.moduleName}, {"message", toString(error)}, {"span",
                    {{"start", {begin.line, begin.column}}, {"end", {end.line, end.column}}}}});
            }
        for (const auto& query : request.at("queries"))
        {
            Position position(query.at("line"), query.at("column"));
            if (auto mapped = state.projections.find(entry); mapped != state.projections.end())
            {
                const auto& sourceMap = mapped->second;
                position = tua_domain_spike::positionAt(sourceMap.projected,
                    sourceMap.toProjected(tua_domain_spike::offset(sourceMap.original, position)));
            }
            Json item{{"id", query.at("id")}, {"type", nullptr}, {"completions", Json::object()}};
            if (auto actual = findTypeAtPosition(*module, *source, position))
                item["type"] = toString(*actual);
            if (query.value("complete", false))
                for (const auto& [name, completion] : autocomplete(*frontend, entry, position, {}).entryMap)
                    item["completions"][name] = completion.type ? Json(toString(*completion.type)) : Json(nullptr);
            result["queries"].push_back(std::move(item));
        }
        return result;
    }
};
} // namespace

int main()
{
    FFlag::LuauSolverV2.value = true;
    try
    {
        Engine engine;
        std::string input;
        while (std::getline(std::cin, input))
        {
            try
            {
                std::cout << engine.analyze(Json::parse(input)).dump() << std::endl;
            }
            catch (const std::exception& e)
            {
                std::cout << Json{{"status", "adapter-error"}, {"message", e.what()}}.dump() << std::endl;
                return 1;
            }
        }
    }
    catch (const std::exception& e)
    {
        std::cerr << e.what() << std::endl;
        return 1;
    }
}
