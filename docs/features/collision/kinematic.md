---
icon: lucide/move
---

# Swept collision

`Collision` indexes axis-aligned rectangles in world coordinates.
The game controls velocity and movement. A sweep finds all relevant
bounds between the current and requested positions so thin walls can stop
fast-moving objects even when the end position would be beyond the wall.

## Move and slide

```luau
type Layer = "player" | "wall" | "sensor" | "shot"
type Owner = { name: string }

local options: CollisionOptions<Layer, Owner> = {
  layers = { "player", "wall", "sensor", "shot" },
  cellSize = 64,
}
local world = Collision.new(options)
local player = world:add({
  layer = "player",
  owner = { name = "courier" },
  group = "courier",
  x = 0,
  y = 0,
  width = 16,
  height = 16,
})
world:add({
  layer = "wall",
  owner = { name = "wall" },
  x = 100,
  y = 0,
  width = 2,
  height = 120,
})

local hits: { CollisionHit<Layer, Owner> } = {}
local x, y = world:move(player, 400, 30, nil, hits)
assert(x == 84 and math.abs(y - 30) < 0.000001)
assert(hits[1].normalX == -1)
```

Coordinates describe the top-left corner and full positive width and height.
The collider's read-only `x` and `y` fields also update after moving.
Make bounds changes using `world:update(collider, x, y, width?, height?)`
for a teleport or resize, or `move` for swept movement.

A solid defaults to `slide`. Movement along the surface is retained; movement
into its normal stops. For a projectile, use `response = "stop"` to stop at
the first solid. A `cross` contact is reported without stopping movement.
If either collider is a sensor, the contact uses `cross` unless excluded
or ignored. A moving trigger can therefore pass through a solid wall.

When two surfaces meet, the sweep reports every collider reached at the
first blocking time, including a landing exactly at the end of the tick.
For example, a floor and a wall can both report a hit. Check all the
normals for ground support. Adjacent tiles on a flat floor share the
floor normal, so the player slides across their seam.

```luau
local movement: CollisionMoveOptions<Layer, Owner> = {
  layers = { "wall", "sensor" },
  response = "slide",
  responses = { sensor = "cross" },
}
world:move(player, 90, 60, movement, hits)
```

Choose layers with `layers`, exclude a specific collider with `ignore`,
and use `responses` to override a layer's movement response. Run movement
inside a fixed simulation tick. Resolve gameplay effects after the sweep,
when it is safe to remove a collider.

## Collision groups

Give the player and its shots the same `group` name to prevent friendly
fire. Use a different name for each team or owner. A layer describes what
an object is. A group describes which other objects it should pass through.

```luau
local bullet = world:add({
  layer = "shot",
  owner = player.owner,
  group = "courier",
  collidesWith = { "player", "wall" },
  x = player.x,
  y = player.y,
  width = 6,
  height = 4,
})
world:move(bullet, 200, bullet.y, { response = "stop" }, hits)
assert(hits[1].collider.layer == "wall")
```

The two objects share a starting position. The shot can still hit players
in other groups. Both objects' `collidesWith` lists must allow the other
layer. Omitting a list allows all layers, and an empty list allows none.
The game can narrow this further with a movement filter.

These rules also apply to sensor events and platform rides. Spatial
queries have no moving object to compare against. Pass
`{ excludeGroup = "courier" }` to a query to skip that group.

## Platforms and character movement

