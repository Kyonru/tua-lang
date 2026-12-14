// M1 measurement control, not a product analyzer. It takes only the
// harness's deterministic fixture snapshots and uses pinned upstream Luau.
// No project filesystem access, interpreter execution, or domain inference.
#include <Luau/Allocator.h>
#include <Luau/AstQuery.h>
#include <Luau/Autocomplete.h>
#include <Luau/BuiltinDefinitions.h>
#include <Luau/Cancellation.h>
#include <Luau/ConfigResolver.h>
#include <Luau/Frontend.h>
#include <Luau/Parser.h>
#include <Luau/ToString.h>
#include <Luau/TypeArena.h>
#include <nlohmann/json.hpp>

#include "../domains/projection.hpp"

#include <cstring>
#include <map>
#include <memory>
#include <mutex>
#include <set>
#include <stdexcept>
#include <string>

LUAU_FASTFLAG(LuauSolverV2)
using namespace Luau;
using Json = nlohmann::json;

namespace
{
using Cancel = std::shared_ptr<FrontendCancellationToken>;
constexpr size_t maxBytes = 1024 * 1024;
constexpr size_t maxSources = 128;

struct NoTypeFunctions : AstVisitor
{
    bool found = false;
    bool visit(AstType*) override { return true; }
    bool visit(AstStatTypeFunction*) override
    {
        found = true;
        return false;
    }
};

void checkFixture(const std::string& text, bool definition)
{
    Allocator allocator;
    AstNameTable names(allocator);
    ParseOptions options;
    options.allowDeclarationSyntax = definition;
    auto parsed = Parser::parse(text.data(), text.size(), names, allocator, options);
    NoTypeFunctions visitor;
    parsed.root->visit(&visitor);
    if (visitor.found || text.find("type function") != std::string::npos)
        throw std::runtime_error("Type functions are forbidden in performance fixtures");
}

struct Resolver : FileResolver
{
    std::map<std::string, std::string> sources;
    std::map<std::pair<std::string, std::string>, std::string> edges;

    std::optional<SourceCode> readSource(const ModuleName& name) override
    {
        auto it = sources.find(name);
        if (it == sources.end()) return std::nullopt;
        return SourceCode{it->second, SourceCode::Module};
    }

