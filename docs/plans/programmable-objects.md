---
icon: lucide/boxes
---

# Exploring prefabs and programmable objects in Tua

**Status — exploration.** Can a game author define a crate, pressure plate or enemy once, place several copies with different settings, and understand who owns each copy’s state and resources? Start with ordinary typed modules. Use the prototype to decide whether Tua needs a shared lifecycle helper. The 3D release can proceed independently.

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

Have the level own the subscription and specify what happens if either endpoint disappears. Start with box overlap queries during simulation. Group contacts by owner and emit a press only on the transition from zero occupants to one or more. Keep the door open until the final occupant leaves. Draw the scene from two cameras and count simulation events. Existing placement handles, collision layers, owners, ECS entities and signals supply the pieces for this experiment. [Spatial queries](../scene3d.md) · [ECS](../ecs.md) · [Signals](../signals.md)

## Implementation and decision steps

1. **Establish the module baseline.** Place two plates linked to different doors and ten inert crates. Record the typed code needed for creation, wiring and teardown. Check editor completion for placement options and confirm that a misspelled option and an invalid value are diagnosed. Use the exercise to identify any tooling gaps.
2. **Test ownership under failure.** Walk an actor with two colliders onto a plate, add a second actor, then remove them one at a time. Check for one press and one release. Remove an occupied plate, remove its door during event dispatch, unload the level twice, and inject a failure after the first collider is registered. Define the door’s response when its active plate disappears. Check that collider, subscription and update counts return to baseline and shared assets remain usable.
3. **Try a second implementation style.** Spawn an enemy through the same authoring pattern, backed by an existing ECS entity and system. Keep one authoritative health and pose. Try a 2D switch as a packaging fixture and inspect its built runtime inventory. The common pattern must work without pulling Scene3D into a 2D build.
4. **Measure the optimization claims.** Compare equivalent hand-authored placements and prefab placements at 1, 100 and 1,000 instances on the same camera path. Record spawn and teardown time, steady-state update time, draw calls, GPU uploads, Lua heap after collection and number of registered update callbacks. Inert crates should register zero callbacks. Confirm which resources the renderer actually shares. Test pooling separately with repeated enemy spawn and despawn, including whether an old handle can affect a reused instance. [Object pooling](../object-pooling.md)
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
values through `numbers?: { [string]: number }`. The game interprets the
speed in degrees per second and enforces its positive range.
