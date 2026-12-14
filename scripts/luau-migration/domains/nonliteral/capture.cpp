// M1-only proof: a resolved emitter's real Luau type becomes a type-only
// dependency of a resolved listener. The existing frontend solves both once.
// The caller supplies the two source-backed domain operation identities;
// this does not replace Tua's signal index or implement expression typing.
#include "../projection.hpp"

#include <iostream>
#include <queue>

using namespace Luau;
using namespace tua_domain_spike;

extern "C" void* tua_luau_spike_session_new();
extern "C" void tua_luau_spike_session_free(void*);
extern "C" void* tua_luau_spike_cancellation_new();
extern "C" void tua_luau_spike_cancellation_free(void*);
extern "C" char* tua_luau_spike_session_analyze(void*, const char*, size_t, void*);
extern "C" void tua_luau_spike_free(char*);

namespace
{
constexpr const char* capturePrefix = "__TuaM1Capture";
constexpr const char* namespaceName = "__TuaM1CaptureEmitter";
constexpr const char* contractEdge = "@tua-m1-analysis-signal-contract";

struct Site
{
    Location statement;
    Location receiver;
    Location afterReceiverThroughOpen;
    std::vector<Location> arguments;
    std::string event;
};

// Use the original pinned AST for trusted ranges, and check the supplied
// resolved site is a standalone top-level call on a local receiver. This
// experiment is limited to static top-level emitter/listener contracts.
Site locate(const std::string& original, const Json& identity, const std::string& method)
{
    Allocator allocator;
    AstNameTable names(allocator);
    ParseResult parsed = Parser::parse(original.data(), original.size(), names, allocator);
    if (!parsed.errors.empty())
        throw std::runtime_error("Capture requires preflighted, complete source");
    Position anchor(identity.at("line"), identity.at("column"));
    for (auto statement : parsed.root->body)
    {
        if (statement->location.begin != anchor)
            continue;
        auto expression = statement->as<AstStatExpr>();
        auto call = expression ? expression->expr->as<AstExprCall>() : nullptr;
        auto member = call ? call->func->as<AstExprIndexName>() : nullptr;
        if (!member || !call->self || method != member->index.value || !member->expr->is<AstExprLocal>() ||
            call->args.size < 2 || call->args.size > 16)
            throw std::runtime_error("Captured operation is not a supported resolved call");
        auto event = literal(call->args.data[0]);
        if (!event || *event != identity.at("event").get<std::string>())
            throw std::runtime_error("Captured event disagrees with resolved site");
        if (method == "on" && (call->args.size != 2 || !call->args.data[1]->is<AstExprFunction>()))
            throw std::runtime_error("Capture listener requires a direct inline callback");
        const size_t afterOpen = offset(original, call->argLocation.begin);
        if (afterOpen == 0 || original[afterOpen - 1] != '(')
            throw std::runtime_error("Capture call must have parenthesized arguments");
        Site site{statement->location, member->expr->location,
            Location(member->opPosition, positionAt(original, afterOpen)), {}, *event};
        for (size_t i = 1; i < call->args.size; ++i)
            site.arguments.push_back(call->args.data[i]->location);
        return site;
    }
    throw std::runtime_error("No captured signal operation at resolved source anchor");
}

std::string authoredText(const std::string& original, const Location& location)
{
    size_t begin = offset(original, location.begin);
    size_t end = offset(original, location.end);
    if (end < begin || !boundary(original, begin) || !boundary(original, end))
        throw std::runtime_error("Invalid capture source span");
    return original.substr(begin, end - begin);
}

bool reaches(const Json& edges, const std::string& start, const std::string& end)
{
    std::set<std::string> visited;
    std::queue<std::string> pending;
    pending.push(start);
    while (!pending.empty())
    {
        std::string module = pending.front();
        pending.pop();
        if (module == end)
            return true;
        if (!visited.insert(module).second)
            continue;
        for (const auto& edge : edges)
            if (edge.at("from") == module)
                pending.push(edge.at("to").get<std::string>());
    }
    return false;
}

void insertCallProjection(ProjectedSource& source, const Site& site,
    const std::string& declarations, const std::string& selector)
{
    const Position begin = site.receiver.begin;
    if (site.statement.begin != begin)
        throw std::runtime_error("Signal capture must begin at statement anchor");
    source.replace(Location(begin, begin), declarations + selector + "(");
    source.replace(site.afterReceiverThroughOpen, ", ");
}

void mapQueries(Json& request, const Json& originalQueries, const ProjectionMapping& mapping)
{
    const auto& consumer = mapping.modules.at(mapping.entry);
    request["queries"] = originalQueries;
    for (auto& query : request["queries"])
    {
        const Position position(query.at("line"), query.at("column"));
        const auto projected = positionAt(consumer.projected, consumer.toProjected(offset(consumer.original, position)));
        query["line"] = projected.line;
        query["column"] = projected.column;
    }
}

void project(Json& request, ProjectionMapping& mapping)
{
    // Target site identity is an explicit input from the hypothetical shared
    // resolved domain index. No lexical spelling search invents a bus ID.
    const auto authored = request;
    const auto emitter = authored.at("capture").at("emitter");
    const auto listener = authored.at("capture").at("listener");
    const auto producerModule = emitter.at("module").get<std::string>();
    const auto consumerModule = listener.at("module").get<std::string>();
    if (producerModule == consumerModule || reaches(authored.at("edges"), producerModule, consumerModule))
        throw std::runtime_error("Synthetic event type dependency would create a cycle");
    if (authored.at("entry") != consumerModule)
        throw std::runtime_error("Capture proof queries the resolved listener module");
    if (emitter.at("busIdentity") != listener.at("busIdentity"))
        throw std::runtime_error("Capture sites disagree on resolved bus identity");
    for (const auto& file : authored.at("sources").items())
    {
        const auto source = file.value().get<std::string>();
        if (source.find(capturePrefix) != std::string::npos || source.find(contractEdge) != std::string::npos)
            throw std::runtime_error("Authored source collides with capture names");
    }

    // Reuse the already-qualified static bus/declaration projection and its
    // source maps. The unresolved nonliteral event is supplemented here.
    applyDomainProjection(request, mapping);
    if (!mapping.applied)
        throw std::runtime_error("No resolved domain projection");
    auto& producer = mapping.modules.at(producerModule);
    auto& consumer = mapping.modules.at(consumerModule);
    Site emission = locate(producer.original, emitter, "emit");
    Site subscription = locate(consumer.original, listener, "on");
    if (emission.event != subscription.event)
        throw std::runtime_error("Capture event names differ");

    std::string emitterDeclarations = "export type __TuaM1CaptureReceiver = typeof(" +
        authoredText(producer.original, emission.receiver) + ")\n";
    std::vector<std::string> consumerArgs, parameters;
    for (size_t i = 0; i < emission.arguments.size(); ++i)
    {
        const std::string alias = std::string(capturePrefix) + "Arg" + std::to_string(i);
        emitterDeclarations += "export type " + alias + " = typeof(" +
            authoredText(producer.original, emission.arguments[i]) + ")\n";
        consumerArgs.push_back(std::string(namespaceName) + "." + alias);
        parameters.push_back(std::string(capturePrefix) + "Value" + std::to_string(i) + ": " + alias);
    }
    const std::string emitterSelector = std::string(capturePrefix) + "Emit";
    emitterDeclarations += "local function " + emitterSelector +
        "(__TuaM1CaptureBus: __TuaM1CaptureReceiver, __TuaM1CaptureEvent: " +
        quote(emission.event) + ", " + join(parameters, ", ") + ")\nend\n";
    insertCallProjection(producer, emission, emitterDeclarations, emitterSelector);

    const std::string listenerSelector = std::string(capturePrefix) + "Listen";
    const std::string handler = "(" + join(consumerArgs, ", ") + ") -> ()";
    const std::string listenerDeclarations = std::string("local ") + namespaceName +
        " = require(" + quote(contractEdge) + ")\nlocal function " +
        listenerSelector + "(__TuaM1CaptureBus: " + namespaceName +
        ".__TuaM1CaptureReceiver, __TuaM1CaptureEvent: " + quote(subscription.event) +
        ", __TuaM1CaptureHandler: " + handler + ")\n  return __TuaM1CaptureHandler\nend\n";
    insertCallProjection(consumer, subscription, listenerDeclarations, listenerSelector);

    // Compose edits in original coordinates, revalidate all boundaries and
    // map author-facing query/diagnostic positions using the existing mapper.
    size_t totalBytes = 0;
    size_t totalEdits = 0;
    for (auto& [module, source] : mapping.modules)
    {
        source.projected.clear();
        source.finish();
        totalBytes += source.projected.size();
        totalEdits += source.edits.size();
        if (totalBytes > 2 * 1024 * 1024 || totalEdits > 4096)
            throw std::runtime_error("Capture projection exceeds bounded experiment");
        request["sources"][module] = source.projected;
    }
    mapping.stats["projectedBytes"] = totalBytes;
    mapping.stats["sourceEdits"] = totalEdits;
    mapQueries(request, authored.at("queries"), mapping);
    request["edges"].push_back({{"from", consumerModule}, {"literal", contractEdge}, {"to", producerModule}});
    // Send exactly one projected snapshot to the same native session; do not
    // recursively run domain projection on generated names or check twice.
    request.erase("domainProjection");
    request.erase("capture");
    request["metrics"] = true;
}

struct ProjectionCache
{
    Json key;
    Json snapshot;
    ProjectionMapping mapping;

