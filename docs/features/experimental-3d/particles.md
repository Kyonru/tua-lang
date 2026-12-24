---
icon: lucide/sparkles
---

# Particle effects

| What should happen? | Use | What the game owns |
| --- | --- | --- |
| A landing or impact creates a short burst oriented to the surface | `world:emit` | The contact point and normal, plus the decision to emit once |
| A moving source leaves a trail that lingers behind it | `world:startEmitter` | Move the emitter with the source and stop it when emission ends |
| Dust, snow or embers continuously fill a volume | `world:addParticleField` | The field position, particle count and lifetime |

Call `world:updateParticles(dt)` once per simulation tick and draw the world in
solid mode. Bursts and continuous emitters use a daylight world. GPU fields
also work in an ordinary world. All three share `particleLimit`: for example,
a field reserving 64 slots in a world with a limit of 96 leaves 32 slots for
live bursts and emitters. Remove the field to make those slots available again.

## Emit particles at a contact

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

## Vary particles within one layer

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

## Emit a filled cone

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

## Continuous emitters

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

## Looping GPU particle fields

For drifting dust, rising embers or steady rain, create a field once and advance
the world with your simulation clock. Each billboard starts at a seeded position
in the spawn box and a staggered phase. Its center follows
`spawn + velocity * age + 0.5 * acceleration * age²` until its lifetime loops.
Size and RGBA interpolate linearly. Angular velocity uses radians per second.

```tua
-- During level setup, with a world that has at least 64 free slots.
local field = world:addParticleField({
  position = { x = 0, y = 2, z = 5 },
  extent = { x = 2, y = 1, z = 2 },
  count = 64, seed = 7, lifetime = 2,
  velocity = { x = 0, y = 0.7, z = 0 },
  acceleration = { x = 0.1, y = 0, z = 0 },
  size = 0.06, endSize = 0.01,
  color = { 1, 0.8, 0.3, 1 }, endColor = { 1, 0.2, 0, 0 },
})
function love.update(dt)
  world:updateParticles(dt)
end

function love.quit()
  field:release()
  world:release()
end
```

With a stationary camera, the embers rise, shrink and fade from amber to red.
Changing the seed rearranges their starting positions. To keep emitted sparks
behind a moving torch, use the continuous emitter above: moving a field moves
all of its existing billboards together.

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

[Method signatures and return values](reference.md#particles) · [Option fields](records/index.md)
