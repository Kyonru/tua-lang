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
| `world:movePlatform(platform, goalX, goalY, riders?, crossings?)` | Actual x, actual y, number of riders carried |
| `world:character(actor, options)` | `CollisionCharacter<L, O>` controlling an existing solid collider |
| `world:queryRect(x, y, width, height, filter?, out?)` | `{ CollisionCollider<L, O> }` |
| `world:queryPoint(x, y, filter?, out?)` | `{ CollisionCollider<L, O> }` |
| `world:querySegment(x1, y1, x2, y2, filter?, out?)` | `{ CollisionRayHit<L, O> }` |
| `world:sensorEvents(collider, filter?, out?)` | `{ CollisionSensorEvent<L, O> }` |
| `world:inspect()` | `{ colliders, cells, large }` counts |
| [`world:inspectSpatial(reset?)`](#spatial-diagnostics) | `CollisionSpatialStats` with cell occupancy and lookup counters |
| `world:drawDebug()` | Draw outlines in collider ID order in stock LÖVE |
| `world:clear()`, `world:close()` | Release indexed objects and sensor history |

`CollisionOptions` contains required `layers` (unique names), optional
`cellSize` (default 64), and optional `initial`, an array of collider
specifications to add during construction.

`CollisionSpec` contains required `x`, `y`, `width`, `height`,
`layer` and a non-nil `owner`. The following fields are optional.

| Field | Default | Behavior |
| --- | --- | --- |
| `sensor` | false | Report crossings and overlap transitions |
| `rider` | false | Allow automatic platform discovery. Characters opt in automatically. Sensors cannot ride |
| `oneWay` | false | Block downward movement through the top face only. Mutually exclusive with `sensor` |
| `group` | nil | Members with the same nonempty string ignore one another |
| `collidesWith` | All layers | Allow contacts with the listed layers. Both sides must allow a pair |

`CollisionCollider` exposes the required fields, `sensor`, `rider`, `oneWay`, `group`
and a stable numeric `id` as read-only values. The world copies the mask at
creation. A removed collider no longer belongs to the world.

`CollisionFilter` supports these optional fields:

| Field | Meaning |
| --- | --- |
| `layers` | Allow only the listed layers |
| `ignore` | Exclude a specific collider |
| `includeSensors` | False excludes sensor colliders |
| `excludeGroup` | Skip a named group |

`CollisionMoveOptions` extends that filter with `response` (default
`slide`), `responses` (per-layer overrides) and `dropThrough` (default false).
With `dropThrough = true`, this move ignores blocking one-way surfaces.
Explicit `cross` responses and spatial queries use the full rectangle.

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
| `CollisionPlatformCrossing` | `body` (platform or rider), `sensor`, `time` (fraction of requested travel) |

Rect and point results are ordered by collider ID. Segment hits are
ordered by time then ID. Swept hits are reported once per collider at its
first reachable contact and ordered by time then ID. Simultaneous contacts
are included even when one requests `stop`. A sensor on either side uses
`cross` unless excluded or ignored. An overlap may
have time zero; a segment starting inside a collider has zero normal.
A supplied output array and its hit records may be reused.

### Spatial diagnostics

`world:inspectSpatial(true)` returns a snapshot, then resets the lookup
counters. Omit `true` to keep accumulating. `world:clear()` resets both
the grid and the counters. Sampling walks the occupied cells and their
entries. Use `world:inspect()` for inexpensive per-frame counts.

| Field | Meaning |
| --- | --- |
| `cellEntries` | Current grid entries. A collider counts once per cell it occupies. Large colliders stored separately are excluded |
| `maxCellOccupancy` | Most entries in any one cell, or zero for an empty grid |
| `busiestCellX`, `busiestCellY` | Grid indices of that cell, or `nil` for an empty grid. Ties use the lowest x, then y |
| `queries` | Lookups since reset, including internal searches during movement, grounding and sensor checks |
| `candidates` | Sum of distinct colliders per lookup after spatial pruning and before layer and contact filtering |
| `maxCandidates` | Largest candidate count from a single lookup since reset |
| `fallbackQueries` | Lookups that walked all colliders because the search bounds were too large for a grid scan |

Multiply the busiest cell's indices by `cellSize` to locate its top-left
corner. A crowded cell can be expensive even when `candidates / queries`
is low. The grid visits the entries before pruning distant colliders.
Replay the same sequence with a smaller `cellSize` and compare tick
time, `maxCellOccupancy` and `cellEntries`. Smaller cells can reduce
crowding while increasing the number of entries per collider.

### Moving platforms

`world:movePlatform(platform, goalX, goalY, riders?, crossings?)` takes an
absolute goal. Both layer masks and collision groups apply in every mode.

| Fourth argument | Eligible passengers |
| --- | --- |
| Omitted or `nil` | The grid finds riders along the platform's path. Binding a character sets its collider's `rider` flag for its lifetime. Other colliders opt in at creation |
| `{ actor, crate }` | Only the listed colliders, even if their `rider` flag is false. Use a dense array of live colliders in the same world. Duplicates count once |
| `{}` | No passengers |

The platform and riders must be distinct and cannot be sensors.

Riders standing on top move with the platform. A rising platform stops
at a new rider's feet and carries them on its next move. At an exact
corner, a lift moving up and under a rider first lifts them vertically.
The lift slides under the rider until it reaches full horizontal overlap
or another rider blocks the way. Horizontal carry starts on the next
move with positive horizontal overlap.
One-way platforms let eligible riders pass through the sides and underside.
Other solids are obstacles. The first obstruction limits travel for
the whole group. This method does not simulate side pushes or stacks of
rigid bodies.

Pass a reusable `{ CollisionPlatformCrossing<L, O> }` array to collect
sensor contacts along the reachable path, including initial overlaps at
time zero. Entries are sorted by time, then body ID and sensor ID.
Read them before reusing the array. These contacts are independent of
`character:step` hits and `sensorEvents` overlap history.

### Character controller

`world:character(actor, options)` binds one existing solid, two-sided
collider. The controller reads `CollisionCharacterOptions` at creation.
Distances use world units and time uses seconds. Positive y points down.

| Option | Required or default | Meaning |
| --- | --- | --- |
| `speed` | Required | Nonnegative horizontal speed at full input |
| `gravity` | Required | Positive downward acceleration |
| `jumpSpeed` | Required | Positive upward launch speed |
| `maxFallSpeed` | Unlimited | Positive terminal downward speed |
| `coyoteTime` | 0 | Jump grace period after leaving ground |
| `jumpBuffer` | 0 | Time to keep an early jump press |

`character:step(dt, axisX, jump?, drop?)` advances a positive time step
with horizontal input from −1 to 1. Pass boolean press edges. Dropping from
a one-way surface takes priority over jumping and clears both jump windows.
Only that surface is ignored until the actor clears it or lands elsewhere.
A descending lift cannot catch the actor again during the drop. Passing
upward through a one-way ledge grants neither support nor a ride.

Coyote time starts at the last supporting edge, even when the actor
lands and runs off a tiled ledge in one tick. A jump press still buffered
at landing launches on the following tick, even if the buffer expires
between those ticks.
The returned hit array is reused on the next step.

| Read-only field | Meaning |
| --- | --- |
| `collider` | The controlled collider |
| `grounded`, `ground` | Whether supported and the supporting collider, or nil. Lowest ID breaks ties |
| `velocityY` | Signed vertical speed |
| `hitCeiling` | Whether the last step hit a ceiling |
| `wallNormalX` | Last horizontal blocking normal, or zero |

The controller samples support at creation and each step. Discard it with
the actor. Removing its collider or clearing the world ends its usable lifetime.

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
| `physics:drawDebug()` | Draw registered native geometry and all [joint anchors](physics.md#inspect-and-draw) |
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
