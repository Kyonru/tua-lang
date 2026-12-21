---
icon: lucide/flag
---

# Tua 1.0.0 framework roadmap

**Status — planned.** Establish a complete, code-first game framework for stock
LÖVE 11.x and LuaJIT. The milestones below describe proposed capabilities and
acceptance criteria. Final API names and signatures will be decided against
working examples.

Tua already supplies typed game helpers, asset pipelines, dialogue and shader
authoring, debugging, logging, profiling, testing and packaging. The 1.0 work
connects those capabilities across the lifetime of a game, from its first screen
through loading, simulation, transitions, cleanup and distribution. See the
[current feature guides](../features/index.md) for supported behavior.

## Milestones

| ID | Deliverable | Depends on | Playable outcome |
| --- | --- | --- | --- |
| F1 | [Scenes and lifecycle](#f1-scenes-and-lifecycle) | Existing LÖVE callbacks | Title, gameplay, pause and game-over screens |
| F2 | [Timers and scheduling](#f2-timers-and-scheduling) | F1 for scene integration | Spawn waves, run cooldowns, cancel on exit |
| F3 | [Typed resources](#f3-typed-resources) | F1, existing asset index and pipelines | Preload a level, share assets, release them safely |
| F4 | [Fixed-step simulation](#f4-fixed-step-simulation) | F1, F2 | Consistent gameplay at different frame rates |
| F5 | [Collision and physics](#f5-collision-and-physics) | F4 | Move through a level, detect hits and triggers |
| F6 | [Prefabs and level integration](#f6-prefabs-and-level-integration) | F1, F3, F5 | Spawn reusable enemies and authored objects |
| F7 | [Integration and release qualification](#f7-integration-and-release-qualification) | F1–F6 | Build, debug, test and distribute a complete game |

## Shared design principles

- Each helper is independently usable in ordinary LÖVE projects. Include its
  runtime only when referenced, retain Lua interoperability and let existing
  compatible project modules replace bundled helpers.
- Prefer ordinary typed tables, functions and methods. Keep public names
  consistent with existing PascalCase modules and lower camel case factories.
- Reuse compiler-owned project and semantic facts for completion, hover,
  diagnostics, navigation and lowering. Project code executes only at runtime.
- Make initialization, update order, ownership and teardown explicit. Support
  multiple independent worlds, stacks, clocks and managers.
- Preserve existing Tween, Input, ECS, Scene3D and LÖVE behavior as each
  applicable system is integrated. Keep development instrumentation opt-in.
- Measure runtime cost on LuaJIT and real LÖVE games. Compare frame times, memory,
  allocation rates and resource counts against equivalent handwritten Lua.
  Reuse buffers and keep work bounded where measurements justify them.
- Qualify editor assistance, build output, hot reload, package contents and
  documentation together with each runtime API.

## F1 · Scenes and lifecycle {#f1-scenes-and-lifecycle}

**Reference:** [HUMP Gamestate](https://hump.readthedocs.io/en/latest/gamestate.html).
Preserve the direct, table-oriented approach, with typed scene arguments and
independent scene stacks. [libGDX lifecycle](https://libgdx.com/wiki/app/the-life-cycle)
provides a reference for application events and resource disposal.

| Proposed operation | Purpose |
| --- | --- |
| `switch(scene, ...)` | Replace the active scene |
| `push(scene, ...)` | Suspend the current scene and open another |
| `pop(...)` | Leave the top scene and resume the previous one |
| `current()` | Read the current scene |
| `update(dt)` / `draw()` | Advance active scenes and render visible scenes |

Support title, gameplay, settings, pause overlays and game-over screens. Provide
explicit policies for drawing underlying scenes, forwarding input and updating
background scenes. Allow application-owned LÖVE callbacks to delegate directly
to a stack, with optional event registration. Evaluate scene transition effects
using the existing [Tween](../tweening.md) API.

### Lifecycle and ownership

| Proposed hook | When it runs |
| --- | --- |
| `init` | First initialization of a scene instance |
| `enter` | Beginning of a visit |
| `pause` | Suspension by a scene above it |
| `resume` | Return from suspension |
| `leave` | End of a visit |
| `destroy` | Final disposal of the instance |

Explore a small independently usable cleanup scope. A scene visit can register
cleanup functions for signal handlers, Store subscriptions, timer handles,
tweens, audio playback, collision objects and acquired resources. Reuse existing
unsubscribe and release operations. Keep shared application resources and
scene-instance resources separate from visit resources. Pause and resume use
explicit clock and audio policies. Avoid per-object callback registration for
inert objects and ECS populations already managed by systems.

Define transition ordering, argument types, scene reuse, quit behavior, requests
made inside callbacks, failure during initialization or teardown, and idempotent
disposal before committing to the public API.

**Acceptance:** convert the existing [arena tutorial's playable loop](../tutorials/arena-game/playable-loop.md)
into a reusable scene example. Navigate and restart repeatedly, push a transparent
pause overlay, resume without accumulated simulation time, and verify input
edges, callback order, cleanup counts and recovery from a failed transition.
Exercise ordinary LÖVE callbacks and independently created stacks.

## F2 · Timers and scheduling {#f2-timers-and-scheduling}

**Reference:** [HUMP Timer](https://hump.readthedocs.io/en/latest/timer.html).
Use a small Lua-compatible scheduler with explicit elapsed time and independently
owned timer groups. Tua's existing [Tween](../tweening.md) already handles
interpolation, delay and animation chains.

Initial candidate API includes `Timer.new()`, `after`, `every`, `during`,
`update`, cancellation handles, pause/resume and clearing a group. Evaluate
coroutine-based sequences (`script` and `wait`) against real cutscene and wave
spawning workflows. Integrate timers with scene cleanup and provide independent
gameplay and presentation clocks. Explore a shared time source with Tween while
preserving its API and animation semantics.

Specify equal-deadline callback order, insertion and cancellation during dispatch,
recurring count and missed-interval policy, zero/invalid delays, time scaling and
callback failure recovery. Compare a compact timer collection with a deadline
queue at realistic populations before selecting the internal representation.

**Acceptance:** spawn waves, schedule cooldowns, pause gameplay while a menu
animates, and cancel all scene work on exit. Test irregular frame times, recurring
callbacks, cancellation during dispatch, reentrant scheduling and bounded catch-up.
Measure per-update allocations and cost for idle, sparse and heavily populated
groups. Verify emission and editor types for standalone timers and scene-owned use.

## F3 · Typed resources {#f3-typed-resources}

**References:** [Cargo](https://github.com/bjornbytes/cargo) for lazy directory
access, [the author's Cargo type generator](https://gist.github.com/Kyonru/3999bbd9ff788dd45f7d9ab302bedb08)
for typed asset trees, and [libGDX AssetManager](https://libgdx.com/wiki/managing-your-assets)
for shared ownership and loading queues.

Illustrative caller using a proposed `Assets` module:

```luau
local assets = Assets.new("assets")
local player = assets.sprites.player
local titleFont = assets.fonts.title(24)
local jump = assets.sounds.jump
```

The compiler already understands asset paths and loader return types through
[LÖVE asset tooling](../language/love.md). Reuse that index to infer nested
directory members and loader types, offer completion and navigate to the original
file. Define deterministic keys for filenames, conflicting extensions or folders,
non-identifier names, and parameterized assets such as font sizes. Support custom
typed loader functions and processors without executing them during analysis.

| Capability | Proposed behavior |
| --- | --- |
| Lazy access | Load on first use and reuse the cached value |
| Preloading | Explicit groups, progress, cancellation, retry and optional per-frame work budgets |
| Cache identity | Canonical path, loader type and load parameters |
| Ownership | Independent scopes acquire shared assets and release their own holds |
| Resource lifetime | Dispose safely after the final owner releases, with explicit rules for borrowed references |
| Mutable assets | Define instance or clone behavior for audio playback and mutable shader state |
| Hot reload | Retain the working asset after an invalid edit, with observable replacement semantics |
| Tooling | Typed directory access, source diagnostics and opt-in resource inspection |

Reuse the build-time [asset pipelines](../asset-pipelines.md), existing
[ShaderScan preloading](../shaders.md) and [hot reload](../hot-reload.md)
where their contracts fit. Investigate background decode and main-thread GPU
creation independently. A frame budget must account for individual blocking
load operations that cannot be split. Establish a packaged asset inventory that
agrees with the compiler index and supports runtime custom loading where needed.

**Acceptance:** two scenes share a texture and font, independently play sound
instances, unload in either order, and load a second level with progress. Test
missing files, ambiguous names, different font sizes, cancellation, custom loader
failure, reload recovery and clean package loading. Measure cache hits, initial
load latency, worst loading frame and retained CPU/GPU memory. Use the real
LÖVE resource lifecycle and both typed and plain Lua callers.

## F4 · Fixed-step simulation {#f4-fixed-step-simulation}

**Reference:** [Fix Your Timestep!](https://gafferongames.com/post/fix_your_timestep/).
Extract the reusable part of the arena tutorial's existing fixed-step combat loop
and keep normal variable-step LÖVE updates available.

Candidate API:

```luau
local simulation = FixedStep.new(60)

function love.update(dt: number)
  simulation:update(dt, updatePhysics)
end
```

Provide configurable ticks per second, a stable tick counter, elapsed simulation
time, bounded accumulated time/substeps, interpolation fraction, reset, pause
and optional time scaling. Define the overload policy and expose skipped time
for performance diagnosis. Leave previous/current pose storage and interpolation
of arbitrary gameplay state to the game. Keep presentation updates distinct
from fixed simulation timers, physics, ECS systems and behavior updates.

Integrate with [Input](../input.md) and existing [input replay](../debugging/profiling.md).
Poll once at the intended host boundary, preserve held input across substeps and
deliver discrete edges according to a documented tick policy, including frames
with zero simulation steps. Fixed timestep is a prerequisite for repeatable
simulation; deterministic replay also depends on input, math and game state.

**Acceptance:** replay the same input sequence at 30, 60, 120 Hz and irregular
frame intervals, including stalls, pause/resume, and scene changes. Compare
simulation tick results within the fixture's stated numeric tolerance, verify
input edge delivery and interpolation, and report overload behavior. Measure
cost and allocation relative to the existing accumulator loop.

## F5 · Collision and physics {#f5-collision-and-physics}

**References:** [Bump.lua](https://github.com/kikito/bump.lua) for lightweight
swept axis-aligned collision and [Windfield](https://github.com/a327ex/windfield)
for collision classes, contact events and an approachable LÖVE physics interface.
Use native `love.physics` for rigid-body simulation.

1. Prototype lightweight 2D collision for platformers, top-down movement and
   large projectile populations. Start with axis-aligned bounds, a measured
   spatial index, movement sweeps, overlaps, point/segment queries, filters,
   sensors and basic slide/stop/pass-through responses. Assess circles and
   additional shape support against the playable examples.
2. Define a typed collision-layer and owner contract. Named layers should provide
   completion and validation, and queries should return typed contact records.
   Support ordinary game objects as well as ECS entity owners.
3. Qualify a thin integration with existing LÖVE physics bodies, fixtures, joints,
   category masks and contact callbacks. Define world stepping, fixture ownership,
   sensor events and deferred mutation rules for native physics callbacks.
4. Reuse existing Scene3D query concepts where appropriate. Keep the 3D roadmap's
   geometry profiles and release qualification independent of the 2D solver.

Provide opt-in debug drawing and inspectable collision counts. Document when to
choose a lightweight kinematic approach or native rigid bodies. Measure proposed
queries with reusable outputs and caller-selected filtering at scale.

**Acceptance:** demonstrate a platformer wall/ground, a top-down sliding character,
fast projectile hits, collision-layer filtering, sensor entry/exit, a native
rigid-body example and ECS/non-ECS object removal. Validate tunneling cases within
the advertised shape profiles, teardown, contact mutation, deterministic query
ordering where promised, native host behavior and fixed-step costs. Compare
against the reference approaches before committing to optimizations.

## F6 · Prefabs and level integration {#f6-prefabs-and-level-integration}

**Reference:** [Flecs Prefabs](https://www.flecs.dev/flecs/PrefabsManual.html).
Continue the existing [prefab and programmable object exploration](programmable-objects.md),
using typed Lua factories and optional ECS component templates for reusable game
objects.

Candidate caller with a game-defined factory:

```luau
local enemy = Enemy.spawn(world, {
  x = 100,
  y = 200,
  health = 50,
})
```

Provide typed defaults and overrides, explicit shared versus per-instance data,
asset reuse, stable placement identities, component initialization and teardown.
Connect authored LDtk entity placements to the existing
[level importer](../level-authoring.md). Reuse [ECS](../ecs.md), object pools,
signals, collision ownership and resource scopes. Keep ordinary non-ECS factories
usable. Evaluate named prefab declarations and compiler-backed inspection only
where they improve the existing factory pattern.

**Acceptance:** implement the crate/pressure-plate/door example from the existing
exploration and an ECS enemy with configurable stats. Spawn multiple instances
with independent mutable state and shared immutable resources. Verify typed
overrides, stable IDs, cancellation and rollback during partial spawn, removal,
pool reuse and level unload. Compare creation, destruction and steady-state cost
with handwritten objects at realistic populations. An inert object should need
no per-frame behavior callback.

## F7 · Integration and release qualification {#f7-integration-and-release-qualification}

Follow the existing [release process](../releases.md) and the repository-level
roadmap's compiler, LSP, editor, security and compatibility work in parallel.

- Provide a minimal project template and a complete multi-scene 2D game. Extend
  the existing arena tutorial and examples wherever they demonstrate the same
  workflows. Include a loading screen, pause, restart, levels, collision, enemy
  prefabs, audio, dialogue, saves and packaging.
- Demonstrate scene switches, resource lifecycle, timer cancellation, predictable
  simulation and repeated game restarts in the same real game. Include a plain
  Lua interop example and a project that uses only the helpers it needs.
- Verify Tua compiler analysis, emitted Lua, formatter, LSP, source maps,
  logging, profiling, testing, hot reload, and installed VS Code/VSCodium
  integration. Preserve existing APIs and record runtime and editor measurements.
- Run supported-platform release builds and clean-install checks on Windows,
  macOS and Linux, including actual game launch from package output. Document
  supported targets and any remaining host-specific limitations.
- Publish a 1.0 compatibility policy covering language, helper APIs, config,
  save formats and the matching CLI/LSP/extension release. Retain migration
  instructions and distinguish experimental capabilities from stable contracts.
- Provide feature overview pages, searchable references, runnable examples,
  measured performance evidence and automated screenshots for relevant editor
  workflows. Verify links and rendered navigation.

Every milestone starts with a focused, runnable example and ends with a
reviewed API, repeatable verification and recorded performance. Keep the
existing [verification architecture](../architecture.md#verification) and use
the affected integration gates before release qualification.

## Beyond 1.0.0

The [post-1.0 roadmap](framework-beyond-1.0.md) tracks headless layout helpers and
other optional expansion areas. General UI widget frameworks are outside the
1.0 scope. Existing [virtual resolution and layers](../shove.md) support games
that draw their own interfaces. Continue the separate [experimental 3D roadmap](3d-support.md)
without requiring full production 3D support for the 1.0 framework release.
