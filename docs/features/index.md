---
icon: lucide/gamepad-2
---

# Features

Use the game APIs and libraries appropriate for your project. Tua's optional
helpers add typed configuration, editor assistance and stock-compatible
runtime modules when used.

## Rendering and movement

| I want to… | Feature |
| --- | --- |
| Animate a sprite sheet | [Sprites and animation](../sprites.md) |
| Work with vectors and game math | [Vectors and game math](../vectors.md) |
| Pick cells, show movement ranges and sight, and find routes on a hex map | [Hex grids](../hex-grids.md) |
| Show movement ranges and find routes on a square map, in four or eight directions | [Square grids](../square-grids.md) |
| Position panels and test pointer hits | [Layout rectangles](../layout.md) |
| Animate values over time | [Tweening](../tweening.md) |
| Track a player or control a view | [Camera](../camera.md) |
| Design and preview GLSL effects | [Shader Graph](../shader-graph/index.md) |
| Draw at a fixed logical resolution | [Virtual resolution and layers](../shove.md) |
| Place and render objects in world space | [Experimental 3D](../experimental-3d/index.md) |
| Import painted terrain and authored levels | [Level authoring](../levels/index.md) |

## Gameplay and state

| I want to… | Feature |
| --- | --- |
| Map player input | [Input](../input.md) |
| Load and share typed game assets | [Typed resources](../resources.md) |
| Organize menus, gameplay and pause overlays | [Screens](../screens.md) |
| Clean up everything a level or screen started | [Cleanup scopes](../scope.md) |
| Schedule gameplay actions, waves and cooldowns | [Timers](../timers.md) |
| Advance physics at a consistent rate | [Fixed-step simulation](../fixed-step.md) |
| Move through walls, detect hits and simulate rigid bodies | [Collision and physics](../collision/index.md) |
| Animate recoil, pose a limb or hang a cable | [Motion and IK](../motion/index.md) |
| Send typed events between systems | [Signals](../signals.md) |
| Share observable state | [State Stores](../stores.md) |
| Persist typed game data | [Typed Save Contracts](../save-contracts.md) |
| Model states and transitions | [State Machines](../state-machines.md) |
| Generate maps and seeded procedural data | [Procedural Game Helpers](../roguelike.md) |
| Choose an actor's behavior | [Behavior Trees](../behavior-trees.md) |
| Process many objects by component | [Entity Component Systems](../ecs.md) |
| Reuse objects | [Object Pooling](../object-pooling.md) |
| Record gameplay diagnostics | [Game logging](../debugging/logs.md) |

## Data structures

| I want to… | Feature |
| --- | --- |
| Limit queued work per frame | [Bounded Queues](../bounded-queues.md) |
| Order turns or scheduled events by time | [Priority Queues](../priority-queues.md) |

## Sound and storytelling

| I want to… | Feature |
| --- | --- |
| Manage sound effects, buses and music | [Audio](../audio.md) |
| Translate text with checked keys | [Localization](../localization.md) |
| Write branching conversations | [Dialogue](../dialogue/index.md) |

See [runnable examples](../examples.md#examplesfeatures) or work through the
[game tutorials](../tutorials/index.md) to combine these features.
