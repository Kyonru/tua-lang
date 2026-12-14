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

inline const TableType* schemaTable(TypeId type)
{
    type = follow(type);
    if (auto alternatives = get<UnionType>(type))
    {
        const TableType* table = nullptr;
        for (auto alternative : alternatives->options)
        {
            alternative = follow(alternative);
            if (isNil(alternative))
                continue;
            if (table)
                return nullptr;
            table = get<TableType>(alternative);
            if (!table)
                return nullptr;
        }
        return table;
    }
    return get<TableType>(type);
}

inline Json schemaField(const Json& node, TypeId type, Position cursor,
    const tua_domain_spike::ProjectedSource* mapping,
    const std::shared_ptr<FrontendCancellationToken>& cancellation)
{
    const auto* table = schemaTable(type);
    if (!table || node.value("kind", "") != std::string("table") || cancellation->requested())
        return nullptr;

    constexpr std::string_view suffix = "Config";
    const bool named = table->name && table->name->rfind("Sprite", 0) == 0 &&
        table->name->compare(table->name->size() - suffix.size(), suffix.size(), suffix) == 0;
    for (const auto& item : node.at("items"))
    {
        if (const auto key = item.find("key"); key != item.end() && key->value("kind", "") == std::string("string"))
        {
            const auto& name = key->at("value").get_ref<const std::string&>();
            if (const auto property = table->props.find(name);
                property != table->props.end() && property->second.readTy)
            {
                const auto fieldType = *property->second.readTy;
                const auto range = location(key->at("span"));
                if (named && range.containsClosed(cursor))
                {
                    const auto authored = mapping ? tua_editor::exactProjectedSpan(*mapping, range) :
                        std::optional<Json>(span(range));
                    if (authored)
                    {
                        ToStringOptions options;
                        return {{"owner", *table->name}, {"field", name}, {"span", *authored},
                            {"type", tua_editor::render(fieldType, options)}};
                    }
                }
                if (auto nested = schemaField(item.at("value"), fieldType, cursor, mapping, cancellation);
                    !nested.is_null())
                    return nested;
                continue;
            }
        }
        if (table->indexer)
            if (auto nested = schemaField(item.at("value"), table->indexer->indexResultType, cursor, mapping,
                    cancellation); !nested.is_null())
                return nested;
    }
    return nullptr;
}

inline Json configSchemaField(const Json& previews, GlobalTypes& globals, Position cursor,
    const tua_domain_spike::ProjectedSource* mapping,
    const std::shared_ptr<FrontendCancellationToken>& cancellation)
{
    if (previews.empty())
        return nullptr;
    const auto config = hostType(globals, "SpriteSheetConfig");
    Json selected;
    for (const auto& preview : previews)
        if (auto field = schemaField(preview.at("config"), config, cursor, mapping, cancellation);
            !field.is_null())
        {
            if (!selected.is_null() && selected != field)
                return nullptr;
            selected = std::move(field);
        }
    return selected;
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
