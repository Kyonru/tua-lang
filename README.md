# Tua

<img src="docs/assets/icon.png" alt="Tua logo" width="72" align="right">

**A modular game development framework and toolchain for Luau, LuaJIT, and LÖVE.**

[Documentation](https://kyonru.github.io/tua/) ·
[Download](https://github.com/Kyonru/tua/releases/latest) ·
[VS Code](https://marketplace.visualstudio.com/items?itemName=SolenodonteLabs.tua) ·
[Open VSX](https://open-vsx.org/extension/SolenodonteLabs/tua)

Build a [LÖVE](https://love2d.org/) game in standard [Luau](https://luau.org/)
or add types to an existing Lua project one file at a time. Tua checks
`.tua` and `.luau` files and compiles them to readable, Lua 5.1-compatible
code that runs alongside your existing Lua modules on LuaJIT.

Choose the systems your game needs, from input and collision to dialogue
and UI layout. Each works with ordinary LÖVE callbacks. You can also use
the compiler, CLI, and editor tools on their own.

![Tua game workspace with source editing, project commands and asset navigation](docs/assets/editor/workspace.png)

## What can you do with Tua?

| Task | What Tua provides |
| --- | --- |
| **Write typed game code** | Standard Luau syntax, type inference, generics and LÖVE-aware completion. |
| **Build games** | Compose scenes, timers, assets, fixed-step simulation, input, audio, ECS and other optional helpers. |
| **Author content visually** | Edit shader graphs and branching dialogue, preview sprites, explore audio and manage localization. |
| **Run and debug** | Launch and restart LÖVE, hot reload, inspect live game systems, profile and navigate runtime errors back to source. |
| **Test and ship** | Run unit tests, replay gameplay scenarios in LÖVE and package games for distribution. |

## Get started

1. Install the [Tua extension](https://marketplace.visualstudio.com/items?itemName=SolenodonteLabs.tua)
   in VS Code or [VSCodium](https://open-vsx.org/extension/SolenodonteLabs/tua).
2. Install [LÖVE 11.x](https://love2d.org/) to run games.
3. Open a new project folder and run **Tua: Initialize Tua Project** from the command palette.
4. Open `src/main.tua` and run **Tua: Run LOVE Project**.

The extension bundles the matching Tua binary. For terminal workflows, download
the standalone CLI for macOS (Apple silicon or Intel), Linux x64 or Windows x64
from [GitHub Releases](https://github.com/Kyonru/tua/releases).

See the [installation guide](docs/getting-started/installation.md), [quickstart](docs/getting-started/quickstart.md)
and [Luau learning guide](docs/getting-started/learn.md).

### A small game in Luau

Replace `src/main.tua` with the following example.

```luau
type Player = {
  x: number,
  speed: number,
}

local player: Player = { x = 80, speed = 120 }

function love.update(dt: number)
  player.x += player.speed * dt
end

function love.draw()
  love.graphics.circle("fill", player.x, 120, 16)
end
```

With the standalone CLI on your PATH, run the commands from your project folder.

```sh
tua check
tua build
love build
```

The compiler checks the Luau source, erases type annotations and lowers Luau
syntax such as `+=` to ordinary Lua. The generated game uses stock LÖVE.
Existing `.lua` modules and assets are copied into the build alongside
compiled Luau files. Optional game helper runtimes are included when referenced.

To check input against the running game, [write a replay scenario](docs/tooling/replay.md)
and run `tua replay tests/jump.lua --frames 120 --fps 60` from the project folder.

## Game development

Tua's game systems compose with each other and with your own Lua code.
You can bring your existing libraries, choose the helpers your game needs,
and use the LÖVE APIs directly.

| Area | Features |
| --- | --- |
| Game lifecycle | [Screens and scenes](docs/features/screens.md), [typed resources](docs/features/resources.md), [timers](docs/features/timers.md), [fixed-step simulation](docs/features/fixed-step.md) |
| Gameplay | [Collision and physics](docs/features/collision/index.md), [motion and IK](docs/features/motion/index.md), [ECS](docs/features/ecs.md), [state machines](docs/features/state-machines.md), [signals](docs/features/signals.md), [object pooling](docs/features/object-pooling.md) |
| Presentation | [Camera](docs/features/camera.md), [sprites](docs/features/sprites.md), [tweening](docs/features/tweening.md), [shader graph](docs/features/shader-graph/index.md), [audio](docs/features/audio/index.md) |
| Game data | [Typed input](docs/features/input.md), [stores](docs/features/stores.md), [save contracts](docs/features/save-contracts.md), [localization](docs/features/localization.md) |
| Content | [Dialogue](docs/features/dialogue/index.md), [level authoring](docs/features/levels/authoring.md), [prefabs](docs/features/levels/prefabs.md), [asset pipelines](docs/tooling/asset-pipelines/index.md) |
| 3D (experimental) | [Scene3D](docs/features/experimental-3d/index.md), cameras, models, animation and spatial queries |

Explore the [complete feature guide](docs/features/index.md).

## Editor tools

| Shader Graph | Dialogue |
| --- | --- |
| [![Shader graph with connected nodes and a live preview](docs/assets/shader-graph/graph-preview.png)](docs/features/shader-graph/index.md) | [![Dialogue flow and conversation reader](docs/assets/editor/dialogue-reader.png)](docs/features/dialogue/index.md) |
| Design GLSL effects with typed connections, reusable subgraphs and live previews. | Author branching conversations, rich text, characters, choices and localization, then playtest them. |

The [VS Code extension](editors/vscode/README.md) also offers source-linked
asset and module explorers, state-machine graphs, audio workbench, sprite
previews and [runtime inspection](docs/tooling/debugging/inspector.md).

[![Game Console showing a runtime failure with source navigation](docs/assets/editor/game-console-failure.png)](docs/tooling/debugging/logging/index.md)

Use the [Game Console](docs/tooling/debugging/logging/index.md) for game output and mapped
errors, and the [debugging tools](docs/tooling/debugging/index.md) for breakpoints,
stepping and performance captures.

## Examples

[Browse the example catalog](examples/README.md) or follow the
[guided tutorials](docs/tutorials/index.md).

| Example | Try it to learn |
| --- | --- |
| [Starter](examples/framework/starter) | Move a dot with named controls and a fixed simulation step |
| [Beacon Run](examples/games/beacon-run) | A complete game with scenes, loading, dialogue, audio and saves |
| [Starfall](examples/games/starfall) | Camera, input and persistence in a playable game |
| [First conversation](examples/dialogue/first-conversation) | Branching dialogue from two source files |
| [Feature tour](examples/features) | Focused Luau and game helper samples |
| [3D examples](examples/3d) | Experimental 3D rendering, movement, models and playable projects |

[![A hiker walks on a low-poly island while the camera swings around it, past the beach, the dock, a boat and a cabin among the trees](docs/assets/experimental-3d/island/island-tour.gif)](examples/3d/scene3d-island)

Open an example's project folder in VS Code, or run `tua check` and `tua build`
from the folder containing `tua.toml`. The example catalog links to project instructions, controls and requirements.

## Reference and tooling

- [Language](docs/luau-and-lua/language/index.md) and [Lua interoperability](docs/luau-and-lua/lua-interop/index.md)
- [CLI](docs/tooling/cli.md), [language server](docs/tooling/lsp/index.md), [testing](docs/tooling/testing.md)
  and [packaging](docs/tooling/packaging.md)
- [External API and MCP](docs/tooling/external-api-bridge.md) for local, read-only analysis
  integrations
- [Releases and compatibility](docs/project/releases.md) and [changelog](CHANGELOG.md)

## Development

See [Contributing](CONTRIBUTING.md) for source builds and verification,
[Roadmap](ROADMAP.md) for current priorities, [Support](SUPPORT.md)
and [Security](SECURITY.md).