    std::optional<ModuleInfo> resolveModule(const ModuleInfo* context, AstExpr* expression, const TypeCheckLimits&) override
    {
        if (!context) return std::nullopt;
        const auto literal = expression->as<AstExprConstantString>();
        if (!literal) return std::nullopt;
        auto it = edges.find({context->name, std::string(literal->value.data, literal->value.size)});
        if (it == edges.end() || !sources.count(it->second)) return std::nullopt;
        return ModuleInfo{it->second};
    }
};

struct Session
{
    Resolver resolver;
    NullConfigResolver config;
    std::unique_ptr<Frontend> frontend;
    std::string definitions;
    std::optional<uint64_t> revision;
};

Json location(const Location& loc)
{
    return {{"start", {loc.begin.line, loc.begin.column}}, {"end", {loc.end.line, loc.end.column}}};
}

Json analyze(Session& session, const Json& request, const Cancel& cancel)
{
    if (request.at("version") != 1 || request.at("sources").size() > maxSources)
        throw std::runtime_error("Unsupported performance request");
    const auto revision = request.at("revision").get<uint64_t>();
    Json response{{"version", 1}, {"revision", revision}, {"diagnostics", Json::array()}, {"queries", Json::array()}};
    response["metrics"] = {{"validatedModules", 0}, {"projectionRecomputed", false}, {"frontendRebuilt", false},
        {"dirtyModules", Json::array()}, {"checkedModules", Json::array()}, {"retainedModules", 0}};
    auto& metrics = response["metrics"];
    if (session.revision && revision < *session.revision)
    {
        response["status"] = "stale";
        return response;
    }
    session.revision = revision;
    if (cancel->requested())
    {
        response["status"] = "cancelled";
        return response;
    }
    Resolver next;
    for (auto& item : request.at("sources").items())
        next.sources.emplace(item.key(), item.value().get<std::string>());
    for (auto& edge : request.at("edges"))
        if (!next.edges.emplace(std::make_pair(edge.at("from").get<std::string>(), edge.at("literal").get<std::string>()), edge.at("to").get<std::string>()).second)
            throw std::runtime_error("Ambiguous fixture edge");
    const std::string definitions = request.at("definitions");
    std::set<std::string> changed;
    bool removed = false;
    for (const auto& [name, source] : next.sources)
    {
        auto prior = session.resolver.sources.find(name);
        if (prior == session.resolver.sources.end() || prior->second != source)
        {
            checkFixture(source, false);
            changed.insert(name);
            metrics["validatedModules"] = metrics["validatedModules"].get<size_t>() + 1;
        }
    }
    for (const auto& [name, source] : session.resolver.sources)
        if (!next.sources.count(name))
        {
            removed = true;
            changed.insert(name);
        }
    for (const auto& [key, target] : next.edges)
    {
        auto prior = session.resolver.edges.find(key);
        if (prior == session.resolver.edges.end() || prior->second != target) changed.insert(key.first);
    }
    for (const auto& [key, target] : session.resolver.edges)
        if (!next.edges.count(key)) changed.insert(key.first);
    const bool rebuild = !session.frontend || removed || session.definitions != definitions;
    FrontendOptions options;
    options.retainFullTypeGraphs = true;
    options.moduleTimeLimitSec = 2.0;
    options.cancellationToken = cancel;
    if (rebuild)
    {
        checkFixture(definitions, true);
        session.frontend.reset();
        session.resolver = std::move(next);
        session.definitions = definitions;
        session.config.defaultConfig.mode = Mode::Strict;
        session.frontend = std::make_unique<Frontend>(&session.resolver, &session.config, options);
        registerBuiltinGlobals(*session.frontend, session.frontend->globals);
        unfreeze(session.frontend->globals.globalTypes);
        auto loaded = session.frontend->loadDefinitionFile(session.frontend->globals, session.frontend->globals.globalScope, definitions, "@host", true);
        if (!loaded.success)
        {
            session.frontend.reset();
            throw std::runtime_error("Upstream projected definitions rejected");
        }
        freeze(session.frontend->globals.globalTypes);
    }
    else
    {
        session.resolver = std::move(next);
        for (const auto& name : changed) session.frontend->markDirty(name);
    }
    metrics["frontendRebuilt"] = rebuild;
    metrics["dirtyModules"] = changed;
    auto& frontend = *session.frontend;
    frontend.options.cancellationToken = cancel;
    options.customModuleCheck = [&](const SourceModule& module, const Module&) { metrics["checkedModules"].push_back(module.name); };
    const std::string entry = request.at("entry");
    if (!session.resolver.sources.count(entry)) throw std::runtime_error("Missing fixture entry");
    auto checked = frontend.check(entry, options);
    if (cancel->requested() || !checked.timeoutHits.empty())
    {
        session.frontend.reset();
        response["status"] = cancel->requested() ? "cancelled" : "timeout";
        return response;
    }
    auto accumulated = frontend.getCheckResult(entry, true);
    if (!accumulated) throw std::runtime_error("Missing upstream result");
    for (const auto& error : accumulated->errors)
        response["diagnostics"].push_back({{"module", error.moduleName}, {"origin", "type"}, {"span", location(error.location)}, {"message", toString(error)}});
    metrics["retainedModules"] = frontend.sourceModules.size();
    auto module = frontend.moduleResolver.getModule(entry);
    auto source = frontend.getSourceModule(entry);
    if (!module || !source) throw std::runtime_error("Missing upstream module");
    for (const auto& query : request.at("queries"))
    {
        Position position(query.at("line"), query.at("column"));
        Json result{{"id", query.at("id")}, {"type", nullptr}, {"binding", nullptr}, {"completions", Json::object()}};
        if (auto type = findTypeAtPosition(*module, *source, position)) result["type"] = toString(*type);
        if (auto binding = findBindingAtPosition(*module, *source, position))
            result["binding"] = {{"span", location(binding->location)}, {"type", toString(binding->typeId)}};
        if (query.value("complete", false))
        {
            auto items = autocomplete(frontend, entry, position, {});
            for (const auto& [name, item] : items.entryMap)
                result["completions"][name] = item.type ? Json(toString(*item.type)) : Json(nullptr);
        }
        response["queries"].push_back(std::move(result));
    }
    if (cancel->requested())
    {
        session.frontend.reset();
        response["queries"] = Json::array();
        response["diagnostics"] = Json::array();
    }
    response["status"] = cancel->requested() ? "cancelled" : "checked";
    return response;
}

char* owned(const Json& result)
{
    auto text = result.dump();
    auto output = std::make_unique<char[]>(text.size() + 1);
    std::memcpy(output.get(), text.c_str(), text.size() + 1);
    return output.release();
}

Json parse(const char* input, size_t length)
{
    if (!input || length > maxBytes) throw std::runtime_error("Fixture request exceeds bound");
    static std::once_flag flags;
    std::call_once(flags, [] { FFlag::LuauSolverV2.value = true; });
    return Json::parse(input, input + length);
}
} // namespace

extern "C" void* tua_perf_session_new() { try { return new Session; } catch (...) { return nullptr; } }
extern "C" void tua_perf_session_free(void* session) { delete static_cast<Session*>(session); }
extern "C" void* tua_perf_cancellation_new() { try { return new Cancel(std::make_shared<FrontendCancellationToken>()); } catch (...) { return nullptr; } }
extern "C" void tua_perf_cancel(void* handle) { (*static_cast<Cancel*>(handle))->cancel(); }
extern "C" void tua_perf_cancellation_free(void* handle) { delete static_cast<Cancel*>(handle); }
extern "C" void tua_perf_free(char* response) { delete[] response; }
extern "C" char* tua_perf_session_analyze(void* session, const char* input, size_t length, void* handle)
{
    if (!session || !handle) return nullptr;
    try { return owned(analyze(*static_cast<Session*>(session), parse(input, length), *static_cast<Cancel*>(handle))); }
    catch (const std::exception& error) { return owned({{"status", "adapter-error"}, {"message", error.what()}}); }
    catch (...) { return nullptr; }
}

// Materialize the exact trusted Tua domain projection *before* timing the
// upstream control. This does not run project code or alter authored fixtures.
extern "C" char* tua_perf_project(const char* input, size_t length)
{
    try
    {
        auto request = parse(input, length);
        tua_domain_spike::ProjectionMapping mapping;
        tua_domain_spike::applyDomainProjection(request, mapping);
        if (!mapping.diagnostics.empty())
            throw std::runtime_error("Projected fixture contains domain diagnostics");
        request.erase("domainProjection");
        return owned(request);
    }
    catch (const std::exception& error) { return owned({{"status", "adapter-error"}, {"message", error.what()}}); }
    catch (...) { return nullptr; }
}
