---
icon: lucide/settings
---

# Commands and settings

Look up VS Code commands and editor settings, including run tasks and per-editor overrides.

[← Language Server overview](../lsp.md)

## VS Code Commands {#vs-code-commands}

**Tua: Run Unit Tests** runs the native Busted-backed test command in a task
terminal. Save source first; see [Testing Tua](../testing.md) for backend setup.
Right-click inside a saved Tua function and choose **Tua: Create Unit Test for
Function** to create or open its pending spec under the configured test source
directory.

The type explanation reports the selected expression and its checked type from
the current upstream snapshot. It includes the expected type, resolved binding,
and authored navigation targets when Luau supplies those facts.

The module graph distinguishes value and type exports, external host/runtime
modules, missing and ambiguous dependencies, cycles, and partial/dynamic
export coverage. Export links point to the actual authored declaration
(including a provider behind a re-export). An export without a proven source
location remains visible but has no fabricated navigation target.

Open the command palette and type **Tua**. The most useful commands are:

| Command | Purpose |
| --- | --- |
| **Tua: Initialize Tua Project** | Create the minimum `tua.toml` and source layout without overwriting existing files |
| **Tua: Explain Type / Why Is This Any?** | Inspect the checked expression type, contextual expected type and resolved declaration, then review available quick fixes |
| **Tua: Select Inlay Hint Mode** | Choose full, compact, filtered, or disabled hints |
| **Tua: Open Generated Lua Beside Tua** | Rebuild and inspect emitted Lua for the active source |
| **Tua: Jump Between Tua and Generated Lua** | Navigate through the generated source map |
| **Tua: Run LOVE Project** / **Stop LOVE Project** / **Restart LOVE Project** | Build, stop, or restart LOVE in a focused VS Code task terminal |
| **Tua: Run LOVE Project With Hot Reload** | Run the game and reload code changes while it plays |
| **Tua: Package Game...** | Choose the project and target platform, build a `.love` or fused Windows/macOS package, then reveal its output |
| **Tua: Debug LOVE Project** | Build and debug generated Lua with breakpoints mapped to Tua |
| **Tua: Workspace Symbols by Module** | Browse compiler symbols grouped by module |
| **Tua: Why Is This Module Included?** | Show the active module's shortest root-to-module path |
| **Tua: Organize Imports** / **Sort Imports** / **Remove Unused Imports** | Apply compiler-backed source actions |
| **Tua: Fix All Safe Diagnostics** | Apply safe fixes in the active file |
| **Tua: Toggle Experimental Completions** | Toggle the two top-level experimental completion lanes |
| **Tua: Focus Output** | Open server, build, and runtime logs |
| **Tua: Show Language Server Health** | Inspect revisions, queues, cache rates, warming, stale results, and request latency |
| **Tua: Restart Language Server** | Restart the current bundled or selected server |
| **Tua: Select Server** | Choose the bundled server, a local executable, or a configured path |
| **Tua: Copy Debug Info** / **Report Issue** | Collect version and workspace context for a bug report |

Context menus and explorer views add symbol, hover, asset, and graph-specific
actions when applicable.

## Settings {#settings}

Project behavior belongs in `tua.toml`; editor-specific behavior belongs in VS
Code settings. Nullable language settings override the project only when they
contain a value.

| Setting | Purpose |
| --- | --- |
| `tua.server.path` | Select the `tua` executable used by the extension |
| `tua.love.command` | Select the LOVE executable used by run tasks |
| `tua.love.windowsRuntime` | Extracted LOVE for Windows folder used for fused Windows packages |
| `tua.love.macosApp` | `love.app` used for fused macOS packages |
| `tua.love.webPlayer` | LÖVE 11.5 standalone player folder used for web packages |
| `tua.trace.server` | Show `off`, `messages`, or `verbose` protocol traces |
| `tua.console.runtimeLevel` | Initial `Log` minimum for new managed games; `project` preserves the project default |
| `tua.console.reveal` | Reveal the Game Console on `launch` (default), `error`, or `manual` opening |
| `tua.console.liveOutput` | Use a temporary line-buffered Run/Dev launcher; enabled by default |
| `tua.console.printSource` | Capture source links for ordinary print calls in temporary Run/Dev launches, off by default. See [logging settings](../debugging/logging/reference.md#editor-settings). |
| `tua.log.verbosity` | Show `off`, `error`, `info`, `debug`, or `trace` server logs |
| `tua.format.*` | Override formatter settings from `tua.toml` |
| `tua.diagnostics.*` | Override individual diagnostic, inline-ignore, and accepted-global settings |
| `tua.jit.enabled` | Enable conservative LuaJIT shape guidance; disabled by default |
| `tua.ecs.enabled` | Enable or disable built-in ECS analysis; enabled by default |
| `tua.completion.sequenceRanking.*` | Configure experimental contextual completion ranking |
| `tua.completion.multiToken.*` | Configure experimental validated multi-token suggestions |
| `tua.completion.inline.*` | Configure experimental deterministic inline completion and its local sources |
| `tua.fileAssociations` | Index additional glob patterns as stock Lua or typed Luau source |
| `tua.ignoredPaths` | Exclude matching paths from indexing and diagnostics |
| `tua.requirePathSeparator` | Suggest module paths with `.` or `/` separators |
| `tua.preview.enabled` | Enable experimental visual previews; disabled by default |

Trace and log settings update without a restart when supported. Changing the
server path restarts the client with the selected executable.
