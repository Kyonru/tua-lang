#pragma once

// Bounded source-local candidate closure for explicit inventory and idle
// shader validation. Candidate hints never authorize a loader occurrence:
// only actual checked native constructor identities can publish references.
#include <map>
#include <set>
#include <string>
#include <string_view>
#include <vector>
#include <algorithm>
#include <nlohmann/json.hpp>

namespace tua_assets
{
using AssetRoots = std::set<std::string>;
using AssetEdges = std::map<std::pair<std::string, std::string>, std::string>;

// Include host values, not just call spellings: an importer may obtain the
// constructor through a local alias or a module that returns its provider.
inline bool potentialAssetRoot(std::string_view name)
{
    return name == "love" || name == "_G" || name == "getfenv" ||
        name == "image" || name == "font" || name == "sound" || name == "music" ||
        name == "imageData" || name == "shader" || name == "ShaderScan" ||
        name == "spriteSheet" || name == "Assets";
}

inline AssetRoots assetCandidateClosure(const AssetRoots& roots, const AssetEdges& edges,
                                        const nlohmann::json& roles)
{
    std::map<std::string, std::vector<std::string>> reverse;
    for (const auto& [edge, provider] : edges)
        reverse[provider].push_back(edge.first);
    AssetRoots seen = roots;
    std::vector<std::string> queue(roots.begin(), roots.end());
    for (size_t index = 0; index < queue.size(); ++index)
        if (const auto found = reverse.find(queue[index]); found != reverse.end())
            for (const auto& importer : found->second)
                if (seen.insert(importer).second)
                    queue.push_back(importer);
    // Host interface roots transfer actual constructor identity to the
    // importer but are not themselves authored inventory entries.
    for (auto it = seen.begin(); it != seen.end();)
        if (roles.value(*it, "authored") != std::string("authored"))
            it = seen.erase(it);
        else
            ++it;
    return seen;
}

inline constexpr size_t kAssetProjectCheckChunk = 64;
} // namespace tua_assets
