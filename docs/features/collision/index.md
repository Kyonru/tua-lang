---
icon: lucide/box-select
---

# Collision and physics

Use two independent helpers for two kinds of gameplay. Both integrate with
[fixed-step simulation](../fixed-step.md), [cleanup scopes](../scope.md) and
ordinary game objects or [ECS entities](../ecs.md).

| I want to… | Choose |
| --- | --- |
| Move a player along walls, land on platforms, or detect a fast projectile | [Collision](kinematic.md) |
| Jump through ledges, ride a lift, or drop to the floor | [Platforms and character movement](kinematic.md#platforms-and-character-movement) |
| Keep a projectile from hitting its owner | [Collision groups](kinematic.md#collision-groups) |
| Query axis-aligned bounds, a point, or a segment | [Collision](kinematic.md#query-the-world) |
| Find crowded cells and measure lookup work | [Spatial diagnostics](reference.md#spatial-diagnostics) |
| Simulate bouncing balls, rolling bodies, forces, circles, polygons or joints | [Physics](physics.md) |
| Build a pendulum, suspension or hinge | [Native joints](physics.md#connect-bodies-with-joints) |
| Animate a recoil, limb or loose cable | [Motion and IK](../motion/index.md) |
| React to triggers and contacts | [Collision sensors](kinematic.md#sensors) or [Physics contacts](physics.md#contacts) |

`Collision` is portable Lua 5.1/LuaJIT logic. It uses swept axis-aligned
bounding boxes and game-controlled positions. `Physics` integrates the
stock LÖVE rigid-body engine with typed fixture ownership and named layers.
Both helpers are bundled only when referenced.

## Try a workshop

| Example | What you can play |
| --- | --- |
| [Collision workshop](https://github.com/Kyonru/tua-lang/tree/main/examples/framework/collision) | Slide along walls, shoot an ECS target, jump onto a moving platform and ride a lift through a sensor. |
| [Physics workshop](https://github.com/Kyonru/tua-lang/tree/main/examples/framework/physics) | Falling and bouncing balls, a trigger and a pendulum that switches between a rigid joint and a physical spring with **S**. |

Run either example from its project directory.

```sh
tua check
tua build
love build
```

Both workshops use a 120 Hz simulation and support **F1** to draw indexed
bounds or native fixture geometry and joint anchors.

| Swept top-down collision | Native rigid bodies |
| --- | --- |
| [![The courier entering an amber sensor in the collision workshop](../../assets/examples/collision-topdown.png)](../../assets/examples/collision-topdown.png) | [![Balls and a pendulum with native fixture outlines in the physics workshop](../../assets/examples/physics-workshop.png)](../../assets/examples/physics-workshop.png) |

These images come from deterministic native LÖVE replays. From the checkout
root, regenerate them with:

```sh
python3 scripts/love_replay.py --project examples/framework/collision \
  --tua target/debug/tua --love /path/to/love \
  --scenario examples/framework/collision/tests/replay.lua \
  --frames 540 --fps 60 --seed 71 --capture --output /tmp/collision-replay

python3 scripts/love_replay.py --project examples/framework/physics \
  --tua target/debug/tua --love /path/to/love \
  --scenario examples/framework/physics/tests/replay.lua \
  --frames 220 --fps 60 --seed 71 --capture --output /tmp/physics-replay
```

The collision screenshots use frames 177 (sensor), 304 (platformer)
and 390 (diagonal lift). The replay then drops from the descending lift
onto a lower shelf and checks that a second press reaches the floor.
The physics screenshot uses frame 135.

## Stress-test moving platforms

From the checkout root, run `make collision-stress-smoke` for a quick
check of rider discovery, grounding, sensor transitions and lookup counts.
Run `make collision-stress` for the full Lua benchmark or
`TUA_COLLISION_STRESS=full love benchmarks/collision-love` for LÖVE.

The full run measures up to 1,024 moving lifts, crowded decks and a
1,008,000-tick ride. Compare the two `crowded` rows with 256 riders
to see how changing `cellSize` affects the same deck. Compare timings
on the same host.
At 120 Hz the whole game has 8.33 ms per tick. These measurements cover
platform movement, character steps and sensor polling, with no rendering.

## Start with typed layers

```luau
type Layer = "player" | "wall" | "sensor"
type Owner = { name: string }

local options: CollisionOptions<Layer, Owner> = {
  layers = { "player", "wall", "sensor" },
}
local world = Collision.new(options)
```

The typed options record preserves the layer literals and owner shape in
subsequent collider creation, queries, contacts and editor completion.
Use the same pattern with `PhysicsOptions<Layer, Owner>` for native fixtures.

[Move a player](kinematic.md) · [Register physics fixtures](physics.md) ·
[API reference](reference.md)
