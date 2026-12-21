---
icon: lucide/home
---

# Tua

**Luau tooling for stock LÖVE and LuaJIT.**

Write standard Luau in `.tua` or `.luau` files, get editor feedback from the
upstream Luau type checker, and compile to readable Lua 5.1-compatible source.
Keep existing `.lua` modules alongside Luau source. Your game runs the
generated Lua and uses the same runtime and libraries.

```mermaid
flowchart LR
  Source["Luau source"] --> Tua["Tua build"]
  Tua --> Output["Lua game"]
  Lua["Lua + assets"] --> Output
```

!!! tip "Fastest way to try Tua"
    Install the [Tua VS Code extension](installation.md), open a folder, and
    run **Tua: Initialize Tua Project**. Published extension packages include
    the matching language server, so this workflow does not require Rust,
    Cargo, or a separate Tua installation. Continue with the
    [Quickstart](quickstart.md) to build and run the project.

## Start here

<div class="grid cards" markdown>

-   :lucide-rocket: **Build your first project**

    ---

    [Installation](installation.md) · [Quickstart](quickstart.md)

    Learn the language with [Lua basics](lua-basics.md) or build a
    small LÖVE project in [Learn Luau with Tua](learn.md).

-   :lucide-folder-code: **Bring an existing Lua project**

    ---

    [Lua interop](lua-interop.md) · [Modules](modules.md)

    Model your data with [typing](typing.md), [objects and prototypes](classes.md)
    and [API comments](comments.md).

-   :lucide-gamepad-2: **Make a game**

    ---

    [Build an arena game](tutorials/arena-game/index.md) · [Build a 3D courtyard](tutorials/courtyard-3d/index.md)

    Create visual effects with [Shader Graph](shader-graph/index.md),
    or write a [branching conversation](dialogue/index.md).

-   :lucide-wrench: **Develop, test and ship**

    ---

    [Debugging](debugging.md) · [Testing](testing.md) · [Packaging](packaging.md)

    Find [game logs](debugging/logs.md), import [authored levels](level-authoring.md)
    and [assets](asset-pipelines.md), or [troubleshoot](troubleshooting.md) the editor.

</div>

Use the [features overview](features/index.md), [language index](language.md)
and [tooling overview](tooling/index.md) when you need an exact API, command
or diagnostic.

## From Luau to Lua {#from-tua-to-lua}

Types improve checking and editor tooling, then disappear from generated code.
Luau compound assignments also lower to portable Lua.

<div class="tua-code-compare" markdown="1">
<div class="tua-code-compare__pane" markdown="1">
<p class="tua-code-compare__label">Luau source</p>

```luau
type Player = {
  x: number,
  speed: number,
}

local player: Player = {
  x = 80,
  speed = 120,
}

function love.update(dt: number)
  player.x += player.speed * dt
end
```

</div>
<div class="tua-code-compare__pane" markdown="1">
<p class="tua-code-compare__label">Generated Lua</p>

```lua
local player = {
  x = 80,
  speed = 120,
}

function love.update(dt)
  player.x = player.x + player.speed * dt
end
```

</div>
</div>

!!! info "Runtime model"
    Ordinary Luau code compiles to standalone Lua. If your code uses optional
    Tua game helpers, the build includes the Lua modules they need.

## What Tua Gives You

- **Upstream Luau analysis.** Get inferred types and add annotations at
  function, module, and data boundaries where they help.
- **Compiler-backed editing.** The VS Code extension provides diagnostics,
  completion, hover, signature help, navigation, rename, semantic highlighting,
  inlay hints, formatting, generated-Lua inspection, and project explorers.
- **Build and debugging tools.** Check and build `.tua` and `.luau` sources,
  copy ordinary Lua and assets, and map runtime errors and breakpoints to the
  original source.
- **LÖVE-aware development.** Built-in LÖVE APIs, callbacks, object methods,
  enums, asset paths, sprites, vectors, Signals, state stores, state machines,
  ECS, and object pools receive dedicated checking and editor support.
- **Normal Lua interoperability.** Use `require(...)`, keep ordinary Lua modules
  beside Luau source, and describe Lua module APIs with supported LuaCATS
  annotations.

## Choose A Game Feature

Use ordinary LÖVE APIs whenever they fit. These optional helpers add typed
configuration and editor support, and builds include their Lua runtimes when used.

| Task | Guide |
| --- | --- |
| Make and preview shader effects | [Shader Graph](shader-graph/index.md) |
| Animate a sprite sheet | [Sprites And Animation](sprites.md) |
| Move and interpolate values | [Vectors And Game Math](vectors.md), [Tweening](tweening.md) |
| Generate seeded maps, routes, visibility, and noise | [Procedural Game Helpers](roguelike.md) |
| Choose actor behavior each frame | [Behavior Trees](behavior-trees.md) |
| Follow a player or convert screen coordinates | [Camera](camera.md) |
| Send typed events between systems | [Signals](signals.md) |
| Share observable state | [State Stores](stores.md) |
| Persist a typed game snapshot | [Typed Save Contracts](save-contracts.md) |
| Model states and transitions | [State Machines](state-machines.md) |
| Map keyboard, mouse, and gamepad controls | [Input](input.md) |
| Process entities by component | [ECS](ecs.md) |
| Reuse frequently allocated objects | [Object Pooling](object-pooling.md) |
| Manage sound effects, buses, and music | [Audio Systems](audio.md) |
| Translate menus and game text | [Localization](localization.md) |
| Write branching conversations | [Dialogue](dialogue/index.md) |
| Draw and move actors in 3D | [Experimental 3D](experimental-3d/index.md) |
| Paint and import terrain or scenery | [Level authoring](levels/index.md) |
| Draw at a fixed logical resolution | [Virtual resolution and layers](shove.md) |
| Drain bounded event queues | [Bounded Queues](bounded-queues.md) |

## Tooling References

Use [Configuration](configuration.md) for `tua.toml`, [CLI](cli.md) for commands,
and [Language Server](lsp.md) for editor features and settings. Look up
diagnostic meanings in [Diagnostic Codes](luahelper-code-matrix.md). Formatting and
lint rules have separate guides: [Formatter](formatter.md) and [Linter](linter.md).
[Hot Reload](hot-reload.md) explains which edits can preserve running state.
[Releases](releases.md) covers checksums and compatibility.

## Project Information

- [Architecture](architecture.md) explains crate ownership, shared analysis,
  request and build flows, and where changes belong.
- [External API And MCP](external-api-bridge.md) documents the shipped,
  read-only stdio JSON-RPC API and MCP adapter for trusted local tools.
- [Contributing](https://github.com/Kyonru/tua-lang/blob/main/CONTRIBUTING.md),
  [Security](https://github.com/Kyonru/tua-lang/blob/main/SECURITY.md), and
  [Support](https://github.com/Kyonru/tua-lang/blob/main/SUPPORT.md) document
  project participation, private vulnerability reporting, and help channels.

Source, issues, and releases are available in the
[Tua GitHub repository](https://github.com/Kyonru/tua-lang).