In the [collision workshop](https://github.com/Kyonru/tua-lang/tree/main/examples/framework/collision),
press **2** for platformer mode. Use **A/D** to move, **Space** to jump
and **S** to drop. The line under the first ledge shows its travel range.

![The courier riding a moving ledge with collision bounds visible](../../assets/examples/collision-platformer.png)

Press **3** to try the lift. It picks up the courier, rises vertically,
then travels diagonally through the scanner. Wait for the straight part
of the descent. Press **S** once to land on the lower shelf and again to
reach the floor.

![The lift carrying the courier into the scanner above the lower shelf](../../assets/examples/collision-lifts.png)

Set `oneWay = true` on a ledge to let a player jump through its underside
and land on top. For a solid elevator, omit that field. The following
example starts with the player standing on a lift.

```luau
type Layer = "player" | "platform"
local settings: CollisionOptions<Layer, string> = {
  layers = { "player", "platform" },
}
local world = Collision.new(settings)
local lift = world:add({
  layer = "platform",
  owner = "lift",
  x = 0,
  y = 80,
  width = 96,
  height = 8,
  oneWay = true,
})
local actor = world:add({
  layer = "player",
  owner = "courier",
  x = 24,
  y = 64,
  width = 16,
  height = 16,
})
local crossings: { CollisionPlatformCrossing<Layer, string> } = {}
local character = world:character(actor, {
  speed = 205,
  jumpSpeed = 430,
  gravity = 900,
  maxFallSpeed = 600,
  coyoteTime = 0.08,
  jumpBuffer = 0.10,
})

local function tick(dt: number, axisX: number, jump: boolean, drop: boolean)
  world:movePlatform(lift, lift.x + 40 * dt, lift.y, nil, crossings)
  character:step(dt, axisX, jump, drop)
end

tick(1 / 120, 0, false, false)
assert(character.ground == lift)
tick(1 / 120, 0, false, true)
assert(not character.grounded)
```

Call `tick` from your [fixed-step simulation](../fixed-step.md). Move
platforms first, step each character once, then poll sensors. If a rider
would hit a ceiling or wall, the platform and all riders stop together.

`world:movePlatform(lift, x, y)` finds nearby characters automatically.
For cargo, set `rider = true` when adding its collider. To restrict a lift
to specific passengers, pass a [rider list](reference.md#moving-platforms)
as the fourth argument. The example passes `nil` to keep automatic discovery
while collecting crossings.

The optional `crossings` array records sensors touched during the ride.
Check `crossing.body` to distinguish the lift from a rider. This catches
fast passes that end outside the sensor, even when the character's own
step starts after the crossing.

Pass jump and drop presses once per input edge. Coyote time lets a jump
succeed briefly after walking off a ledge. Jump buffering remembers a
press made just before landing and launches the jump on the next tick.
Set either window to zero to disable it. A drop skips only the supporting
ledge, even when two ledges are within one step. For a custom controller,
use `{ ignore = ledge }` to skip one collider or `{ dropThrough = true }`
to bypass all one-way surfaces during a call to `world:move`.

[Controller options and state](reference.md#character-controller) ·
[Moving platform limits](reference.md#moving-platforms)

## Sensors

A sensor is a collider created with `sensor = true`. Poll
`world:sensorEvents(player, filter?, out?)` after moving for the tick.
The first overlapping poll returns an `enter` record; later overlapping
polls return no new event. Leaving returns `exit`.

```luau
local events: { CollisionSensorEvent<Layer, Owner> } = {}
for _, event in ipairs(world:sensorEvents(player, nil, events)) do
  print(event.kind, event.sensor.owner.name)
end
```

A projectile can cross a sensor completely within one sweep. The movement
contact records describe that crossing even if there is no final overlap.
Removing either collider discards its sensor history immediately.

## Query the world

| Method | Result |
| --- | --- |
| `queryRect(x, y, width, height, filter?, out?)` | Colliders with positive-area overlap |
| `queryPoint(x, y, filter?, out?)` | Colliders containing the point, including their boundary |
| `querySegment(x1, y1, x2, y2, filter?, out?)` | Contacts along the finite segment, sorted by distance fraction and collider ID |

```luau
local ray: { CollisionRayHit<Layer, Owner> } = {}
world:querySegment(0, 12, 200, 12, { layers = { "wall" } }, ray)
if ray[1] then
  print(ray[1].x, ray[1].y, ray[1].collider.owner.name)
end
```

Supply the same dense output array on each tick to reuse storage. The
returned array is the provided array, with unused entries cleared. Hit
records in the array can be overwritten by the next operation, so copy
a record's fields when keeping historical events.

## Ownership and limits

Use a typed record or numeric ECS ID as the owner. Remove the collider
when destroying its game object. `world:clear()` removes all bounds
and sensor histories for reuse; `world:close()` ends the world.

- The solver handles AABBs, with sequential movement of one collider at a time.
- Exact touching is allowed when sliding tangentially. Movement uses up
  to eight sweep legs, including minimum translations for starting overlaps.
  A trapped object stops at the last resolved position.
- Queries use a sparse uniform grid. Extremely broad bounds or queries
  fall back to a bounded walk over existing objects.
- Exact circles, arbitrary rotated polygons, forces, stacked rigid bodies and
  joints are available through [native physics](physics.md).

`world:inspect()` reports live colliders, occupied grid cells and unusually
large bounds. Call `world:drawDebug()` inside LÖVE's draw callback to see solid
and sensor outlines. If a busy area slows down, sample
[`world:inspectSpatial(true)`](reference.md#spatial-diagnostics) once a second
to locate crowded cells and measure lookup work over each interval.

Source: [collision workshop](https://github.com/Kyonru/tua-lang/tree/main/examples/framework/collision).
See the [API reference](reference.md) for all signatures.
