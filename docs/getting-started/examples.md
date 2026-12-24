---
icon: lucide/flask-conical
---

# Examples

The repository includes examples for Luau, stock Lua interoperability, and
LÖVE workflows. Clone or download the repository first. To use the `make`
commands, follow the [source build instructions](installation.md#build-the-cli-from-source)
and run the commands from the checkout root.

If you already have the standalone CLI, enter an example folder containing
`tua.toml`, then run `tua check` and `tua build`. For a LOVE example, run
`love build` after building, or `tua dev` for hot reload. You can also open that
folder in VS Code and use **Tua: Run LOVE Project** without building the compiler.

## Example catalog

Browse the [complete source catalog](https://github.com/Kyonru/tua-lang/tree/main/examples).
Projects are grouped by the workflow they teach.

| Folder under `examples/` | What you will find |
| --- | --- |
| [`framework/`](https://github.com/Kyonru/tua-lang/tree/main/examples/framework) | Starter, plain Lua helpers, screens, resources, timers, fixed-step, collision, physics, [motion and IK](../features/motion/index.md), [prefabs](../features/levels/prefabs.md), [inventory layout](../features/layout.md#scroll-an-inventory), [card hands and radial menus](../features/layout.md#fan-out-a-hand-of-cards) and pause/input examples. |
| [`games/`](https://github.com/Kyonru/tua-lang/tree/main/examples/games) | Beacon Run, Starfall, the Love Tua bullet hell, Hex Scout and Grid Tactics. |
| [`love/`](https://github.com/Kyonru/tua-lang/tree/main/examples/love) | Minimal and mixed Lua projects, saves, audio, authored levels and virtual resolution. |
| [`3d/`](https://github.com/Kyonru/tua-lang/tree/main/examples/3d) | Experimental rendering, models, animation, movement, courtyard tutorial and playable 3D games. |
| [`dialogue/`](https://github.com/Kyonru/tua-lang/tree/main/examples/dialogue) | Focused conversations, localization, actions, rich text, audio and the complete showcase. |
| [`tooling/`](https://github.com/Kyonru/tua-lang/tree/main/examples/tooling) | Logging, project configuration, unit tests and intentional lint diagnostics. |
| [`features/`](https://github.com/Kyonru/tua-lang/tree/main/examples/features) | The buildable language and game-helper tour. |
| [`tutorials/`](https://github.com/Kyonru/tua-lang/tree/main/examples/tutorials) | The arena game checkpoints, playable character and enemy wave. |
| [`type-libraries/`](https://github.com/Kyonru/tua-lang/tree/main/examples/type-libraries) | Copyable declaration subsets for existing Lua libraries. |

Start with `framework/starter` for a minimal game, `love/love-minimal` for
basic build and run, or [Beacon Run](#beacon-run) to see the systems working
together. For dialogue, follow [Your first dialogue](../tutorials/first-dialogue.md).
For 3D, follow [Build a courtyard](../tutorials/courtyard-3d/index.md).

## Beacon Run {#beacon-run}

Recover three signal cells, stun pursuing drones and unlock the gate in each
of two stations. The game includes branching dialogue, sound effects, saved
progress and a pause menu.

![Colorful comic-print Beacon Run station with a recovered signal cell, a pursuing drone and a locked gate](../assets/examples/beacon-run.png)

```bash
cd examples/games/beacon-run
tua check
tua build
love build
```

Use WASD or the arrow keys to move, Space to pulse, Esc to pause and R to
restart. The title screen lets you continue after unlocking station two.

```mermaid
flowchart TD
    Title --> Briefing --> Loading --> Gameplay
    Gameplay --> Pause
    Pause --> Gameplay
    Pause --> Title
    Gameplay -->|Restart or next station| Loading
    Gameplay -->|Victory or defeat| Result
    Result -->|Retry| Loading
    Result --> Title
```

| Source | What to learn |
| --- | --- |
| [`flow.tua`](https://github.com/Kyonru/tua-lang/blob/main/examples/games/beacon-run/src/flow.tua) | [Screens](../features/screens.md) own visits and loading transitions. |
| [`library.tua`](https://github.com/Kyonru/tua-lang/blob/main/examples/games/beacon-run/src/library.tua) | [Assets](../features/resources.md) share and preload resources. |
| [`level.tua`](https://github.com/Kyonru/tua-lang/blob/main/examples/games/beacon-run/src/level.tua) | [FixedStep](../features/fixed-step.md) drives gameplay at 120 Hz, with [timers](../features/timers.md) for waves and cooldowns. |
| [`deck.tua`](https://github.com/Kyonru/tua-lang/blob/main/examples/games/beacon-run/src/deck.tua) | Draws the deck, actors, gate indicators and HUD with ordinary LÖVE graphics primitives. |
| [`screenprint.glsl`](https://github.com/Kyonru/tua-lang/blob/main/examples/games/beacon-run/src/assets/shaders/screenprint.glsl) | A [post-processing shader](../tooling/shaders.md) applies a vivid comic-print grade and selective halftone shading to the complete frame. |
| [`profile.tua`](https://github.com/Kyonru/tua-lang/blob/main/examples/games/beacon-run/src/profile.tua) | A versioned [save contract](../features/save-contracts.md) stores progress. |
| [`briefing.tdialogue`](https://github.com/Kyonru/tua-lang/blob/main/examples/games/beacon-run/src/briefing.tdialogue) | An authored [dialogue](../features/dialogue/index.md) branches by player choice. |

Every level visit closes its timers, active audio and asset scope before
the next visit starts. The pause screen stops gameplay updates while keeping
the current level alive. The game uses simple circle collision implemented
in its own gameplay code.

![Pause overlay leaving the current station visible](../assets/examples/beacon-run-pause.png)

Both images were captured from a deterministic native LÖVE replay. From the
checkout root, regenerate them with the local compiler and LÖVE:

```bash
python3 scripts/love_replay.py --project examples/games/beacon-run \
  --tua target/debug/tua --love /path/to/love \
  --scenario examples/games/beacon-run/tests/replay.lua \
  --frames 104 --fps 30 --seed 71 --capture \
  --output /tmp/beacon-replay
```

Use `frames/000064.png` for gameplay and `frames/000104.png` for the pause menu.
The replay collects two cells, stuns a pursuing drone and pauses the station.

Run `tua package` to build `dist/beacon-run.love` and open it with LÖVE.
See [Packaging Games](../tooling/packaging.md) for standalone builds.

### Start smaller

Copy [`examples/framework/starter`](https://github.com/Kyonru/tua-lang/tree/main/examples/framework/starter)
to start with [named controls](../features/input.md) and [fixed-step movement](../features/fixed-step.md), or try
[`examples/framework/framework-lua`](https://github.com/Kyonru/tua-lang/tree/main/examples/framework/framework-lua)
to use the same lifecycle helpers from ordinary Lua.

### Qualification

From the checkout root, run `make framework-check` for clean-copy builds,
format and type checks, runtime presence and reproducible portable archives.
Add `--love` to the standalone runner for actual packaged gameplay tests:

```bash
python3 scripts/qualify-framework.py --tua target/debug/tua \
  --love /path/to/love --output /tmp/tua-framework-report
```

The native game test exercises repeated restarts, pause, both levels, defeat,
save readback and cleanup counts with an isolated save identity. On Windows,
pass the console executable `lovec.exe` so the runner can capture test output.

## `examples/features`

A buildable tour of Luau, Tua game helpers, and editor features.

```bash
make build-features
```

The feature tour opts out of the default standard lint set because several
files demonstrate intentionally incomplete or suspicious patterns. Use the
dedicated `examples/tooling/linter` fixture to exercise those rules.

The feature tour includes placeholder assets under `src/assets/` so static LOVE
asset validation, asset-path completion, and asset metadata hovers can run
without depending on real art or audio files.

The tour's `coverage.json` maps each documentation **Features** guide to a
`.tua` source file. `make feature-examples-check` checks those mappings and
their imports from `src/main.tua`; `make build-features` compiles the sources.
Both run in repository CI.

The [feature file index](https://github.com/Kyonru/tua-lang/blob/main/examples/features/README.md)
lists the language, game-helper, and Lua interop examples.

Try the [Shader Graph guide](../features/shader-graph/index.md) to edit a runnable wave effect,
or browse the node reference for additional shader demos.

For structural update contracts, start with `src/protocols.tua`: it
demonstrates function-valued records and generic helpers, with assertions
that run without LÖVE. `src/polymorphism.tua` demonstrates imported shared
methods and typed adapters; see the [migration guide](../luau-and-lua/lua-interop/migration.md#migrate-singleton-tables-and-mixins).

`src/timer_services.tua` binds an existing handle-based timer to a typed service
with cancellation closures. `examples/type-libraries/hump/timer.lua` is a
copyable declaration subset, not an executable example or bundled HUMP runtime.
See [timer migration](../luau-and-lua/lua-interop/migration.md#keep-existing-timers-and-engine-services)
for installation, supported methods and update ownership.

## `examples/tooling/linter` {#exampleslinter}

A standard Luau project with intentional lint diagnostics. The examples name
the rules for declarations, control flow, library calls, symbols, and
directives.

```bash
cargo build -p tua-cli
cd examples/tooling/linter
../../../target/debug/tua lint
```

The lint command exits with status `1` by design. Run `tua check` to see type
and project diagnostics alongside lint warnings.

## `examples/love/love-minimal` {#exampleslove-minimal}

A small LOVE project for basic compile-and-run validation.

```bash
make build-love-minimal
make run-love-minimal
```

!!! info "LOVE is required only for run targets"
    Build targets work without LOVE. `make run-love-minimal` and
    `make run-love-full`, `make run-love-tua`, and `make run-audio-system`
    require a local LOVE installation.

## `examples/love/love-full` {#exampleslove-full}

A larger LOVE conversion example with Lua interop.

```bash
make build-love-full
make run-love-full
```

The run target uses a smoke mode suitable for local validation.

## `examples/games/love-tua` {#exampleslove-tua}

A small playable bullet hell that combines Tua's ECS, object pool, store, state
machine, and input helpers with a hand-written Lua projectile-pattern module
and declaration-typed [feel.lua](https://github.com/Kyonru/feel.lua) feedback.

```bash
make check-love-tua
make run-love-tua
```

The `.tua` and `.lua` sources live together at the example root, including the
tracked Feel runtime and declarations under `lib/feel`. Tua indexes the
declarations without emitting them, copies runtime Lua unchanged, and writes
the runnable project under `build/`.

## `examples/games/starfall` {#examplesstarfall}

A small complete game: collect stars and dodge meteors in a world larger than
the screen, with title, play, and game-over scenes and a saved high score. It
uses the built-in [`Camera`](../features/camera.md) and [`tween`](../features/tweening.md) modules with
`input`, `stateMachine`, `objectPool`, and `vec2`. The Start action uses
[automatic input forwarding](../features/input.md#capture-short-taps) to catch quick
clicks, keyboard taps and gamepad button presses.

```bash
make run-starfall
# Alternatively, with the standalone CLI:
cd examples/games/starfall
tua dev
# After closing the game:
tua package
```

`tua dev` plays it with [hot reload](../tooling/hot-reload.md), and `tua package` writes
`dist/starfall.love` (see [Packaging Games](../tooling/packaging.md)). `make
smoke-starfall` plays a scripted round and quits, which exercises the whole
game in LOVE without input.

## `examples/love/audio-system` {#examplesaudio-system}

A self-contained LOVE audio project demonstrating typed buses, sound-effect
cues, layered music scenes, beat and bar events, and cached waveform and tempo
analysis. The checked-in generated catalog lets editor features work from a
fresh checkout; builds rerun the built-in `audio-analysis` pipeline when its
inputs or options change.

```bash
make build-audio-system
make run-audio-system
```

The synthetic `sample*.wav` fixtures deliberately include an ambiguous tempo,
so `TL2012` may report a low-confidence analysis warning. The example authors
the intended BPM for that scene and remains safe to build and run.

## `examples/tooling/project-model` {#examplesproject-model}

A focused fixture for configured source/output roots, project-relative module
resolution, and mixed `.tua` compilation plus `.lua` copying.

```bash
make build-project-model
```

## `examples/tooling/unit-testing` {#examplesunit-testing}

A headless unit-test project with typed data, an exported alias,
and mixed Luau and Lua specs. Install Busted, then run from the repository root:

```bash
cd examples/tooling/unit-testing
tua test
```

See [Testing Tua](../tooling/testing.md). The example needs Busted and Lua, not LOVE.
