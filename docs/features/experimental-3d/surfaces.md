---
icon: lucide/layers
---

# Placement, terrain and water

Use a retained primitive for a deck, a sampled field for the ground and a water surface for the pond. Over the same X/Z position, a terrain sample gives the bed height, a downward world ray can hit the deck, and the pond reports the water depth. Pick the query according to what the actor is standing on or moving through.

## Place models in a daylight world

Use a daylight world to share one directional sun across retained models, foliage,
boxes, ramps and terrain. The direction points along the rays, from the sun toward
the scene. Colors are RGB triples and intensity is a multiplier.

```tua
local world = Scene3D.world({ lighting = "daylight" })
world.sun:setDirection({ x = -0.5, y = -0.8, z = 0.3 })
world.sun:setColor({ 1, 0.96, 0.89 }, 1)
local car = world:addModel(assets.car, { position = { x = 1, y = 0, z = 5 } })
local twin = world:addModel(assets.car, { position = { x = 5, y = 0, z = 5 } })
twin:setTransform({ position = { x = 8, y = 0, z = 5 }, yaw = math.rad(65) })
world:draw(camera)
```

An asset can be a loaded Scene3D model or a record with a `parts` array. Each
part contains a Scene3D `mesh` and an optional `material`. Define the
parts once and keep the asset alive until its instances have been removed.
An instance takes its own position, scale and Euler angles. The optional third
placement argument supplies material replacements by one-based part index.
Use `setPosition(point)` to move an instance while preserving its orientation and scale.
Use `setTransform(pose)` to replace the whole pose. Omitted angles default to zero
and omitted scale defaults to one on all axes. A changed pose refreshes shadows on
the next draw. Reapplying the same pose reuses the cached shadow map.

<a id="emit-particles-at-a-contact"></a>
<a id="vary-particles-within-one-layer"></a>
<a id="emit-a-filled-cone"></a>
<a id="continuous-emitters"></a>
<a id="looping-gpu-particle-fields"></a>

For bursts, trails and looping GPU fields, see [Particle effects](particles.md).

### Point lights

Use up to four unshadowed point lights to illuminate painted mesh models near a lamp
or flash. Set the range in world units. Intensity falls with squared distance and
fades to zero at the range boundary. Calling the setter replaces the list. An
empty list restores the sun-only shader. Point lights leave the sun shadow cache
valid. Foliage cards, grass blades and primitive terrain use directional lighting.

```tua
world:setPointLights({
  { position = { x = 1, y = 2, z = 5 }, color = { 1, 0.3, 0.1 }, intensity = 4, range = 8 },
})
```

### Materials and shadow updates

A painted material accepts a `ramp` image, `bias`, `specular` (enabled, size,
edge softness), `specularColor`, `rim` (enabled, size, light alignment, softness)
and `rimColor`. Enabled values in these triples and quadruples are 0 or 1.
Omitting specular gives a matte surface. Use
`{ foliage = Scene3D.foliageMaterial(options) }` for foliage cards, or
`grass = true` with a textured blade mesh, a height gradient ramp and
`windStrength` / `windSpeed` for grass. Grass UV V runs from 0 at the root to 1
at the tip. Grass receives shadows. Opaque parts and alpha-cutout foliage cast
them by default; `castShadow = false` disables casting for a part. A model
face turned away from the sun is in its own shadow. Its shadow fades in over
the last few degrees before the face turns away.

The world caches one shadow map across views. Placing, moving or removing a
model that casts a shadow, editing visible primitive geometry, or changing the
sun direction refreshes it on the next solid draw. A model with no casting
parts moves without a refresh. Camera movement changes specular highlights
without refreshing that map. Foliage shadows use the resting canopy pose.
`world.sun.shadowUpdates` counts completed shadow passes for inspection.

### Choose shadow quality

A shadow pass draws every casting model and primitive into the shadow map. On
a small GPU, a pass every frame can cost more than the scene itself. Each lit
pixel then compares its depth with the map. Change the settings at any time:

```tua
world.sun:setShadows({ resolution = 1024, filter = "hard" })
hiker:setCastShadow(false)
```

