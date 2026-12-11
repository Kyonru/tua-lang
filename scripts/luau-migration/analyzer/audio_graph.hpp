#pragma once

// Authored Workbench metadata from actual checked Audio and asset-loader
// markers. This model never executes Lua, guesses a shadow's identity, or
// reports sampled playback state.
#include "audio_magic.hpp"
#include "asset_magic.hpp"
#include "editor_document.hpp"

namespace tua_audio
{
using Json = nlohmann::json;

inline constexpr size_t kMaxGraphSystems = 1024;
inline constexpr size_t kMaxGraphItems = 4096;
inline constexpr size_t kMaxGraphProperties = 16384;
inline constexpr size_t kMaxGraphText = 8192;

inline bool graphText(std::string_view text)
{
    if (text.size() > kMaxGraphText)
        throw std::runtime_error("Audio graph text exceeds owned fact bound");
    try
    {
        (void)Json(std::string(text)).dump();
        return true;
    }
    catch (const Json::type_error&)
    {
        return false;
    }
}

class GraphCapture final : public AstVisitor
{
    const Module& module;
    const tua_editor::DocumentSourceView view;
    const std::shared_ptr<FrontendCancellationToken>& cancellation;
    size_t visits = 0;
    size_t items = 0;
    size_t properties = 0;

    std::optional<std::string> excerpt(const Json& span) const
    {
        const auto location = tua_editor::editorSpanLocation(span);
        const auto begin = view.index->authored.offset(location.begin);
        const auto end = view.index->authored.offset(location.end);
        if (!begin || !end || *begin > *end)
            return std::nullopt;
        if (*end - *begin > kMaxGraphText)
            throw std::runtime_error("Audio authored property text exceeds owned fact bound");
        return view.index->authored.text.substr(*begin, *end - *begin);
    }

    Json property(const std::string& name, AstExpr* expression)
    {
        if (++properties > kMaxGraphProperties)
            throw std::runtime_error("Audio graph property count exceeds bound");
        auto span = view.structure(expression->location);
        if (!span)
            return nullptr; // no invented location for synthetic/unowned text
        expression = unwrapGroup(expression);
        std::string kind = "dynamic";
        Json value = nullptr;
        if (const auto text = literal(expression))
        {
            if (graphText(*text))
            {
                kind = "string";
                value = *text;
            }
            else
            {
                // Lua strings may contain binary escaped bytes. The authored
                // spelling remains valid UTF-8; do not corrupt it in a JSON
                // string or pretend we have evaluated a dynamic expression.
                kind = "authoredExpression";
                if (auto raw = excerpt(*span))
                    value = *raw;
            }
        }
        else if (tua_input::numberLiteral(expression))
        {
            kind = "number";
            if (auto raw = excerpt(*span))
                value = *raw;
        }
        else if (const auto boolean = expression->as<AstExprConstantBool>())
        {
            kind = "boolean";
            value = boolean->value ? "true" : "false";
        }
        else if (expression->is<AstExprTable>())
        {
            kind = "authoredExpression";
            if (auto raw = excerpt(*span))
                value = *raw;
        }
        return {{"name", name}, {"kind", kind}, {"value", std::move(value)}, {"span", std::move(*span)}};
    }

    Json source(AstExpr* expression)
    {
        auto span = view.structure(expression->location);
        if (!span)
            return nullptr;
        expression = unwrapGroup(expression);
        std::string kind = "unknown";
        Json loader = nullptr;
        Json path = nullptr;
        if (const auto call = expression->as<AstExprCall>())
        {
            kind = "computed";
            if (!call->self)
                if (const auto actual = module.astOriginalCallTypes.find(call->func))
                    if (const auto marker = tua_assets::marker(*actual); marker &&
                        (marker->kind == "sound" || marker->kind == "music"))
                    {
                        loader = marker->soundMode ? "love.audio.newSource" : marker->kind;
                        if (call->args.size)
                            if (const auto text = literal(call->args.data[0]); text && graphText(*text))
                            {
                                kind = "asset";
                                path = *text;
                            }
                    }
        }
        return {{"kind", kind}, {"loader", std::move(loader)}, {"assetPath", std::move(path)}, {"span", std::move(*span)}};
    }

