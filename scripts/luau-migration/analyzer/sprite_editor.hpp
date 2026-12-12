#pragma once

// Exact literal navigation follows checked Sprite receiver identity back to
// its actual constructor and ordered declaration keys. Retained source facts
// contain no arena pointers and are invalidated with their checked modules.
#include "sprite_preview.hpp"
#include "editor_intelligence.hpp"

namespace tua_sprite
{
inline Location location(const Json& value)
{
    return Location(Position(value.at("start").at(0), value.at("start").at(1)),
                    Position(value.at("end").at(0), value.at("end").at(1)));
}

inline std::optional<Json> definitionDetails(
    Frontend& frontend, const ModuleName& entry, Position position,
    const std::map<ModuleName, Json>& uses, const std::map<ModuleName, Json>& constructions,
    const tua_domain_spike::ProjectionMapping& projection, const Json& request)
{
    const auto current = uses.find(entry);
    if (current == uses.end())
        return std::nullopt;
    for (const auto& use : current->second)
    {
        if (!location(use.at("span")).containsClosed(position))
            continue;
        tua_editor::LocationCollector targets{projection, request.at("sources")};
        const auto owner = use.at("ownerModule").get<ModuleName>();
        const auto found = constructions.find(owner);
        if (found == constructions.end() || frontend.isDirty(owner))
        {
            targets.omit(owner, "Sprite constructor owner is not a current checked module");
            return std::move(targets).finish("definition");
        }
        const auto& ownerSpan = use.at("ownerSpan");
        const auto kind = use.at("kind").get<std::string>();
        const auto& name = use.at("name");
        const char* keys = kind == "animation" ? "animationKeys" : kind == "child" ? "childKeys" : "markers";
        for (const auto& construction : found->second)
            if (construction.at("qualified") == true && construction.at("callSpan") == ownerSpan)
                for (const auto& key : construction.at(keys))
                    if (key.at("name") == name)
                        targets.add(owner, location(key.at("span")));
        return std::move(targets).finish("definition");
    }
    return std::nullopt;
}

inline void remapPreviewNode(Json& node, const tua_domain_spike::ProjectedSource& source)
{
    for (const char* field : {"span", "expressionSpan"})
        node[field] = source.remap(node.at(field));
    if (node.value("kind", "") == std::string("table"))
        for (auto& item : node.at("items"))
        {
            if (item.contains("key"))
                remapPreviewNode(item["key"], source);
            remapPreviewNode(item["value"], source);
        }
}

inline void remapPreviews(Json& previews, const tua_domain_spike::ProjectedSource& source)
{
    for (auto& preview : previews)
    {
        for (const char* field : {"callSpan", "nameSpan"})
            preview[field] = source.remap(preview.at(field));
        remapPreviewNode(preview["config"], source);
    }
}
} // namespace tua_sprite
