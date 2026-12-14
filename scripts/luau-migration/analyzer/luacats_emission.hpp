#pragma once

#include "../lowering/luacats_type.hpp"

namespace tua_luacats_emission
{
using namespace Luau;
using Json = nlohmann::json;

// Only the optional metadata query renders semantic types. Reuse the
// lowering renderer to qualify which upstream type displays LuaCATS can
// faithfully express. This parses a bounded type label, with no checker.
inline std::optional<std::string> render(TypeId type, bool exhaustive)
{
    ToStringOptions options;
    options.exhaustive = exhaustive;
    options.ignoreSyntheticName = true;
    options.hideTableKind = true;
    options.maxTypeLength = 4096;
    options.maxTableLength = 4096;
    options.functionTypeArguments = true;
    auto label = toStringDetailed(type, options);
    if (label.invalid || label.error || label.truncated || label.cycle || label.name.size() > 4096)
        return std::nullopt;

    const std::string declaration = "type Emitted = " + label.name;
    Allocator allocator;
    AstNameTable names(allocator);
    auto parsed = Parser::parse(declaration.data(), declaration.size(), names, allocator);
    if (!parsed.root || !parsed.errors.empty() || parsed.root->body.size != 1)
        return std::nullopt;
    if (const auto* alias = parsed.root->body.data[0]->as<AstStatTypeAlias>())
        return tua_luacats::Type::ty(alias->type);
    return std::nullopt;
}

inline Json facts(const Module& module, const SourceModule& source, const std::string& entry,
    const tua_domain_spike::ProjectionMapping& projection)
{
    auto authored = [&](const Location& location) -> std::optional<Json> {
        if (projection.applied)
            if (auto mapped = projection.modules.find(entry); mapped != projection.modules.end())
                return tua_editor::exactProjectedSpan(mapped->second, location);
        return tua_editor::span(location);
    };
    Json aliases = Json::array();
    Json exports = Json::array();
    Json returnSpan = nullptr;
    for (const AstStat* statement : source.root->body)
    {
        const auto* alias = statement->as<AstStatTypeAlias>();
        if (!alias || alias->generics.size || alias->genericPacks.size || tua_luacats::Type::ty(alias->type))
            continue;
        const auto* type = module.astResolvedTypes.find(alias->type);
        auto where = authored(alias->location);
        if (type && where)
            if (auto label = render(*type, true))
                aliases.push_back({{"name", alias->name.value}, {"type", *label}, {"span", *where}});
        if (aliases.size() == 128)
            break;
    }
    if (source.root->body.size != 0 && module.returnType)
    {
        const auto* returned = source.root->body.data[source.root->body.size - 1]->as<AstStatReturn>();
        const auto pack = flatten(module.returnType);
        if (returned && returned->list.size == 1 && pack.first.size() == 1 && !pack.second
            && returned->list.data[0]->is<AstExprTable>())
        {
            if (const auto* record = get<TableType>(follow(pack.first.front())))
                if (!record->indexer && record->props.size() <= 128)
                    if (auto where = authored(returned->location))
                    {
                        returnSpan = *where;
                        for (const auto& [name, property] : record->props)
                        {
                            if (!property.readTy || name.empty() || name.size() > 256 ||
                                !std::all_of(name.begin(), name.end(), [](unsigned char c){ return std::isalnum(c) || c == '_'; }) ||
                                std::isdigit(static_cast<unsigned char>(name.front())))
                                continue;
                            auto label = render(*property.readTy, false);
                            if (!label)
                                label = render(*property.readTy, true);
                            if (label)
                                exports.push_back({{"name", name}, {"type", *label}});
                        }
                    }
        }
    }
    return {{"kind", "emission-annotations"}, {"aliases", std::move(aliases)},
        {"exports", std::move(exports)}, {"returnSpan", std::move(returnSpan)}};
}
}