    Json section(AstExprTable* config, const char* sectionName, bool scene)
    {
        Json result = Json::array();
        auto table = tableExpr(field(config, sectionName));
        if (!table)
            return result; // no invented authored items for a computed map
        std::map<std::string, Json> byName;
        std::vector<std::string> order;
        for (const auto& entry : table->items)
        {
            if (cancellation && cancellation->requested())
                return Json::array();
            const auto name = literal(entry.key);
            if (!name)
                continue;
            if (!graphText(*name))
                throw std::runtime_error("Audio graph name is not a UTF-8 source identity");
            auto span = view.selection(entry.key->location);
            if (!span)
                continue;
            if (++items > kMaxGraphItems)
                throw std::runtime_error("Audio graph item count exceeds bound");
            const auto valueSpan = view.structure(entry.value->location);
            Json item = {{"name", *name}, {"span", std::move(*span)}, {"valueSpan", valueSpan ? *valueSpan : Json(nullptr)},
                {"properties", Json::array()}, {"source", nullptr}, {"layers", Json::array()}};
            if (auto options = valueSpan ? tableExpr(entry.value) : nullptr)
            {
                // Lua's final authored assignment to a duplicate field is
                // authoritative. Keep that field's own source position.
                std::map<std::string, Json> fields;
                for (const auto& option : options->items)
                    if (auto key = literal(option.key))
                    {
                        if (!graphText(*key))
                            throw std::runtime_error("Audio graph property name is not UTF-8");
                        if (*key == "source")
                            item["source"] = source(option.value);
                        else if (*key != "layers")
                        {
                            auto fact = property(*key, option.value);
                            if (!fact.is_null())
                                fields[*key] = std::move(fact);
                        }
                    }
                for (auto& [_, fact] : fields)
                    item["properties"].push_back(std::move(fact));
                if (scene)
                    item["layers"] = section(options, "layers", false);
            }
            // Keep the last definition's source order, not two identical IDs.
            if (byName.count(*name))
                order.erase(std::find(order.begin(), order.end(), *name));
            order.push_back(*name);
            byName[*name] = std::move(item);
        }
        for (const auto& name : order)
            result.push_back(std::move(byName.at(name)));
        return result;
    }

public:
    Json systems = Json::array();

    GraphCapture(const Module& module, const std::string& analysisText,
        const tua_domain_spike::ProjectedSource* mapping,
        const std::shared_ptr<FrontendCancellationToken>& cancellation)
        : module(module), view(analysisText, mapping), cancellation(cancellation)
    {
    }

    bool visit(AstNode*) override
    {
        if (cancellation && cancellation->requested())
            return false;
        if (++visits > tua_editor::maxDocumentAstVisits)
            throw std::runtime_error("Audio graph authored AST exceeds qualification bound");
        return true;
    }

    bool visit(AstType*) override { return false; }

    bool visit(AstExprCall* call) override
    {
        if (!visit(static_cast<AstNode*>(call)))
            return false;
        const auto actual = module.astOriginalCallTypes.find(call->func);
        if (!actual || !constructorHook(*actual) || call->self || call->args.size != 1)
            return true;
        auto config = ownedLiteral(call->args.data[0], module.root);
        if (!config)
            return true;
        auto span = view.structure(call->location);
        auto configurationSpan = view.structure(config->location);
        if (!span || !configurationSpan)
            return true;
        if (systems.size() >= kMaxGraphSystems)
            throw std::runtime_error("Audio graph system count exceeds bound");
        systems.push_back({{"ordinal", systems.size()}, {"span", std::move(*span)}, {"configurationSpan", std::move(*configurationSpan)},
            {"busItems", section(config, "buses", false)}, {"cueItems", section(config, "cues", false)},
            {"effectItems", section(config, "effects", false)}, {"sceneItems", section(config, "music", true)}});
        return true;
    }
};

inline Json captureGraph(const SourceModule& source, const Module& module, const std::string& analysisText,
    const tua_domain_spike::ProjectedSource* mapping, const std::shared_ptr<FrontendCancellationToken>& cancellation)
{
    // Unrelated checked modules have no extra AST traversal or source index.
    bool found = false;
    for (const auto& [_, type] : module.astOriginalCallTypes)
        if (constructorHook(type))
        {
            found = true;
            break;
        }
    if (!found)
        return Json::array();
    GraphCapture visitor(module, analysisText, mapping, cancellation);
    source.root->visit(&visitor);
    return cancellation && cancellation->requested() ? Json::array() : std::move(visitor.systems);
}
} // namespace tua_audio
