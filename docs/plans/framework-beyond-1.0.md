---
icon: lucide/route
---

# Tua beyond 1.0.0

**Status — planned and exploratory.** Build on the stable game foundation
described in the [1.0.0 framework roadmap](framework-1.0.md). Release individual
features when their supported workflows and performance are verified. Collision,
prefabs and grid navigation come first. Headless layout has a tentative target.
The remaining areas have no assigned release version or implementation order.

## Expansion areas

| ID | Area | Target | First outcome |
| --- | --- | --- | --- |
| F5 | [Collision and physics](#f5-collision-and-physics) | First after 1.0 | Move through a level, detect hits and triggers |
| F6 | [Prefabs and level integration](#f6-prefabs-and-level-integration) | After F5 | Spawn reusable enemies and authored objects |
| F8 | [Headless layout helpers](#f8-headless-layout-helpers) | 1.1+ | Responsive game menus and HUD geometry |
| F9 | [Networking and multiplayer](#f9-networking-and-multiplayer) | Future release | Two players in one authoritative simulation |
| F10 | [Particle effects and authoring](#f10-particle-effects-and-authoring) | Future release | Reusable, previewable effects |
| F11 | [Tilemaps and world authoring](#f11-tilemaps-and-world-authoring) | Future release | Efficient rendering and placement of authored maps |
| F12 | [Visual scene authoring](#f12-visual-scene-authoring) | Future release | Inspect and place typed game objects |
| F13 | [Advanced 3D rendering](#f13-advanced-3d-rendering) | Separate roadmap | Qualified 3D rendering and asset workflows |
| F14 | [Skeletal 2D animation](#f14-skeletal-2d-animation) | Future release | Play imported skeletal clips |
| F15 | [Cinematic timelines](#f15-cinematic-timelines) | Future release | Author a coordinated sequence of game events |
| F16 | [Navigation meshes and paths](#f16-navigation-meshes-and-paths) | Future release | Route agents through an authored level |
| F17 | [Extensions and library ecosystem](#f17-extensions-and-library-ecosystem) | Future release | Reusable third-party helpers with typed APIs |
| F18 | [Grid navigation and hex grids](#f18-grid-navigation-and-hex-grids) | Available | Show a unit's movement range on a hex or square map and preview its route |
| F19 | [Turn-order scheduling](#f19-turn-order-scheduling) | Exploratory | Preview upcoming turns that match the order they then happen in |

Use the same stock LÖVE compatibility, opt-in runtime inclusion, typed contracts,
resource ownership and measured performance requirements as 1.0. Keep new
features independently composable. Prefer external formats and existing LÖVE
capabilities when they fit the workflow.

## F5 · Collision and physics {#f5-collision-and-physics}

**Implemented, with local qualification.** [Collision and Physics](../collision/index.md)
provide an independent portable kinematic world and a thin LÖVE native
integration. Both have typed layers and owners, opt-in runtime inclusion,
reusable outputs, debug drawing and explicit cleanup. The AABB shape
profile is intentional; exact circles, polygons and rigid-body behavior
are available from native physics. Further lightweight shapes remain a
follow-up only if a representative game requires them.


**References:** [Bump.lua](https://github.com/kikito/bump.lua) for lightweight
swept axis-aligned collision and [Windfield](https://github.com/a327ex/windfield)
for collision classes, contact events and an approachable LÖVE physics interface.
Use native `love.physics` for rigid-body simulation. Run both on the
[fixed-step simulation](framework-1.0.md#f4-fixed-step-simulation) from 1.0.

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

### Local qualification

- [x] Typed layer and owner contracts, implicit and explicit imports,
  absent-runtime and local-shadow checks, and editor completion and hover.
- [x] Swept AABB movement, slide and stop responses, sensor pass-through,
  point/rectangle/segment queries, reusable arrays, initial penetration,
  deterministic ordering and bounded work.
- [x] LÖVE fixture registration, named masks, sensor enter/exit, native joints,
  post-step delivery and locked-world deferred mutation.
- [x] Playable top-down/platformer and rigid-body workshops, with native
  replay checks and ECS owner removal in the collision workshop.
- [x] Collision groups, reciprocal layer masks, one-way ledges, moving
  platforms and a [character controller](../collision/kinematic.md#platforms-and-character-movement)
  with buffered jumps and coyote time.
- [x] Native replay of horizontal, vertical and diagonal rides, a drop
  from a descending lift onto a lower one-way shelf and a second drop
  to the floor.
- [ ] Extend native host qualification to the remaining release platforms
  through the normal CI and release workflows.

The prototype includes a [matched collision benchmark](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/collision.lua).
It exercises 1,000 independent lanes with 2,000 colliders and compares
game-controlled sweeps, rectangle queries and segment queries against
Bump.lua 3.1.7 at revision
[`95d9e40b`](https://github.com/kikito/bump.lua/tree/95d9e40b8aee295fc9d9b78ca214a829d6c21555).
The benchmark uses caller-owned reusable outputs for Tua and Bump's
ordinary allocated result arrays. From the repository root, run
`TUA_BUMP_REFERENCE=/path/to/bump.lua love benchmarks/collision-love`
with the pinned reference downloaded separately.

On local macOS Apple silicon, stock LÖVE 11.5 with LuaJIT
2.1.1700008891 (JIT compilation disabled), two runs of the revised solver
gave the following range of median CPU times. Each median covers five
samples of 25 batches. Allocation measurements use a single warmed batch.

| Workload (1,000 operations) | Tua | Bump.lua | Tua allocated with GC stopped | Bump allocated |
| --- | ---: | ---: | ---: | ---: |
| Move and reset | 6.136–8.181 ms | 8.166–8.399 ms | 0.3 KiB | 1,882.6 KiB |
| Rectangle query | 1.453–1.991 ms | 0.882–1.327 ms | 0.1 KiB | 195.3 KiB |
| Segment query with hit coordinates | 2.358–2.588 ms | 2.901–4.041 ms | 0.1 KiB | 945.2 KiB |

The seeded comparison also matched Bump's resolved positions for 4,099
stop and 4,099 slide sweeps from non-overlapping starting poses. The native
steady-state benchmark with 400 dynamic bodies at 120 Hz measured 0.394–0.451 ms
per raw LÖVE tick and 0.361–0.479 ms per typed Physics tick, with matching position
checksums.

These are application-independent, matched synthetic workloads and measure
CPU time, not full game frame time; results vary by host and scene
density. They establish the benefit of reusing query storage on this
workload, with no universal performance claim.


## F6 · Prefabs and level integration {#f6-prefabs-and-level-integration}

**Reference:** [Flecs Prefabs](https://www.flecs.dev/flecs/PrefabsManual.html).
Continue the existing [prefab and programmable object exploration](programmable-objects.md),
using typed Lua factories and optional ECS component templates for reusable game
objects. This work builds on collision (F5) and on the
[cleanup scopes](framework-1.0.md#f0-cleanup-scopes) and
[typed resources](framework-1.0.md#f3-typed-resources) from 1.0.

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

## F8 · Headless layout helpers {#f8-headless-layout-helpers}

**Tentative target:** 1.1.0 or later.

**References:** [Yoga](https://www.yogalayout.dev/docs/about-yoga) for independent
layout calculation, and [libGDX Scene2D UI](https://libgdx.com/wiki/graphics/2d/scene2d/scene2d-ui)
for tree-based layout and flexible containers.

Games have their own visual identities, interaction models and drawing needs.
Provide a small, headless geometry and layout library focused on performance,
tweening and ease of use. The game supplies drawing, visual design, text
measurement, input handling and interactions. A general widget toolkit and UI
theme framework are deferred indefinitely.

| Candidate capability | Purpose |
| --- | --- |
| Box tree | Define reusable parent/child layout relationships |
| Row and column | Arrange groups of rectangles horizontally or vertically |
| Grid and wrapping | Arrange repeated items such as inventory slots |
| Arcs and fans | Arrange items along an arc, such as a hand of cards, a radial menu or an ability wheel |
| Padding, gaps and alignment | Control spacing and placement |
| Flexible dimensions | Distribute remaining size with optional minimum and maximum constraints |
| Anchors and layers | Place HUD elements, independent overlays and modal content |
| Measurement callback | Supply the size of custom text, sprites or other leaf content |
| Cached layout | Recalculate affected geometry when constraints or measurements change |
| Tween integration | Animate positions, sizes and transitions using existing Tween groups |
| Transformed hit testing | Find the item under the pointer when items are rotated or overlap |

Return plain reusable rectangles in logical viewport coordinates. Compose with
[Shöve virtual resolution and render layers](../shove.md), [Tween](../tweening.md),
typed input, and game-owned hit testing. Establish how layout bounds interact
with visual animation, clipping and z-order. Explore an optional minimal render
layer ordering helper where existing Shöve layers do not cover the use case.

Prototype a compact Lua implementation first and measure LuaJIT behavior. Choose
layout rules and caching based on typical HUD and menu trees, and avoid doing
unchanged geometry work every frame. Define a small supported layout model with
predictable sizing and document its constraints.

**Acceptance:** use one layout tree to draw an inventory grid, pause menu,
dialogue choice list, HUD and a fanned hand of cards that spreads around the
hovered card, with completely game-authored drawing. Resize the
viewport, change localized text, animate a panel, and verify bounds and hit
coordinates. Benchmark initial computation and unchanged/dirty frame cost at
small and large node counts, memory and allocations, and display on a lower-power
target. Compare with directly positioned game rectangles.

## F9 · Networking and multiplayer {#f9-networking-and-multiplayer}

Start with a small real-time game and a transport qualification. Evaluate
available LÖVE/Lua-compatible transports, their supported platforms, delivery
semantics and distribution requirements.

- Define client, server or peer session lifetimes, connection events and
  disconnect/reconnect behavior. Start with an authoritative server prototype.
- Explore compiler-checked message contracts, bounded serialization, message
  versioning and explicit reliability/channel choices.
- Reuse fixed-step simulation, input replay and ECS/prefab identity where
  appropriate. Design stable network identities separately from local ECS IDs.
- Establish snapshot and input synchronization, latency compensation,
  interpolation and optional prediction/reconciliation against a playable case.
- Define untrusted input validation, bounded queues and resource limits, session
  authorization and handling of malformed messages. Qualify transport security
  and deployment practices before exposing any public-server workflow.
- Connect per-player logs and diagnostics to Tua's existing multiplayer launch
  and Game Console workflows. Measure bandwidth and CPU/heap costs.

**Acceptance:** two clients join, move, interact and disconnect from an
authoritative simulation. Exercise simulated latency, jitter, loss, duplication,
reordering, reconnect and hostile input. Verify state convergence and bounded
resource use. Qualify transport and clean distribution on claimed targets.

## F10 · Particle effects and authoring {#f10-particle-effects-and-authoring}

Build on LÖVE ParticleSystem support, existing [Scene3D particles](../experimental-3d/particles.md),
and Shader Graph. Investigate typed emitter definitions, bursts, lifetime curves,
reusable emitters and scene-owned cleanup. Provide editor previews for authoring
parameters, sprite and shader selection, and live preview controls where useful.
Use native particle systems and measured batch paths appropriate to each effect.
Explore GPU particles only where representative workloads justify the added
complexity. The [precipitation experiments](precipitation-and-gradient-fog.md)
already contain a useful measured workload.

**Acceptance:** demonstrate hits, ambient particles and a larger weather effect.
Validate pause, pooling/reuse, lifetime, reproducible seeded authoring where
supported and package output. Record frame time, draw calls, uploads and memory
on representative devices. Capture the real editor only after the feature works.

## F11 · Tilemaps and world authoring {#f11-tilemaps-and-world-authoring}

Extend the existing [level pipeline](../level-authoring.md) with richer 2D tile
rendering. Evaluate LDtk and Tiled map formats using actual authored maps.
Support typed named layers and entities, atlas reuse, efficient chunk or batch
rendering, viewport culling, collision metadata and runtime tile edits where
needed. Connect prefab placement (F6), collision layers (F5) and the resource
loading from 1.0. Reuse build-time validation and generated modules.

Also support unbounded procedural worlds generated in chunks around a moving
point. Load the chunks within a radius, keep chunks that are already loaded,
release distant ones, and update only after the point moves a set distance.
Generate each chunk from its coordinates and the world seed, so a revisited
chunk is identical. This applies to square and hex grids (F18).

**Acceptance:** load and navigate a multi-layer tilemap, edit tiles and entity
placements, rebuild and preserve stable IDs. Verify collision and visual layer
alignment, animated tiles if supported, loading/unloading chunks and packaged
output. Compare draw calls and frame costs with straightforward tile loops.
Walk across a procedural world, return to a chunk and verify identical content,
and measure the generation cost added to any single frame.

## F12 · Visual scene authoring {#f12-visual-scene-authoring}

Use the typed scene and asset contracts from 1.0, the prefabs from F6 and the
existing level contracts. Start with source-linked inspection and placement in an
existing level workflow. Research comparable real visual editors before designing
an authoring interface. Support selection, transforms, typed property editing and
stable object identities, with undo/redo and source updates owned by the
appropriate shared tools. Preserve ordinary text-based scene authoring and
existing LDtk workflows. Coordinate with the
[Scene3D authoring plan](scene3d-authoring.md) and current static/live editor
inspection contracts.

**Acceptance:** edit properties, create/duplicate/delete placements, move them
and undo changes in a real game. Verify persistence, build output, selection
identity and native runtime parity. Measure update cost for populated maps and
review actual rendered editor screenshots.

## F13 · Advanced 3D rendering {#f13-advanced-3d-rendering}

The [Scene3D roadmap](3d-support.md) owns geometry, rendering and qualification.
Continue its existing work independently. Potential expansions include richer
materials, lighting and shadows, transparent rendering, larger-world culling,
animation depth, generalized physics and authoring compatibility. Follow the
[lighting plan](scene3d-lighting.md) and
[Scene3D evaluation](scene3d-evaluation.md) for specific workloads and limits.

**Acceptance:** qualify each feature in a playable 3D scene on supported GPU
and LÖVE profiles. Preserve existing 2D behavior, measurable frame budgets,
resource cleanup, asset conversion parity and clean packaging. Publish precise
supported profiles as capabilities mature.

## F14 · Skeletal 2D animation {#f14-skeletal-2d-animation}

Evaluate existing interchange formats and available compatible runtimes using a
small authored character with several clips. Study format and runtime licensing
before choosing an import path. Reuse Tua's asset pipeline, sprite workflows,
typed clip names and resource cache. Explore blending, markers, attachment points
and shared immutable animation data with separately owned instance poses. Keep
animation evaluation independent of draw calls and multiple cameras.

**Acceptance:** two actors share one imported rig with independent playback,
blend idle/walk/action clips, emit authored markers and reload or dispose safely.
Compare pose and rendered output against the source asset, including package
validation and runtime performance at representative populations.

## F15 · Cinematic timelines {#f15-cinematic-timelines}

Explore a typed timeline composed of independent tracks for camera, Tween,
animation, audio, dialogue and game events. Provide explicit playback, pause,
skip, cancellation and seek semantics, especially for irreversible gameplay
effects. Reuse 1.0 timer and scene ownership. Start with a code-authored sequence
before assessing visual authoring, track editing and preview controls.

**Acceptance:** play a short sequence across camera, audio and dialogue, skip it
safely, pause/resume, and cancel when its scene exits. Verify intended game state,
event order, audio cleanup, source navigation and repeatable timing.

## F16 · Navigation meshes and paths {#f16-navigation-meshes-and-paths}

Build on the [procedural game helpers](../roguelike.md), authored level routes
and existing Scene3D spatial queries. Evaluate graph and polygonal navigation
based on game geometry and agent requirements. Grid and hex routing belong to
F18; reuse its search results and priority queue. Explore build-time
navigation data, dynamic obstacles, agent clearance, reachability and bounded
replanning. Keep route planning and local collision/movement as explicit
simulation responsibilities.

**Acceptance:** route agents around obstacles in an authored level, close a
route dynamically, handle unreachable goals and replan within a measured frame
budget. Verify route clearance with the applicable collision system and compare
CPU/memory with existing pathfinding on representative populations.

## F17 · Extensions and library ecosystem {#f17-extensions-and-library-ecosystem}

Develop stable integration conventions for reusable Lua/Luau libraries and
framework helpers. Build on ordinary modules, declaration interfaces, compatible
runtime replacement and existing asset importer protocols. Explore dependency
metadata, version compatibility, reproducible resolution, typed library discovery
and extension documentation. Prioritize adoption of useful independent libraries
and source-level interoperability.

Executable third-party tooling or compiler extensions need a separate design
covering trust, isolation, ordering, version compatibility and performance. The
existing compiler's trusted domain contracts and read-only analysis boundaries
remain the foundation for 1.x. A package manager is an exploratory possibility
subject to demonstrated workflow demand.

**Acceptance:** integrate an independent library in two projects, transition
between compatible versions, and verify reproducible builds, types, diagnostics,
source navigation and packaging. Qualify any proposed executable integration's
security and isolation with a dedicated design and tests before release.

## F18 · Grid navigation and hex grids {#f18-grid-navigation-and-hex-grids}

Extend the [procedural game helpers](../roguelike.md). `Rot.Path` searches
four-way through square grids, and every step costs the same. Tactics,
strategy and board games also need per-cell movement costs, movement ranges
and hexagonal maps.

| Candidate capability | Purpose |
| --- | --- |
| Weighted search | Available as [`Hex.search`](../hex-grids.md#movement-ranges-and-routes) and [`Grid.search`](../square-grids.md#movement-ranges-and-routes), with per-cell costs, costs that depend on the cell moved from, and impassable cells. Square grids move four-way or [eight-way](../square-grids.md#diagonal-movement) |
| Movement range | Available: `search:range` returns every cell within a budget, with the cost to reach it |
| Reusable search results | Available: `path`, `costTo` and `each` read the last search without searching again |
| Priority queue | Available as the typed [`PriorityQueue`](../priority-queues.md). The searches share their own internal heap |
| Hex coordinates | Available as [`Hex`](../hex-grids.md): axial coordinates, integer keys, neighbors, distance, lines, rings and ranges |
| Hex layout | Available as [`Hex.layout`](../hex-grids.md#draw-a-grid-and-pick-a-cell): pointy and flat layouts, hex to pixel, pixel to hex and offset coordinates |

Hex and square searches share one engine: they key cells by integer and reuse
their buffers rather than building string keys. The game supplies the cost of
entering each cell. Terrain rules, unit abilities and movement animation stay
in game code.

**Acceptance:** on a hex map with several terrain costs, highlight the cells a
unit can reach with its movement points, preview the cheapest route to the
hovered cell, then walk it. Repeat on a square map with eight-way movement.
Compare search time and allocations with the current four-way search at the
largest supported map size. The hex scout and grid tactics examples and their
replays meet both halves. The grid tactics smoke mode compares `Grid.search`
with `Rot.Path` on a 500 by 500 map: [the results](../square-grids.md#compared-with-rotpath)
show faster searches and no allocation for repeated searches.

## F19 · Turn-order scheduling {#f19-turn-order-scheduling}

**Exploratory.** Turn-based combat often orders actors by speed. An actor acts
every `1 / speed` time units, ties follow a fixed order, and an extra turn acts
again at the same moment. Players expect to see the next several turns,
including how a haste or slow effect would change them.

Explore a small scheduler that owns the timeline and the ordering rule. The
game supplies one function that returns an actor's interval after it acts, so
speed changes and expiring effects come from game rules. Damage formulas,
status effects and stat modifiers stay in game code.

A preview runs the same step as a real turn, on a copy of the timeline. A
preview that advances time in a different order from real turns shows the wrong
turn order whenever a speed change expires. [`PriorityQueue`](../priority-queues.md)
already orders actors by time with ties in queue order, as the grid tactics
example shows; a scheduler would add the preview and the extra-turn rules.

**Acceptance:** preview the next ten turns for actors with different speeds,
apply a speed change that expires after one turn, and verify that the preview
matches the turns that then happen. Include ties, extra turns, and actors that
join or leave.

## Prioritization

F5 and then F6 are the first proposed additions after 1.0. F18 is
available. F8 depends on none of them, so it can proceed separately. F19 is
exploratory. The remaining areas are evaluated against concrete
game needs, supported platform scope, maintenance cost and performance. Existing
production fixes and compatibility work continue across 1.x, and the
independently tracked 3D and tooling plans retain their own acceptance criteria.
Each chosen area receives a focused implementation plan with a runnable example
before work begins.
