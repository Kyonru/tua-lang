// Qualified stock constructor rewrites from the retained checker and authored AST.
#pragma once

#include "asset_magic.hpp"
#include "editor_references.hpp"
#include "editor_source_index.hpp"

namespace tua_editor
{
inline const char* loveAssetHelper(const AstExprCall& call, const Module& module)
{
    if (call.self)
        return nullptr;
    const auto method = call.func->as<AstExprIndexName>();
    const auto owner = method ? method->expr->as<AstExprIndexName>() : nullptr;
    const auto receiver = owner ? owner->expr->as<AstExprGlobal>() : nullptr;
    if (!receiver || receiver->name != "love")
        return nullptr;
    const auto original = module.astOriginalCallTypes.find(call.func);
    const auto loader = original ? tua_assets::marker(*original) : nullptr;
    if (!loader)
        return nullptr;
    if (loader->kind == "image" && !loader->soundMode && owner->index == "graphics" &&
        method->index == "newImage" && call.args.size == 1)
        return "image";
    if (!loader->soundMode || owner->index != "audio" || method->index != "newSource" || call.args.size != 2)
        return nullptr;
    const auto mode = call.args.data[1]->as<AstExprConstantString>();
    if (!mode)
        return nullptr;
    const std::string_view value{mode->value.data, mode->value.size};
    if (value == "static")
        return "sound";
    if (value == "stream")
        return "music";
    return nullptr;
}

inline Json assetHelperRewrites(Frontend& frontend, const Module& module,
    const std::vector<const AstExprCall*>& calls, const std::set<std::string_view>& shadowed,
    const IndexedEditorSource& view, const Json& query, const Json& facts,
    FrontendCancellationToken& cancellation, size_t limit)
{
    Json result = Json::array();
    std::optional<Location> selection;
    if (const auto range = query.find("range"); range != query.end())
        selection = readEditorSpan(*range);
    std::set<std::string> globalWrites;
    if (const auto globals = facts.find("globalUses"); globals != facts.end())
        for (const auto& global : *globals)
            if (global.value("write", false) && !global.value("typeOnly", false))
                globalWrites.insert(global.at("name").get<std::string>());
    for (const auto* call : calls)
    {
        if (cancellation.requested() || result.size() == limit)
            break;
        const char* helper = loveAssetHelper(*call, module);
        if (!helper || shadowed.count(helper) || globalWrites.count(helper))
            continue;
        const auto builtin = tua_ecs_spike::lookupHostBinding(frontend.globals, helper);
        if (!builtin || !tua_assets::marker(*builtin))
            continue;
        const auto path = call->args.data[0]->as<AstExprConstantString>();
        const auto owned = view.exact(call->location);
        if (!path || !owned || (selection && (owned->end < selection->begin || selection->end < owned->begin)))
            continue;
        const auto literal = view.exact(path->location);
        if (!literal || view.spelling(Location(call->location.begin, path->location.begin)).find("--") != std::string_view::npos ||
            view.spelling(Location(path->location.end, call->location.end)).find("--") != std::string_view::npos)
            continue;
        result.push_back({{"helper", helper}, {"call", span(*owned)}, {"literal", span(*literal)}});
    }
    return result;
}
} // namespace tua_editor
