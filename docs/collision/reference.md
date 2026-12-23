---
icon: lucide/book-open
---

# Collision API reference

Layer `L` and owner `O` come from the typed options record provided to the
constructor. Both constructors require string layer names. Use a union of
string literals for completion and typo checks. A collider belongs to the
world that created or registered it.

## Collision

In Luau, use the built-in `Collision`. Plain Lua imports
`local Collision = require("tuacollision")`.

| API | Returns or effect |
| --- | --- |
| `Collision.new(options: CollisionOptions<L, O>)` | `CollisionWorld<L, O>` |
| `world:add(spec: CollisionSpec<L, O>)` | `CollisionCollider<L, O>` |
| `world:contains(collider)` | Boolean membership |
| `world:remove(collider)` | True if removed |
| `world:update(collider, x, y, width?, height?)` | Teleport/resize and reindex |
| `world:move(collider, goalX, goalY, options?, out?)` | Actual x, actual y, `{ CollisionHit<L, O> }` |
| `world:queryRect(x, y, width, height, filter?, out?)` | `{ CollisionCollider<L, O> }` |
| `world:queryPoint(x, y, filter?, out?)` | `{ CollisionCollider<L, O> }` |
| `world:querySegment(x1, y1, x2, y2, filter?, out?)` | `{ CollisionRayHit<L, O> }` |
| `world:sensorEvents(collider, filter?, out?)` | `{ CollisionSensorEvent<L, O> }` |
| `world:inspect()` | `{ colliders, cells, large }` counts |
| `world:drawDebug()` | Draw outlines in stock LÖVE |
| `world:clear()`, `world:close()` | Release indexed objects and sensor history |

`CollisionOptions` contains required `layers` (unique names), optional
`cellSize` (default 64), and optional `initial`, an array of collider
specifications to add during construction.

`CollisionSpec` contains required `x`, `y`, `width`, `height`,
`layer`, `owner` (non-nil) and optional `sensor` (default false).
`CollisionCollider` exposes those indexed values as read-only fields plus
a stable numeric `id`. A removed collider no longer belongs to the world.

`CollisionFilter` supports these optional fields:

| Field | Meaning |
| --- | --- |
| `layers` | Allow only the listed layers |
| `ignore` | Exclude a specific collider |
| `includeSensors` | False excludes sensor colliders |

`CollisionMoveOptions` extends that filter with `response` (default
`slide`) and `responses`, a map of layer-to-response overrides.

| Response | Meaning |
| --- | --- |
| `slide` | Stop the normal movement, keep the tangent |
| `stop` | Stop at the contact |
| `cross` | Report a contact without blocking |
| `ignore` | Skip the contact entirely |

| Record | Fields |
| --- | --- |
| `CollisionHit` | `collider`, `time` (fraction of movement), `normalX`, `normalY`, `response`, `overlap` |
| `CollisionRayHit` | `collider`, `time` (fraction of segment), `x`, `y`, `normalX`, `normalY` |
| `CollisionSensorEvent` | `sensor`, `kind` (`enter` or `exit`) |

Rect and point results are ordered by collider ID. Segment hits are
ordered by time then ID. Swept hits are reported once per collider at its
first reachable contact and ordered by time then ID. Simultaneous contacts
are included even when one requests `stop`. A sensor on either side uses
`cross` unless excluded or ignored. An overlap may
have time zero; a segment starting inside a collider has zero normal.
A supplied output array and its hit records may be reused.

## Physics

In a LÖVE project, use the built-in `Physics`. Plain Lua with LÖVE
imports `local Physics = require("tuaphysics")`.

| API | Returns or effect |
| --- | --- |
| `Physics.new(options: PhysicsOptions<L, O>)` | `PhysicsWorld<L, O>` |
| `physics.native` | Stock LÖVE physics `World` |
| `physics:register(fixture, spec: PhysicsSpec<L, O>)` | `PhysicsCollider<L, O>` |
| `physics:contains(collider)` | Boolean live registration |
| `physics:remove(collider)` | Unregister and destroy fixture; returns boolean |
| `physics:destroyBody(body)` | Unregister its fixtures and destroy body; returns boolean |
| `physics:step(dt, out?)` | `{ PhysicsContact<L, O> }` |
| `physics:defer(callback)` | Apply after the current step, or immediately outside it |
| `physics:inspect()` | `{ fixtures, bodies, joints }` counts |
| `physics:drawDebug()` | Draw registered native geometry |
| `physics:close()` | Destroy owned world |

`PhysicsOptions` contains required `layers` (1–16 unique names),
optional `gravityX`, `gravityY` (default 0), `sleep` (default true),
`onContact(event)` and `preSolve(a, b, contact)`.

`PhysicsSpec` contains required `layer` and non-nil `owner`,
optional `collidesWith` (allowed native layer names) and `sensor`.
`PhysicsCollider` exposes read-only `id`, `fixture`, `layer`, `owner`.

`PhysicsContact` contains `a`, `b` (registered colliders), `kind`
(`enter` or `exit`), and `sensor` (true if either fixture is a sensor).
The native world is locked during `preSolve`; body and fixture mutations
must run after the step. See [native rigid bodies](physics.md#contacts).
