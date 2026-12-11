// M1 experiment only: the adapter consumes a complete owned snapshot, never
// discovers files or executes project code. It is not a shipping analyzer.
#include <Luau/Allocator.h>
#include <Luau/Ast.h>
#include <Luau/AstQuery.h>
#include <Luau/Autocomplete.h>
#include <Luau/BuiltinDefinitions.h>
#include <Luau/BytecodeBuilder.h>
#include <Luau/Cancellation.h>
#include <Luau/Compiler.h>
#include <Luau/ConfigResolver.h>
#include <Luau/Frontend.h>
#include <Luau/Parser.h>
#include <Luau/ToString.h>
#include <Luau/TypeArena.h>

#include <nlohmann/json.hpp>

#include "ecs_magic.hpp"
#include "../domains/projection.hpp"

#include <cstring>
#include <iostream>
#include <map>
#include <memory>
#include <set>
#include <mutex>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

LUAU_FASTFLAG(LuauSolverV2)

using Json = nlohmann::json;
using namespace Luau;

namespace
{
constexpr size_t maxRequestBytes = 1024 * 1024;
constexpr size_t maxSources = 128;

Json span(const Location& location)
{
    return {{"start", {location.begin.line, location.begin.column}}, {"end", {location.end.line, location.end.column}}};
}

Json diagnostic(const std::string& module, const std::string& origin, const Location& location, const std::string& message)
{
    return {{"module", module}, {"origin", origin}, {"span", span(location)}, {"message", message}};
}

struct Preflight : AstVisitor
{
    const std::string& module;
    Json& diagnostics;
    bool ecsRoot = false;
    bool signalsRoot = false;

    Preflight(const std::string& module, Json& diagnostics)
        : module(module)
        , diagnostics(diagnostics)
    {
    }

    bool visit(AstType*) override
    {
        // Visit types as well as runtime expressions, including typeof(...).
        return true;
    }

    bool visit(AstStatTypeFunction* node) override
    {
        diagnostics.push_back(diagnostic(module, "target", node->location, "User-defined type functions are not allowed in analysis"));
        return false;
    }

    // Scope-aware, deliberately narrow target probe. This is NOT the full
    // target pass: aliases of a library table and computed access still need
    // upstream binding/type facts in the production implementation.
    bool visit(AstExprGlobal* node) override
    {
        const std::string_view name = node->name.value;
        // Same lexical identities used by the trusted M1 domain extractor.
        // A local replacement of these globals cannot introduce a domain.
        ecsRoot |= name == "ECS";
        signalsRoot |= name == "signal";
        if (name == "buffer" || name == "vector" || name == "bit32" || name == "typeof")
            diagnostics.push_back(diagnostic(module, "target", node->location, "Unavailable runtime global: " + std::string(name)));
        return true;
    }

    void validateTableMember(AstExpr* receiver, std::string_view name, const Location& location)
    {
        const auto global = receiver->as<AstExprGlobal>();
        if (!global || std::string_view(global->name.value) != "table")
            return;
        if (name == "freeze" || name == "isfrozen" || name == "clone" || name == "clear" || name == "create" || name == "find")
            diagnostics.push_back(diagnostic(module, "target", location, "Unavailable runtime table member: " + std::string(name)));
    }

    bool visit(AstExprIndexName* node) override
    {
        validateTableMember(node->expr, node->index.value, node->indexLocation);
        return true;
    }

