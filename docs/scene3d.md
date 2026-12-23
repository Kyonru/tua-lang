---
icon: lucide/package
---

# Place and pick your first crate

Use this exercise to practice placement in the existing bridge project. For a blank project, start with the [two-file walkthrough](experimental-3d/index.md#build-a-scene-without-assets). For method signatures and miss behavior, use the [Scene3D reference](experimental-3d/reference.md).

## Edit the bridge starter

Open `examples/3d/scene3d-bridge` and run `tua dev` with a Scene3D-capable compiler. The starter supplies a deck, supports, three camera views and a picking HUD. For a new project, enable the helper in `tua.toml`:

```toml
[scene3d]
enabled = true
```

In typed source, use `Scene3D.world()` directly. In plain Lua, import the module with `require("tuascene3d")`. The compiler bundles it when the project enables Scene3D and compiled code references it.

**Place the crate.** In the starter’s `src/scene.tua`, find the final standalone `world:addBox` call just above `return`. This is the existing crate. Replace that call with the following placement and save to reload. Keep one crate so that overlapping boxes cannot compete for the same pick.

```tua
local crateHeight = 1
local deckTop = 3
world:addBox({
  center = { x = 0, y = deckTop + crateHeight / 2, z = 0 },
  size = { x = 1, y = crateHeight, z = 2 },
})
```

Y points up. The deck is centered at Y = 2.75 and is 0.5 units thick, so its top is at 3. The crate’s center is at 3.5, its base at 3 and its lid at 4. Size gives full dimensions along X, Y and Z. Putting the center at 3 would sink half the crate into the deck.

**Check it from three views.** Press **3** and point at the middle of the lid. The HUD should say **Added object · Top face**, with hit Y = 4 and normal (0, 1, 0). Press **1** and point at a vertical crate face. The hit normal’s Y component is zero. Press **2** to look through the opening beneath the crate. The fixed center ray should read **Clear**. All three views inspect the same world.

**Use the pick in game code.** This is the query behind the HUD. In a draw or input callback with access to the camera, world and crate handle, use the mouse position in logical window pixels:

```tua
local x, y = love.mouse.getPosition()
local hit = world:raycast(camera:screenRay(x, y), 30)
if hit and hit.instance == crate then
  print(hit.point.y, hit.normal.x, hit.normal.y, hit.normal.z)
end
```

Here `crate` is the handle for the placement. To use this exact comparison across the starter’s two modules, assign the result of the crate’s `addBox` to `local crate`, include `crate = crate` in the table returned by `scene.tua`, and compare against `scene.crate` in `main.tua`. The limit is 30 world units. A miss returns nil. The handle identifies the crate even if another object shares its dimensions or color. The bridge starter performs its equivalent pick in `src/main.tua`, where its camera lives.

## An existing Play build reports a missing Scene3D method

Build a fresh copy of the same project with the same compiler and compare its emitted Scene3D runtime with the failing build. Tua preserves files it treats as project overrides. A runtime file from an older build can therefore survive a compiler upgrade if its ownership entry in the output manifest was cleared. Back up the affected output and inspect local runtime customizations first. For a confirmed stock file, move that file aside and rebuild with `tua build --no-cache`. Run the original Play configuration and check that the rebuilt runtime exposes the method. Keep intentional overrides and update their API compatibility explicitly.

## Continue with the feature guides

### Cameras and picking

- <a id="frame-draw-and-pick-a-world"></a>[Frame, draw and pick a world](experimental-3d/cameras.md#frame-draw-and-pick-a-world)
- <a id="animate-the-lens-and-stack-screen-effects"></a>[Animate the lens and stack screen effects](experimental-3d/cameras.md#animate-the-lens-and-stack-screen-effects)

### Placement and terrain

- <a id="move-or-remove-a-placed-object"></a>[Move or remove a placed object](experimental-3d/surfaces.md#move-or-remove-a-placed-object)
- <a id="place-sampled-terrain"></a>[Place sampled terrain](experimental-3d/surfaces.md#place-sampled-terrain)
- <a id="place-and-style-a-ramp"></a>[Place and style a ramp](experimental-3d/surfaces.md#place-and-style-a-ramp)
- <a id="finite-planes"></a>[Finite planes](experimental-3d/surfaces.md#finite-planes)
- <a id="interactive-water-and-walking-wakes"></a>[Interactive water and walking wakes](experimental-3d/surfaces.md#interactive-water-and-walking-wakes)

### Movement and collision

- <a id="choose-the-geometry-for-a-query"></a>[Choose the geometry for a query](experimental-3d/movement.md#choose-the-geometry-for-a-query)
- <a id="find-support-while-falling"></a>[Find support while falling](experimental-3d/movement.md#find-support-while-falling)
- <a id="one-way-platforms"></a>[One-way platforms](experimental-3d/movement.md#one-way-platforms)
- <a id="moving-a-queryable-character"></a>[Moving a queryable character](experimental-3d/movement.md#moving-a-queryable-character)
- <a id="sweeping-player-cover"></a>[Sweeping player cover](experimental-3d/movement.md#sweeping-player-cover)
- <a id="collision-layers-and-owners"></a>[Collision layers and owners](experimental-3d/movement.md#collision-layers-and-owners)
- <a id="collision-only-and-decorative-placements"></a>[Collision-only and decorative placements](experimental-3d/movement.md#collision-only-and-decorative-placements)
- <a id="nonblocking-sensor-queries"></a>[Nonblocking sensor queries](experimental-3d/movement.md#nonblocking-sensor-queries)
- <a id="test-projectile-travel-against-moving-actors"></a>[Test projectile travel against moving actors](experimental-3d/movement.md#test-projectile-travel-against-moving-actors)
- <a id="route-a-courier-move-a-lift-and-detect-entry"></a>[Route a courier, move a lift and detect entry](experimental-3d/movement.md#route-a-courier-move-a-lift-and-detect-entry)

### Sprites and batches

- <a id="draw-a-sprite-in-world-space"></a>[Draw a sprite in world space](experimental-3d/sprites.md#draw-a-sprite-in-world-space)
- <a id="draw-a-directional-sprite"></a>[Draw a directional sprite](experimental-3d/sprites.md#draw-a-directional-sprite)
- <a id="paint-an-impact-in-world-space"></a>[Paint an impact in world space](experimental-3d/sprites.md#paint-an-impact-in-world-space)
- <a id="place-a-sprite-stack"></a>[Place a sprite stack](experimental-3d/sprites.md#place-a-sprite-stack)
- <a id="fields-of-static-billboards"></a>[Fields of static billboards](experimental-3d/sprites.md#fields-of-static-billboards)
- <a id="draw-a-world-space-stroke"></a>[Draw a world-space stroke](experimental-3d/sprites.md#draw-a-world-space-stroke)

### Meshes and animation

- <a id="indexed-textured-triangles"></a>[Indexed textured triangles](experimental-3d/models.md#indexed-textured-triangles)
- <a id="transition-between-imported-model-clips"></a>[Transition between imported model clips](experimental-3d/models.md#transition-between-imported-model-clips)
- <a id="trigger-gameplay-at-a-clip-marker"></a>[Trigger gameplay at a clip marker](experimental-3d/models.md#trigger-gameplay-at-a-clip-marker)

### Rendering and depth

- <a id="color-the-scene-by-distance"></a>[Color the scene by distance](experimental-3d/rendering.md#color-the-scene-by-distance)
- <a id="draw-into-a-scene-canvas"></a>[Draw into a scene canvas](experimental-3d/rendering.md#draw-into-a-scene-canvas)
- <a id="draw-a-sky-through-gaps-in-opaque-geometry"></a>[Draw a sky through gaps in opaque geometry](experimental-3d/rendering.md#draw-a-sky-through-gaps-in-opaque-geometry)
- <a id="sample-the-opaque-scene-depth"></a>[Sample the opaque scene depth](experimental-3d/rendering.md#sample-the-opaque-scene-depth)
- <a id="provide-depth-from-a-custom-renderer"></a>[Provide depth from a custom renderer](experimental-3d/rendering.md#provide-depth-from-a-custom-renderer)