| Setting | Effect |
| --- | --- |
| `enabled = false` | Skip shadow passes and comparisons, and free the map. Faces turned away from the sun stay dark. |
| `resolution` | Draw a smaller or larger map. A change redraws the map once. |
| `filter = "hard"` | Compare one texel instead of blending four, for crisp texel-sized edges. Changing the filter does not redraw the map. |
| `instance:setCastShadow(false)` | Leave a placement out of the map, so moving it no longer redraws the map. |

A moving character that casts a shadow redraws the whole map on every frame
it moves. To keep the map still, stop the character casting and draw a small
dark shape under its feet instead. The sun keeps lighting the character's
faces either way. `world.sun:getShadows()` returns the current settings, for a
settings menu or HUD.

A game can keep a few named profiles as plain tables and apply one with
`setShadows`. The [island example](lens.md#try-the-island) switches between
four:

- **Dynamic**: shadows on, 2048-pixel map, soft edges, and the hiker casts.
- **Static**: the same map, but the hiker shows a dark disc instead.
- **Handheld**: a 1024-pixel map with hard edges, and the disc.
- **No shadows**: shadows off, and the disc.

On an RG35XX Plus handheld (Mali-G31 GPU, 640×480), one run of the island
gave these mean frame times with the hiker walking. Each frame waited for the
GPU to finish, so the times include work hidden below the 60 Hz display cap.

| View | Dynamic | Static | Handheld | No shadows |
| --- | --- | --- | --- | --- |
| Pixel view, 160 lines, with tilt-shift | 61 ms | 34 ms | 33 ms | 31 ms |
| Full resolution | 74 ms | 67 ms | 62 ms | 54 ms |

The walking hiker's shadow redraws the whole island's map every frame, which
nearly doubles the frame in the pixel view. With few pixels to light, the
other settings change little there. At full resolution each pixel's
comparison costs more, so a smaller map, hard edges or no shadows save more.
Baked lighting would cost about the same as no shadows. The hiker's
collision checks took about 12 ms of each walking frame on the handheld's
CPU. Standing still, the pixel view took 20 to 22 ms.

For thin silhouettes such as wires, request multisampling when creating the world
with `Scene3D.world({ lighting = "daylight", msaa = 4 })`. The internal scene canvas
requests 0 (default), 2, 4, or 8 samples. The graphics driver may supply fewer.
When drawing into a caller-provided canvas, its allocation determines the sample count.
Shadow filtering uses four depth comparisons regardless of the scene sample count.
`world:remove(instance)` removes only that placement. `world:release()` releases
lighting resources; the original meshes and images remain owned by the caller.

## Move or remove a placed object

Keep the handle returned by `addBox`, `addRamp` or `addPlane`. Update any of its placement fields in world units and radians. Omitted fields retain their current values. Scale is absolute relative to the authored dimensions.

```tua
crate:setTransform({ center = { x = 2, y = 3.5, z = 0 }, yaw = math.rad(90) })
-- The next raycast sees the updated crate and returns the same handle.
world:remove(crate)
```

A failed transform leaves the previous placement intact. Removal invalidates the handle, and another world rejects it. Terrain can be removed; its sampled grid defines its spatial coordinates. When unloading a scene, call `world:release()` to invalidate its remaining instances and free its meshes, shader and render target. Images, stacks and cached art supplied by the caller can be reused in another world. Transform updates teleport static geometry. Games own rider motion for moving platforms.

## Place sampled terrain

Supply either the baked height array or a sampler as the second argument to `Scene3D.heightfield(grid, heights)`. A sampler receives world X and Z, returns a finite world-space Y and runs exactly once per vertex at construction in X-first row order. For example, `Scene3D.heightfield(grid, function(x, z) return 0.2 * math.sin(x + z) end)` produces a static field. Subsequent rendering and collision queries use the stored heights.

```tua
local field = Scene3D.heightfield({
  originX = -2, originZ = -1,
  cellsX = 1, cellsZ = 1,
  spacingX = 4, spacingZ = 2,
}, { 0, 0, 0, 4 })
local ground = world:addTerrain(field, { color = { 0.3, 0.6, 0.4 } })
local height, gradeX, gradeZ = field:surface(1, 0.5)
```

Provide one world-space Y value per vertex, with X advancing first. A grid of 16 × 16 cells takes 17 × 17 samples. Construction copies the grid and samples. Both rendering and queries split each cell between its high-X/low-Z corner and low-X/high-Z corner. Within the footprint, `surface` gives elevation and the two slopes in world units. Outside it, sampling extends the adjacent edge plane. Use `footprintRange(x0, z0, x1, z1)` for placement: it returns the lowest and highest elevation over the whole rectangle, or nil for an empty or overhanging footprint. These queries use colon method calls.

`world:raycast` picks terrain together with boxes and ramps and returns world distance and a unit normal. For collision, the terrain fills the space beneath the triangulated top within its closed footprint. A ray entering under an outer edge hits that boundary; a strictly embedded origin gives distance zero and a zero normal. The renderer draws the top triangles. For a velocity or segment calculation, `field:rayDepth(x,y,z,dx,dy,dz)` returns the parameter in origin + direction × parameter, or infinity on a miss. `field:corners(column,row)` returns the four world heights in X-first order for a zero-based cell, including for custom shaders.

## Shape terrain from a height image

Paint the ground as a grayscale PNG in any image editor, then read it with `Scene3D.heightmap(image, settings)`. Black is the `low` world height and white is `high`. The result is an ordinary `SceneHeightfield`: add it to a world, sample it and use it as a water bed.

```tua
local ground = Scene3D.heightmap(imageData "assets/island-height.png", {
  low = -2.4,
  high = 10.8,
  spacing = 1,
})
world:addTerrain(ground, { color = { 0.48, 0.69, 0.39 } })
local y = ground:surface(4, -2)
```

Each pixel is one grid corner, so an image W pixels wide and H tall makes (W − 1) × (H − 1) cells. Columns run along +X and rows along +Z, starting at the top-left pixel, as in LDtk and image editors. `spacing` is the world distance between neighboring pixels. The map is centered on the world origin unless `originX` and `originZ` place its top-left pixel. `field:grid()` returns the resulting origin, spacing and cell counts, for code that builds its own ground mesh from `field:corners`. To draw the ground in flat-colored facets instead, see [Color the ground](#color-the-ground).

Save heights as 16-bit grayscale PNGs. 16 bits keep gentle slopes smooth; 8 bits give 256 levels, which show as steps on long, shallow slopes. Tua reads the red channel, so a gray image in any color mode works. LÖVE keeps all 16 bits when it decodes the image.

The image can be:

- **`imageData "path"`**: Tua completes the path and reports a missing file when it checks the project. Release a large image after construction, or let the garbage collector free it.
- **A path string**: the constructor reads the file and releases it.
- **A decoded PGM**: the result of `PGM.decode(bytes)` or a `builtin = "pgm"` pipeline. Plain Lua tests use it without LÖVE.

Ship the PNG rather than baking heights into Lua. On a Mac, LÖVE decodes a 1025 × 1025 16-bit PNG in about 8 ms, five times faster than `PGM.decode`. The same map as a Lua table is several times larger, and a generated Lua source over 1 MiB fails to build.

To place objects over the same ground in LDtk, give the PNG to the [level importer](../levels/authoring.md#shape-the-ground-with-a-height-map) as its `heightMap`. The grid's size, origin and height range then come from its manifest.

### Choose how hard the terrain steps

`terrace = { step, hardness, base }` raises shelves every `step` world units above `base`. The shelves follow the ground's contour lines, and neighboring shelves meet halfway between their heights. `hardness` decides how the ground gets from one shelf to the next:

- **0** keeps the painted slope.
- **1** makes each shelf flat and joins it to the next with a vertical wall on the halfway line.
- **In between**, a ramp takes the middle `1 - hardness` of each step, and the rest of the step is flat.

Ground below `base` stays as painted, which keeps a beach running smoothly into the sea. `base` defaults to `low`.

```tua
local ground = Scene3D.heightmap(imageData "assets/island-height.png", {
  low = -2.4,
  high = 10.8,
  terrace = {
    step = 1.2,
    hardness = 0.6,
    base = 0.3,
  },
})
```

![The island height map drawn by groundMesh with terraces of hardness 0, 0.6 and 1, each above a cross-section of its collider through the summit](../../assets/experimental-3d/terrain/terrace-hardness.png)

Draw terraced ground with [`Scene3D.groundMesh`](#color-the-ground). It cuts the painted ground along the contour lines, so the edge of a shelf curves with the hill rather than following the grid. Each wall takes the cliff color of the band above it, every other shelf a little darker, like layers of rock. Where the painted ground climbs several steps within a pixel, as on the crag above, the shelves crowd into narrow rings; use a wider `step` for broader shelves. `scripts/render-terrain-figures.py` redraws this figure from the island example's height map.

The field that `Scene3D.heightmap` returns is the collider, and it follows the drawn shelves: walking, climbing, `surface` and raycasts stop at the walls and stand on the shelves. It samples the terraced ground `detail` times per pixel along each axis, 4 by default, so a wall stands within a quarter of a pixel of where it is drawn. `field:grid()` reports that finer grid. Memory and build time grow with the square of `detail`: from the island's 45 × 45 map, the terraced collider has 177 × 177 corners and takes about 9 ms to build on a Mac.

#### Mix slopes, ramps and walls

`hardnessMap` gives each grid corner its own hardness. It is a grayscale image the size of the height image, read like it: a path, image data or a decoded PGM. Black keeps the painted slope, the terrace's `hardness` makes its ramps, and white makes vertical walls. Values in between blend the two nearest shapes, so a cliff can fade into a ramp, and a ramp into a slope, across a few pixels. Paint black where walls must not stand, such as along a trail.

```tua
local ground = Scene3D.heightmap(imageData "assets/island-height.png", {
  low = -2.4,
  high = 10.8,
  terrace = {
    step = 1.2,
    hardness = 0.6,
    base = 0.3,
    hardnessMap = imageData "assets/island-hardness.png",
  },
})
```

### Color the ground

`Scene3D.groundMesh(field, style)` draws any heightfield as flat-shaded, low-poly ground with one color per facet. It returns a mesh asset. Use it as a model part, so the ground takes the daylight ramp and shadows like the rest of the scene, and keep the field as the hidden collider. Here `ramp` is the scene's painted diffuse ramp, as in [Materials and shadow updates](#materials-and-shadow-updates):

```tua
local ground = Scene3D.heightmap(imageData "assets/island-height.png", {
  low = -2.4,
  high = 10.8,
})
local GROUND: SceneGroundStyle = {
  bands = {
    {
      top = 0.55,
      color = { 0.95, 0.86, 0.64 },
    },
    {
      top = 7,
      color = { 0.56, 0.79, 0.40 },
      cliff = { 0.58, 0.52, 0.56 },
      speckle = {
        color = { 0.45, 0.70, 0.36 },
        share = 0.35,
      },
    },
    {
      color = { 0.97, 0.97, 1.00 },
    },
  },
  cliffAngle = math.rad(52),
  paint = imageData "assets/island-ground.png",
}
local asset: SceneModelAsset = {
  parts = {
    {
      mesh = Scene3D.groundMesh(ground, GROUND),
      material = {
        ramp = ramp,
      },
    },
  },
}
world:addModel(asset, {
  position = { x = 0, y = 0, z = 0 },
})
world:addTerrain(ground, nil, {
  visible = false,
})
```

The bands run from lowest to highest. A facet belongs to the first band whose `top` is above its center, and only the last band may leave out `top`. Within its band, a facet takes:

1. **The band's `cliff` color** when the facet is steeper than `cliffAngle`. The angle is in radians and defaults to π/4, the default walking limit, so by default the ground looks like a cliff where it is too steep to walk up. A band without a cliff color keeps its color on any slope, like a beach or a snowfield.
2. **The band's `speckle` color** on about `share` of its other facets. The choice depends only on each facet's place in the grid, so every run and every platform speckles the same facets.
3. **The band's `color`** everywhere else.

The `paint` image draws over every facet that is not a cliff, pixel by pixel, in a layer just above the ground. A trail keeps the shape it was painted with instead of following the facets, and pixels with alpha below one half are clear. The layer belongs to the mesh asset: a model draws it as one more part that casts no shadow. With `paintEdges = "facet"`, a facet takes the painted pixel over its center instead, for paint as chunky as the facets.

![The island's ground colored by height bands, then with cliff colors and a speckle, then with a painted trail](../../assets/experimental-3d/terrain/ground-colors.png)

Paint trails, fields and plazas on a transparent PNG in the exact colors to draw. The image stretches over the whole map, whatever its size, so it can hold as much detail as you paint into it. Paint much finer than the camera shows can shimmer as the camera moves: from its usual distance, the island's camera shows about four pixels of paint to a world unit. The island paints its trail at 16 pixels to a unit, so the soft rim and pebbles keep their shape when the camera comes close, and the pebbles stay sparse so they do not crowd into noise from afar. Paint skips steep facets, so a trail can cross a crag without coloring its walls. `paint` is image data or a path; the constructor reads a path and releases it.

A [level manifest](../levels/authoring.md#color-the-ground-and-preview-it-in-ldtk) can hold the same style as JSON, hand it to the game as `level.ground`, and draw it into a top-down preview to place objects over in LDtk. Its paint can also be [drawn in LDtk tile layers](../levels/authoring.md#paint-the-grounds-texture-in-ldtk), where LDtk's rules lay a path's edges and corners as you paint its cells.

The facets split each cell along the same diagonal as the collision surface, so the ground the player stands on is the ground they see. Each facet has its own three vertices and a normal for flat lighting, so the island's 44 × 44 cells make 11,616 vertices. Terraces cut the facets into more pieces: with hardness 0.6, the island's ground has 20,820 vertices and its paint layer 2,646, built in about 19 ms on a Mac. The mesh owns the small palette texture and the paint layer it creates, and `mesh:release()` releases them.

### Reshape the ground while the game runs

Load the height and paint images through an [`Assets` manager](../resources.md) instead of `imageData`, and the ground can change while the game runs. Under [`tua dev`](../../tooling/hot-reload.md), saving either image makes the manager load it again and count a revision. When the revision changes, place the new ground, then remove the old one:

```tua
local assets = Assets.new("assets")

local function decode(path: string): ImageData
  return love.image.newImageData(path)
end

-- The ground's drawn model and hidden collider, from the current images.
local function placeGround(world: SceneWorld)
  local field = Scene3D.heightmap(assets:load("island-height.png", decode), {
    low = -2.4,
    high = 10.8,
  })
  GROUND.paint = assets:load("island-ground.png", decode)
  local mesh = Scene3D.groundMesh(field, GROUND)
  local asset: SceneModelAsset = {
    parts = {
      {
        mesh = mesh,
        material = {
          ramp = ramp,
        },
      },
    },
  }
  return {
    field = field,
    mesh = mesh,
    model = world:addModel(asset, {
      position = { x = 0, y = 0, z = 0 },
    }),
    collider = world:addTerrain(field, nil, {
      visible = false,
    }),
  }
end

local ground = placeGround(world)
local seen = assets:revision()

function love.update(dt: number)
  -- Under `tua dev`, a saved image counts a revision.
  if assets:revision() ~= seen then
    seen = assets:revision()
    -- Build the new ground first, so an unreadable image keeps the old one.
    local ok, fresh = pcall(placeGround, world)
    if ok then
      world:remove(ground.model)
      world:remove(ground.collider)
      ground.mesh:release()
      ground = fresh
      sea:setTerrain(fresh.field)
    end
  end
end
```

Build the new ground before removing the old one, so an image that cannot be read leaves the game as it was; `tua dev` prints the manager's error. Read the images from the manager again after each revision, as `placeGround` does, since the manager releases the ones it replaced. `sea:setTerrain(field)` has the water measure its depths over the new ground: its foam, color and ripples follow the new shore.

Anything else placed from the ground's heights moves the same way, such as trees, rocks and their colliders. Put characters back on the ground with `world:supportCapsule` from above their feet. The [island example](https://github.com/Kyonru/tua-lang/tree/main/examples/3d/scene3d-island) reshapes this way when its images or its [LDtk level](../levels/authoring.md#color-the-ground-and-preview-it-in-ldtk) are saved, and its Terrain page uses the same path to change the terraces while you play. On the Mac, the island reshapes in about 22 ms. With a release build of `tua`, a saved image reaches the screen in about 0.85 s and a saved LDtk level in about 1 s, most of it the rebuild in `tua dev`.

## Place and style a ramp

The ramp rises along local +X. Its base spans the full X/Z footprint, and its high end is vertical. Both boxes and ramps use the center of their bounds as the pivot. Tua multiplies each size dimension by its positive local scale, applies `roll` (Z), `pitch` (X), and `yaw` (Y) in that order in radians, then places the pivot at `center`. Positive yaw turns local +X toward world −Z. Picking returns world-space normals after scaling and rotation.

```tua
local moss = { color = { 0.38, 0.74, 0.46 }, outlineWidth = 0.025, ditherLevels = 5 }
world:addRamp({
  center = { x = 2, y = 0.5, z = 0 },
  size = { x = 2, y = 1, z = 1 },
  yaw = math.rad(90),
  scale = { x = 1.5, y = 1, z = 1 },
  material = moss,
})
```

Reuse the same material on boxes, ramps, image billboards and sprite stacks. Each placement or frame submission copies its values. An explicit placement `color` overrides the material color. In the solid pass, `outlineWidth` adds a black band inside each visible face edge, measured in world units. Triangle diagonals stay hidden. `ditherLevels` selects 2–256 levels per RGB channel with an ordered 2×2 screen-space pattern. Omit either setting to disable that effect.

For a billboard, pass the material with its height. For a stack, pass it with the dimensions of that instance. The material color multiplies the artwork. The black outline follows opaque texels along the cutout and the outer boundary of each sprite or slice. Transparent pixels stay clear, and the outline width uses the same world units as on solids.

```tua
world:draw(camera, "solid", function(frame)
  frame:billboard(beacon, feet, { height = 2, material = moss })
  frame:stack(battery, { position = feet }, { width = 1.5, depth = 1, height = 1, material = moss })
end)
```

## Finite planes

`world:addPlane({ center = { x = 0, y = 0, z = 0 }, width = 10, depth = 6 })` places a zero-thickness rectangle centered on the local X/Z plane. It accepts the same material, Euler rotations and positive scale as a box. Both sides render and accept ray hits. The contact normal faces the incoming ray, with local +Y used for coplanar rays. A plane has no interior. A horizontal plane can support an upright capsule. Use a box when the deck needs thickness or solid sides, and a [one-way plane](movement.md#one-way-platforms) when the player should jump through from below.

## Interactive water and walking wakes

Place an elliptical surface with its center at the **water level** and its full width and depth
in world units. The terrain supplies the bed height. Omitting terrain gives the ellipse a
uniform depth of one world unit. The helper samples a static bed on creation.

```tua
local pond = Scene3D.waterSurface({
  center = { x = 9, y = 0.54, z = 12 },
  size = { x = 10.8, z = 8.4 },
  terrain = field,
})
local wake = pond:wakeEmitter()
-- After moving this actor, once per simulation update:
wake:move(actor.x, actor.feet, actor.z, dt)
pond:update(dt, { x = 0.85, z = 0.36 })
-- In each world's solid draw callback:
frame:water(pond)
```

Give each moving actor its own emitter. Steps push a crest ahead of the feet and a trough behind.
Dry ground, feet above the surface and teleports reset the stride. An emitter needs no manual
release. For isolated impacts call `pond:disturb(x, z, { strength = 0.35 })`; a negative
strength depresses the surface. It returns true for an accepted impulse. `pond:depthAt(x, z)`
returns water depth above the bed, or zero on dry ground and outside the ellipse.

The 49 × 37 wave grid advances at 20 Hz. The 147 × 111 painted texture refreshes for the
view's eye and daylight independently of simulation. For a custom room shader, consume
`pond:texture(eye, daylight)` before preparing the next view. This is one reusable canvas.
Pass an optional alpha-silhouette panorama to `pond:setReflection(image)`; the caller owns
that image. A surface owns its mesh, simulation texture, canvas and shader. Call
`pond:release()` at scene teardown.

A literal `Scene3D.waterSurface` member reference includes the water helper and its embedded
shader. If selecting the factory using a computed key, explicitly require `tuascene3d_water`
alongside Scene3D to declare the package dependency.

### Wash water up a shore

Add `shore` settings to draw stylized water: a color that deepens away from the ground,
drifting wave crests, and foam where the water meets the ground. The water also moves up and
down around its resting level. Each wash rushes up the shore for the first 30 percent of its
period, then slowly draws back. A new surface starts at its lowest point.

```tua
local sea = Scene3D.waterSurface({
  center = { x = 0, y = 0, z = 0 },
  size = { x = 90, z = 90 },
  terrain = field,
  shore = {
    rise = 0.16,
    period = 5,
  },
})
```

![Swells roll past the island and wave caps drift with them, while the waterline climbs the beach and falls back unevenly and foam rings the sand, the dock posts and a stone](../../assets/experimental-3d/water/water-shore.gif)

| Setting | Default | Effect |
| --- | --- | --- |
| `rise` | Required | Height from the lowest to the highest water in world units, from 0 to 1. Half of it lies above the resting level and half below. |
| `period` | 5 | Seconds per wash. |
| `foam` | 0.12 | Thickness along the view, in world units, over which foam builds up toward flat ground. Steep faces use 3.5 times as much. |
| `clarity` | 0.6 | Thickness along the view at which the water reaches its deep color and stops showing the ground under it. |

A shore surface draws after the opaque layers of each view and reads their depth. For each
pixel it measures the water between the surface and whatever lies under it along the view:

- Thin water is light turquoise and shows the ground through it. The color deepens up to
  the `clarity` thickness.
- Wave crests come from a noise pattern with a threshold. Only the highest crests show on
  open water. They are stretched across the wind passed to `update`, drift downwind and
  are bent by a slower pattern. One tile of the pattern covers about 13 units of water,
  so copies of a crest do not line up toward the horizon. A finer copy crosses the wind
  at an angle, and broad calmer and choppier stretches drift with the wind. A stronger wind moves the crests faster and raises more
  of them.
- Within the `foam` thickness the threshold falls, so the crests merge into solid foam
  at the ground. The foam follows the waterline up the beach and also rings dock posts,
  rocks and wading characters. The pass rebuilds the ground under the water from the depth.
  Steep ground gets a deeper foam range, so posts and rocks show a band about as wide as the
  beach does.

After the water, the pass writes the surface depth, so billboards and depth of field treat
the water as a surface.

Call `update` once per simulation update to move the water and its waves. `pond:level()`
returns the current water height. `depthAt` and wakes measure from that height.

Reading the scene depth needs a readable depth canvas without multisampling. In a world with
`msaa`, in a direct draw into a multisampled canvas or a depth target that cannot be read,
and on a system without readable depth formats, the surface draws as opaque water in its
deep color. It still rises and falls, but draws no waves, swells or foam.

### Roll swells onto a shore

A wash lifts the whole surface at once. Add `waves` to the shore settings to raise swells
that travel across the water instead. Where a crest reaches the ground, the foam line climbs
the beach, and it falls back in the trough behind it, so the waterline moves unevenly along
the shore.

```tua
local sea = Scene3D.waterSurface({
  center = { x = 0, y = 0, z = 0 },
  size = { x = 90, z = 90 },
  terrain = field,
  shore = {
    rise = 0.06,
    period = 7,
    waves = {
      height = 0.35,
      length = 5,
      period = 3,
    },
  },
})

-- Each update:
sea:update(dt, { x = 1.8, z = 0.9 })
local swimmerLevel = sea:level(player.x, player.z)
```

| Setting | Default | Effect |
| --- | --- | --- |
| `height` | Required | Height from trough to crest in world units at full wind strength. |
| `length` | 4 | Distance between crests of the longest swell in world units. |
| `period` | 3 | Seconds between crests of the longest swell passing a point. |

The wind passed to `update` drives the swells. They travel in its direction, and their
height grows with its speed up to the full `height` at 2.5 units per second. Without wind
the water is flat. Five swells add up: the longest runs straight downwind, and four shorter
ones cross it at angles to either side, so the crests and troughs scatter instead of
forming straight lines or diagonal rows. A shorter swell travels more slowly, as on deep
water. Crests catch more light
and troughs fall darker in flat steps, and the highest crests carry more of the drifting
wave caps.

With a point, `pond:level(x, z)` returns the height of the swells there, so a swimmer can
ride them. `depthAt` and wakes include the swells. The depth that the pass writes for later
layers and the lens holds the moving surface.

A surface with swells is a grid of about five vertices per shortest swell, up to 128 by 128
cells across the whole water. Longer swells need fewer cells.

### Change the shore while the game runs

`pond:setShore(settings)` replaces the shore settings of water created with them, for
example to calm the sea at night or raise it for a storm. It takes the same table as
`shore`, so leave out `waves` to return to a flat surface that only washes up and down. The
wash and the swells keep their place in time, so changing the foam or the swell height
does not restart them. `pond:getShore()` returns a copy of the current settings with the
defaults filled in.

```tua
-- Calm the sea: keep the wash and the foam, and drop the swells.
local shore = sea:getShore()
if shore then
  shore.waves = nil
  sea:setShore(shore)
end
```

Adding or removing `waves` rebuilds the surface between a flat disc and the wave grid, as
can changing the swell `length`; other settings change in place. Invalid settings raise
an error and leave the water as it was. Water created without `shore` has none to change.

## Draw foliage with a cutout material

Create the material once and share it across plants. A horizontal ramp selects the
canopy color from the surface normal and the direction toward the light. Transparent
pixels in the shape texture leave both color and depth untouched.

```tua
local leaves = Scene3D.foliageMaterial({
  shape = image "assets/leaf.png",
  ramp = image "assets/canopy-ramp.png",
  facing = "fixed",
  alphaCutoff = 0.45,
  windStrength = 0.12,
  windSpeed = 0.3,
})

-- crown was created with Scene3D.indexedMesh and has authored canopy normals.
world:draw(camera, "solid", function(frame)
  frame:foliage(crown, { position = { x = 3, y = 0, z = 2 } }, leaves, elapsed)
end)
```

Use `fixed` for authored geometry, `leaf` to expand leaf vertices around their
original positions toward the camera using the direction from the center of each
leaf's UV square, or `object` to orient a whole crown to the view. Set `cardSize`
in local units for leaf expansion or as a multiplier for object facing. Normal
offset moves a facing surface outward. The optional time argument is in seconds,
so gameplay controls the wind clock. The material snapshots scalar and vector
settings and borrows its textures. Keep textures alive until the last draw.

An optional fill image modulates the lighting ramp using `fillAmount` and
`fillScale`. Set `flipV` for bottom-origin artwork. Use `rimColor` (RGBA),
`rimPower` and `rimStart` for silhouette highlights. The solid pass applies the
camera fog and the same depth projection as meshes, sprites and terrain. Materials
compile their shader variant on first draw. The optional foliage runtime is
bundled when the enabled project's code references the foliageMaterial factory.
A dynamic lookup needs an explicit require of tuascene3d_foliage.

For packed geometry, `Scene3D.adoptMesh(buffer, extent)` transfers ownership of a
LÖVE triangle mesh to a Scene3D mesh asset. Supply VertexPosition (float3),
VertexTexCoord (float2) and VertexNormal (float3) attributes. Extent is the
maximum absolute vertex coordinate on each local axis, measured from the pivot.
Call the returned asset's release method once after its final draw. The caller
retains ownership of the textures.

[Method signatures and return values](reference.md#world-and-placement) · [Option fields](records/index.md)