    bool visit(AstExprIndexExpr* node) override
    {
        if (const auto literal = node->index->as<AstExprConstantString>())
            validateTableMember(node->expr, {literal->value.data, literal->value.size}, node->index->location);
        return true;
    }
};

// Check every input, even unreachable modules and definition files, before
// constructing Frontend. Malformed syntax fails closed for this experiment.
struct ValidatedSource
{
    std::string text;
    bool ecsRoot = false;
    bool signalsRoot = false;
};

ValidatedSource validate(const std::string& module, const std::string& source, bool definition, Json& diagnostics)
{
    Allocator allocator;
    AstNameTable names(allocator);
    ParseOptions options;
    options.allowDeclarationSyntax = definition;
    ParseResult result = Parser::parse(source.data(), source.size(), names, allocator, options);
    for (const ParseError& error : result.errors)
        diagnostics.push_back(diagnostic(module, "syntax", error.getLocation(), error.getMessage()));
    if (!result.errors.empty())
        return {source};

    const size_t before = diagnostics.size();
    Preflight visitor(module, diagnostics);
    result.root->visit(&visitor);
    ValidatedSource validated{source, visitor.ecsRoot, visitor.signalsRoot};
    if (diagnostics.size() != before || definition)
        return validated;

    // Compilation verifies non-type semantic legality (but never loads or
    // executes the resulting bytecode). The bytecode itself is discarded.
    try
    {
        BytecodeBuilder bytecode;
        compileOrThrow(bytecode, result, names);
    }
    catch (const CompileError& error)
    {
        diagnostics.push_back(diagnostic(module, "compiler", error.getLocation(), error.what()));
    }
    return validated;
}

class SnapshotResolver : public FileResolver
{
public:
    std::map<std::string, std::string> sources;
    std::map<std::pair<std::string, std::string>, std::string> edges;

    std::optional<SourceCode> readSource(const ModuleName& name) override
    {
        const auto it = sources.find(name);
        if (it == sources.end())
            return std::nullopt;
        return SourceCode{it->second, SourceCode::Module};
    }

    std::optional<ModuleInfo> resolveModule(const ModuleInfo* context, AstExpr* expression, const TypeCheckLimits&) override
    {
        if (!context)
            return std::nullopt;
        const auto literal = expression->as<AstExprConstantString>();
        if (!literal)
            return std::nullopt;
        const auto it = edges.find({context->name, std::string(literal->value.data, literal->value.size)});
        if (it == edges.end() || !sources.count(it->second))
            return std::nullopt;
        return ModuleInfo{it->second};
    }
};

// Use the upstream global scope/type table (the LSP has a similar
// disabledGlobals facility). This demonstrates typed environment control,
// not an assertion that deleting a signature enforces runtime validity.
void restrictGlobals(GlobalTypes& globals)
{
    unfreeze(globals.globalTypes);
    for (const char* name : {"buffer", "vector", "typeof", "bit32"})
    {
        const AstName symbol = globals.globalNames.names->get(name);
        if (symbol.value)
            globals.globalScope->bindings.erase(symbol);
    }
    if (auto table = getMutable<TableType>(follow(getGlobalBinding(globals, "table"))))
    {
        for (const char* name : {"freeze", "isfrozen", "clone", "create", "clear", "find"})
            table->props.erase(name);
    }
    freeze(globals.globalTypes);
}

struct UsageFacts : AstVisitor
{
    Json values = Json::array();
    Json types = Json::array();

    bool visit(AstType*) override
    {
        return true;
    }

    bool visit(AstExprLocal* node) override
    {
        values.push_back({{"name", node->local->name.value}, {"use", span(node->location)}, {"binding", span(node->local->location)}});
        return true;
    }

