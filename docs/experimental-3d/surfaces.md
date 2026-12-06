---
icon: lucide/layers
---

# Placement, terrain and water

Use a retained primitive for a deck, a sampled field for the ground and a water surface for the pond. Over the same X/Z position, a terrain sample gives the bed height, a downward world ray can hit the deck, and the pond reports the water depth. Pick the query according to what the actor is standing on or moving through.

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

`world:addPlane({ center = { x = 0, y = 0, z = 0 }, width = 10, depth = 6 })` places a zero-thickness rectangle centered on the local X/Z plane. It accepts the same material, Euler rotations and positive scale as a box. Both sides render and accept ray hits. The contact normal faces the incoming ray, with local +Y used for coplanar rays. A plane has no interior. Use a box for a deck with thickness and player capsule collisions.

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
