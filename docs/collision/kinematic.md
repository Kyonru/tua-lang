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
type Layer = "player" | "wall" | "sensor"
type Owner = { name: string }

local options: CollisionOptions<Layer, Owner> = {
  layers = { "player", "wall", "sensor" },
  cellSize = 64,
}
local world = Collision.new(options)
local player = world:add({
  layer = "player",
  owner = { name = "courier" },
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
assert(x == 84 and y == 30)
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

![A jumping player with indexed platform and wall bounds outlined](../assets/examples/collision-platformer.png)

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
and sensor outlines.

Source: [collision workshop](https://github.com/Kyonru/tua-lang/tree/main/examples/framework/collision).
See the [API reference](reference.md) for all signatures.
