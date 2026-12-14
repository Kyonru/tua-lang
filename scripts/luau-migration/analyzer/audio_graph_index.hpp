#pragma once

#include "audio_graph.hpp"

namespace tua_audio
{
// Explicit Workbench queries use a conservative source prefilter followed
// by the ordinary resolved require reverse closure. The prefilter is not
// semantic admission: every published graph comes from actual checked
// Audio constructor and asset TypeIds. Source content is inspected only on
// changed or newly admitted source revisions; warm queries never reparse.
class GraphIndex
{
    std::map<ModuleName, bool> candidate;
    std::map<ModuleName, Json> retained;

public:
    void reset()
    {
        candidate.clear();
        retained.clear();
    }

    void synchronize(const std::map<ModuleName, std::string>& sources, const Json& roles,
        const std::set<ModuleName>& changed, const tua_domain_spike::ProjectionMapping& projection)
    {
        for (auto it = candidate.begin(); it != candidate.end();)
            if (!sources.count(it->first))
            {
                retained.erase(it->first);
                it = candidate.erase(it);
            }
            else
                ++it;
        for (const auto& [module, analysisText] : sources)
        {
            const bool authored = roles.value(module, "authored") == "authored";
            if (!authored)
                retained.erase(module);
            if (candidate.count(module) && !changed.count(module))
                continue;
            // The only constructor admission points are the declared host
            // global and the explicit virtual runtime interface. A module
            // containing that spelling can export a factory under any name.
            // Comments/local lookalikes merely overapproximate the checking
            // target; actual markers are mandatory for every graph fact.
            const std::string* text = &analysisText;
            if (auto source = projection.modules.find(module); source != projection.modules.end())
                text = &source->second.original;
            candidate[module] = text->find("audioSystem") != std::string::npos ||
                module == "@tua-host-modules/tuaaudio.luau";
            retained.erase(module);
        }
    }

    std::set<ModuleName> targets(const std::map<std::pair<ModuleName, std::string>, ModuleName>& edges,
        const Json& roles) const
    {
        std::map<ModuleName, std::vector<ModuleName>> reverse;
        for (const auto& [edge, target] : edges)
            reverse[target].push_back(edge.first);
        std::set<ModuleName> connected;
        std::vector<ModuleName> queue;
        for (const auto& [module, root] : candidate)
            if (root && connected.insert(module).second)
                queue.push_back(module);
        for (size_t index = 0; index < queue.size(); ++index)
            if (auto importers = reverse.find(queue[index]); importers != reverse.end())
                for (const auto& importer : importers->second)
                    if (connected.insert(importer).second)
                        queue.push_back(importer);
        std::set<ModuleName> result;
        for (const auto& module : connected)
            if (candidate.count(module) && roles.value(module, "authored") == "authored")
                result.insert(module);
        return result;
    }

    void invalidate(const ModuleName& module)
    {
        retained.erase(module);
    }

private:
    void capture(const SourceModule& source, const Module& module,
        const std::map<ModuleName, std::string>& sources, const Json& roles,
        const tua_domain_spike::ProjectionMapping& projection,
        const std::shared_ptr<FrontendCancellationToken>& cancellation)
    {
        if (roles.value(source.name, "authored") != "authored")
            return;
        const auto text = sources.find(source.name);
        if (text == sources.end())
            throw std::runtime_error("Checked Audio graph module has no admitted source text");
        const auto projected = projection.modules.find(source.name);
        const auto mapping = projection.applied && projected != projection.modules.end() ? &projected->second : nullptr;
        retained[source.name] = captureGraph(source, module, text->second, mapping, cancellation);
    }

public:
    Json graph(Frontend& frontend, const std::set<ModuleName>& targets,
        const std::map<ModuleName, std::string>& sources, const Json& roles,
        const tua_domain_spike::ProjectionMapping& projection,
        const std::shared_ptr<FrontendCancellationToken>& cancellation,
        std::set<ModuleName>& captured)
    {
        Json result = Json::object();
        size_t systems = 0;
        for (const auto& module : targets)
        {
            if (cancellation && cancellation->requested())
                return Json::object();
            if (frontend.isDirty(module))
                throw std::runtime_error("Audio graph target is not current");
            auto facts = retained.find(module);
            if (facts == retained.end())
            {
                // A clean module may have been checked for an ordinary
                // edit/hover. Reuse that retained AST/type graph lazily.
                // Ordinary checking never traverses a Workbench graph.
                const auto checked = frontend.moduleResolver.getModule(module);
                const auto authored = frontend.getSourceModule(module);
                if (!checked || !authored)
                    throw std::runtime_error("Audio graph target has no qualified checked source facts");
                capture(*authored, *checked, sources, roles, projection, cancellation);
                captured.insert(module);
                facts = retained.find(module);
            }
            if (facts->second.empty())
                continue;
            systems += facts->second.size();
            if (systems > 4096)
                throw std::runtime_error("Project Audio graph system count exceeds bound");
            result[module] = facts->second;
        }
        return result;
    }
};
} // namespace tua_audio
