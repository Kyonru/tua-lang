---
icon: lucide/move
---

# Movement, collisions and sensors

Start with the shape of the moving object. A cursor pick needs a ray, a character needs clearance around its feet and a projectile may need a swept radius. Use the query table below to choose a shape, then use layers and owners to select the participating objects.

## Choose the geometry for a query

| Authoring task | API | What participates |
| --- | --- | --- |
| Pick a surface with the mouse or a world-space ray | `world:raycast(ray, maxDistance)` | Retained boxes, ramps, planes, terrain and character hitboxes in that world |
| Find floor height and grade at X/Z | `field:surface(x, z)` | One sampled heightfield. A deck above it needs a world ray to select that layer. |
| Check clearance for a moving player | `world:sweepCapsule(shape, delta)` | Upright boxes and ramps, horizontal planes and sampled terrain. The capsule starts at its feet. |
| Check whether a player can stand | `world:overlapCapsule(shape)` | Deepest reported penetration across the included shapes, or nil when clear |
| Sweep a projectile radius or find objects inside a blast | `world:sweepSphere(center, radius, delta)` or `world:overlapSphere(center, radius)` | Sampled terrain plus boxes, ramps and finite planes at any rotation |
| Trace a projectile against moving actors | `targets:castSegment(start, finish)` | Upright cylinders and capsules registered by ID in that collider space |
| Draw a duck, impact sprite or layered prop | `frame:billboard(...)` or `frame:stack(...)` | Visuals submitted for this draw. Add pickable geometry for interactions. |

## Find support while falling

The beacon measures each update’s downward travel under gravity. It casts from its previous feet position and limits the ray to that travel distance. An upward-facing hit lands the beacon at the contact point and clears its vertical speed. A miss advances the fall. Repeating the query when grounded catches the first step off a ledge, and a deck above the feet cannot pull the beacon up from the underpass. The example assumes a point starting in free space or on a surface, and handles downward motion only. See `examples/3d/scene3d/src/falling.tua` in the Tua checkout.

