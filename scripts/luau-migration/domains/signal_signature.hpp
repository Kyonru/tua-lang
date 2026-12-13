#pragma once
#include "signal_editor.hpp"
#include <Luau/AstQuery.h>

namespace tua_domain_spike::signal_editor
{
// This is a display projection of the actual closed captured TypePack and
// the original upstream call/argument ancestry. It never participates in
// inference and leaves ordinary/dynamic/pattern signatures upstream-owned.
inline std::optional<Json> capturedSignature(const SignalContracts& contracts, const SignalIndexCache& index,
    const ProjectionMapping& projection, const Module& module, const SourceModule& source, Position position)
{
    if (!projection.applied)
        return {};
    auto mapped = projection.modules.find(module.name);
    auto moduleFacts = index.facts().find(module.name);
    if (mapped == projection.modules.end() || moduleFacts == index.facts().end())
        return {};
    const AstExprCall* call = nullptr;
    auto chain = findAstAncestryOfPosition(source, position, true);
    for (auto it = chain.rbegin(); it != chain.rend(); ++it)
    {
        if (auto candidate = (*it)->as<AstExprCall>(); candidate && candidate->argLocation.containsClosed(position))
        {
            call = candidate;
            break;
        }
        if (auto callback = (*it)->as<AstExprFunction>(); callback && callback->body && callback->body->location.contains(position))
            break;
    }
    if (!call || !call->self)
        return {};
    auto method = call->func->as<AstExprIndexName>();
    auto actual = module.astOriginalCallTypes.find(call->func);
    if (!method || !actual || !eventMethod(method->index.value) || !contracts.editorMethod(*actual, method->index.value))
        return {};
    auto original = originalLocation(mapped->second, call->location);
    auto operation = std::find_if(moduleFacts->second.facts.operations.begin(), moduleFacts->second.facts.operations.end(),
        [&](const auto& op) { return op.call == original; });
    if (operation == moduleFacts->second.facts.operations.end())
        return {};
    auto pack = contracts.editorContract({operation->bus, operation->event});
    if (!pack)
        return {};
    std::map<std::string, std::string> busNames;
    for (const auto& [id, definition] : index.busDefinitions)
        busNames.emplace(definition.first, id);
    auto labels = packLabels(pack->pack, {}, busNames);
    if (labels.is_null())
        return {};
    std::vector<std::string> renderedArgs;
    Json parameters = Json::array();
    auto add = [&](std::string parameter, std::string rendered) {
        parameters.push_back({{"label", std::move(parameter)}});
        renderedArgs.push_back(std::move(rendered));
    };
    std::vector<std::string> payload;
    for (const auto& value : labels)
    {
        const auto type = value.at("type").get<std::string>();
        payload.push_back(value.at("name") == "..." ? "..." + type : type);
    }
    const std::string handler = "(" + join(payload, ", ") + ") -> ()";
    std::string returns = "()";
    const auto event = signal_index::luaString(operation->event);
    add(event, event);
    if (operation->method == "emit")
    {
        const auto names = index.editorPayloadNames.find({operation->bus, operation->event});
        for (size_t i = 0; i < payload.size(); ++i)
        {
            if (labels[i].at("name") == "...")
                add("...: " + labels[i].at("type").get<std::string>(), payload[i]);
            else if (names != index.editorPayloadNames.end() && i < names->second.size() &&
                !names->second[i].empty() && names->second[i] != "_")
            {
                const auto label = names->second[i] + ": " + payload[i];
                add(label, label);
            }
            else
                add(payload[i], payload[i]);
        }
    }
    else if (operation->method == "on" || operation->method == "once" ||
        (operation->method == "declare" && operation->argumentCount == 2))
    {
        add(handler, handler);
        returns = "(" + handler + ")";
    }
    else if (operation->method == "off")
    {
        const std::string optional = "(" + handler + ")?";
        add(optional, optional);
    }
    else if (operation->method == "listeners")
        returns = "{ " + handler + " }";
    else
        return {};
    size_t active = 0;
    for (auto argument : call->args)
    {
        if (argument->location.containsClosed(position) || position < argument->location.begin)
            break;
        ++active;
    }
    active = std::min(active, parameters.size() - 1);
    const std::string signature = "(" + join(renderedArgs, ", ") + ") -> " + returns;
    if (signature.size() > 8192)
        throw std::runtime_error("Signal display signature exceeds editor bound");
    return Json{{"kind", "signature"}, {"activeSignature", 0}, {"activeParameter", active},
        {"signatures", Json::array({{{"label", signature}, {"parameters", std::move(parameters)}, {"activeParameter", active}}})}};
}
} // namespace tua_domain_spike::signal_editor
