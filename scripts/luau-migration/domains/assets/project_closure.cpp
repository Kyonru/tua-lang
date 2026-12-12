#include "../../analyzer/asset_project.hpp"
#include <cassert>

int main()
{
    using namespace tua_assets;
    assert(potentialAssetRoot("love"));
    assert(potentialAssetRoot("spriteSheet"));
    assert(!potentialAssetRoot("localShadow"));
    // Imported/forwarded alias closure, disconnected asset provider,
    // host-interface provider and cycle, unrelated module omitted.
    const AssetRoots roots{"provider", "disconnected", "@host/image"};
    const AssetEdges edges{
        {{"alias", "provider"}, "provider"},
        {{"entry", "alias"}, "alias"},
        {{"provider", "cycle"}, "alias"},
        {{"host-user", "image"}, "@host/image"},
        {{"unrelated", "ordinary"}, "ordinary"},
    };
    const nlohmann::json roles{{"@host/image", "host-interface"}};
    assert(assetCandidateClosure(roots, edges, roles) ==
        (AssetRoots{"provider", "disconnected", "alias", "entry", "host-user"}));
}