For a doorway, choose the query by the question the game is asking. Use a ray
for a shot down its centerline. Use a capsule sweep for a player trying to walk
through. Aim close to the jamb: the ray can clear the edge while the capsule
touches it. This is a useful check that the opening admits the whole player.
Put an invisible sensor just inside the doorway if entry should trigger a sound.
The [sensor example](#nonblocking-sensor-queries) shows how to query it separately.

Try this in an empty world. The right jamb starts at X = 0.5. A player
centered at X = 0.3 has 0.2 units of lateral clearance:

```tua
local world = Scene3D.world()
local jamb = world:addBox({
  center = { x = 1, y = 1, z = 3 },
  size = { x = 1, y = 2, z = 0.4 },
})
local ray = { origin = { x = 0.3, y = 1, z = 0 }, direction = { x = 0, y = 0, z = 1 } }
assert(world:raycast(ray, 6) == nil)
local body = { feet = { x = 0.3, y = 0, z = 0 }, radius = 0.4, height = 1.8 }
local hit = world:sweepCapsule(body, { x = 0, y = 0, z = 6 })
assert(hit and hit.instance == jamb)
```

Move the feet to X = 0 and repeat the sweep. The 0.4-unit radius now fits
inside the 0.5-unit clearance and the sweep returns nil.

## One-way platforms

A finite plane has two blocking sides by default. Use `world:addPlane({ center = p, width = 4, depth = 2, collisionSide = "front" })` for a platform that a player can jump through from below. Its front is local +Y and rotates with the placement. Choose `"back"` to reverse it. The side setting applies to rays and volume queries. Rendering uses the existing plane material.

Sphere queries support rotated rectangles and rounded contacts at the finite edges. Upright capsules support horizontal planes. During motion a one-way plane accepts an approaching volume from its blocking side. A stationary overlap uses the capsule endpoint closest to that side. A thin box provides a distinct floor and ceiling when a deck needs thickness.

## Moving a queryable character

Use `world:addCharacter` when other objects need to pick, hit or collide with a moving upright capsule. The world stores its feet, radius and full height. The game supplies velocity, gravity and input, and draws the character using its current pose. A character collider works headlessly.

```tua
local body = world:addCharacter({
  owner = playerId,
  layer = "actors",
  feet = spawn,
  radius = 0.4,
  height = 2,
  maxDrop = 0.15,
  stepHeight = 0.25,
  maxSlopeAngle = math.rad(45),
})
local motion = body:move(delta, wasGrounded)
player.feet = motion.feet
local support = body:support(0.02)
if wantsToStand and body:tryHeight(2) then
  player.crouched = false
end
```

`body:move(delta, grounded?, filter?)` updates the collider before returning. Pass true for grounded movement to enable the configured steps and ground following. The default drop and step height are zero. `body:support(maxDrop, filter?)` uses the configured slope limit. `body:tryHeight(height, filter?)` resizes at the feet when there is clearance. All three skip the character itself and honor the caller’s query filter. `body:place(feet, filter?)` teleports the capsule, for example out of a vehicle or to a checkpoint. It passes through anything between the two points, and returns false without moving when the capsule would overlap a solid at the new spot. Standing on the ground does not count as overlapping. `body:shape()` returns a snapshot for drawing or inspection. Editing a snapshot or movement result leaves the collider at its committed pose.

Raycasts and volume queries against a character use the cylindrical middle and both spherical ends. Set `sensor = true` for a character that should appear only in queries that include sensors. A moving solid character sees other solids at their current poses. Movement order belongs to the game. Remove the character at despawn with `world:remove(body)`. Removing it or releasing the world invalidates the handle.

### Jump, glide, climb and swim

The island example's `src/hiker.tua` builds an adventure controller on one character collider. In most updates it calls `body:move` once and reads the result:

| Move | What the controller reads |
| --- | --- |
| Walk | A grounded move. `motion.support` keeps the hiker on the ground. Without support the hiker falls, with a short grace period for a late jump. |
| Jump and fall | Ungrounded moves under gravity. A contact facing up lands the hiker, and a contact facing down stops the rise. |
| Glide | The same air move, with the fall speed capped while jump is held. |
| Climb | A contact steeper than the walkable slope, pushed into for a moment. The hiker moves along the face toward its top while pressing into it and spends stamina. A floor contact, or no contact past the top edge, ends the climb. |
| Swim | The water's current `pond:level()`. Deep water holds the feet at a fixed depth below it, and a floor contact in the shallows walks the hiker out. |

A grounded move that rises without finding support has slid up a face too steep to stand on. The controller undoes it, as it does a move wedged into a corner, so pushing into a cliff never walks up it. Capsule and sphere queries skip solids whose bounds lie outside the swept volume, so props elsewhere in the world add little to each query.

### Drive a boat

The island's `src/boat.tua` moves a boat without a character collider. Two spheres along the keel stand in for the hull:

| Step | What the boat does |
| --- | --- |
| Drive | The engine pushes along the heading. Drag grows with speed, so full throttle settles at the top speed. The keel damps sideways speed, so the boat carves turns instead of sliding. |
| Steer | The rudder turns the boat in proportion to the water flowing past it, from the hull's speed or the engine's own stream. A stopped boat with its engine off does not turn. |
| Turn | Before the heading changes, `world:overlapSphere` tests both spheres at the turned position. A turn that would push the hull into a solid waits. |
| Travel | `world:sweepSphere` sweeps both spheres along the move and stops at the first contact, which bounces the boat off the beach, the dock or a rock. The spheres reach below the keel, so the hull stops in water before it touches the seabed. |
| Float | `pond:level(x, z)` at the bow, the stern and both sides sets the hull's height, pitch and roll through springs, with a slow rock on top. |

The hiker's collider waits where they boarded. Stepping off uses `world:supportCapsule` to find the dock or ground beside the boat, then `body:place(feet)` to put the collider there, or puts it in the sea beside the boat to swim.

## Sweeping player cover

Use sampled terrain, upright boxes and closed upright ramps for `world:sweepCapsule(shape, delta)`. The feet anchor, total height and radius describe an upright capsule. The height must be at least twice the positive radius. Delta is a displacement in world units. Boxes and ramps support yaw and positive nonuniform scale. A closed ramp has a walkable slope, a solid underside and finite side faces. Contacts on its edges and corners use the rounded query volume’s separation normal.

The first blocking contact gives the instance, travel fraction from 0 to 1, outward unit normal and initial penetration depth in world units. An embedded start returns fraction zero. A zero displacement tests overlap. Tangent and separating motion at a touching surface can continue. A clear sweep returns nil. The arena uses the result to keep tangential velocity while sliding along a crate. All included shapes must support capsule sweeping.

Use `world:supportCapsule(shape, maxDrop, maxSlopeAngle?, filter?)` to find a walkable surface within a vertical drop in world units. The slope limit is measured from horizontal in radians and defaults to 45°. The result includes the placement, owner, layer, sensor flag, outward normal, world-space contact point and the vertical gap. To follow the ground, subtract `support.gap` from the feet height. On a ramp the contact point is offset from the capsule’s vertical axis. A zero drop checks for current contact, treating gaps up to `radius × 1e-12` as zero to absorb roundoff after snapping. The result is nil for a ledge beyond reach, an embedded start or a steep first blocker. At equal travel and penetration the flatter surface wins. The query leaves the capsule in place, so a jumping character can skip ground following.

To stand from a crouch, call `world:canResizeCapsule(shape, standingHeight, filter?)`. It keeps the feet fixed and checks the path of the upper hemisphere for clearance. Ending exactly against a ceiling is allowed. One-way surfaces and filters follow the same rules as sphere sweeps. Shrinking or keeping the current height always fits. Both heights must be finite and span at least the capsule diameter. The query leaves the shape untouched, so the game can update its stance and camera tween together when it returns true.

Use `world:moveCapsule(shape, delta, filter?)` when game code owns the character’s pose. It sweeps the requested displacement, separates initial penetrations and projects the remaining travel along each blocking surface. Read `result.feet` for the final pose, `result.displacement` for the actual change and `result.contacts` for velocity or grounding decisions. The input shape and displacement are reusable. Each contact fraction refers to that sweep’s remaining travel. The filter selects blockers with the same rules as `sweepCapsule`; the default skips sensors. The solver resolves up to six contacts. A repeated zero-time tangent contact on the same face receives a separation of `min(1e-8, radius × 1e-8)` world units to clear floating-point roundoff. If the next sweep still blocks, `result.exhausted` is true and the unresolved travel is discarded. To follow ground after a grounded move, pass a fourth argument, such as `world:moveCapsule(shape, delta, filter, { maxDrop = 0.25 })`. The solver sweeps downward from the resolved pose, using the same filter and optional `maxSlopeAngle`. A walkable hit sets `result.support`, lowers the feet by its gap and includes that correction in the displacement. A ledge beyond reach leaves the character airborne. Upward requests and exhausted moves skip the probe. Omit the settings while jumping or falling to let the game apply gravity.

Set `stepHeight` alongside `maxDrop` to try stairs on grounded horizontal moves. For example, `{ maxDrop = 0.15, stepHeight = 0.3, maxSlopeAngle = math.rad(40) }` allows a 0.3-unit rise. If sliding leaves horizontal travel unfinished, the solver checks for support at the start, clearance for the full lift and horizontal travel, then a higher walkable landing. A successful step sets `result.stepped` and returns the landing in `result.support`; its gap is measured from the raised pose. While stepping onto the upper edge of a flat box, the top face qualifies the tread and the contact normal still describes the rounded capsule. This lets short ticks climb the same stair as long ticks and lets a paused character keep its footing. Rejected steps keep the ordinary slide result. Zero or omitted step height disables the retry. A low ceiling that blocks the configured lift prevents stepping.

```tua
local shape = { feet = player.feet, radius = 0.4, height = player.height }
local motion = world:moveCapsule(shape, { x = vx * dt, y = vy * dt, z = vz * dt })
player.feet = motion.feet
for _, contact in ipairs(motion.contacts) do
  if vy < 0 and contact.normal.y > 0.7 then vy = 0 end
end
```

Use `world:overlapCapsule(shape, filter?)` to inspect an entire capsule at a fixed pose. It returns the deepest initial penetration or nil. For a round volume use `world:sweepSphere(center, radius, delta, filter?)` against sampled terrain or arbitrarily rotated boxes and closed ramps. A sphere uses its world-space center and a positive radius. Sweeps return the earliest blocking contact. `world:overlapSphere(center, radius, filter?)` returns an array of all penetrating contacts in placement order, one per instance. A sphere just touching a surface has zero penetration and is absent from the array.

A heightfield uses its rendered triangles and the outer vertical sides of its footprint. A sphere can graze a ridge or the footprint boundary even when a center ray misses. An upright capsule contacts this downward-filled solid with its lower rounded end. For an embedded start the reported correction clears the field. In a concave valley where resolving one face would leave another penetration, the query supplies an upward escape distance.

Volume queries and raycasting accept an optional final filter. For example, `world:sweepCapsule(player, delta, { ignore = deck })` skips the deck during a ramp crossing while still stopping at crates. Use `world:raycast(ray, distance, { ignore = picked })` to pick the next surface behind an object. The handle must be live and belong to the queried world. The filter applies only to that call.

## Collision layers and owners

Give each placement a named `layer` and optionally an `owner`. A layer describes which queries should see it. An owner identifies the game object behind one or more colliders.

```lua
world:addBox({ center = feetCenter, size = bodySize, layer = "actors", owner = player })
world:addBox({ center = shieldCenter, size = shieldSize, layer = "actors", owner = player })
local shot = { mask = { cover = true, actors = true }, ignoreOwner = player }
local hit = world:raycast(ray, 80, shot)
if hit then
  print(hit.layer, hit.owner, hit.distance)
end
```

The default placement layer is `"default"`. Omitting `mask` includes every layer. An empty mask accepts none. Keys are case-sensitive layer names with boolean values. Reuse the same filter across queries. A mask, an ignored instance and an ignored owner can all apply together. Tables used as owners compare by identity. Overlaps return one contact per matching instance, so two colliders can report the same owner.

Boxes, ramps and planes accept these fields in their placement record. Use `world:addTerrain(field, material, { layer = "ground" })` for terrain. Filters apply before shape checks, so a capsule query can select upright boxes in a world that also contains terrain. Rendering draws visible geometry across all layers.

## Collision-only and decorative placements

Set `visible = false` on a box to use it as a collider for a sprite stack. Both solid and wireframe views hide the box, while picking, sweeps and overlaps can still hit it. The runnable Scene3D example uses the battery stack’s position, yaw and dimensions for its hidden box. Click the top of the battery to drop the beacon onto it.

Use `collision = false` to draw decorative geometry that spatial queries pass through. Both flags default to true and are independent of layer masks. Boxes, ramps and planes accept them in the placement record. Terrain accepts them in its third argument alongside the layer and owner. Changing a primitive’s transform preserves its flags.

## Nonblocking sensor queries

Set `sensor = true` on a placement to make it a pickup or trigger volume. All ray, sweep and overlap queries skip sensors by default, including standing clearance. Pass `sensors = "only"` for sensors alone or `"include"` for sensors and solids. Query results expose a boolean `sensor` field. Layer masks and exclusions still apply. A placement with `collision = false` participates in neither kind of query.

```tua
world:addBox({
  center = pickupCenter,
  size = pickupSize,
  visible = false,
  sensor = true,
  layer = "pickups",
  owner = pickupId,
})
local nearby = world:overlapSphere(playerCenter, radius, {
  sensors = "only",
  mask = { pickups = true },
})
```

Each overlap call samples the current world. The game can compare owners between simulation ticks when it needs enter and leave events.

## Make a pickup

Add this excerpt to the [first scene](index.md#build-a-scene-without-assets),
below the crate placement. Press **Space** to reach for the key on the crate.
The sensor is centered half a unit above the lid. The orange crate supplies
the visible landmark; the sensor supplies an independent interaction volume.

```tua
local key = world:addBox({
  center = { x = 0, y = 2.5, z = 3 },
  size = { x = 1, y = 1, z = 1 },
  layer = "pickups",
  sensor = true,
  visible = false,
})
local reach = world:monitorSphere(0.35, { sensors = "only", mask = { pickups = true } })

local function collectAt(position)
  local entered = reach:update(position)
  for _, item in ipairs(entered) do
    if item == key then
      world:remove(key)
      return true
    end
  end
  return false
end

function love.keypressed(button)
  if button == "space" then
    local collected = collectAt({ x = 0, y = 2.5, z = 3 })
    love.window.setTitle(collected and "Key collected" or "Crate is empty")
  end
end
```

Run `tua dev`. The first press changes the window title to **Key collected**.
Press again to see **Crate is empty**. The crate still blocks ordinary rays.
In a game with movement, call `collectAt` with the player’s position after
movement each tick and award the key when it returns true.

## Test projectile travel against moving actors

Create a collision space once. Register an upright cylinder by a positive integer ID and its bottom center in world units. Call `setCylinder` with the same ID after movement or a size change. Use `setCapsule(id, feet, radius, height)` for rounded ends. Height includes both caps and must span the diameter. Both setters update the same spatial index and replace the previous shape at that ID. For a projectile with a positive collision radius, use `targets:castSphere(start, finish, radius)`. It sweeps the projectile center against the rounded capsule or the sides, caps and circular rims of a cylinder. The hit point is the projectile center at entry. A sphere already touching or overlapping a target reports fraction zero. The space copies the coordinates. Call `remove(id)` when the actor despawns.

```tua
local targets = Scene3D.colliders()
targets:setCylinder(42, { x = 2, y = 0, z = 8 }, 0.5, 2)
local hit = targets:castSegment({ x = 2, y = 1, z = 0 }, { x = 2, y = 1, z = 10 })
if hit then
  print(hit.id, hit.fraction, hit.point.z)
end
```

The nearest hit includes both endpoints. Starting inside or on a cylinder returns fraction zero, including for a stationary point. Ties select the smallest ID. A miss returns nil. The space indexes registered cylinders in X/Z and tests their sides and caps in 3D. For separately owned terrain or cover, clip the segment at the obstruction and decide which hit wins an exact tie. Damage, piercing and impact effects stay in game code.

## Route a courier, move a lift and detect entry

The freight yard in `examples/3d/scene3d-yard` uses these calls. Press **R** to route the courier, **G** to change the gate and **L** to carry the purple passenger.

```tua
local points = { startFeet, gateFeet, sideFeet, goalFeet }
local links = { { 2, 3 }, { 4 }, { 4 }, {} }
local route = world:routeCapsule(body:shape(), points, links, 1, 4, {
  ignore = body,
  mask = { cover = true },
})
```

Each row in `links` contains the IDs reachable from that waypoint. Describe walkable surfaces with directed links, including the connections at each end of a bridge. Give the deck and underpass different IDs. At query time Tua sweeps the capsule along candidate links and returns the shortest clear route by 3D distance. The returned array includes both endpoints. A disconnected goal returns `nil`. Request another route when cover changes. This search is designed for small authored graphs. Ground support, the ability to jump a gap, and movement along the chosen route belong to the controller.

```tua
local traveled = lift:translateWithRiders({ x = 0, y = rise, z = 0 }, passengers)
local actualRise = rise * traveled
local monitor = world:monitorSphere(0.6, { sensors = "only", mask = { pickups = true } })
local entered, exited = monitor:update(playerFeet)
```

Supply live characters in the same world. The lift carries candidates whose feet already touch it. A ceiling or wall encountered by a rider clips the whole group's displacement. Process jumping before the lift update when a jump should detach immediately. The game owns the platform's track, clearance for the platform itself and momentum at departure.

Keep one monitor per observer and poll after simulation updates. The first poll reports current contacts as entered. Moving away or removing a sensor produces one exit on the next poll. A removed handle can still be compared by identity. An overlap that begins and ends between polls requires a sweep.

[Method signatures and return values](reference.md#movement-and-queries) · [Option fields](records/index.md)
