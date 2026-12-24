---
icon: lucide/boxes
---

# Exploring prefabs and programmable objects in Tua

**Status — 2D prototype implemented.** See [Night Shift results](#night-shift-results). Can a game author define a crate, pressure plate or enemy once, place several copies with different settings, and understand who owns each copy’s state and resources? Start with ordinary typed modules. Use the prototype to decide whether Tua needs a shared lifecycle helper. The 3D release can proceed independently.

## What gets shared?

A prefab is a reusable definition. A programmable object is an instance with game-authored behavior. A crate can use a prefab with no behavior at all. A plate needs to remember who is standing on it. An ECS enemy can get all of its behavior from systems that already run once per simulation tick.

| Scope | Pressure plate example | Lifetime |
| --- | --- | --- |
| Definition | Local positions of the base and pad, default size, shared artwork, behavior functions | Reused by every placement that refers to the definition |
| Instance | World pose, occupants, current pressed state, collider handles | Created on placement and cleaned up on removal |
| Level wiring | Which door responds to this plate | Owned by the level that connects the two instances |
| Shared simulation | Actor positions and the system that updates active plates | Owned by the game world and independent of camera count |

Treat definition data as read-only. Test two placements with different overrides and mutate one after spawn. Its sibling and the authored defaults should retain their original values. Use one root pose for a multi-part object and check that rotating or moving it keeps visuals and collision aligned.

## First prototype

Build a crate, a pressure plate and a door in a small example. Use typed module functions for placement options and returned handles. Give both colliders of a test actor the same game owner. The proposed caller below uses game-defined modules and Tua’s existing signal convention.

```tua
local door = Door.spawn(level, { center = doorway })
local plate = PressurePlate.spawn(level, { center = landing })
plate.events:on("pressed", function()
  door:open()
end)
```

Have the level own the subscription and specify what happens if either endpoint disappears. Start with box overlap queries during simulation. Group contacts by owner and emit a press only on the transition from zero occupants to one or more. Keep the door open until the final occupant leaves. Draw the scene from two cameras and count simulation events. Existing placement handles, collision layers, owners, ECS entities and signals supply the pieces for this experiment. [Spatial queries](../features/experimental-3d/scene3d.md) · [ECS](../features/ecs.md) · [Signals](../features/signals.md)

## Implementation and decision steps

1. **Establish the module baseline.** Place two plates linked to different doors and ten inert crates. Record the typed code needed for creation, wiring and teardown. Check editor completion for placement options and confirm that a misspelled option and an invalid value are diagnosed. Use the exercise to identify any tooling gaps.
2. **Test ownership under failure.** Walk an actor with two colliders onto a plate, add a second actor, then remove them one at a time. Check for one press and one release. Remove an occupied plate, remove its door during event dispatch, unload the level twice, and inject a failure after the first collider is registered. Define the door’s response when its active plate disappears. Check that collider, subscription and update counts return to baseline and shared assets remain usable.
3. **Try a second implementation style.** Spawn an enemy through the same authoring pattern, backed by an existing ECS entity and system. Keep one authoritative health and pose. Try a 2D switch as a packaging fixture and inspect its built runtime inventory. The common pattern must work without pulling Scene3D into a 2D build.
4. **Measure the optimization claims.** Compare equivalent hand-authored placements and prefab placements at 1, 100 and 1,000 instances on the same camera path. Record spawn and teardown time, steady-state update time, draw calls, GPU uploads, Lua heap after collection and number of registered update callbacks. Inert crates should register zero callbacks. Confirm which resources the renderer actually shares. Test pooling separately with repeated enemy spawn and despawn, including whether an old handle can affect a reused instance. [Object pooling](../features/object-pooling.md)
5. **Choose the smallest useful API.** If typed modules give authors clear ownership and concise teardown, publish the pattern and worked examples. If multiple examples repeat the same failure-prone cleanup, prototype a scoped lifecycle helper and rerun the same fixtures. Record what code it removes, editor behavior, runtime cost and unused-bundle behavior before proposing a public contract.

The outcome is a runnable example, regression fixtures, a measurement table and a short decision record. Revisit nested prefabs, serialized overrides and editor placement once an authoring example needs them. Player-authored programs at runtime would require a separate design for commands, execution and persistence.

## Walk-in mill composition result

The two-mill game example uses one typed door definition. A mill supplies its
local point conversion and a placement function that records each created
handle. The level iterates the live instances once per simulation tick.
Removing a mill drops it from that list and removes its geometry. Failure on
the second allocation rolls back the first. These operations use existing
Scene3D handles and ordinary typed modules.

The missing framework capability was carrying an authored numeric setting
through the LDtk bake. A prefab rule can opt in with
`"numbers": ["OpeningSpeed"]`. Each matching instance must supply that field
as a non-null LDtk Float or Int. The generated placement exposes the selected
values through `placement.numbers`. The game interprets the
speed in degrees per second and enforces its positive range.

## Night Shift results

**Decision.** Keep typed module factories. Use `scope:spawn` when an object
needs independent cleanup and `scope:spawnBatch` for objects that leave together.
Both own one child per call and roll back on failure. The game decides which values to
share, which components to attach and which handles to return. Normal module
completion and diagnostics cover the typed options and results. There is no
new declaration syntax or inspector.

The [workshop](../features/levels/prefabs.md) loads ten inert crates, two switches, two
gates and two drones. The crates share a batch and one scoped font. The
headless lifecycle test covers two colliders with one owner, a second owner,
removal during dispatch, failure after registration, cancellation, 500 pool
reuse cycles, two rooms with a shared patrol system and repeated unload.
The native replay switches couriers, draws two views, parks a courier inside
an open gate while the other leaves the plate and checks resource ownership after
a reload. The emitted project omits Scene3D, Motion and native Physics.

### Crate measurements

The [benchmark](https://github.com/Kyonru/tua-lang/blob/main/examples/framework/prefabs/tests/benchmark.lua)
compares the same collider dimensions, positions, stencil font and camera path.
Manual cleanup uses a reverse removal loop. Individual scopes check liveness
for every object. The batch shares a single cleanup function and keeps a
private array of handles to release. All three register zero crate update callbacks.

Local LÖVE 11.5 measurements with JIT disabled. CPU and heap values are medians
of 15 trials after warmup, rotating method order. Draw counts are medians of
five separate frames after warming the largest workload. Times are microseconds
for the whole population. Visibility
is the CPU cost of two view scans averaged over 240 positions, excluding drawing.
Heap is live Lua memory after collection relative to empty owners.

| Crates | Lifetime | Spawn µs | Close µs | Visibility µs | Live KiB | Draw calls for two views |
| ---: | --- | ---: | ---: | ---: | ---: | ---: |
| 1 | Manual | 3 | 2 | 0.12 | 0.9 | 2 |
| 1 | Individual | 4 | 2 | 0.22 | 1.4 | 2 |
| 1 | Batch | 4 | 2 | 0.13 | 1.6 | 2 |
| 100 | Manual | 137 | 42 | 9.80 | 73.7 | 4 |
| 100 | Individual | 197 | 74 | 16.49 | 123.1 | 4 |
| 100 | Batch | 149 | 46 | 10.31 | 75.3 | 4 |
| 1,000 | Manual | 1,575 | 445 | 158.64 | 736.1 | 4 |
| 1,000 | Individual | 2,579 | 695 | 239.30 | 1,228.5 | 4 |
| 1,000 | Batch | 1,651 | 477 | 165.12 | 744.8 | 4 |

Grouping stencil labels after crate geometry lets LÖVE batch the font draws.
The warmed draws reported zero additional
texture memory. This counter measures resident bytes and cannot establish GPU
upload counts. Use one cleanup for large static batches that always unload
together. Pay the per-object cost for independent removal or multi-step
construction. The smallest timings are close to the resolution of the host clock.