    bool apply(Json& request)
    {
        Json nextKey = request;
        nextKey.erase("revision");
        nextKey.erase("queries");
        nextKey.erase("metrics");
        if (nextKey == key)
        {
            const Json revision = request.at("revision");
            const Json queries = request.at("queries");
            request = snapshot;
            request["revision"] = revision;
            mapQueries(request, queries, mapping);
            return false;
        }
        ProjectionMapping nextMapping;
        project(request, nextMapping);
        key = std::move(nextKey);
        snapshot = request;
        mapping = std::move(nextMapping);
        return true;
    }
};

bool synthetic(const std::string& name)
{
    return name.find(capturePrefix) == 0 || name.find(prefix) == 0;
}

Json filteredResult(Json response, const ProjectionMapping& mapping)
{
    if (!response.contains("diagnostics"))
        return response;
    remapDomainProjection(response, mapping);
    size_t typeUses = 0;
    size_t valueUses = 0;
    if (response.contains("imports"))
        response["imports"].erase(namespaceName);
    for (const char* field : {"valueUses", "typeUses"})
    {
        if (!response.contains(field))
            continue;
        Json authored = Json::array();
        for (auto& use : response[field])
        {
            const std::string name = use.at(std::string(field) == "valueUses" ? "name" : "namespace");
            if (name == namespaceName)
            {
                if (std::string(field) == "valueUses")
                    ++valueUses;
                else
                    ++typeUses;
            }
            if (!synthetic(name))
                authored.push_back(std::move(use));
        }
        response[field] = std::move(authored);
    }
    if (response.contains("queries"))
    {
        for (auto& query : response["queries"])
        {
            if (query.contains("completions"))
            {
                for (auto it = query["completions"].begin(); it != query["completions"].end();)
                {
                    if (synthetic(it.key()))
                        it = query["completions"].erase(it);
                    else
                        ++it;
                }
            }
        }
    }
    response["capture"] = {{"syntheticNamespaceTypeUses", typeUses}, {"syntheticNamespaceValueUses", valueUses}};
    return response;
}
} // namespace

