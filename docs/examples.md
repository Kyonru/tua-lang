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

| Start with | When you want |
| --- | --- |
| `love-minimal` | The smallest LOVE build/run example. |
| `features` | Focused Luau and Tua tooling samples. |
| `screens` | [Title, gameplay, pause and game-over screens](screens.md) in one file each, with typed navigation and visit cleanup. |
| `resources` | [Typed lazy loading, shared scope ownership and a loading bar](resources.md). |
| `fixed-step` | [Fixed-rate simulation, buffered input, interpolation and slow motion](fixed-step.md). |
| `timers` | [Timed waves, cooldowns and independent pause animation](timers.md). |
| `love-save` | A playable typed save contract with a store binding, migration, checkpoint, and recovery controls. |
| `starfall` | A playable game with scenes, input, camera, and persistence. |
| `love-tua` | A game combining typed systems with existing Lua libraries. |
| `authored-level` | [Painted placements, PGM heights and LDtk paths](level-authoring.md) in a headless harbor example. |
| `logging` | [Try game logs, runtime failures, rotating files and the on-screen overlay](debugging/logs.md#try-a-runtime-failure). |
| `audio-system` | Audio buses, cues, music scenes, and analysis metadata. |
| `dialogue/durable` | Typed local-action reconciliation with Save receipts and crash-window recovery tests. |
| `dialogue/showcase` | [Seven interchangeable LÖVE presentations](dialogue/showcase.md), localized story, rich text, voice, bounded channels and presentation controls. |
| `dialogue/checkpoint` | Line, choice and wait checkpoints; optional typed Save persistence with recovery tests. |
| `dialogue/audio` | Playable character chatter, recording cues, independent mute and pause controls. |
| `dialogue/localization` | Headless English/French conversations, plural text, independent locales and translation coverage. |
| `unit-testing` | Typed functions and plain Lua specs run through Busted. |
| `linter` | Intentionally failing examples of diagnostics. |

## `examples/features`

A buildable tour of Luau, Tua game helpers, and editor features.

```bash
make build-features
```

The feature tour opts out of the default standard lint set because several
files demonstrate intentionally incomplete or suspicious patterns. Use the
dedicated `examples/linter` fixture to exercise those rules.

The feature tour includes placeholder assets under `src/assets/` so static LOVE
asset validation, asset-path completion, and asset metadata hovers can run
without depending on real art or audio files.

The tour's `coverage.json` maps each documentation **Features** guide to a
`.tua` source file. `make feature-examples-check` checks those mappings and
their imports from `src/main.tua`; `make build-features` compiles the sources.
Both run in repository CI.

The [feature file index](https://github.com/Kyonru/tua-lang/blob/main/examples/features/README.md)
lists the language, game-helper, and Lua interop examples.

Try the [Shader Graph guide](shader-graph/index.md) to edit a runnable wave effect,
or browse the node reference for additional shader demos.

For structural update contracts, start with `src/protocols.tua`: it
demonstrates function-valued records and generic helpers, with assertions
that run without LÖVE. `src/polymorphism.tua` demonstrates imported shared
methods and typed adapters; see the [migration guide](lua-interop/migration.md#migrate-singleton-tables-and-mixins).

`src/timer_services.tua` binds an existing handle-based timer to a typed service
with cancellation closures. `examples/type-libraries/hump/timer.lua` is a
copyable declaration subset, not an executable example or bundled HUMP runtime.
See [timer migration](lua-interop/migration.md#keep-existing-timers-and-engine-services)
for installation, supported methods and update ownership.

## `examples/linter`

A standard Luau project with intentional lint diagnostics. The examples name
the rules for declarations, control flow, library calls, symbols, and
directives.

```bash
cargo build -p tua-cli
cd examples/linter
../../target/debug/tua lint
```

The lint command exits with status `1` by design. Run `tua check` to see type
and project diagnostics alongside lint warnings.

## `examples/love-minimal`

A small LOVE project for basic compile-and-run validation.

```bash
make build-love-minimal
make run-love-minimal
```

!!! info "LOVE is required only for run targets"
    Build targets work without LOVE. `make run-love-minimal` and
    `make run-love-full`, `make run-love-tua`, and `make run-audio-system`
    require a local LOVE installation.

## `examples/love-full`

A larger LOVE conversion example with Lua interop.

```bash
make build-love-full
make run-love-full
```

The run target uses a smoke mode suitable for local validation.

## `examples/love-tua`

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

## `examples/starfall`

A small complete game: collect stars and dodge meteors in a world larger than
the screen, with title, play, and game-over scenes and a saved high score. It
uses the built-in [`Camera`](camera.md) and [`tween`](tweening.md) modules with
`input`, `stateMachine`, `objectPool`, and `vec2`.

```bash
make run-starfall
# Alternatively, with the standalone CLI:
cd examples/starfall
tua dev
# After closing the game:
tua package
```

`tua dev` plays it with [hot reload](hot-reload.md), and `tua package` writes
`dist/starfall.love` (see [Packaging Games](packaging.md)). `make
smoke-starfall` plays a scripted round and quits, which exercises the whole
game in LOVE without input.

## `examples/audio-system`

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

## `examples/project-model`

A focused fixture for configured source/output roots, project-relative module
resolution, and mixed `.tua` compilation plus `.lua` copying.

```bash
make build-project-model
```

## `examples/unit-testing`

A headless unit-test project with typed data, an exported alias,
and mixed Luau and Lua specs. Install Busted, then run from the repository root:

```bash
cd examples/unit-testing
tua test
```

See [Testing Tua](testing.md). The example needs Busted and Lua, not LOVE.
