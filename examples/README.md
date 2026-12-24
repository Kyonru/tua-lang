# Tua examples

Each project demonstrates real Tua features with standard Luau, ordinary Lua
or stock LÖVE. Install the [Tua CLI or VS Code extension](../docs/getting-started/installation.md)
first. Open the folder containing `tua.toml` in the editor, or run the following
commands there.

```sh
tua check
tua build
```

For a playable example with the default build folder, run `love build` or
`tua dev` with LÖVE installed. Check the project README for special requirements
and controls. Headless examples have their own test or execution instructions.

## Start here

| Project | Demonstrates |
| --- | --- |
| [framework/starter](framework/starter) | Minimal LÖVE project with named controls and fixed-step movement |
| [love/love-minimal](love/love-minimal) | Basic build and run |
| [features](features) | Language and game helper tour with individual source examples |
| [dialogue/first-conversation](dialogue/first-conversation) | A first branching conversation |

## Framework

| Project | Demonstrates |
| --- | --- |
| [starter](framework/starter) | Input bindings and fixed-step movement |
| [framework-lua](framework/framework-lua) | Framework helpers with explicit imports from plain Lua |
| [screens](framework/screens) | Typed scene navigation, overlays and cleanup |
| [resources](framework/resources) | Typed assets, loading and scoped ownership |
| [timers](framework/timers) | Scheduling, sequences and pause animation |
| [fixed-step](framework/fixed-step) | Fixed-rate simulation and interpolation |
| [collision](framework/collision) | One-way lifts, a character controller, collision groups, top-down movement and fast projectiles |
| [physics](framework/physics) | Native rigid bodies, named fixture layers, contact events and a switchable physical spring |
| [motion](framework/motion) | Guide an underwater lamp with springs, two-bone IK, a flexible hose and a hanging cord |
| [inventory](framework/inventory) | Scroll 10,000 minerals and inspect a selected item with Layout |
| [layout-playground](framework/layout-playground) | Inspect a live layout, resize a route card and diagnose overflow |
| [moonpost](framework/moonpost) | Deliver letters using localized clues, animated postcards and a scrollable stamp book in one layout |
| [night-passage](framework/night-passage) | Rearrange a hand of cards and assign abilities on a radial menu |
| [prefabs](framework/prefabs) | Two couriers, pressure plates and gates linked in LDtk, plus pooled ECS enemies |
| [pause-input](framework/pause-input) | Gameplay input, pause state and transitions |

## Playable games

| Project | Demonstrates |
| --- | --- |
| [Beacon Run](games/beacon-run) | Scenes, loading, dialogue, combat, saves and packaging |
| [Starfall](games/starfall) | Camera, input, pooled objects and high scores |
| [Love Tua](games/love-tua) | Bullet hell combining typed systems with plain Lua libraries |
| [Hex Scout](games/hex-scout) | Hex movement ranges, route previews, field of view and fog of war |
| [Grid Tactics](games/grid-tactics) | Square-grid movement ranges, eight-way routes and turn order |

## LÖVE workflows

| Project | Demonstrates |
| --- | --- |
| [love-minimal](love/love-minimal) | Basic LÖVE project |
| [love-full](love/love-full) | Gradual Lua interop and conversion |
| [love-save](love/love-save) | Typed saves, migrations and recovery |
| [audio-system](love/audio-system) | Buses, sound cues, music scenes and waveform analysis |
| [authored-level](love/authored-level) | Painted placements, heightmaps and imported LDtk paths |
| [Inca Escape](love/ldtk-entities) | Play LDtk’s Entities map with fixed-step platforming, patrols and portals. Hold Tab to inspect placements and collision bounds |
| [shove](love/shove) | Virtual resolution and layers |

## Dialogue

The [dialogue catalog](dialogue/README.md) contains focused examples for
branching, context, actions, events, localization, rich text, audio, playtesting
and checkpoint recovery. The [showcase](dialogue/showcase) combines these
features in several interchangeable LÖVE presentations.

## Experimental 3D

See the [3D example catalog](3d/README.md) for focused rendering and movement
samples, imported models, animation, and larger playable projects. These
examples use the [experimental Scene3D API](../docs/features/experimental-3d/index.md).

## Tooling

| Project | Demonstrates |
| --- | --- |
| [logging](tooling/logging) | Game output, log files, runtime errors and overlays |
| [project-model](tooling/project-model) | Configured source/output roots and mixed Luau/Lua |
| [unit-testing](tooling/unit-testing) | Busted tests with Luau and Lua |
| [linter](tooling/linter) | Intentional lint diagnostics (expected failures) |

## Tutorials and declarations

- [Arena game](tutorials/arena-game) — a complete tutorial with eight runnable checkpoints.
- [Playable character](tutorials/playable-character) — movement, sprites and camera.
- [Enemy wave](tutorials/enemy-wave) — combat and waves.
- [3D courtyard](3d/courtyard-3d) — the completed 3D tutorial.
- [Type libraries](type-libraries) — copyable Lua declaration examples.

See the [examples guide](../docs/getting-started/examples.md) for build commands, gameplay
instructions and integration details.