int main()
{
    auto session = std::unique_ptr<void, decltype(&tua_luau_spike_session_free)>(
        tua_luau_spike_session_new(), tua_luau_spike_session_free);
    if (!session)
        return 1;
    ProjectionCache cache;
    std::string line;
    while (std::getline(std::cin, line))
    {
        try
        {
            if (line.size() > 1024 * 1024)
                throw std::runtime_error("Capture request exceeds experiment bound");
            auto request = Json::parse(line);
            bool recomputed = cache.apply(request);
            std::string data = request.dump();
            auto cancellation = std::unique_ptr<void, decltype(&tua_luau_spike_cancellation_free)>(
                tua_luau_spike_cancellation_new(), tua_luau_spike_cancellation_free);
            if (!cancellation)
                throw std::runtime_error("Unable to allocate cancellation handle");
            auto result = std::unique_ptr<char, decltype(&tua_luau_spike_free)>(
                tua_luau_spike_session_analyze(session.get(), data.data(), data.size(), cancellation.get()), tua_luau_spike_free);
            if (!result)
                throw std::runtime_error("No owned analyzer result");
            auto response = filteredResult(Json::parse(result.get()), cache.mapping);
            response["capture"]["projectionRecomputed"] = recomputed;
            std::cout << response.dump() << std::endl;
        }
        catch (const std::exception& error)
        {
            std::cout << Json{{"status", "capture-rejected"}, {"message", error.what()}}.dump() << std::endl;
        }
    }
}
