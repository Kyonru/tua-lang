---
icon: lucide/route
---

# Tua beyond 1.0.0

**Status — planned and exploratory.** Build on the stable game foundation
described in the [1.0.0 framework roadmap](framework-1.0.md). Release individual
features when their supported workflows and performance are verified. Except
for the tentative headless layout target, these areas have no assigned release
version or implementation order.

## Expansion areas

| ID | Area | Target | First outcome |
| --- | --- | --- | --- |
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

Use the same stock LÖVE compatibility, opt-in runtime inclusion, typed contracts,
resource ownership and measured performance requirements as 1.0. Keep new
features independently composable. Prefer external formats and existing LÖVE
capabilities when they fit the workflow.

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
| Padding, gaps and alignment | Control spacing and placement |
| Flexible dimensions | Distribute remaining size with optional minimum and maximum constraints |
| Anchors and layers | Place HUD elements, independent overlays and modal content |
| Measurement callback | Supply the size of custom text, sprites or other leaf content |
| Cached layout | Recalculate affected geometry when constraints or measurements change |
| Tween integration | Animate positions, sizes and transitions using existing Tween groups |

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
dialogue choice list and HUD with completely game-authored drawing. Resize the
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
needed. Connect prefab placement, collision layers and resource loading to
existing 1.0 contracts. Reuse build-time validation and generated modules.

**Acceptance:** load and navigate a multi-layer tilemap, edit tiles and entity
placements, rebuild and preserve stable IDs. Verify collision and visual layer
alignment, animated tiles if supported, loading/unloading chunks and packaged
output. Compare draw calls and frame costs with straightforward tile loops.

## F12 · Visual scene authoring {#f12-visual-scene-authoring}

Use typed scene, prefab, asset and level contracts established for 1.0. Start with
source-linked inspection and placement in an existing level workflow. Research
comparable real visual editors before designing an authoring interface. Support
selection, transforms, typed property editing and stable object identities, with
undo/redo and source updates owned by the appropriate shared tools. Preserve
ordinary text-based scene authoring and existing LDtk workflows. Coordinate with
the [Scene3D authoring plan](scene3d-authoring.md) and current static/live editor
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
and existing Scene3D spatial queries. Evaluate graph, tile/grid and polygonal
navigation based on game geometry and agent requirements. Explore build-time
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

## Prioritization

F8 is the first proposed post-1.0 addition. The remaining areas are evaluated
against concrete game needs, supported platform scope, maintenance cost and
performance. Existing production fixes and compatibility work continue across
1.x, and the independently tracked 3D and tooling plans retain their own
acceptance criteria. Each chosen area receives a focused implementation plan
with a runnable example before work begins.
