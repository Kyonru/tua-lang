---
icon: lucide/map
---

# Level Authoring

Use Tua’s level pipeline to turn painted PNG layers, PGM height samples and LDtk entities into a typed module. The harbor example shows how one map can supply props, vegetation and an ordered route to a game.

- [Paint and import a level](../level-authoring.md) walks through building the harbor, editing its sources and sampling the baked route.
- [Play Inca Escape](https://github.com/Kyonru/tua-lang/tree/main/examples/love/ldtk-entities) on LDtk’s Entities map. Collect the treasure and escape through a portal. Hold Tab to inspect the collision grid and enemy patrols.
- [Spawn prefabs from a level](prefabs.md) connects LDtk switches to doors, shares resources and spawns ECS enemies with individual stats.
- [Troubleshoot a level edit](../level-troubleshooting.md) identifies the file to fix for palette, layer and route errors and explains the build cache messages.

For a smaller starting point, the [feature tour's height-map example](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/level_authoring.tua)
imports a single cell and samples a corner in world coordinates.
