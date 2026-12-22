# Tua

Luau tooling for stock LÖVE and LuaJIT.

[Documentation](https://kyonru.github.io/tua-lang/) ·
[GitHub Releases](https://github.com/Kyonru/tua-lang/releases) ·
[VS Code Extension](editors/vscode/README.md)

Write standard Luau in `.tua` or `.luau` files. Tua uses the upstream Luau
parser and type checker, then compiles your source to readable Lua
5.1-compatible code for stock LÖVE and LuaJIT. Keep existing `.lua` modules
alongside your Luau code and use the same runtime and libraries.

```luau
type Player = { x: number, speed: number }
local player: Player = { x = 80, speed = 120 }

function love.update(dt: number)
  player.x += player.speed * dt
end

function love.draw()
  love.graphics.circle("fill", player.x, 120, 16)
end
```

The game runs the generated Lua, and type annotations are erased at build time.
Luau is the default for both suffixes, including standalone files.

Start with [Installation](docs/installation.md) and [Quickstart](docs/quickstart.md).
If you're new to Lua, start with [Lua Basics](docs/lua-basics.md) and then
[Learn Luau with Tua](docs/learn.md).

## What Tua Provides

- Check, format, lint, build, watch, test, and package a project from the
  [CLI](docs/cli.md). Builds emit Lua from Luau files and copy ordinary Lua
  modules and assets into the output. [`tua test`](docs/testing.md) runs
  Busted specs.
- Edit Luau with completion, diagnostics, navigation, rename, and inlay hints
  from the [language server](docs/lsp.md). Tua supplies LÖVE API types and
  checks asset paths and callback signatures.
- Launch, hot reload, profile, and [debug LÖVE games](docs/debugging.md) with
  source maps back to the authored code.
- Use stock LÖVE APIs or add optional game helpers. Tua can infer components,
  events, callback parameters, save shapes, and other types from the APIs
  and configuration you use. Start with the
  [feature guides](docs/language.md#feature-guides).

## VS Code Extension

The extension lives in `editors/vscode` and is distributed through GitHub
release VSIXs plus registry publishing for Visual Studio Marketplace and Open
VSX. Published VSIX packages bundle the matching `tua` server binary for each
platform, so extension installs do not download a server at activation time.

It provides compiler-backed Luau editing, LÖVE-aware completion and diagnostics,
generated Lua inspection, project commands for running or debugging LÖVE, and
source-linked explorers for assets, audio, modules, signals, state machines,
ECS, and object pools. Experimental deterministic ghost text can be enabled for
source-only statement snippets and conservative current-file recall; it stays
local, reads no pattern database, and is off by default.

The opt-in [live Runtime Inspector](docs/debugging/inspector.md#live-runtime-inspector)
shows per-player ECS components, active states, signal activity, pool counts,
and store state with update and subscription counts.
Its editor-owned development shim leaves build and release output untouched.
Short [LÖVE performance captures](docs/debugging.md) show sampled CPU stacks,
slow frames, and selected game-system timings with links back to Tua source.

When deterministic ghost text is enabled, the extension tries it before
experimental local Ollama completion. Ollama remains a separate opt-in and is
compiler validated before display. Trusted local tools can also explicitly
start the read-only `tua api --stdio` JSON-RPC session or `tua mcp --stdio`; neither
service opens a network socket or starts automatically.

## Learn More

- [Documentation site](https://kyonru.github.io/tua-lang/)
- [Installation](https://kyonru.github.io/tua-lang/installation/)
- [Quickstart](https://kyonru.github.io/tua-lang/quickstart/)
- [Luau in Tua](https://kyonru.github.io/tua-lang/language/)
- [Typed state machines](https://kyonru.github.io/tua-lang/state-machines/)
- [Typed state stores](https://kyonru.github.io/tua-lang/stores/)
- [Typed input](https://kyonru.github.io/tua-lang/input/)
- [Audio systems](https://kyonru.github.io/tua-lang/audio/)
- [Localization](https://kyonru.github.io/tua-lang/localization/)
- [Typed save contracts](https://kyonru.github.io/tua-lang/save-contracts/)
- [CLI reference](https://kyonru.github.io/tua-lang/cli/)
- [Language server](https://kyonru.github.io/tua-lang/lsp/)
- [External API and MCP](https://kyonru.github.io/tua-lang/external-api-bridge/)
- [Debugging](https://kyonru.github.io/tua-lang/debugging/)
- [Examples](https://kyonru.github.io/tua-lang/examples/)
- [Releases and compatibility](https://kyonru.github.io/tua-lang/releases/)
- [Contributing](CONTRIBUTING.md)
- [Security policy](SECURITY.md)
- [Support](SUPPORT.md)
- [CHANGELOG.md](CHANGELOG.md)

## Development

See [CONTRIBUTING.md](CONTRIBUTING.md) for setup and verification, the
Makefile for specialized test and benchmark workflows, and
[ROADMAP.md](ROADMAP.md) for current priorities.

## Examples

- `examples/features` is a buildable tour of Luau, game helpers, and editor features.
- `examples/starter` starts with ordinary LÖVE callbacks and one optional fixed-step helper.
- `examples/beacon-run` is a complete two-station game with scenes, scoped loading, dialogue, audio, saves and packaging.
- `examples/framework-lua` demonstrates the framework helpers through explicit imports from plain Lua.
- `examples/linter` shows common lint diagnostics and is expected to fail
  `tua lint` because one example imports a missing module.
- `examples/logging` demonstrates game output, failure navigation, rotating JSON Lines logs, and the screen overlay.
- `examples/screens` demonstrates one file per screen, typed scene transitions, pause overlays and visit cleanup.
- `examples/resources` demonstrates typed assets, shared ownership and incremental loading.
- `examples/fixed-step` demonstrates fixed-rate simulation, buffered input, interpolation and slow motion.
- `examples/timers` demonstrates timed waves, cooldowns, independent pause animation and scene-owned timers.
- `examples/love-minimal` is a small LÖVE smoke-test project.
- `examples/love-full` is a larger LÖVE conversion example with Lua interop.
- `examples/love-tua` blends Luau and plain Lua in a bullet-hell showcase combining ECS,
  object pools, stores, state machines, typed input, and vendored Feel feedback.
- [Your first dialogue](docs/tutorials/first-dialogue.md) starts with the two-source-file
  `examples/dialogue/first-conversation` LÖVE example and introduces optional features gradually.
- `examples/dialogue/showcase` demonstrates conversation panels, NPC bubbles and radio
  with custom rendering, localized rich text, voice, queues and checkpoint restore.
- `examples/audio-system` demonstrates typed audio buses, cues, music scenes,
  cached waveform and tempo analysis, and the VS Code Audio Workbench data.
- `examples/project-model` demonstrates config-aware source/output roots,
  module resolution, and mixed `.tua`/`.lua` builds.
