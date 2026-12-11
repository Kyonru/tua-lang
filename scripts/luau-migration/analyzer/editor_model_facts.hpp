#pragma once

// Read-only model/API facts over the same retained upstream checked module.
// This is not a scope resolver: Luau's own Scope bindings and interface
// TypePacks supply the exact local types and exported members.
#include "editor_document.hpp"

namespace tua_editor
{
// Upstream maxTypeLength is an advisory recursion/display budget. A large
// single literal or completed table label can exceed it. Keep only an exact
// UTF-8 prefix and explicitly mark truncation; never substitute another type.
inline void boundModelLabel(ToStringResult& result)
{
    if (result.name.size() <= maxLabelBytes)
        return;
    size_t end = maxLabelBytes - 3;
    while (end && !tua_domain_spike::boundary(result.name, end))
        --end;
    result.name.resize(end);
    result.name += "...";
    result.truncated = true;
}

inline Json modelExportFact(const std::string& name, TypeId type, bool typeOnly,
    const std::optional<ModuleName>& owner, const std::optional<Location>& location,
    const tua_domain_spike::ProjectionMapping& projection, const Json& request)
{
    ToStringOptions options;
    options.ignoreSyntheticName = true;
    options.functionTypeArguments = true;
    options.maxTypeLength = maxLabelBytes;
    options.maxTableLength = maxLabelBytes;
    options.exhaustive = typeOnly;
    auto rendered = toStringDetailed(type, options);
    if (rendered.invalid && !rendered.error && !rendered.truncated)
    {
        options.exhaustive = true;
        rendered = toStringDetailed(type, options);
    }
    boundModelLabel(rendered);
    if (rendered.name.empty())
        throw std::runtime_error("Model export type display is empty");
    Json result{{"name", name}, {"type", std::move(rendered.name)}, {"typeOnly", typeOnly},
        {"truncated", rendered.truncated}, {"invalid", rendered.invalid || rendered.error}, {"recursive", rendered.cycle}};
    if (owner && location)
    {
        LocationCollector origin{projection, request.at("sources")};
        origin.add(owner, *location);
        if (origin.locations.size() == 1)
            result["location"] = std::move(origin.locations.front());
    }
    return result;
}

inline Json modelFactsDetails(const Module& module, const SourceModule& source, const ModuleName& entry,
    const tua_domain_spike::ProjectionMapping& projection,
    const std::shared_ptr<FrontendCancellationToken>& cancellation, const Json& request, bool exportsOnly = false)
{
    constexpr size_t maxBindings = 4096;
    constexpr size_t maxExportNames = 4096;
    const bool authored = request.value("sourceRoles", Json::object()).value(entry, "authored") == "authored";
    const tua_domain_spike::ProjectedSource* mapped = nullptr;
    if (projection.applied)
        if (auto found = projection.modules.find(entry); found != projection.modules.end())
            mapped = &found->second;
    // A checked module may contain many refined use scopes. A local's
    // actual declaration binding is owned by its own Symbol and Location;
    // never choose a narrower type merely from a later reference.
    std::map<std::pair<Position, Position>, std::pair<const AstLocal*, TypeId>> locals;
    if (authored && !exportsOnly) for (const auto& [location, scope] : module.scopes)
    {
        (void)location;
        if (cancellation->requested())
            return {{"kind", "model-facts"}, {"bindings", Json::array()}, {"exports", Json::array()},
                {"typeExports", Json::array()}, {"exportDetails", Json::array()}, {"coverage", "cancelled"}, {"authoredBindings", authored}, {"symbols", Json::array()}};
        for (const auto& [symbol, binding] : scope->bindings)
        {
            const AstLocal* local = symbol.local;
            if (!local || !local->name.value || local->location != binding.location)
                continue;
            if (std::string_view(local->name.value).rfind(tua_domain_spike::prefix, 0) == 0)
                continue; // trusted analysis-only selector
            const auto key = std::pair(local->location.begin, local->location.end);
            if (auto found = locals.find(key); found != locals.end())
            {
                if (found->second.first != local || follow(found->second.second) != follow(binding.typeId))
                    throw std::runtime_error("Conflicting upstream declaration identity");
            }
            else
            {
                if (locals.size() >= maxBindings)
                    throw std::runtime_error("Model binding count exceeds bound");
                locals.emplace(key, std::pair(local, binding.typeId));
            }
        }
    }
    Json bindings = Json::array();
    for (const auto& [_, binding] : locals)
    {
        const auto* local = binding.first;
        auto range = mapped ? exactProjectedSpan(*mapped, local->location) : std::optional<Json>{span(local->location)};
        if (!range)
            continue;
        ToStringOptions options;
        options.ignoreSyntheticName = true;
        options.functionTypeArguments = true;
        options.maxTypeLength = maxLabelBytes;
        options.maxTableLength = maxLabelBytes;
        auto type = toStringDetailed(binding.second, options);
        // At this pin ordinary stringification can select a synthetic
        // local table name and marks that result invalid (e.g. `actor`).
        // Re-render that very TypeId structurally; preserve real aliases
        // when the upstream display already has valid source provenance.
        if (type.invalid && !type.error && !type.truncated)
        {
            options.exhaustive = true;
            type = toStringDetailed(binding.second, options);
        }
        boundModelLabel(type);
        // Preserve upstream display status. A recursive/truncated display
        // is never represented as a different inferred type.
        bindings.push_back({{"name", local->name.value}, {"span", std::move(*range)},
            {"type", std::move(type.name)}, {"truncated", type.truncated}, {"invalid", type.invalid || type.error},
            {"recursive", type.cycle}});
    }
    std::set<std::string> exportNames;
    Json exportDetails = Json::array();
    std::string coverage = "value";
    if (module.returnType)
    {
        auto returns = flatten(module.returnType);
        if (!returns.first.empty())
        {
            TypeId first = follow(returns.first.front());
            if (const auto* meta = get<MetatableType>(first))
                first = follow(meta->table);
            if (const auto* record = get<TableType>(first))
            {
                coverage = record->indexer ? "record-with-dynamic-index" : "record";
                const auto origin = getDefinitionModuleName(first);
                for (const auto& [name, property] : record->props)
                    if (property.readTy || property.writeTy)
                    {
                        if (exportDetails.size() >= maxExportNames)
                            throw std::runtime_error("Module export count exceeds bound");
                        exportNames.insert(name);
                        exportDetails.push_back(modelExportFact(name,
                            property.readTy ? *property.readTy : *property.writeTy, false, origin,
                            property.location ? property.location : property.typeLocation, projection, request));
                    }
            }
        }
    }
    std::set<std::string> typeNames;
    for (const auto& [name, binding] : module.exportedTypeBindings)
        if (name.rfind(tua_domain_spike::prefix, 0) != 0)
        {
            if (exportDetails.size() >= maxExportNames)
                throw std::runtime_error("Module export count exceeds bound");
            typeNames.insert(name);
            auto scope = module.getModuleScope();
            auto location = scope ? aliasLocation(*scope, name) : std::nullopt;
            exportDetails.push_back(modelExportFact(name, binding.type, true, entry, location, projection, request));
        }
    std::sort(exportDetails.begin(), exportDetails.end(), [](const Json& left, const Json& right) {
        return std::make_pair(left.at("typeOnly").get<bool>(), left.at("name").get<std::string>()) <
            std::make_pair(right.at("typeOnly").get<bool>(), right.at("name").get<std::string>());
    });
    if (exportNames.size() + typeNames.size() > maxExportNames)
        throw std::runtime_error("Module export count exceeds bound");
    for (const auto& name : exportNames)
        if (name.size() > maxLabelBytes)
            throw std::runtime_error("Module export name exceeds bound");
    for (const auto& name : typeNames)
        if (name.size() > maxLabelBytes)
            throw std::runtime_error("Module export type name exceeds bound");
    if (exportsOnly)
        return {{"kind", "module-exports"}, {"exports", exportNames}, {"typeExports", typeNames},
            {"exportDetails", std::move(exportDetails)}, {"coverage", coverage}};
    Json emptyQuery = Json::object();
    Json structure = authored ? documentDetails(module, source, entry, Position(0, 0),
        "document-symbols", projection, cancellation, request, emptyQuery) : Json{{"symbols", Json::array()}};
    return {{"kind", "model-facts"}, {"bindings", std::move(bindings)}, {"exports", exportNames},
        {"typeExports", typeNames}, {"exportDetails", std::move(exportDetails)}, {"coverage", coverage}, {"authoredBindings", authored},
        {"symbols", std::move(structure.at("symbols"))}};
}
} // namespace tua_editor
