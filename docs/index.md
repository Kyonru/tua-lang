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
  Source["Luau source (.tua or .luau)"] --> Tua[Tua checks and builds]
  Tua --> Output[Generated .lua files]
  Lua[Existing .lua modules and assets] --> Output
  Output --> Runtime[Stock LÖVE or LuaJIT]
```

!!! tip "Fastest way to try Tua"
    Install the [Tua VS Code extension](installation.md), open a folder, and
    run **Tua: Initialize Tua Project**. Published extension packages include
    the matching language server, so this workflow does not require Rust,
    Cargo, or a separate Tua installation. Continue with the
    [Quickstart](quickstart.md) to build and run the project.

## Start Here

| Your goal | Read this |
| --- | --- |
| Install Tua and choose an editor or CLI setup | [Installation](installation.md) |
| Create and run a first project in VS Code | [Quickstart](quickstart.md) |
| Debug a LÖVE game from the authored Luau source | [Debugging](debugging.md) |
| Find game logs and jump from errors to source | [Game logs and runtime errors](debugging.md#find-game-logs-and-runtime-errors) |
| Learn Lua values, tables, loops, and method calls | [Lua Basics](lua-basics.md) |
| Learn Luau by building a small LÖVE project | [Learn Luau with Tua](learn.md) |
| Use Luau alongside an existing Lua codebase | [Lua Interop](lua-interop.md) |
| Model data and share type-safe module APIs | [Typing](typing.md) and [Modules And Imports](modules.md) |
| Use prototypes, composition, and structural method contracts | [Objects and prototypes](classes.md) |
| Write API comments and understand annotations | [Comments And Documentation](comments.md) |
| Fix missing suggestions, formatting, imports, or run failures | [Troubleshooting](troubleshooting.md) |
| Run typed unit tests | [Testing Tua](testing.md) |
| Ship a game to players | [Packaging Games](packaging.md) |
| Paint scenery, sample terrain heights or import an LDtk route | [Level authoring](level-authoring.md) |
| Generate typed modules from source assets | [Asset Pipelines](asset-pipelines.md) |
| Look up Luau syntax and runtime support | [Luau in Tua](language.md) |
| Animate sprites from a sprite sheet | [Sprites And Animation](sprites.md) |
| Move things with vectors, interpolation, and colors | [Vectors And Game Math](vectors.md) |
| Decouple game systems with typed events | [Signals](signals.md) |
| Define typed keyboard, mouse, or gamepad controls | [Input](input.md) |
| Build a managed LÖVE audio graph | [Audio Systems](audio.md) |
| Translate game text with checked keys | [Localization](localization.md) |
| Write and style branching conversations | [Dialogue](dialogue/index.md) and [Dialect and Semantics](dialogue/dialect.md) |
| Look up commands, build output, and diagnostics | [CLI](cli.md) and [Diagnostic Codes](luahelper-code-matrix.md) |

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

## Tooling References

Use [Configuration](configuration.md) for `tua.toml`, [CLI](cli.md) for commands,
and [Language Server](lsp.md) for editor features and settings. Formatting and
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
