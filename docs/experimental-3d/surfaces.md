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

### Emit particles at a contact

Pass a reusable array of mesh layers to a daylight world. Use a raycast’s
`hit.point` and `hit.normal` for a surface impact. Each emission takes its own
copy of the contact pose and continues while subsequent bursts play.

```tua
local world = Scene3D.world({ lighting = "daylight", particleLimit = 128 })
local landingDust = {
  { asset = assets.ring, count = 1, lifetime = 0.5, size = 0.1, endSize = 4, offset = 0.02 },
  { asset = assets.puff, count = 24, lifetime = 1.5, size = 0.1, peakSize = 0.7, speed = 2 },
}
-- On impact
world:emit(landingDust, hit.point, hit.normal)
-- Once per simulation update, before drawing
world:updateParticles(dt)
```

Author meshes with local +Y pointing away from the surface. Distances are
world units, velocities are units per second, and lifetime is in seconds.
`radius` sets the initial ring of spawn positions, `speed` spreads particles
in the tangent plane, and `lift` moves them along the normal. Radial angles and
speeds vary per burst. Use `acceleration = { x = 0, y = -9.8, z = 0 }` for world-space gravity.
Optional `drag` damps velocity exponentially per second. Scale interpolates from `size` to `endSize` (default
zero), optionally passing through `peakSize` at 25% of the lifetime. The world
removes expired instances. The shared cap defaults to 256 and accepts zero.
Layers consume available slots in order. The return value is the number spawned.

### Vary particles within one layer

Use a number or a `{ min = ..., max = ... }` range for lifetime, size, radius,
radial speed, lift, normal offset, and billboard rotation (radians). Each range
is sampled once per particle. Numeric radial speed retains the original ±25%
spread. Supply equal endpoints for exact radial speed. The default ring places
particles around the perimeter. Use `shape = "disk"` to fill its area.

```lua
local sparks = { {
  art = spark, count = 100, shape = "disk", radius = 0.8,
  lifetime = { min = 0.4, max = 0.65 }, size = 0.04,
  speed = { min = 3, max = 8 }, rotation = { min = 0, max = math.pi },
  opacityOverLife = { { 0, 1 }, { 0.7, 1 }, { 1, 0 } },
} }
world:emit(sparks, hit.point, hit.normal)
```

Curve keys use normalized age from zero to one with linear interpolation.
`sizeOverLife` multiplies sampled size and replaces the peak/end-size envelope.
`opacityOverLife` affects billboard art. Both burst and continuous emitters
use the same layer format.

### Emit a filled cone

This example runs inside a Tua project with Scene3D enabled:

```lua
local world = Scene3D.world({ lighting = "daylight", particleLimit = 128 })
local art = Scene3D.billboardArt(function(p)
  p:rectangle("fill", -0.5, -0.5, 1, 1)
end)
local up = { x = 0, y = 1, z = 0 }
local origin = { x = 0, y = 0, z = 0 }
local burst = { {
  art = art, shape = "cone", count = 100, angle = math.rad(50), radius = 0.1,
  length = 5, speed = { min = 5, max = 10 }, lifetime = 2,
  size = { min = 0.01, max = 0.02 }, acceleration = { x = 0, y = -20, z = 0 },
  velocityLimit = { speed = 1, decay = 6, sizeDrag = 0.2 },
  collisionPlane = { point = origin, normal = up, bounce = 1 },
} }
assert(world:emit(burst, origin, up) == 100)
world:updateParticles(1 / 60)
world:release()
```

The emission normal is the cone axis. Each particle starts on a sampled ray
through the base disk. The center ray points along the axis and the rim rays
make the specified half-angle with it. The base disk is sampled uniformly by
area; distance along each ray is uniform from zero to `length`. This fills the
interior. Length is measured along the ray, so the outer rays end below the
central tip. Speed follows the ray; lift adds velocity along the axis.

`velocityLimit` exponentially reduces excess speed at `decay` per second.
Optional `sizeDrag` adds damping proportional to initial size and current speed.
The one-sided world-space plane uses a normalized copy of its normal and a point
defaulting to the burst origin. Contact uses half the initial particle size as
its radius. Restitution `bounce` ranges from zero (slide) to one (reflect).
Pass the terrain contact point and normal to align a burst with a slope.

### Continuous emitters

Use `world:startEmitter` for drifting dust or other repeated effects. Supply
`art = Scene3D.billboardArt(...)` on a layer to draw camera-facing particles,
or use the same mesh asset layers as a burst.

```tua
local dust = world:startEmitter(dustLayers, {
  rate = 12, position = center, extent = { x = 5, y = 2, z = 5 },
})
dust:setPosition(nextCenter)
world:updateParticles(dt)
dust:stop()
```

The rate counts emissions per second. Each emission spawns the layer counts at
a uniformly sampled point inside the world-axis-aligned half extents. Moving or
stopping the emitter affects future particles. Keep advancing the world to let
existing particles expire. Emitters share the burst cap and discard excess
emissions when full. After a long frame, surviving new particles start at the
age they would have reached during that interval.

### Looping GPU particle fields

For drifting dust, rising embers or steady rain, create a field once and advance
the world with your simulation clock. Each billboard starts at a seeded position
in the spawn box and a staggered phase. Its center follows
`spawn + velocity * age + 0.5 * acceleration * age²` until its lifetime loops.
Size and RGBA interpolate linearly. Angular velocity uses radians per second.

```tua
local field = world:addParticleField({
  position = { x = 0, y = 2, z = 5 },
  extent = { x = 2, y = 1, z = 2 },
  count = 64, seed = 7, lifetime = 2,
  velocity = { x = 0, y = 0.7, z = 0 },
  acceleration = { x = 0.1, y = 0, z = 0 },
  size = 0.06, endSize = 0.01,
  color = { 1, 0.8, 0.3, 1 }, endColor = { 1, 0.2, 0, 0 },
})
world:updateParticles(dt)
```

The solid pass draws each visible field with one static indexed mesh. The vertex
shader evaluates motion and spin without a compute shader or per-frame mesh
upload. The default sprite is a soft disc. Supply a borrowed `texture` and
`angularVelocity` for spinning leaves or flakes. Choose `blendMode = "add"`
for glowing sparks. Fields use camera fog and
test against opaque depth. Transparent particles draw in mesh order, so dense
overlapping smoke can show sorting artifacts.

`field:setPosition(point)` moves the entire field including live particles.
`field:release()` returns its reserved count to the shared world particle budget.
Releasing the world also releases its fields. Use a CPU emitter for bursts,
moving emission trails, mesh particles or collision responses.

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

A painted material accepts a `ramp` image, `bias`, `specular` (enabled, size,
edge softness), `specularColor`, `rim` (enabled, size, light alignment, softness)
and `rimColor`. Enabled values in these triples and quadruples are 0 or 1.
Omitting specular gives a matte surface. Use
`{ foliage = Scene3D.foliageMaterial(options) }` for foliage cards, or
`grass = true` with a textured blade mesh, a height gradient ramp and
`windStrength` / `windSpeed` for grass. Grass UV V runs from 0 at the root to 1
at the tip. Grass receives shadows. Opaque parts and alpha-cutout foliage cast
them by default; `castShadow = false` disables casting for a part.

The world caches one shadow map across views. Placing, moving or removing a model,
editing visible primitive geometry, or changing the sun direction refreshes it
on the next solid draw. Camera movement changes specular highlights without
refreshing that map. Foliage shadows use the resting canopy pose.
`world.sun.shadowUpdates` counts completed shadow passes for inspection.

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
