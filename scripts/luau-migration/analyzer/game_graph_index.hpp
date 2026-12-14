#pragma once

// Bounded explicit graph requests share the current Frontend and the same
// changed-source/checked-module invalidation path as editor diagnostics.
#include "editor_document.hpp"

namespace tua_game_graph
{
using namespace Luau;
using Json = nlohmann::json;

enum class Kind { Pool, Ecs };

class Index
{
    Kind kind;
    bool initialized = false;
    std::map<ModuleName, bool> candidates;
    std::map<ModuleName, Json> retained;

    bool potential(const ModuleName& name, const std::string& text)
    {
        if (kind == Kind::Pool)
            return name == "@tua-host-modules/tuaobjectpool.luau" || text.find("objectPool") != std::string::npos ||
                text.find("ObjectPool") != std::string::npos || text.find("tuaobjectpool") != std::string::npos;
        return name == "@tua-host-modules/tuaecs.luau" || text.find("ECS") != std::string::npos ||
            text.find("ecs") != std::string::npos || text.find("Ecs") != std::string::npos;
    }

public:
    explicit Index(Kind kind): kind(kind) {}
    void reset()
    {
        initialized = false;
        candidates.clear();
        retained.clear();
    }

    void synchronize(const std::map<ModuleName, std::string>& sources, const std::set<ModuleName>& changed,
        const tua_domain_spike::ProjectionMapping& projection)
    {
        auto update = [&](const ModuleName& name) {
            auto found = sources.find(name);
            if (found == sources.end())
            {
                candidates.erase(name);
                retained.erase(name);
                return;
            }
            const auto projected = projection.modules.find(name);
            const auto& text = projection.applied && projected != projection.modules.end() ? projected->second.original : found->second;
            candidates[name] = potential(name, text);
            retained.erase(name);
        };
        if (!initialized)
        {
            for (const auto& [name, _] : sources) update(name);
            initialized = true;
        }
        else
            for (const auto& name : changed)
                update(name);
    }

    void invalidate(const ModuleName& name) { retained.erase(name); }

    std::set<ModuleName> targets(const std::map<std::pair<ModuleName, std::string>, ModuleName>& edges,
        const Json& roles) const
    {
        std::map<ModuleName, std::vector<ModuleName>> reverse;
        for (const auto& [edge, target] : edges)
            reverse[target].push_back(edge.first);
        std::set<ModuleName> connected;
        std::vector<ModuleName> queue;
        for (const auto& [name, root] : candidates)
            if (root && connected.insert(name).second)
                queue.push_back(name);
        for (size_t i = 0; i < queue.size(); ++i)
            if (auto importers = reverse.find(queue[i]); importers != reverse.end())
                for (const auto& importer : importers->second)
                    if (connected.insert(importer).second)
                        queue.push_back(importer);
        std::set<ModuleName> result;
        for (const auto& name : connected)
            if (candidates.count(name) && roles.value(name, "authored") == "authored")
                result.insert(name);
        if (result.size() > 4096)
            throw std::runtime_error("Game graph module count exceeds qualification bound");
        return result;
    }

    template<typename Capture>
    const Json* current(Frontend& frontend, const ModuleName& name,
        const std::map<ModuleName, std::string>& sources, const Json& roles,
        const tua_domain_spike::ProjectionMapping& projection,
        const std::shared_ptr<FrontendCancellationToken>& cancellation, Capture capture, bool& captured)
    {
        if ((cancellation && cancellation->requested()) || roles.value(name, "authored") != "authored")
            return nullptr;
        auto found = retained.find(name);
        if (found != retained.end() && !frontend.isDirty(name))
            return &found->second;
        const auto checked = frontend.moduleResolver.getModule(name);
        const auto authored = frontend.getSourceModule(name);
        const auto text = sources.find(name);
        if (frontend.isDirty(name) || !checked || !authored || text == sources.end())
            throw std::runtime_error("Game graph target lacks current retained upstream facts");
        const auto projected = projection.modules.find(name);
        const auto mapping = projection.applied && projected != projection.modules.end() ? &projected->second : nullptr;
        auto facts = capture(*authored, *checked, text->second, mapping, cancellation);
        if (facts.is_null() || (cancellation && cancellation->requested()))
            return nullptr;
        captured = true;
        return &retained.insert_or_assign(name, std::move(facts)).first->second;
    }

    template<typename Capture>
    Json graph(Frontend& frontend, const std::set<ModuleName>& targets,
        const std::map<ModuleName, std::string>& sources, const Json& roles,
        const tua_domain_spike::ProjectionMapping& projection,
        const std::shared_ptr<FrontendCancellationToken>& cancellation, Capture capture,
        std::set<ModuleName>& captured)
    {
        Json result = Json::object();
        size_t elements = 0;
        for (const auto& module : targets)
        {
            bool fresh = false;
            const auto facts = current(frontend, module, sources, roles, projection, cancellation, capture, fresh);
            if (!facts)
                continue;
            if (fresh)
                captured.insert(module);
            size_t count = 0;
            for (const auto& [_, collection] : facts->items())
                count += collection.size();
            if (!count)
                continue;
            elements += count;
            if (elements > 16384)
                throw std::runtime_error("Game graph element count exceeds qualification bound");
            result[module] = *facts;
        }
        return result;
    }
};
} // namespace tua_game_graph
