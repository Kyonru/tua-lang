---
icon: lucide/bug
---

# Debugging

Tua debugging is Lua debugging with source maps. LOVE executes the generated
`.lua` files, while VS Code maps breakpoints and stopped stack frames back to
the original `.tua` or `.luau` source.

## Choose a guide

| Task | Read next |
| --- | --- |
| Pause at an authored breakpoint | [Quick setup](#quick-setup) |
| Follow a runtime error to Luau | [Game Console](debugging/logging/console.md) |
| Write game logs | [Game logging](debugging/logs.md) |
| Practice investigating a failure | [Logging playground](debugging/logs.md#try-a-runtime-failure) |
| Inspect active game state | [Live Runtime Inspector](debugging/inspector.md) |
| Find slow frames and reproduce inputs | [Performance and input replay](debugging/profiling.md) |
| Read how emitted Lua maps to source | [Source-map files](#source-map-files) |

## Quick Setup

1. Install the [Tua VS Code extension](installation.md).
2. Install
   [Second Local Lua Debugger](https://marketplace.visualstudio.com/items?itemName=ismoh-games.second-local-lua-debugger-vscode).
   You can do this from **Tua: Set Up Tua → Add game-development tools**.
3. Open the folder containing `tua.toml` and place a breakpoint in a `.tua`
   or `.luau` file.
4. Open **Run and Debug → Select and Start Debugging**, then choose **Debug Tua
   LOVE Game**. You can also run **Tua: Debug LOVE Project** from the Command
   Palette.

Both workflows build the project before launching LOVE. If LOVE is not on
`PATH`, set `tua.love.command` to the executable path in VS Code settings.

Keep source-map emission enabled in `tua.toml`:

```toml
emit_maps = true
```

This is the default for new projects.

!!! important "Opt the launch configuration into Tua"
    A normal `lua-local` configuration bypasses Tua's build and source-map
    preparation. The suggested **Debug Tua LOVE Game** configuration includes
    `tuaProject: true`. Add it to any custom configuration as shown below so
    Tua can prepare an isolated debug copy on every launch and restart.

## Run From The VS Code UI

The **Select and Start Debugging** picker offers **Debug Tua LOVE Game** when
the workspace folder contains `tua.toml`. Tua builds the project and launches
LOVE through Second Local Lua Debugger. No `launch.json` is needed for this
default configuration.

To customize debugger options or keep a named configuration in the Run and
Debug dropdown, create or update `.vscode/launch.json`:

```json
{
  "version": "0.2.0",
  "configurations": [
    {
      "name": "Debug Tua LOVE Game",
      "type": "lua-local",
      "request": "launch",
      "tuaProject": true,
      "program": {
        "command": "${config:tua.love.command}",
        "communication": "pipe"
      }
    }
  ]
}
```

Select **Debug Tua LOVE Game** in the Run and Debug view and press ++f5++. Tua
uses the workspace folder containing this launch configuration to find
`tua.toml`; no output paths need to be duplicated in `launch.json`.

Optional values supported by Second Local Lua Debugger, such as `stopOnEntry`,
`breakInCoroutines`, or extra `args`, can be added to the same configuration.
Tua prepends the generated game directory to `args` before LOVE starts.

## What Runs

The debug target is a temporary copy of the configured output directory,
normally `build/`. Tua
uses Second Local Lua Debugger's `lua-local` adapter for execution, stepping,
variables, watches, conditional breakpoints, and debug-console evaluation.

Tua owns the integration around that adapter:

1. Run `tua build` for the active project.
2. Copy the generated output and add a debugger bootstrap to the copy's `conf.lua`.
3. Launch LOVE against the temporary copy.
4. Map authored `.tua` or `.luau` breakpoints to generated Lua and map stopped
   frames back to the original source.
5. Remove the temporary copy when the session ends or fails to start. The
   original build remains available for normal runs.

When you start a managed game, **Tua Console** opens in the bottom panel by
default. It captures normal game output and debugger output events. Open
**Run and Debug** for paused variables, breakpoints and stack frames, or use
**Debug Console** to evaluate expressions in the debugger. The **Development**
run configuration uses a normal task, with output in the terminal and Tua
Console. See [Game Console](debugging/logging/console.md) for session
filters, failure details, source navigation and reveal settings.

The debugger bootstrap and development console launcher operate in temporary
launch directories.

## Source-Map Files

With `emit_maps = true`, each generated Lua file can have two adjacent maps:

| File             | Used for                                                    |
| ---------------- | ----------------------------------------------------------- |
| `*.lua.map`      | Standard source map v3 consumed by compatible Lua debuggers |
| `*.lua.map.json` | Tua traceback remapping and source/generated navigation     |

Unmapped generated helper lines are skipped while stepping by default. Source
maps currently provide line provenance, so mapped target columns begin at
column zero.

!!! note "Restart after source changes"
    VS Code's debugger **Restart** button rebuilds the Tua project and starts
    a fresh debug copy. An older session can finish shutting down without
    changing the restarted game's files.

## Inspect Generated Lua

Use **Tua: Open Generated Lua Beside Tua** to save and rebuild the active
source, then inspect its freshly emitted file. Use
**Tua: Jump Between Tua and Generated Lua** to move between mapped lines in either direction.

This is useful when a stop lands near lowered class, helper, or compound
assignment code and you need to see the exact Lua executed by LOVE.

## Troubleshooting

| Problem                                                                 | Check                                                                                          |
| ----------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------- |
| Second Local Lua Debugger is unavailable or disabled by the environment | Install and enable it in the same VS Code build and profile as Tua.                            |
| LOVE cannot be launched                                                 | Set `tua.love.command` to the LOVE executable and trust the workspace.                         |
| A `.tua` or `.luau` breakpoint remains unbound                          | Confirm `emit_maps = true`, then stop and start the Tua launch configuration or command again. |
| The session runs stale generated code                                   | Use the debugger Restart button or start the Tua launch configuration again to rebuild.       |
| The debug build fails                                                   | Run **Tua: Focus Output** and fix the reported build diagnostics before relaunching.           |

## Section links

Find a specific section or follow an older bookmark.

??? info "Game logs and runtime errors"

    - <span id="find-game-logs-and-runtime-errors"></span>[Find game logs and runtime errors](debugging/logs.md#find-game-logs-and-runtime-errors)
    - <span id="write-logs-to-a-file"></span>[Write logs to a file](debugging/logging/destinations.md#write-logs-to-a-file)
    - <span id="show-recent-logs-on-screen"></span>[Show recent logs on screen](debugging/logging/destinations.md#show-recent-logs-on-screen)

??? info "Live Runtime Inspector"

    - <span id="live-runtime-inspector"></span>[Live Runtime Inspector](debugging/inspector.md#live-runtime-inspector)
    - <span id="enable-and-connect"></span>[Enable and connect](debugging/inspector.md#enable-and-connect)
    - <span id="read-an-object"></span>[Read an object](debugging/inspector.md#read-an-object)
    - <span id="control-updates"></span>[Control updates](debugging/inspector.md#control-updates)
    - <span id="causal-traces-in-the-runtime-inspector"></span>[Causal traces in the Runtime Inspector](debugging/inspector.md#causal-traces-in-the-runtime-inspector)

??? info "Performance and input replay"

    - <span id="capture-love-performance"></span>[Capture LÖVE Performance](debugging/profiling.md#capture-love-performance)
    - <span id="record-and-replay-input"></span>[Record and replay input](debugging/profiling.md#record-and-replay-input)
    - <span id="navigate-between-source-and-runtime"></span>[Navigate between source and runtime](debugging/profiling.md#navigate-between-source-and-runtime)
    - <span id="troubleshoot"></span>[Troubleshoot](debugging/profiling.md#troubleshoot)
    - <span id="limits-and-development-only-behavior"></span>[Limits and development-only behavior](debugging/profiling.md#limits-and-development-only-behavior)
