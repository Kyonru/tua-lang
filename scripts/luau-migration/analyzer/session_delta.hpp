// Owned, revisioned M2 wire snapshot. This adapter never discovers files;
// its only module IDs and resolution edges are supplied by the shared host.
#pragma once

#include "authored_expression.hpp"
#include <nlohmann/json.hpp>

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <map>
#include <memory>
#include <optional>
#include <set>
#include <stdexcept>
#include <string>
#include <utility>

namespace tua_luau_boundary
{
using Json = nlohmann::json;
constexpr size_t maxDeltaBytes = 32 * 1024 * 1024;
constexpr size_t maxSnapshotBytes = 32 * 1024 * 1024;
constexpr size_t maxSourceBytes = 1024 * 1024;
constexpr size_t maxDefinitionBytes = 8 * 1024 * 1024;
constexpr size_t maxResponseBytes = 64 * 1024 * 1024;
constexpr size_t maxSources = 4096;
constexpr size_t maxEdges = 131072;
constexpr size_t maxQueries = 64;
constexpr size_t maxIdentifierBytes = 4096;

struct Source
{
    uint64_t version;
    std::string role;
    bool associatedLua;
    // A transactional copy of the path/version index shares unchanged authored
    // bytes. Only changed sources allocate a new owned text.
    std::shared_ptr<const std::string> text;
    std::shared_ptr<const Json> generatedDataInsertions;
};

struct DeltaSession
{
    std::optional<uint64_t> revision;
    // Independent of client revision: cancellation after publication must
    // never reuse a prepared analyzer snapshot from different input bytes.
    uint64_t contentGeneration = 0;
    std::map<std::string, Source> sources;
    std::map<std::pair<std::string, std::string>, std::string> edges;
    std::set<std::pair<std::string, std::string>> runtimeRequireEdges;
    std::string definitions;
    std::string strictness;
    Json moduleStrictness = Json::object();
    Json diagnosticPolicy = Json::object();
    Json moduleDiagnosticPolicies = Json::object();
    Json nativeDomains = Json::array();
    std::string domainProjection;
    Json hostEnvironment = nullptr;
    std::set<std::string> runtimeOutputModules;
    Json shaderAssets = nullptr;
    Json i18nCatalog = nullptr;
};

inline Json revisionValue(std::optional<uint64_t> revision)
{
    return revision ? Json(*revision) : Json(nullptr);
}

inline Json outcome(const DeltaSession& session, uint64_t revision, const char* status)
{
    return {{"version", 2}, {"revision", revision}, {"acceptedRevision", revisionValue(session.revision)},
        {"status", status}, {"diagnostics", Json::array()}, {"queries", Json::array()}};
}

inline std::string identifier(const Json& item)
{
    const auto value = item.get<std::string>();
    if (value.empty() || value.size() > maxIdentifierBytes || value.find('\0') != std::string::npos)
        throw std::runtime_error("Invalid module ID or require literal");
    return value;
}

inline uint64_t unsignedInteger(const Json& item)
{
    if (!item.is_number_unsigned())
        throw std::runtime_error("Expected an unsigned integer");
    return item.get<uint64_t>();
}

inline void validateQueries(const Json& queries)
{
    if (!queries.is_array() || queries.size() > maxQueries)
        throw std::runtime_error("Too many semantic queries");
    std::set<std::string> ids;
    for (const auto& query : queries)
    {
        if (!ids.insert(identifier(query.at("id"))).second)
            throw std::runtime_error("Duplicate query ID");
        if (unsignedInteger(query.at("line")) > UINT32_MAX || unsignedInteger(query.at("column")) > UINT32_MAX)
            throw std::runtime_error("Query position exceeds upstream bounds");
        if (!query.at("complete").is_boolean() || query.contains("authoredAnnotationType"))
            throw std::runtime_error("Invalid query operation");
        if (query.contains("operation"))
        {
            const std::string operation = identifier(query.at("operation"));
            if (operation != "definition" && operation != "type-definition" && operation != "implementation" && operation != "signature" &&
                operation != "references" && operation != "prepare-rename" && operation != "rename" &&
                operation != "document-symbols" && operation != "folding-ranges" && operation != "selection-range" && operation != "inlay-hints" &&
                operation != "semantic-tokens" && operation != "document-highlights" &&
                operation != "call-hierarchy-prepare" && operation != "call-hierarchy-incoming" &&
                operation != "call-hierarchy-outgoing" && operation != "code-actions" && operation != "signal-graph" && operation != "audio-graph" &&
                operation != "object-pool-graph" && operation != "ecs-graph" &&
                operation != "explain-type" && operation != "code-lenses" && operation != "model-facts" && operation != "module-exports" && operation != "type-imports" && operation != "value-imports" && operation != "i18n-uses" && operation != "asset-project" && operation != "inspect" && operation != "dialogue-registry" && operation != "emission-annotations")
                throw std::runtime_error("Unknown editor query operation");
            if (query.contains("range"))
            {
                if (operation != "inlay-hints" && operation != "semantic-tokens" && operation != "code-actions")
                    throw std::runtime_error("Unexpected editor query range");
                const Json& range = query.at("range");
                const auto readPosition = [](const Json& value) {
                    if (!value.is_array() || value.size() != 2)
                        throw std::runtime_error("Invalid editor query range position");
                    auto line = unsignedInteger(value.at(0));
                    auto column = unsignedInteger(value.at(1));
                    if (line > UINT32_MAX || column > UINT32_MAX)
                        throw std::runtime_error("Editor query range exceeds upstream bounds");
                    return std::pair<uint64_t, uint64_t>{line, column};
                };
                if (readPosition(range.at("end")) < readPosition(range.at("start")))
                    throw std::runtime_error("Reversed editor query range");
            }
            if (operation == "type-imports" || operation == "value-imports")
            {
                const auto& candidates = query.at("importCandidates");
                if (!candidates.is_array() || candidates.empty() || candidates.size() > 16 || query.at("complete").get<bool>())
                    throw std::runtime_error("Invalid import candidate bound");
                std::set<std::pair<std::string, std::string>> unique;
                for (const auto& candidate : candidates)
                {
                    const auto module = identifier(candidate.at("module"));
                    const auto name = identifier(candidate.at("name"));
                    if (name.size() > 1024 || !unique.emplace(module, name).second)
                        throw std::runtime_error("Invalid import candidate identity");
                }
            }
            else if (query.contains("importCandidates"))
                throw std::runtime_error("Unexpected import candidate options");
            if (operation == "references")
            {
                if (!query.contains("includeDeclaration") || !query.at("includeDeclaration").is_boolean() || query.contains("newName"))
                    throw std::runtime_error("Invalid reference query options");
            }
            else if (operation == "rename")
            {
                if (query.contains("includeDeclaration") || !query.contains("newName") || identifier(query.at("newName")).size() > 1024)
                    throw std::runtime_error("Invalid rename query options");
            }
            else if (query.contains("includeDeclaration") || query.contains("newName"))
                throw std::runtime_error("Unexpected editor query options");
        }
        else if (query.contains("includeDeclaration") || query.contains("newName") || query.contains("range") || query.contains("importCandidates"))
            throw std::runtime_error("Editor query options require an operation");
    }
}

inline void updateSettings(DeltaSession& next, const Json& request, bool initial)
{
    for (const char* key : {"definitions", "strictness", "moduleStrictness", "nativeDomains", "domainProjection"})
        if (initial && !request.contains(key))
            throw std::runtime_error(std::string("Missing initial setting: ") + key);
    if (request.contains("definitions"))
    {
        next.definitions = request.at("definitions").get<std::string>();
        if (next.definitions.size() > maxDefinitionBytes)
            throw std::runtime_error("Definition input exceeds bound");
    }
    if (request.contains("strictness"))
    {
        next.strictness = request.at("strictness").get<std::string>();
        if (next.strictness != "strict" && next.strictness != "nonstrict" && next.strictness != "nocheck")
            throw std::runtime_error("Unsupported Luau strictness");
    }
    if (request.contains("moduleStrictness"))
    {
        const auto& modes = request.at("moduleStrictness");
        if (!modes.is_object() || modes.size() > maxSources)
            throw std::runtime_error("Invalid module strictness settings");
        for (const auto& [module, value] : modes.items())
        {
            const auto mode = value.get<std::string>();
            if (!next.sources.count(module) || (mode != "strict" && mode != "nonstrict" && mode != "nocheck"))
                throw std::runtime_error("Invalid module strictness");
        }
        next.moduleStrictness = modes;
    }
    for (const auto& [module, value] : next.moduleStrictness.items())
        if (!next.sources.count(module))
            throw std::runtime_error("Module strictness references removed source");
    auto validatePolicy = [&](const Json& policy) {
        if (!policy.is_object())
            throw std::runtime_error("Invalid diagnostic policy");
        if (policy.contains("enabled")) unsignedInteger(policy.at("enabled"));
        if (policy.contains("fatal")) unsignedInteger(policy.at("fatal"));
        if (policy.contains("typeErrors")) policy.at("typeErrors").get<bool>();
        if (policy.contains("lintErrors")) policy.at("lintErrors").get<bool>();
        if (policy.contains("assignmentLints"))
        {
            const auto selection = identifier(policy.at("assignmentLints"));
            if (selection != "assignments" && selection != "declarations")
                throw std::runtime_error("Invalid assignment lint selection");
        }
        if (policy.contains("sourceLints"))
        {
            const auto& lints = policy.at("sourceLints");
            if (!lints.is_object())
                throw std::runtime_error("Invalid optional source lint policy");
            if (lints.contains("maxCyclomaticComplexity")) unsignedInteger(lints.at("maxCyclomaticComplexity"));
            for (const char* name : {"divideByZero", "almostSwapped", "mixedTables", "uncalledLocalFunctions", "unusedAssignments"})
                if (lints.contains(name)) lints.at(name).get<bool>();
        }
        if (policy.contains("globals"))
        {
            const auto& globals = policy.at("globals");
            if (!globals.is_array() || globals.size() > maxSources)
                throw std::runtime_error("Invalid dynamic global list");
            for (const auto& name : globals)
                identifier(name);
        }
    };
    if (request.contains("diagnosticPolicy"))
    {
        validatePolicy(request.at("diagnosticPolicy"));
        next.diagnosticPolicy = request.at("diagnosticPolicy");
    }
    if (request.contains("moduleDiagnosticPolicies"))
    {
        const auto& policies = request.at("moduleDiagnosticPolicies");
        if (!policies.is_object() || policies.size() > maxSources)
            throw std::runtime_error("Invalid module diagnostic policies");
        for (const auto& [module, policy] : policies.items())
            validatePolicy(policy);
        next.moduleDiagnosticPolicies = policies;
    }
    for (const auto& [module, policy] : next.moduleDiagnosticPolicies.items())
        if (!next.sources.count(module))
            throw std::runtime_error("Diagnostic policy references removed source");
    if (request.contains("nativeDomains"))
    {
        const auto& domains = request.at("nativeDomains");
        if (!domains.is_array() || domains.size() > 64)
            throw std::runtime_error("Invalid native domain selection");
        std::set<std::string> unique;
        for (const auto& item : domains)
            if (!unique.insert(identifier(item)).second)
                throw std::runtime_error("Duplicate native domain");
        next.nativeDomains = domains;
    }
    if (request.contains("hostEnvironment"))
    {
        const auto& env = request.at("hostEnvironment");
        if (!env.is_null() && (!env.is_object() || env.dump().size() > maxDefinitionBytes))
            throw std::runtime_error("Invalid host environment");
        next.hostEnvironment = env;
    }
    if (request.contains("runtimeOutputModules"))
    {
        const auto& output = request.at("runtimeOutputModules");
        if (!output.is_array() || output.size() > maxSources)
            throw std::runtime_error("Invalid runtime output module scope");
        next.runtimeOutputModules.clear();
        for (const auto& item : output)
            if (!next.runtimeOutputModules.insert(identifier(item)).second)
                throw std::runtime_error("Duplicate runtime output module");
    }
    for (const auto& module : next.runtimeOutputModules)
    {
        const auto source = next.sources.find(module);
        if (source == next.sources.end() || source->second.role != "authored" ||
            (!source->second.associatedLua && !tua_source::stockLuaPath(module)))
            throw std::runtime_error("Runtime output scope references ineligible source");
    }
    if (request.contains("shaderAssets"))
    {
        const auto& assets = request.at("shaderAssets");
        if (!assets.is_null() && (!assets.is_object() || assets.size() > 1024 ||
            assets.dump().size() > maxSnapshotBytes / 2))
            throw std::runtime_error("Invalid shader asset metadata");
        if (!assets.is_null())
            for (const auto& [literal, asset] : assets.items())
            {
                identifier(Json(literal));
                identifier(asset.at("id"));
                if (const auto site = asset.value("inlineSite", Json(nullptr)); !site.is_null())
                {
                    const auto name = identifier(site.at("module"));
                    if (!next.sources.count(name) || next.sources.at(name).role != "authored" ||
                        site.at("literal").get_ref<const std::string&>().size() > maxSourceBytes)
                        throw std::runtime_error("Invalid shader inline source identity");
                }
            }
        next.shaderAssets = assets;
    }
    if (request.contains("i18nCatalog"))
    {
        const auto& catalog = request.at("i18nCatalog");
        if (!catalog.is_null() && (!catalog.is_object() || !catalog.contains("keys") || !catalog.contains("locales") ||
            catalog.dump().size() > maxSnapshotBytes / 2))
            throw std::runtime_error("Invalid I18n catalog metadata");
        next.i18nCatalog = catalog;
    }
    // Removing an inline site must update its retained metadata in the same
    // transaction, not leave a stale origin pointing into a removed module.
    if (!next.shaderAssets.is_null())
        for (const auto& [literal, asset] : next.shaderAssets.items())
            if (const auto site = asset.value("inlineSite", Json(nullptr)); !site.is_null() &&
                !next.sources.count(site.at("module").get<std::string>()))
                throw std::runtime_error("Shader metadata references removed source");
    if (request.contains("domainProjection"))
    {
        next.domainProjection = request.at("domainProjection").get<std::string>();
        if (next.domainProjection.size() > maxIdentifierBytes)
            throw std::runtime_error("Invalid domain projection setting");
    }
}

inline void applyChanges(DeltaSession& next, const Json& request, bool initial)
{
    const auto& changed = request.at("sourceChanges");
    const auto& removed = request.at("removedSources");
    const auto& edges = request.at("edgeChanges");
    if (!changed.is_object() || changed.size() > maxSources || !removed.is_array() || removed.size() > maxSources ||
        !edges.is_array() || edges.size() > maxEdges)
        throw std::runtime_error("Delta collection exceeds bound");
    for (const auto& item : removed)
    {
        const auto module = identifier(item);
        if (changed.contains(module) || !next.sources.erase(module))
            throw std::runtime_error("Conflicting or unknown source removal");
    }
    for (const auto& [module, item] : changed.items())
    {
        identifier(Json(module));
        auto version = unsignedInteger(item.at("version"));
        auto text = item.at("text").get<std::string>();
        const auto role = item.value("role", std::string("authored"));
        if (role != "authored" && role != "luacats-interface" && role != "host-interface" && role != "dialogue-interface")
            throw std::runtime_error("Unsupported analysis source role");
        const bool associatedLua = item.value("associatedLua", false);
        if (associatedLua && role != "authored" && role != "luacats-interface")
            throw std::runtime_error("Lua file association requires an authored Lua source");
        const bool reserved = module.rfind("@tua-host-modules/", 0) == 0;
        if (reserved != (role == "host-interface"))
            throw std::runtime_error("Invalid virtual host interface identity");
        auto prior = next.sources.find(module);
        if (version == 0 || (prior != next.sources.end() && version <= prior->second.version))
            throw std::runtime_error("Non-monotonic source version");
        if (text.size() > maxSourceBytes)
            throw std::runtime_error("Source input exceeds bound");
        std::shared_ptr<const Json> generatedData;
        if (item.contains("generatedDataInsertions"))
        {
            const auto& insertions = item.at("generatedDataInsertions");
            if (role != "authored" || !insertions.is_array() || insertions.size() > maxEdges)
                throw std::runtime_error("Invalid generated data annotation source");
            size_t previous = 0;
            for (const auto& insertion : insertions)
            {
                const size_t at = unsignedInteger(insertion.at("at"));
                const auto& annotation = insertion.at("text").get_ref<const std::string&>();
                if (at < previous || at > text.size() || annotation.empty() || annotation.size() > maxSourceBytes)
                    throw std::runtime_error("Invalid generated data annotation insertion");
                if (const auto origins = insertion.find("copiedTypeNames"); origins != insertion.end())
                {
                    if (!origins->is_array() || origins->size() > maxEdges)
                        throw std::runtime_error("Invalid copied LuaCATS type names");
                    for (const auto& range : *origins)
                    {
                        if (!range.is_array() || range.size() != 3)
                            throw std::runtime_error("Invalid copied LuaCATS type name range");
                        const auto authored = unsignedInteger(range.at(0));
                        const auto projected = unsignedInteger(range.at(1));
                        const auto length = unsignedInteger(range.at(2));
                        if (!length || authored > text.size() || length > text.size() - authored ||
                            projected > annotation.size() || length > annotation.size() - projected ||
                            text.compare(authored, length, annotation, projected, length) != 0)
                            throw std::runtime_error("LuaCATS type name is not copied from authored source");
                    }
                }
                previous = at;
            }
            generatedData = std::make_shared<const Json>(insertions);
        }
        next.sources.insert_or_assign(
            module, Source{version, role, associatedLua, std::make_shared<const std::string>(std::move(text)), std::move(generatedData)});
    }
    std::set<std::pair<std::string, std::string>> seen;
    for (const auto& edge : edges)
    {
        auto key = std::make_pair(identifier(edge.at("from")), identifier(edge.at("literal")));
        if (!seen.insert(key).second)
            throw std::runtime_error("Conflicting edge delta");
        const auto& target = edge.at("to");
        const bool executesRuntime = edge.value("executesRuntime", false);
        if (target.is_null())
        {
            if (executesRuntime || !next.edges.erase(key))
                throw std::runtime_error("Unknown edge removal");
            next.runtimeRequireEdges.erase(key);
        }
        else
        {
            if (executesRuntime)
                next.runtimeRequireEdges.insert(key);
            else
                next.runtimeRequireEdges.erase(key);
            next.edges.insert_or_assign(std::move(key), identifier(target));
        }
    }
    updateSettings(next, request, initial);

    // Bound retained authored state, not just this one delta. Every edge must
    // reference a source in this accepted VFS revision (never native disk).
    if (next.sources.size() > maxSources || next.edges.size() > maxEdges)
        throw std::runtime_error("Snapshot collection exceeds bound");
    size_t bytes = next.definitions.size() + next.strictness.size() + next.domainProjection.size() + next.nativeDomains.dump().size() + next.moduleStrictness.dump().size() + next.hostEnvironment.dump().size()
        + next.diagnosticPolicy.dump().size() + next.moduleDiagnosticPolicies.dump().size() + next.shaderAssets.dump().size()
        + next.i18nCatalog.dump().size();
    for (const auto& [module, source] : next.sources)
    {
        bytes += module.size() + source.role.size() + source.text->size();
        if (source.generatedDataInsertions)
        {
            if (next.domainProjection != "signals-index")
                throw std::runtime_error("Generated data annotations require source projection");
            bytes += source.generatedDataInsertions->dump().size();
        }
    }
    for (const auto& module : next.runtimeOutputModules)
        bytes += module.size() + 8;
    for (const auto& [key, target] : next.edges)
    {
        if (!next.sources.count(key.first) || !next.sources.count(target))
            throw std::runtime_error("Resolution edge references removed or missing source");
        const auto& role = next.sources.at(key.first).role;
        const bool executesRuntime = next.runtimeRequireEdges.count(key);
        // The host verifies each LuaCATS dependency against the exact
        // authored literal. Generated interfaces never execute that import.
        if (role != "authored" && role != "dialogue-interface" && (role != "luacats-interface" || executesRuntime))
            throw std::runtime_error("Generated interface has unqualified require edge");
        bytes += key.first.size() + key.second.size() + target.size();
        if (executesRuntime && next.sources.at(target).role == "host-interface")
            throw std::runtime_error("Authored runtime require names a virtual host module");
        if (bytes > maxSnapshotBytes)
            throw std::runtime_error("Authored snapshot exceeds bound");
    }
    if (bytes > maxSnapshotBytes)
        throw std::runtime_error("Authored snapshot exceeds bound");
}

inline Json materialize(const DeltaSession& session, const Json& request)
{
    // Compatibility with the already qualified single-Frontend analysis path.
    // This value owns its inputs and can be projected without mutating the
    // accepted source revision. M4 can consume these maps directly.
    Json sources = Json::object();
    Json sourceRoles = Json::object();
    Json associatedLua = Json::array();
    Json generatedData = Json::object();
    for (const auto& [module, source] : session.sources)
    {
        sources[module] = *source.text;
        sourceRoles[module] = source.role;
        if (source.associatedLua)
            associatedLua.push_back(module);
        if (source.generatedDataInsertions)
            generatedData[module] = *source.generatedDataInsertions;
    }
    Json edges = Json::array();
    for (const auto& [key, target] : session.edges)
    {
        Json edge{{"from", key.first}, {"literal", key.second}, {"to", target}};
        if (session.runtimeRequireEdges.count(key))
            edge["executesRuntime"] = true;
        edges.push_back(std::move(edge));
    }
    return {{"version", 1}, {"production", true}, {"revision", *session.revision},
        {"entry", request.at("entry")}, {"sources", std::move(sources)}, {"sourceRoles", std::move(sourceRoles)}, {"edges", std::move(edges)},
        {"associatedLuaModules", std::move(associatedLua)},
        {"generatedDataInsertions", std::move(generatedData)},
        {"definitions", session.definitions}, {"strictness", session.strictness}, {"moduleStrictness", session.moduleStrictness},
        {"diagnosticPolicy", session.diagnosticPolicy}, {"moduleDiagnosticPolicies", session.moduleDiagnosticPolicies},
        {"nativeDomains", session.nativeDomains}, {"domainProjection", session.domainProjection}, {"hostEnvironment", session.hostEnvironment}, {"shaderAssets", session.shaderAssets}, {"i18nCatalog", session.i18nCatalog},
        {"runtimeOutputModules", session.runtimeOutputModules},
        {"queries", request.at("queries")}, {"allowIncomplete", request.value("allowIncomplete", false)},
        {"includeUsageFacts", request.value("includeUsageFacts", true)}, {"metrics", true}};
}

// The transaction publishes input identity independently of solver success:
// incomplete syntax and type errors belong to the accepted authored revision.
// Cancellation before publication leaves the previous revision intact.
template<typename Cancelled, typename Analyze>
Json applyDelta(DeltaSession& session, const char* input, size_t length, Cancelled cancelled, Analyze analyze)
{
    uint64_t revision = 0;
    try
    {
        if (!input || length > maxDeltaBytes)
            throw std::runtime_error("Source delta exceeds input bound");
        const auto request = Json::parse(input, input + length);
        if (unsignedInteger(request.at("version")) != 2)
            throw std::runtime_error("Unsupported production ABI version");
        revision = unsignedInteger(request.at("revision"));
        const auto& base = request.at("baseRevision");
        const std::optional<uint64_t> expectedBase = base.is_null()
            ? std::nullopt : std::optional<uint64_t>(unsignedInteger(base));
        if (expectedBase != session.revision || (session.revision && revision < *session.revision))
            return outcome(session, revision, "stale");
        if (cancelled())
            return outcome(session, revision, "cancelled");
        validateQueries(request.at("queries"));
        if (!request.value("includeUsageFacts", true))
        {
            // Narrow cursor response selection is not a settings mutation.
            // Full lowering, diagnostics, model, graph and semantic-token
            // requests can never omit their usage/provenance surface.
            const auto& queries = request.at("queries");
            if (!request.value("allowIncomplete", false) || queries.empty() ||
                std::any_of(queries.begin(), queries.end(), [](const Json& query) {
                    const auto operation = query.value("operation", std::string{});
                    return operation != "" && operation != "definition" && operation != "type-definition" &&
                        operation != "signature" && operation != "document-symbols" &&
                        operation != "folding-ranges" && operation != "selection-range" && operation != "inlay-hints";
                }))
                throw std::runtime_error("Minimal cursor response is not qualified for this request");
        }
        const auto entry = identifier(request.at("entry"));
        const bool initial = !session.revision;
        const bool changes = !request.at("sourceChanges").empty() || !request.at("removedSources").empty() || !request.at("edgeChanges").empty()
            || request.contains("definitions") || request.contains("strictness") || request.contains("moduleStrictness") || request.contains("nativeDomains") || request.contains("domainProjection") || request.contains("hostEnvironment") || request.contains("runtimeOutputModules") || request.contains("diagnosticPolicy") || request.contains("moduleDiagnosticPolicies") || request.contains("shaderAssets") || request.contains("i18nCatalog");
        if (!initial && revision == *session.revision && changes)
            return outcome(session, revision, "conflict");

        if (initial || changes)
        {
            auto next = session;
            applyChanges(next, request, initial);
            if (!next.sources.count(entry) || next.sources.at(entry).role == "host-interface")
                throw std::runtime_error("Entry module absent from authored snapshot");
            if (cancelled())
                return outcome(session, revision, "cancelled");
            if (next.contentGeneration == UINT64_MAX)
                throw std::runtime_error("Native content generation exhausted");
            ++next.contentGeneration;
            next.revision = revision;
            session = std::move(next);
        }
        else
        {
            if (!request.at("sourceChanges").is_object() || !request.at("removedSources").is_array() || !request.at("edgeChanges").is_array())
                throw std::runtime_error("Invalid empty delta collections");
            if (!session.sources.count(entry) || session.sources.at(entry).role == "host-interface")
                throw std::runtime_error("Entry module absent from authored snapshot");
            session.revision = revision;
        }

        if (cancelled())
            return outcome(session, revision, "cancelled");
        // The retained analyzer may reuse qualified prepared state for a
        // cursor-only request, so do not materialize the full snapshot here.
        auto response = analyze(session, request);
        response["version"] = 2;
        response["revision"] = revision;
        response["acceptedRevision"] = revision;
        if (response.contains("metrics"))
        {
            auto& metrics = response["metrics"];
            metrics["receivedSources"] = request.at("sourceChanges").size();
            metrics["removedSources"] = request.at("removedSources").size();
            metrics["receivedEdges"] = request.at("edgeChanges").size();
            metrics["receivedBytes"] = length;
        }
        return response;
    }
    catch (const std::exception& error)
    {
        auto result = outcome(session, revision, "adapter-error");
        result["message"] = error.what();
        return result;
    }
}
} // namespace tua_luau_boundary