    bool visit(AstTypeReference* node) override
    {
        if (node->prefix && node->prefixLocation)
            types.push_back({{"namespace", node->prefix->value}, {"name", node->name.value}, {"use", span(*node->prefixLocation)}});
        return true;
    }
};

struct Session
{
    // Destruction order matters: Frontend can reference these resolver/config
    // objects and its types; it is destroyed before both (declared last).
    SnapshotResolver resolver;
    NullConfigResolver config;
    std::string definitions;
    std::string mode;
    std::map<std::string, ValidatedSource> validated;
    Json projectionKey;
    Json projectedRequest;
    tua_domain_spike::ProjectionMapping projection;
    std::optional<uint64_t> revision;
    std::unique_ptr<Frontend> frontend;
};

SnapshotResolver resolverFrom(const Json& request)
{
    if (request.at("sources").size() > maxSources)
        throw std::runtime_error("Too many sources for experiment");
    SnapshotResolver resolver;
    for (const auto& entry : request.at("sources").items())
        resolver.sources.emplace(entry.key(), entry.value().get<std::string>());
    for (const auto& edge : request.at("edges"))
    {
        if (!resolver.edges.emplace(std::make_pair(edge.at("from").get<std::string>(), edge.at("literal").get<std::string>()), edge.at("to").get<std::string>()).second)
            throw std::runtime_error("Ambiguous snapshot edge");
    }
    return resolver;
}

std::set<std::string> changedModules(const SnapshotResolver& previous, const SnapshotResolver& next)
{
    std::set<std::string> changed;
    for (const auto& [name, source] : next.sources)
    {
        auto old = previous.sources.find(name);
        if (old == previous.sources.end() || old->second != source)
            changed.insert(name);
    }
    for (const auto& [name, _] : previous.sources)
    {
        if (!next.sources.count(name))
            changed.insert(name);
    }
    auto edgesChanged = [&changed](const auto& before, const auto& after) {
        for (const auto& [key, target] : before)
        {
            auto other = after.find(key);
            if (other == after.end() || other->second != target)
                changed.insert(key.first);
        }
    };
    edgesChanged(previous.edges, next.edges);
    edgesChanged(next.edges, previous.edges);
    return changed;
}

void adoptCachedProjection(Json& request, const Session& session)
{
    // The projection owns only a conservative domain-connected subset. The
    // rest of the new snapshot must reach the same ordinary Frontend unchanged.
    for (const auto& [module, source] : session.projectedRequest.at("sources").items())
        request["sources"][module] = source;
    request["definitions"] = session.projectedRequest.at("definitions");
    if (!session.projection.applied)
        return;
    const auto& entry = session.projection.modules.at(session.projection.entry);
    for (auto& query : request.at("queries"))
    {
        const Position original(query.at("line"), query.at("column"));
        const Position projected = tua_domain_spike::positionAt(entry.projected,
            entry.toProjected(tua_domain_spike::offset(entry.original, original)));
        query["line"] = projected.line;
        query["column"] = projected.column;
    }
}

// The source-backed prototype recognizes only lexical global domain roots
// and values propagated over explicit module edges. Both directions of the
// graph matter: e.g. an otherwise unreachable emitter can constrain listeners
// importing the same bus. Keep entire connected components containing roots,
// so imported schema aliases and nested re-exports are never dropped. This is
// a conservative isolation bound, not a full per-event invalidation index.
Json projectionInput(const Json& request, const SnapshotResolver& resolver,
    const std::map<std::string, ValidatedSource>& validated, const std::string& mode)
{
    std::set<std::string> selected;
    std::vector<std::string> pending;
    std::map<std::string, std::vector<std::string>> adjacent;
    for (const auto& [key, target] : resolver.edges)
    {
        if (resolver.sources.count(key.first) && resolver.sources.count(target))
        {
            adjacent[key.first].push_back(target);
            adjacent[target].push_back(key.first);
        }
    }
    auto add = [&](const std::string& module) {
        if (selected.insert(module).second)
            pending.push_back(module);
    };
    for (const auto& [module, source] : resolver.sources)
    {
        // Keep the prototype's reserved-name check for all authored sources,
        // including disconnected modules omitted from domain extraction.
        if (source.find(tua_domain_spike::prefix) != std::string::npos)
            throw std::runtime_error("Authored source collides with reserved domain experiment names");
        const auto& facts = validated.at("authored:" + module);
        if ((mode == "ecs-context" && facts.ecsRoot) || (mode == "signals-context" && facts.signalsRoot))
            add(module);
    }
    for (size_t i = 0; i < pending.size(); ++i)
        for (const auto& neighbor : adjacent[pending[i]])
            add(neighbor);

    // The entry is also needed for exact query mapping. A root-free component
    // has no recognized domain facts; include just this unchanged entry file.
    const auto entry = request.at("entry").get<std::string>();
    if (!resolver.sources.count(entry))
        throw std::runtime_error("Entry source unavailable");
    selected.insert(entry);
    Json sources = Json::object();
    for (const auto& module : selected)
        sources[module] = resolver.sources.at(module);
    Json edges = Json::array();
    for (const auto& edge : request.at("edges"))
        if (selected.count(edge.at("from").get<std::string>()) && selected.count(edge.at("to").get<std::string>()))
            edges.push_back(edge);
    return {{"domainProjection", mode}, {"entry", entry}, {"sources", std::move(sources)},
        {"edges", std::move(edges)}, {"definitions", request.at("definitions")}};
}

Json analyze(Session& session, Json request, const std::shared_ptr<FrontendCancellationToken>& cancellation)
{
    if (request.at("version") != 1)
        throw std::runtime_error("Unsupported experiment ABI version");
    const auto revision = request.at("revision").get<uint64_t>();
    Json response{{"version", 1}, {"revision", revision}, {"diagnostics", Json::array()}, {"queries", Json::array()}};
    auto& diagnostics = response.at("diagnostics");
    response["metrics"] = {{"validatedModules", 0}, {"projectionRecomputed", false}, {"frontendRebuilt", false},
        {"dirtyModules", Json::array()}, {"checkedModules", Json::array()}, {"retainedModules", 0}};
    auto& metrics = response.at("metrics");
    if (session.revision && revision < *session.revision)
    {
        response["status"] = "stale";
        return response;
    }
    session.revision = revision;
    if (cancellation->requested())
    {
        response["status"] = "cancelled";
        return response;
    }

    // Preflight cache is keyed by exact immutable bytes and role. Store only
    // current, valid inputs; deleted or malformed sources cannot retain a
    // stale validation result. The analyzer never receives unchecked input.
    std::map<std::string, ValidatedSource> validated;
    auto validateInput = [&](const std::string& key, const std::string& module, const std::string& text, bool definition) {
        auto old = session.validated.find(key);
        if (old != session.validated.end() && old->second.text == text)
        {
            validated.emplace(key, old->second);
            return;
        }
        const auto before = diagnostics.size();
        auto facts = validate(module, text, definition, diagnostics);
        metrics["validatedModules"] = metrics["validatedModules"].get<size_t>() + 1;
        if (diagnostics.size() == before)
            validated.emplace(key, std::move(facts));
    };

    auto resolver = resolverFrom(request);
    std::string definitions = request.at("definitions");
    const std::string mode = request.value("domainProjection", std::string{});
    const bool nativeEcs = mode == "native-ecs";
    if (nativeEcs)
        definitions += tua_ecs_spike::definitions;
    validateInput("authored:@host", "@host", definitions, true);
    for (const auto& [module, source] : resolver.sources)
        validateInput("authored:" + module, module, source, false);
    if (!diagnostics.empty())
    {
        session.validated = std::move(validated);
        response["status"] = "preflight-rejected";
        return response;
    }

    // The trusted source-backed domain fixture prepass is not a second
    // semantic engine. Cache exact inputs in the domain-connected subset.
    // A disconnected ordinary edit cannot force another domain extraction.
    // M2/M4 still need finer-grained per-domain invalidation within this
    // conservative graph component, where multiple roots can share imports.
    tua_domain_spike::ProjectionMapping projection;
    if (mode == "ecs-context" || mode == "signals-context")
    {
        Json key = projectionInput(request, resolver, validated, mode);
        if (session.projectionKey == key)
        {
            projection = session.projection;
            adoptCachedProjection(request, session);
        }
        else
        {
            Json projected = key;
            projected["queries"] = request.at("queries");
            tua_domain_spike::applyDomainProjection(projected, projection);
            session.projectionKey = std::move(key);
            session.projectedRequest = {{"sources", projected["sources"]}, {"definitions", projected["definitions"]}};
            session.projection = projection;
            adoptCachedProjection(request, session);
            metrics["projectionRecomputed"] = true;
        }
    }
    else
    {
        session.projectionKey = nullptr;
        session.projectedRequest = nullptr;
        session.projection = {};
    }
    if (projection.applied)
    {
        if (request.dump().size() > maxRequestBytes)
            throw std::runtime_error("Projected snapshot exceeds experiment input bound");
        auto projected = resolverFrom(request);
        definitions = request.at("definitions").get<std::string>();
        validateInput("projected:@host", "@host", definitions, true);
        for (const auto& [module, source] : projected.sources)
        {
            auto original = resolver.sources.find(module);
            if (original == resolver.sources.end() || original->second != source)
                validateInput("projected:" + module, module, source, false);
        }
        resolver = std::move(projected);
        if (!diagnostics.empty())
        {
            session.validated = std::move(validated);
            response["status"] = "preflight-rejected";
            tua_domain_spike::remapDomainProjection(response, projection);
            return response;
        }
    }
    session.validated = std::move(validated);
    if (cancellation->requested())
    {
        response["status"] = "cancelled";
        return response;
    }

    FrontendOptions options;
    options.retainFullTypeGraphs = true;
    options.moduleTimeLimitSec = 2.0;
    options.cancellationToken = cancellation;
    const auto changed = changedModules(session.resolver, resolver);
    // Removing a source drops the whole old arena in this bounded prototype,
    // ensuring arbitrarily many rename/delete edits do not retain modules.
    // Ordinary source edits dirty only the upstream dependency closure.
    bool removed = std::any_of(session.resolver.sources.begin(), session.resolver.sources.end(),
        [&](const auto& item) { return !resolver.sources.count(item.first); });
    const bool rebuild = !session.frontend || removed || session.definitions != definitions || session.mode != mode;
    if (rebuild)
    {
        session.frontend.reset();
        session.resolver = std::move(resolver);
        session.config.defaultConfig.mode = Mode::Strict;
        session.definitions = definitions;
        session.mode = mode;
        session.frontend = std::make_unique<Frontend>(&session.resolver, &session.config, options);
        auto& frontend = *session.frontend;
        registerBuiltinGlobals(frontend, frontend.globals);
        unfreeze(frontend.globals.globalTypes);
        auto loaded = frontend.loadDefinitionFile(frontend.globals, frontend.globals.globalScope, definitions, "@host", true);
        if (!loaded.success)
        {
            if (loaded.module)
                for (const auto& error : loaded.module->errors)
                    diagnostics.push_back(diagnostic("@host", "definition", error.location, toString(error)));
            session.frontend.reset();
            response["status"] = "definition-rejected";
            tua_domain_spike::remapDomainProjection(response, projection);
            return response;
        }
        if (nativeEcs)
        {
            unfreeze(frontend.globals.globalTypes);
            tua_ecs_spike::registerHooks(frontend.globals);
        }
        restrictGlobals(frontend.globals);
    }
    else
    {
        // Existing resolver object stays at the same address; update only its
        // immutable source values and explicit edges, then dirty changed IDs.
        session.resolver = std::move(resolver);
        for (const auto& module : changed)
            session.frontend->markDirty(module);
    }
    metrics["frontendRebuilt"] = rebuild;
    metrics["dirtyModules"] = changed;
    auto& frontend = *session.frontend;
    frontend.options.cancellationToken = cancellation;
    const std::string entry = request.at("entry");
    if (!session.resolver.sources.count(entry))
        throw std::runtime_error("Entry source unavailable");
    options.customModuleCheck = [&](const SourceModule& source, const Module&) {
        metrics["checkedModules"].push_back(source.name);
    };
    auto checked = frontend.check(entry, options);
    if (cancellation->requested())
    {
        session.frontend.reset();
        response["status"] = "cancelled";
        return response;
    }
    if (!checked.timeoutHits.empty())
    {
        session.frontend.reset();
        response["status"] = "timeout";
        return response;
    }
    // Frontend::check returns only newly checked modules on a dirty build.
    // Reuse the upstream accumulated diagnostics to include cached dependency
    // errors too, rather than dropping them on an unrelated importer edit.
    auto accumulated = frontend.getCheckResult(entry, true);
    if (!accumulated)
        throw std::runtime_error("Missing accumulated upstream check result");
    for (const auto& error : accumulated->errors)
        diagnostics.push_back(diagnostic(error.moduleName, "type", error.location, toString(error)));
    metrics["retainedModules"] = frontend.sourceModules.size();

    auto module = frontend.moduleResolver.getModule(entry);
    SourceModule* source = frontend.getSourceModule(entry);
    if (!module || !source)
        throw std::runtime_error("No checked entry module");
    UsageFacts usage;
    source->root->visit(&usage);
    response["valueUses"] = std::move(usage.values);
    response["typeUses"] = std::move(usage.types);
    response["imports"] = module->getModuleScope()->importedModules;
    for (const auto& query : request.at("queries"))
    {
        Position position(query.at("line"), query.at("column"));
        Json result{{"id", query.at("id")}, {"type", nullptr}, {"binding", nullptr}, {"completions", Json::object()}};
        if (auto type = findTypeAtPosition(*module, *source, position))
            result["type"] = toString(*type);
        if (auto binding = findBindingAtPosition(*module, *source, position))
            result["binding"] = {{"type", toString(binding->typeId)}, {"span", span(binding->location)}};
        if (query.value("complete", false))
        {
            auto items = autocomplete(frontend, entry, position, {});
            for (const auto& [name, item] : items.entryMap)
                result["completions"][name] = item.type ? Json(toString(*item.type)) : Json(nullptr);
        }
        response["queries"].push_back(std::move(result));
    }
    if (cancellation->requested())
    {
        session.frontend.reset();
        response["status"] = "cancelled";
        response["diagnostics"] = Json::array();
        response["queries"] = Json::array();
        response.erase("valueUses");
        response.erase("typeUses");
        response.erase("imports");
        return response;
    }
    response["status"] = "checked";
    tua_domain_spike::remapDomainProjection(response, projection);
    return response;
}

std::string call(Session& session, const char* input, size_t length, const std::shared_ptr<FrontendCancellationToken>& cancellation)
{
    try
    {
        if (!input || length > maxRequestBytes)
            throw std::runtime_error("Input exceeds experiment request bound");
        static std::once_flag flags;
        std::call_once(flags, [] { FFlag::LuauSolverV2.value = true; });
        auto request = Json::parse(input, input + length);
        const bool includeMetrics = request.value("metrics", false);
        auto response = analyze(session, std::move(request), cancellation);
        if (!includeMetrics)
            response.erase("metrics");
        return response.dump();
    }
    catch (const std::exception& error)
    {
        session.frontend.reset();
        return Json{{"version", 1}, {"status", "adapter-error"}, {"message", error.what()}}.dump();
    }
}
} // namespace

