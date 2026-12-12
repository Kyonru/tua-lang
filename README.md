# tua

Typed Lua source-to-source tooling for LuaJIT and LOVE projects.

[Documentation](https://kyonru.github.io/tua-lang/) ·
[GitHub Releases](https://github.com/Kyonru/tua-lang/releases) ·
[VS Code Extension](editors/vscode/README.md)

Tua uses standard Luau syntax and upstream type analysis in adopted projects,
then emits readable Lua 5.1-compatible source. Both `.tua` and `.luau`
work with ordinary Lua, LuaJIT and stock LÖVE. Game-domain inference and
asset/editor tooling remain Tua-owned; no Luau VM or Roblox is required.
The migration branch retains the legacy path until its replacement passes
the [qualification gates](docs/plans/luau-migration-status.md).

```lua
type Player = { x: number, speed: number }
local player: Player = { x = 80, speed = 120 }

function love.update(dt: number)
  player.x += player.speed * dt
end

function love.draw()
  love.graphics.circle("fill", player.x, 120, 16)
end
```

Types are checked during development and erased from the Lua output. Use
ordinary Lua modules alongside Tua, then add types where they help.

Start with [Installation](docs/installation.md) and [Quickstart](docs/quickstart.md).
New to Lua? Read [Lua Basics](docs/lua-basics.md). For everyday questions, see
[Modules And Imports](docs/modules.md), [Classes](docs/classes.md),
[Comments And Documentation](docs/comments.md), and [Troubleshooting](docs/troubleshooting.md).

This repository contains the compiler core, CLI, language server, VS Code
extension, documentation site, and bundled example projects.

## What Tua Provides

- Standard erased Luau annotations, generic aliases/functions, structural
  records, arrays, unions and literal types; ordinary Lua factories,
  prototypes and composition.
- Trusted game-domain inference for actual components, events, callbacks,
  schemas and configuration-derived members without annotation boilerplate.
- Readable Lua 5.1-compatible output for LuaJIT and LOVE 11.x.
- A CLI for `init`, `actions init`, `check`, `fmt`, `lint`, `build`, `traceback`, `watch`,
  `dev`, `package`, `test`, and `lsp`.
- A compiler-backed language server and VS Code extension with diagnostics,
  completion, hover, signature help, rename, references, semantic tokens,
  inlay hints, document/workspace symbols, and more.
- LOVE-aware helpers, API catalogs, callback guidance, and asset-path
  validation for both Tua helpers and native LOVE constructors.
- Opt-in built-in helpers such as the `vec2(...)` constructor (`Vec2` type),
  `spriteSheet({...})`, Baton-backed
  typed input, signal buses, state stores, state machines, ECS, and object
  pools, plus `audioSystem({...})` for typed buses, cues, music scenes, and
  cached audio analysis.
- Opt-in catalog-backed localization with translation-key editor assistance,
  and typed save contracts for bounded, recoverable LOVE persistence.
- Mixed-source builds where `.tua` files compile to `.lua`, while plain `.lua`
  files and assets are copied into the build output for runnable LOVE folders.

Use [`tua test`](docs/testing.md) for typed unit tests with Busted.

## What You Can Do With It

- Write typed gameplay code that still ships as ordinary Lua source.
- Keep existing Lua modules and gradually adopt `.tua` where stronger tooling
  helps.
- Build LOVE projects with editor-aware assets, generated-Lua/source-map
  navigation, source-mapped Lua debugging, and project graphs for modules,
  signals, state machines, ECS, and object pools.
- Use one versioned toolchain across the CLI, language server, release VSIXs,
  and documentation.

## VS Code Extension

The extension lives in `editors/vscode` and is distributed through GitHub
release VSIXs plus registry publishing for Visual Studio Marketplace and Open
VSX. Published VSIX packages bundle the matching `tua` server binary for each
platform, so extension installs do not download a server at activation time.

It provides compiler-backed Tua editing, LOVE-aware completion and diagnostics,
generated Lua inspection, project commands for running or debugging LOVE, and
source-linked explorers for assets, audio, modules, signals, state machines,
ECS, and object pools. Experimental deterministic ghost text can be enabled for
source-only statement snippets and conservative current-file recall; it stays
local, reads no pattern database, and is off by default.

The opt-in [live Runtime Inspector](docs/debugging.md#live-runtime-inspector)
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
- [Language overview](https://kyonru.github.io/tua-lang/language/)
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

- `examples/features` is a buildable tour of the v1 language and LSP features.
- `examples/linter` intentionally breaks every currently emitted standard lint
  rule and is expected to fail `tua lint`.
- `examples/love-minimal` is a small LÖVE smoke-test project.
- `examples/love-full` is a larger LÖVE conversion example with Lua interop.
- `examples/love-tua` is a mixed Tua/Lua bullet-hell showcase combining ECS,
  object pools, stores, state machines, typed input, and vendored Feel feedback.
- [Your first dialogue](docs/tutorials/first-dialogue.md) starts with the two-source-file
  `examples/dialogue/first-conversation` LÖVE example and introduces optional features gradually.
- `examples/dialogue/showcase` demonstrates conversation panels, NPC bubbles and radio
  with custom rendering, localized rich text, voice, queues and checkpoint restore.
- `examples/audio-system` demonstrates typed audio buses, cues, music scenes,
  cached waveform and tempo analysis, and the VS Code Audio Workbench data.
- `examples/project-model` demonstrates config-aware source/output roots,
  module resolution, and mixed `.tua`/`.lua` builds.
