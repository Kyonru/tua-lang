---
icon: lucide/flag
---

# Tua 1.0.0 framework roadmap

**Status — [1.0.0 released](https://github.com/Kyonru/tua-lang/releases/tag/v1.0.0).** Tua has typed
helpers for input, animation, audio, saves, dialogue, shaders and more. The 1.0
helpers connect them over the life of a game, from entering a screen and loading
assets to running the simulation and cleaning up when the player leaves.

Tua stays a set of optional helpers for stock LÖVE 11.x and LuaJIT. A game can
use one of them, all of them or none. Sections marked implemented describe
the shipped APIs. Remaining proposals record future work. See the
[feature guides](../features/index.md) for what Tua supports today.

## What 1.0 includes

Version 1.0 is a promise that the APIs it ships will stay stable. These are the
only new helpers it needs. Work on the compiler, editor and releases continues in
the repository's `ROADMAP.md`.

| ID | Milestone | Needs | What you can play |
| --- | --- | --- | --- |
| F0 | [Cleanup scopes](#f0-cleanup-scopes) | Nothing | Leave a level and return with nothing left running |
| F4 | [Fixed-step simulation](#f4-fixed-step-simulation) | Nothing | The same jump at 30 and 144 frames per second |
| F2 | [Timers](#f2-timers-and-scheduling) | Nothing | Timed enemy waves and cooldowns |
| F1 | [Scenes](#f1-scenes-and-lifecycle) | F0 | Title, gameplay, pause and game-over screens |
| F3 | [Typed resources](#f3-typed-resources) | F0 | A loading screen, and levels that share assets |
| F7 | [Integration and release](#f7-integration-and-release-qualification) | F0–F4 | A complete packaged game |

The rows are in build order, and the sections below follow the IDs. The IDs stay
fixed because the post-1.0 roadmap continues the same numbering. F4 and F2 come
early because they are small and useful on their own.

Collision (F5) and prefabs (F6) are the first additions after 1.0. Collision
alone means a 2D solver, typed layers and a `love.physics` integration, and a
game can ship without it. Both are in the
[post-1.0 roadmap](framework-beyond-1.0.md).

Each milestone must work without the others. When two of them meet, such as a
timer owned by a scene, the one that lands second adds the connection and its
test.

## First steps

- [x] Fix global names in typed projects, described in [Names](#names). Each new
  helper adds a built-in name, so this comes first.
- [x] Prototype a cleanup scope and compare the code before and after. The
  prototype used a copy of arena checkpoint 08, as the F0 acceptance asks,
  rather than `examples/tutorials/enemy-wave`.
- [x] Record what the prototype removed, and choose a helper or a documented
  pattern to start with. The [result](#f0-prototype-result) chose a helper:
  [`Scope`](../features/scope.md) shipped, each `Screens` visit owns one, and F3 confirmed shared asset
  ownership.
- [x] Prototype `FixedStep` in a copy of `examples/3d/scene3d-salvage-yard`.
  The native before/after route replays matched, including delivery and restart.

## Rules for every milestone

- **Optional:** the runtime is bundled only when a project uses it. Plain Lua
  callers can import it, and a compatible project module can replace it. Debug
  tools are off unless the developer turns them on.
- **Explicit:** the game decides when things start, update and stop. Several
  independent stacks, clocks and timer groups can exist at once.
- **Plain:** use ordinary typed tables, functions and methods. Module names use
  PascalCase and factory functions use lower camel case, as they do today.
- **Compatible:** existing helpers keep their current API and behavior.
- **Compiler-owned types:** completion, hover, diagnostics and navigation come
  from the shared compiler. Tua never runs project code to find types.
- **Measured:** compare frame time, memory, allocations and the number of live
  resources with the same feature written by hand in Lua. Reuse buffers and limit
  work per frame where the measurements call for it.

A milestone is done when it has:

1. A small runnable example and a guide page.
2. Tests on emitted Lua for normal use, errors and an unused helper.
3. Checked completion, hover and diagnostics in the editor.
4. A working hot reload and a working package.
5. Recorded measurements.
6. A final review of its API.

The acceptance notes below list only what each milestone adds to that.

## Names {#names}

New built-in names must not break existing games. A typed project can assign
`Timer = require("hump.timer")` today, and must still build when `Timer` becomes
a built-in. The [module guide](../luau-and-lua/lua-interop/modules.md#project-globals)
describes the rule: the project's own global is used in every file.

- [x] Make a project's own global win for every built-in name, with a regression
  test for the assignment and for its use in another file.
- [ ] Check each new name against that test before it ships. The test reads the
  list of helper names, and a second test fails if a declared helper is missing
  from that list.

A `local Timer = require(...)` already works, and plain Lua projects are not
affected.

Scene3D already has `SceneWorld`, `SceneCharacter` and other types that start
with `Scene`. Give the scene stack a module name that does not look like part of
Scene3D, such as `Screens`. The other proposed names are `Scope`, `Timer`,
`Assets` and `FixedStep`.

## How the new parts fit existing helpers

| New part | Existing helper | How they relate |
| --- | --- | --- |
| Scenes | [State machines](../features/state-machines.md) | A state machine names states and the events between them. A scene stack owns what each screen draws, updates and cleans up. Keep a state machine for flow inside one scene, or for a small game with one screen flow. |
| Timers | [Tween](../features/tweening.md) `:delay` and `:after` | Use Tween to change numbers over time. Use a timer to call a function later. |
| Timers | [HUMP timers](../luau-and-lua/lua-interop/migration.md#keep-existing-timers-and-engine-services) | Games that use HUMP keep it. Tua already types that library. |
| Resource preloading | [ShaderScan preloading](../tooling/shaders.md#preload-shaders-for-a-loading-screen) | Shaders keep loading through ShaderScan. A loading screen shows one progress value for both. |
| Resource preloading | [Bounded queues](../features/data-structures/bounded-queues.md) | Try a bounded queue first: set its capacity to the number of assets, and drain one at a time until the frame's time is spent. |
| Fixed step | [Input](../features/input.md) and [input replay](../tooling/debugging/profiling.md#record-and-replay-input) | Input is still polled once per frame. FixedStep buffers an edge until the next tick. |

## F0 · Cleanup scopes {#f0-cleanup-scopes}

**Shipped.** [`Scope`](../features/scope.md) is available, and each `Screens` visit owns
one. F3 confirms the same choice for shared assets: each scope holds its own view.

Leaving a screen means stopping everything it started. Each helper already has a
way to do that, but no two are quite alike:

| Helper | How you stop it today |
| --- | --- |
| State stores and audio events | Call the function that `subscribe`, `watch` or `audio:on` returned |
| Signals | `bus:off(name, handler)`, or `bus:clear()` for all of them |
| Tween | `tween:stop()` |
| Audio voices | `voice:stop()` |
| ECS and object pools | `world:clear()` and `pool:clear()` |
| Dialogue players and save bindings | `:dispose()` |
| LÖVE objects and Scene3D worlds | `:release()` |

Nine example projects write their own `dispose` or `release` function. Five of
them add a flag so a second call does nothing. A scope would collect these calls
in one place:

```luau
local scope = Scope.new()
scope:defer(store:watch("score", refreshScore))
scope:defer(function()
  events:off("player.hit", onHit)
end)
scope:close()
```

The [prefab exploration](programmable-objects.md) sets the test for a shared
helper: ship one only if several examples repeat the same error-prone cleanup.
If the prototype does not remove real code, start with the pattern. F1 needs
something that owns a visit, and F3 needs something that holds shared assets. If
both end up writing the same owner, that settles it in favor of the helper.

Decide and document:

- Cleanup order. Last added, first cleaned up is the expected default.
- What happens when one cleanup fails. The rest should still run, and the error
  should still be reported.
- What happens when a scope closes twice, or gains an entry after it closed.
- Whether a scope can own another scope.
- Saves. `dispose()` on a save binding does not write unsaved changes, so a scope
  must not suggest that closing it saves the game. Call `flush()` first.

Objects that need no cleanup should not register anything. An ECS world is one
entry, not one per entity.

**Acceptance:** replace the hand-written cleanup in a copy of the last arena
checkpoint, which has an ECS world, a pool, audio, tweens, a save binding and
LÖVE objects. Add one signal handler and one store watcher. Enter and leave 100
times, and check that entity, pooled object, voice, handler and image counts
return to where they started. Fail one cleanup on purpose and check that the
others still run.

### Prototype result {#f0-prototype-result}

A prototype `Scope` replaced the hand-written cleanup in a copy of arena
checkpoint 08. Each module takes a scope and registers its cleanup where it
acquires the resource. An `Arena.new(scope)` function builds the whole arena,
including one signal handler and one store watcher on game-wide services.

| | Before | With a scope |
| --- | --- | --- |
| Lines in the six modules with cleanup | 833 | 800 |
| `dispose` functions | 6 | 0 |
| Lines mentioning a `disposed` flag | 37 | 0 |
| Checks for use after cleanup | part of those 37 | 20, as `scope:isClosed()` |
| Enter and leave again | not possible; cleanup only on quit | 100 times |
| One cleanup fails | the rest of `love.quit` is skipped | the rest run; the error is reported |

- `main.tua`, a new `arena.tua` and a new `hub.tua` add 61 lines between them.
  They build the arena in a function that returns its parts, hold the
  game-wide bus and store, and add the handler and watcher the acceptance asks
  for. The whole game is slightly longer; the gain is in what the scope
  removes, not in length.
- 100 visits took about 7 ms each, including loading images, fonts, sounds and
  the dialogue. Image, font, canvas, texture memory, playing source and handler
  counts returned to their start after every visit, including visit 50, where a
  cleanup failed on purpose. Lua memory stayed at about 900 KB.
- Removing an image release, the signal `off`, the store unsubscribe or the
  audio `stopBus` makes the check fail at the first visit. LÖVE also frees an
  image when the collector finds it, so the check reads graphics counts before
  collecting.
- The checkpoint's six headless suites, five LÖVE replays and two-process save
  check pass on the scope version.

Decisions the prototype settled:

- Cleanups run last added first, so registering next to each acquisition
  releases audio templates after their voices stop.
- A failing cleanup does not stop the others. All errors are reported together
  after the last cleanup.
- Closing twice does nothing. Adding to a closed scope is an error, as with
  `ScreenVisit`.
- `scope:child()` creates a scope that its parent closes.
- Closing a scope never saves. The arena calls `progress.save()` before closing,
  and the save binding's cleanup only disposes it.

Findings for the API:

- A cleanup must be allowed to return values. `() -> ()` rejected a cleanup that
  only raises an error.
- A store's `watch` returns an unsubscribe function that can be registered
  directly. A signal handler needs a wrapper that calls `off` with the event
  name.
- The scope replaces the flags and the hand-ordered quit list, and adds the
  error isolation that list lacked. It does not remove the checks that make a
  module ignore calls after cleanup.
- A child closed before its parent stays in the parent's list until the parent
  closes. A shipped version should remove it.

`ScreenVisit` from F1 already has the same rules under `visit:defer`. F3 has
not started. The prototype removes real, error-prone code and F1 already
needed the same owner, so the recommendation is to ship `Scope` as a built-in
helper, make each screen visit one, and confirm the choice when F3 holds shared
assets. The prototype calls the method `add`; the built-in should call it
`defer`, as Screens does, so the Screens API stays unchanged.

### Shipped

[`Scope`](../features/scope.md) follows the decisions above. Its cleanup type is
`() -> ...any`, and a child closed early leaves its parent. Each `Screens` visit
owns a scope that its stack closes. `visit:child()` returns a `Scope` for code
that takes one, and a visit has no `close`, so a screen cannot end its own
visit. The arena tutorial keeps its hand-written cleanup; the prototype copy
under `internal/f0-scope` is not shipped.

Measured with LÖVE 11.5's LuaJIT, 20,000 scopes of eight empty cleanups each:
registering and closing costs about 95 ns and 37 bytes per cleanup. A
hand-written list costs about 25 ns and 17 bytes, or 28 ns with `pcall`. That
is about 10 µs for a level with 100 cleanups, paid when it ends, not every
frame. Keeping the cleanups in the scope table itself saved memory but no time,
so the runtime keeps a separate list.

## F1 · Scenes {#f1-scenes-and-lifecycle}

**Implementation in progress.** The `Screens` runtime, native Luau contract,
[guide](../features/screens.md) and `examples/framework/screens` are available. Each visit owns an
F0 [`Scope`](../features/scope.md) that its stack closes.

Hook order supports both choices. By default, `switch` and `reset` enter the
next screen before the current one leaves, so a failed entry keeps the current
screen. A screen with `leaveFirst = true` leaves and cleans up first, for a
large level or a timer group the next screen also uses; a failed entry then
resumes the screen below or empties the stack. See
[Leave before the next screen enters](../features/screens.md#leave-before-the-next-screen-enters).

Two decisions are still open:

- Misspelled hooks. A screen table with `udpate` instead of `update` passes the
  type checker, even when annotated `Screen<>`, and the hook never runs.
- Held keys. A key pressed in one screen and released after a change reaches
  the next screen as a `keyreleased` without a `keypressed`.

Installed-editor, representative performance and cross-platform release
qualification continue under F7.

### Initial qualification

- The headless lifecycle fixture exercises 100 visits, typed destination
  arguments, independent stacks, overlay dispatch, repeated initialization,
  restart, failed initialization/entry, cleanup errors and recovery.
- The fixture also checks that one press acts in one scene, whether the change
  comes from a forwarded event, a host callback or `update`. It checks `reset`
  order and recovery, and that finished scenes can be collected.
- The native LÖVE smoke example and its packaged `.love` archive passed on
  macOS. The smoke path pauses gameplay, restarts 100 times and verifies that
  active visit counts return to zero.
- CLI and native LSP regression tests cover optional runtime bundling, explicit
  imports, local shadowing, runtime replacement, entry argument diagnostics,
  stack method completion and hover. Installed-editor and multi-platform
  qualification remain open.
- `examples/framework/screens` builds four transitions in game code: blob, fade, slide
  and wipe. They draw a picture of the stack taken before each change, so
  `Screens` needs no transition API.
- `scripts/verify-framework-reload.py` runs `tua dev` with stock LÖVE and edits
  the open screen's module. The edited `update` runs on the original screen
  table, `enter` does not run again, and the module table keeps its data. CI
  runs it on Linux.
- Initial LuaJIT dispatch measurement in native LÖVE 11.5 on macOS used five
  alternating trials of one million no-allocation updates after warm-up. Median
  direct callback time was 8.337 ms and managed stack dispatch was 81.271 ms
  (approximately 73 ns extra per update). With GC stopped, both measured
  0.016 KiB heap growth. This is a synthetic dispatch measurement. Representative
  gameplay frame budgets and longer editor sessions still need qualification.

**References:** [HUMP Gamestate](https://hump.readthedocs.io/en/latest/gamestate.html)
for scenes as plain tables, and [the libGDX life cycle](https://libgdx.com/wiki/app/the-life-cycle)
for application events and disposal.

| Operation | Purpose |
| --- | --- |
| `switch(scene, ...)` | Replace the active scene. The arguments are checked against its `enter` hook. |
| `reset(scene, ...)` | Leave every scene and enter this one, such as quitting to the title from a pause menu |
| `push(scene, ...)` | Pause the current scene and open another above it |
| `pop()` | Close the top scene and return to the one below |
| `current()` | Read the top scene |
| `update(dt)` and `draw()` | Run the scenes that should update and draw |

| Hook | When it runs |
| --- | --- |
| `init` | Once, before the first visit |
| `enter` and `leave` | At the start and end of each visit |
| `pause` and `resume` | When a scene opens above this one, and when it closes |
| `destroy` | Once, when the scene is no longer needed |

Each visit gets its own cleanup scope, which closes after `leave`. Assets shared
by the whole game belong to the game, not to a visit.

The game calls the stack from its own LÖVE callbacks. Registering callbacks
automatically can be an option, but not a requirement.

### Input and time

- The top scene receives input and updates. Scenes below it do neither unless
  they ask to.
- Scenes below still draw when the top scene is an overlay, such as a pause menu.
- A window resize reaches every open scene. Focus changes go to the top scene,
  so a game that pauses on lost focus does not try to pause twice.
- Keep polling input while a scene is paused. Otherwise an old press can appear
  as a new one on resume.
- The press that changes the scene must not also act in the next scene. This
  must hold when the change comes from `love.update` and from events such as
  `love.keypressed`.
- Paused time is never added up and replayed on resume.
- The game controls scene audio using the existing audio bus pause and resume
  operations from its lifecycle hooks, as the
  [Screens guide](../features/screens.md#lifecycle-and-cleanup) shows.

### Hot reload

`tua dev` copies new functions into a module's existing table. The stack keeps
that table and looks up hooks on every call, so an edited scene continues its
current visit without running `enter` again.
`scripts/verify-framework-reload.py` checks this in stock LÖVE.
The [Screens guide](../features/screens.md) explains the behavior of factory-created
scenes and private local state.

### Saves

Save plain data, such as the level name and score, through
[save contracts](../features/save-contracts.md). To load a game, read that data and switch
to the right scene with it. Do not save the stack itself.

The [Screens guide](../features/screens.md#hook-order-and-failure-recovery) documents
hook order, failure recovery, duplicate visits, transition requests and final
cleanup. The example implements four game-owned transition effects with captured
screen images.

**Acceptance passed:** the example exercises title, gameplay, a see-through
pause menu and game over. Lifecycle regressions cover repeated restarts and
pauses, hook order, cleanup, input presses, failed `enter` recovery and two
independent stacks. `scripts/verify-framework-reload.py` verifies edits to a
running scene in stock LÖVE.

Leave the [arena tutorial](../tutorials/arena-game/playable-loop.md) on its state
machine. It has one screen flow and says that it needs no scene framework.

## F2 · Timers {#f2-timers-and-scheduling}

**Reference:** [HUMP Timer](https://hump.readthedocs.io/en/latest/timer.html).

**Implemented — initial qualification complete.** The `Timer` runtime and
native Luau contract are available. See the [Timers guide](../features/timers.md) and
`examples/framework/timers` for the supported API and gameplay example. The scheduler
uses independent groups and integrates with scene-owned cleanup through the
existing `visit:defer` and `Scope` APIs.

The implementation uses `Timer.new()`, `after`, `every`, `during`, `script`,
`update`, `clear`, pause and resume. Every scheduling method returns a handle that
can cancel the work. Each group advances only when the game updates it, so gameplay timers can
stop while menu timers continue. Tween groups already work this way, so a scene
can advance or stop both together.

The initial contract specifies registration-order dispatch, new callbacks
deferred until the next update, and at most eight catch-up firings per recurring
timer per update. Excess overdue occurrences are skipped with phase preserved.
Zero-length one-shots run on the next update, recurring intervals are positive,
and invalid time values raise errors. Each group advances by the supplied `dt`.
Cancellation and clearing suppress remaining work during dispatch. A failing
callback cancels its handle, other jobs continue, and errors are reported after
dispatch. During steps clip their final elapsed time to the requested duration.

`script` runs a function as a coroutine from the next update, for a cutscene or
scripted wave written top to bottom. Each `wait(seconds)` counts like `after`,
and one update finishes at most one wait. The script ends when the function
returns, fails or is cancelled; a screen that changes from inside a script stops
it at the next `wait` through the visit's cleanup. The example's briefing screen
uses one.

The initial implementation uses a dense ordered list with amortized compaction
of canceled handles. A native LÖVE 11.5 LuaJIT measurement on macOS ran five
alternating trials after warm-up. Median milliseconds per update are shown
below. The direct loop omits cancellation, error handling and lifecycle.

| Jobs | Workload | Direct countdown | Timer group |
| ---: | --- | ---: | ---: |
| 0 | Idle | 0.000006 | 0.000060 |
| 32 | Idle | 0.000629 | 0.001578 |
| 10,000 | Idle | 0.164930 | 0.365381 |
| 32 | Recurring each update | 0.001014 | 0.004158 |
| 10,000 | Recurring each update | 0.256902 | 1.248784 |

All measured timed loops reported 0.000 KiB heap growth with GC stopped.
Reproduce with `examples/framework/timers/tests/benchmark.lua`. This is a synthetic
dispatch benchmark. Representative game frame budgets and installed-editor
qualification remain separate release work.

### Initial qualification

- The runtime fixture passed under stock Lua and LÖVE LuaJIT. It covers zero
  delays, finite repeat counts, long frames, cancellation, deferred scheduling,
  pause, cleanup, error handling, invalid inputs and release of captured state.
  Its script checks cover start and wait timing, one wait per update,
  registration order, cancellation from inside and outside, clearing, failures
  and `wait` called outside its script. A randomized run of about 4,500 scripts
  mixed with other jobs found no resume after cancellation and no double resume.
- The native example and packaged `.love` archive passed their briefing script,
  wave, cooldown, paused-gameplay, animated-menu and restart assertions. CLI
  tests also verify scene-visit cleanup when a timer or a script changes scenes,
  or a destination fails to enter.
- Compiler and LSP tests cover callback types, completions, hover, optional
  runtime inclusion, explicit imports, project module replacement and built-in
  global shadowing.
- `scripts/verify-framework-reload.py` runs `tua dev` with stock LÖVE and edits
  a module that a pending timer calls. The timer runs the edited function
  through the existing module table, keeps its data, and is neither duplicated
  nor dropped. CI runs it on Linux.
- The seven documentation snippets compile and the feature tour builds with the
  new timer sample. Installed-editor and cross-platform release qualification
  remain open.

## F3 · Typed resources {#f3-typed-resources}

**Implemented.** See the [typed resources guide](../features/resources.md) and
`examples/framework/resources` for the initial API, including typed directory access,
scope ownership, incremental loading, transactional resource replacement and
a sampled Runtime Inspector category. The compiler uses the captured source
asset index; the runtime uses LÖVE's directory and resource APIs.

| Acceptance check | Result |
| --- | --- |
| Checked directory members, missing files, ambiguous names, font sizes, custom loaders | Compiler and runtime tests |
| More than eight asset directories, and messages that name the fix (`TL5013`) | Compiler test with twelve directories |
| Completion of members and `Assets.new` directories | Language server test with twelve directories |
| Go to Definition | Language server test for nested and bracket access |
| Rename a file within its folder | Language server test for field, bracket and neighbouring keys |
| Shared assets, independent sound and shader instances, release in either order | Runtime tests and native LÖVE scene transition |
| Progress, failed loader, cancellation and retry | Runtime tests and native loading screen |
| Invalid asset edit followed by a valid edit | Runtime tests, and `scripts/verify-asset-reload.py` in stock LÖVE (CI on Linux) |
| Portable package | Packaged `.love` launched successfully |

One macOS LÖVE run of the example's smoke test measured a 2.54 ms first image
load and 10.14 ms for 100,000 cached reads. The slowest file in the loading
list, the shader, took 3.01 ms: one file cannot be split, so it overran the
2 ms frame budget. Reported texture memory dropped from 3,254,416 bytes to zero
after both screens closed. Lua heap usage after collection dropped from
406.79 KiB to 394.64 KiB. These are single-machine measurements; native audio
allocations and process-wide memory are not included.

Background-thread loading remains a separate future investigation. Cross-platform
release and installed editor-host qualification belong to F7.

**References:** [Cargo](https://github.com/bjornbytes/cargo) for loading a
directory on demand, [a Cargo type generator](https://gist.github.com/Kyonru/3999bbd9ff788dd45f7d9ab302bedb08)
for typed asset trees, and [libGDX AssetManager](https://libgdx.com/wiki/managing-your-assets)
for sharing and loading queues.

The compiler derives the directory types from its
[asset index](../luau-and-lua/language/love.md), including supported resources produced
under the source root by [asset pipelines](../tooling/asset-pipelines/index.md).

```luau
local assets = Assets.new("assets")
local player = assets.sprites.player
local titleFont = assets.fonts.title(24)
local jump = assets.sounds.jump
```

The implementation provides three parts.

- **Typed access.** Directory members load lazily. Completion and navigation
  use the checked directory shape. Ambiguous names use full filenames.
  Custom loaders and processors run in the game.
- **Shared ownership.** Each scope holds its own view of the manager.
  Images and fonts are shared, while sounds, shaders and videos have
  independent per-owner instances.
- **Loading screens.** Named jobs track progress, cancellation, errors,
  retries and the slowest load. A time budget limits work between individual
  resource loads.

[Hot reload](../tooling/hot-reload.md) preserves working resources after an invalid
edit. A successful replacement increments the manager revision so game code
can retrieve the new handles. The [Runtime Inspector](../tooling/debugging/inspector.md)
shows sampled loaded resources and their owners.

## F4 · Fixed-step simulation {#f4-fixed-step-simulation}

**Implemented.** The [fixed-step simulation guide](../features/fixed-step.md)
documents the optional runtime. The runnable `examples/framework/fixed-step` has
two drawing lanes so the latest tick and interpolated pose can be compared.

**Reference:** [Fix Your Timestep!](https://gafferongames.com/post/fix_your_timestep/)

```luau
local simulation = FixedStep.new(120)

function love.update(dt: number)
  controls:update()
  if controls:pressed("jump") then
    simulation:queuePress("jump")
  end
  simulation:update(dt, stepGame)
end
```

The helper owns an independent clock, a bounded catch-up budget, tick count
and simulated time, skipped-time reporting, input edges, pause, reset and
positive time scaling. It forwards frame input to a reusable tick callback.
The game owns previous/current poses, and draws between them with
`simulation:alpha()`.

Gameplay timers, physics and other simulation systems run inside the tick.
Menus, visual effects and camera smoothing can continue at frame rate.

### Qualification

| Check | Result |
| --- | --- |
| 30, 60, 120 and 144 FPS | 1,200 tick-indexed results matched at each rate, within 1e-9 |
| Irregular deltas and stalls | Same tick results, bounded dispatch, skipped-time accounting |
| Zero-tick input, multiple-tick frames, pause and reset | Runtime regression checks |
| Invalid configuration | Unknown option names, a zero frame limit and a non-integer rate such as `1 / (1 / 99)` raise errors |
| Tick errors | A string error keeps the stack trace of the code that raised it; forwarded values are not retained |
| Smooth interpolation | Constant-velocity interpolation matched the expected one-tick-delayed pose; native 144 FPS replay verified actual drawn coordinates, buffered jump, pause and reset |
| Salvage Yard | Native baseline and migrated 520-frame route matched the waypoint and delivery results |
| Relay Room | Both 2,400-frame native replays passed orbit, alarm, stealth and dungeon transition |
| Windward Run | Both 5,700-frame native replays passed level, jetpack, skill and endless route |
| Arena tutorial, final checkpoint | 3,600 mixed updates matched the previous combat implementation field by field |
| Packaged example | The portable `.love` ran its headless benchmark successfully |

CI replays `examples/framework/fixed-step` at 144 FPS in LÖVE on Linux.
`make fixed-step-replays` runs that replay and the Salvage Yard, Relay Room
and Windward Run routes above; it opens LÖVE windows, so it is a local check.

The four game loops now use the helper. Earlier Arena checkpoints retain
their incremental teaching of the hand-written accumulator; the final
checkpoint replaces it. The 3D games keep the 100 ms clamp and 12-tick
limit, and the final Arena checkpoint keeps the 250 ms clamp and 30-tick
limit. Each passes an integer rate constant and derives its step from it.

A native macOS LÖVE 11.5 dispatch benchmark measured 9.85 ms for 200,000
manual-accumulator updates and 101.44 ms for the helper (medians of three
runs; about 0.51 µs per update with two empty ticks). A separate GC-stopped 60,000-update probe
reported zero measured heap growth for both, and the collected heap
delta was zero. The helper adds bounded input handling, validation and
clock bookkeeping; these microbenchmarks do not measure rendered game FPS.

## F7 · Integration and release {#f7-integration-and-release-qualification}

- [x] Provide a small starting template, and one complete 2D game with several
  scenes, a loading screen, pause, restart, levels, enemies, audio, dialogue,
  saves and packaging. It can use its own small collision module, as the arena
  tutorial does.
- [x] Include an example that calls the new helpers from plain Lua, and one that
  uses a single helper.
- [x] Play that game through repeated restarts, scene changes and level loads, and
  check that nothing is left behind.
- [x] Replace the "Before 1.0" part of the
  [compatibility policy](../project/releases.md#compatibility-policy). Cover the language,
  helper APIs, configuration, save files and matching tool versions. Say which
  features stay experimental, and keep the upgrade instructions.
- [x] Check the compiler, formatter, language server, source maps, logs, profiler,
  tests, hot reload and the installed VS Code and VSCodium extensions.
- [x] Build and smoke-test release packages for Windows x64, macOS Intel and
  Apple silicon, and Linux x64. Publish the checksummed and attested packages.
- [ ] Complete native graphical installation and game launch checks on Windows
  and the full installed editor suite on Intel macOS.
- [x] Publish guides, examples, measurements and editor screenshots. Check their
  links and navigation, and that search finds them.

Follow the [release process](../project/releases.md) and the
[verification guide](../project/architecture.md#verification).

### Local integration evidence

[Beacon Run](../getting-started/examples.md#beacon-run) combines the five new helpers with
audio, branching dialogue and versioned saves. `examples/framework/starter` demonstrates
named input and fixed-step movement, and `examples/framework/framework-lua` imports the helpers from
ordinary Lua. `make framework-check` builds all three from fresh source copies.

The clean-copy qualifier ran on macOS Apple silicon with LÖVE 11.5 and the
local 1.0.0-alpha compiler. Each example passed two byte-identical portable
package builds and a native smoke test.

| Example | Portable archive size | Native test |
| --- | ---: | --- |
| Starter | 9,576 bytes | Movement across four fixed ticks |
| Framework Lua | 155,158 bytes | Timer, restart and resource cleanup |
| Beacon Run | 460,411 bytes | Both stations, pause, repeated restarts, defeat, save readback and cleanup |

The examples profiling smoke gate also measured one release-compiler check
and build per project on the same Mac. Starter took 96 ms to check and 128 ms
to build, Framework Lua 39 ms and 108 ms, and Beacon Run 127 ms and 473 ms.
These single samples are useful integration evidence. They do not establish
latency percentiles or gameplay performance.

Beacon Run also passed a 64-frame native replay during release qualification.
The current [examples guide](../getting-started/examples.md#beacon-run) uses a longer replay
that collects cells and stuns a drone before pausing.

The installed Apple silicon VSIX passed the adopted-project integration suite
in both VS Code and VSCodium. The installed Game Console suite exercised Run,
Dev, runtime errors and source navigation, filters and isolated player stop.
The native profiler reported linked Tua source samples. Five editor screenshots
were regenerated and visually reviewed, and the public and local-preview
documentation routes, source links, and search index were checked.

The full `make ci-check` gate passed with the new framework check included.
The dependency audit reported four allowed warnings for the unmaintained `paste`
crate and the yanked `serde`, `serde_core` and `serde_derive` versions.

| Release platform | Local qualification |
| --- | --- |
| macOS Apple silicon | CLI archive and VSIX built, checksummed and smoke-tested. Installed editor suites and all three game archives passed. Beacon Run also passed from the fused `.app`. |
| macOS Intel | CLI archive and VSIX built, checksummed and smoke-tested under Rosetta. All three game archives passed using Intel LÖVE. The VSIX installed in an x64 VS Code process and launched the matching x64 server. The translated editor suite timed out waiting for the dialogue preview. Full native Intel editor qualification remains pending. |
| Linux x64 | Pending native package build and installation. The local Docker daemon was unavailable. |
| Windows x64 | Beacon Run's fused `.exe` built from the official LÖVE 11.5 runtime and verified against the portable archive. The Tua CLI/VSIX build, clean installation and native game launch require a Windows host. |

### Published release qualification

The [1.0.0 release workflow](https://github.com/Kyonru/tua-lang/actions/runs/51203175734)
passed on the final release commit, including native package smoke tests for
all four targets. The Linux installed VSIX also passed the adopted-project
LÖVE Run, Restart, Stop and mapped Game Console checks. The published Apple
silicon CLI archive and VSIX passed independent checksum, attestation and
extracted-binary smoke checks.

The [registry publishing workflow](https://github.com/Kyonru/tua-lang/actions/runs/51211725317)
published all four VSIX targets to both Visual Studio Marketplace and Open VSX.
The [documentation site](https://kyonru.github.io/tua-lang/) includes the guides,
examples, measurements and screenshots. Native graphical qualification on
Windows and full native Intel macOS editor coverage remain open follow-up work.

## After 1.0

The [post-1.0 roadmap](framework-beyond-1.0.md) starts with collision and prefabs,
followed by layout helpers and other optional areas. General UI widgets are not
planned. [Virtual resolution and layers](../features/shove.md) already support games that
draw their own interface. The [experimental 3D roadmap](scene3d/index.md) continues
separately and does not hold back 1.0.