// Versioned, owned C ABI. No pointer into a Luau arena crosses this boundary.
// Cancellation handle is retained by the caller until the call returns.
extern "C" void* tua_luau_spike_cancellation_new()
{
    try
    {
        return new std::shared_ptr<FrontendCancellationToken>(std::make_shared<FrontendCancellationToken>());
    }
    catch (...)
    {
        return nullptr;
    }
}

extern "C" void tua_luau_spike_cancel(void* handle)
{
    (*static_cast<std::shared_ptr<FrontendCancellationToken>*>(handle))->cancel();
}

extern "C" void tua_luau_spike_cancellation_free(void* handle)
{
    delete static_cast<std::shared_ptr<FrontendCancellationToken>*>(handle);
}

extern "C" void* tua_luau_spike_session_new()
{
    try { return new Session; }
    catch (...) { return nullptr; }
}

extern "C" void tua_luau_spike_session_free(void* session)
{
    delete static_cast<Session*>(session);
}

extern "C" char* tua_luau_spike_session_analyze(void* session, const char* input, size_t length, void* handle)
{
    if (!handle || !session)
        return nullptr;
    try
    {
        const auto result = call(*static_cast<Session*>(session), input, length, *static_cast<std::shared_ptr<FrontendCancellationToken>*>(handle));
        auto output = std::make_unique<char[]>(result.size() + 1);
        std::memcpy(output.get(), result.c_str(), result.size() + 1);
        return output.release();
    }
    catch (...)
    {
        return nullptr;
    }
}

extern "C" char* tua_luau_spike_analyze(const char* input, size_t length, void* handle)
{
    // One-shot reference path for simple contract tests. The shared core and
    // persistent worker reuse a session instead.
    try
    {
        Session session;
        return tua_luau_spike_session_analyze(&session, input, length, handle);
    }
    catch (...) { return nullptr; }
}

extern "C" void tua_luau_spike_free(char* result)
{
    delete[] result;
}

#ifdef TUA_LUAU_SPIKE_WORKER
// A persistent worker comparison using the same in-memory adapter. This is
// an experiment protocol, not a production transport: compare overhead and
// crash isolation, do not expose it as an unrestricted project service.
int main()
{
    Session session;
    std::string line;
    while (std::getline(std::cin, line))
        std::cout << call(session, line.data(), line.size(), std::make_shared<FrontendCancellationToken>()) << std::endl;
}
#endif
