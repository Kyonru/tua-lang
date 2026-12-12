#pragma once
#include "signal_editor.hpp"
#include <Luau/Error.h>

namespace tua_domain_spike::signal_editor
{
inline bool privateIdentifier(char value)
{
    return (value >= 'A' && value <= 'Z') || (value >= 'a' && value <= 'z') ||
        (value >= '0' && value <= '9') || value == '_';
}

// Replace only a generated type identity with the actual checked TypeId
// belonging to the exact source projection owner. Ordinary diagnostic text,
// source span, error code and checker reason remain upstream-owned.
inline std::string publicDiagnostic(const TypeError& error, Frontend& frontend, const ProjectionMapping& projection,
    const SignalEditor& editor)
{
    std::string message = toString(error);
    if (!projection.applied || !projection.sourceAwareSignalIndex || message.find(prefix) == std::string::npos)
        return message;
    std::map<std::string, std::optional<std::string>> resolved;
    size_t at = 0;
    while ((at = message.find(prefix, at)) != std::string::npos)
    {
        size_t end = at + prefix.size();
        while (end < message.size() && privateIdentifier(message[end]))
            ++end;
        if (at && privateIdentifier(message[at - 1]))
        {
            at = end;
            continue;
        }
        const std::string name = message.substr(at, end - at);
        auto [cached, inserted] = resolved.try_emplace(name);
        if (inserted)
        {
            std::optional<TypeFun> type;
            if (auto owner = projection.editorTypes.find(name); owner != projection.editorTypes.end())
            {
                if (!frontend.isDirty(owner->second))
                    if (auto checked = frontend.moduleResolver.getModule(owner->second))
                        type = checked->getModuleScope()->lookupType(name);
            }
            else if (name.rfind(prefix + "IndexedBus", 0) == 0 || name.rfind(prefix + "SignalContractSchema", 0) == 0)
                type = frontend.globals.globalScope->lookupType(name);
            else if (name.rfind(prefix + "SignalContractParam", 0) == 0)
                if (auto checked = frontend.moduleResolver.getModule(error.moduleName))
                    type = checked->getModuleScope()->lookupType(name);
            if (type)
            {
                auto label = editor.publicTypeLabel(type->type);
                if (!label.empty() && label.find(prefix) == std::string::npos)
                    cached->second = std::move(label);
            }
        }
        if (cached->second)
        {
            // Upstream may qualify an imported projected type with its
            // private synthetic namespace. Only remove it as part of this
            // specific successfully qualified replacement.
            size_t begin = at;
            if (begin && message[begin - 1] == '.')
            {
                size_t qualifier = begin - 1;
                while (qualifier && privateIdentifier(message[qualifier - 1]))
                    --qualifier;
                if (message.compare(qualifier, prefix.size(), prefix) == 0)
                    begin = qualifier;
            }
            message.replace(begin, end - begin, *cached->second);
            at = begin + cached->second->size();
        }
        else
            at = end;
    }
    return message;
}
} // namespace tua_domain_spike::signal_editor
