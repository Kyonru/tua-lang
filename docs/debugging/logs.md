---
icon: lucide/terminal
---

# Game logs and runtime errors

Follow runtime messages back to your authored code and collect logs in a file or on screen.

[← Debugging overview](../debugging.md)

## Find game logs and runtime errors {#find-game-logs-and-runtime-errors}

Managed Run, Dev and Debug sessions send their game output to **Tua Console**
in VS Code's bottom panel. Click **Game Logs** in the status bar or run
**Tua: Open Game Console** to return to it. By default the panel opens when a
session starts and when its first confirmed failure is reported.

| View | What you use it for |
| --- | --- |
| Tua Console | Game prints, warnings, errors, tracebacks and session controls |
| Terminal | Raw task output, shell commands and independent CLI runs |
| Debug Console | Debugger output and expression evaluation |
| Run and Debug | Breakpoints, paused variables, watches and live call stacks |
| Problems | Compiler and editor diagnostics |

### Find a message

1. Choose a session, including an individual multiplayer instance, or **All sessions**.
2. Filter by severity or scope, and enter text in **Search output**.
3. Select a row to inspect its full message. Click its source link to open the
   authored code when a location is available.

The console retains recent raw records within per-session and global limits
(up to 1,000 and 2,000 records respectively, with byte limits). **Collapse**
groups consecutive duplicates, and **Follow** scrolls to new messages. Scroll
back or select a message to pause following. Use the overflow menu to copy or
export filtered output. **Clear** removes the selected session's retained
output. **Stop** targets the selected running session. Restart is available
for managed Run and Dev configurations.

### Investigate a runtime failure

A recognized runtime failure opens its details, including the original error,
available stack frames, source excerpt and an explanation of common failure
messages. Open the source or a mapped caller, inspect relevant diagnostics and
available code actions, or open Run and Debug during a debug session. Use
**Copy error context** to collect the failure and recent output for sharing.
The editor agent can also request the selected failure through its existing
consent-gated debug-context tool.

Keep `emit_maps = true` to map generated Lua traceback locations back to
`.tua` or `.luau`. If source changed after the captured run, the source details
warn you and offer to open the current file. Ordinary `print` messages have
no automatic call-site metadata. Tagged `Log` entries, mapped traceback
frames and debugger metadata can provide a location.

The managed development launcher enables line-buffered stdout so prints
become visible while a game is running. It uses a temporary copy of the build's
root files with the same directory name and mirrors rebuilds; the original
configuration still runs. Set `tua.console.liveOutput` to `false` to launch
ordinary Run and Dev games directly from the build when a project needs that
path. Set `tua.console.reveal` to `error` for failure-only reveal or `manual`
to open the panel yourself. Independent commands in a shell retain their own
output. Custom game error handlers must emit a failure or allow the debugger
to report an exception for the console to capture it.

For structured game messages, Tua provides an optional `Log` global:

```lua
local combat = Log.scope("combat")
combat.info("enemy spawned", enemyId)
combat.warn("low health", health)
Log.error("asset failed", assetPath) -- logs; does not throw
```

Levels are `trace`, `debug`, `info`, `warn`, and `error`. The default minimum is
`info`; call `Log.setLevel("debug")` during development to see debug messages.
Arguments are converted to text and separated by tabs. Newlines are escaped
so each call stays one console entry. When Lua's debug library is available,
each message includes its generated Lua call site; the Game Console maps that
location to Tua when source maps exist.

The logger runs only when called, and its runtime is copied into a build only
when Tua source uses `Log`. In a plain `.lua` file, write
`local Log = require("tualog")` explicitly. For a real exception and traceback,
use Lua's `error(...)` instead of `Log.error(...)`.

### Write logs to a file {#write-logs-to-a-file}

Call `Log.configure` after LÖVE starts to append to a file in the game's
[save directory](https://www.love2d.org/wiki/love.filesystem):

```lua
function love.load()
  Log.configure({ file = { path = "logs/game.log", bufferBytes = 8192 } })
end

function love.quit()
  Log.close()
end
```

The console stays enabled unless `console = false`. The file uses LÖVE's
[full buffering](https://www.love2d.org/wiki/%28File%29%3AsetBuffer), so a
message does not force a disk write on every call. `Log.error(...)` flushes
immediately. Call `Log.flush()` at checkpoints if you need recent info or warn
messages on disk before the buffer fills; `Log.close()` flushes and closes the
file. File output is disabled until configured and does no work in the game
loop on its own. Tua does not rotate log files; choose a path and retention
policy appropriate for your game.

### Show recent logs on screen {#show-recent-logs-on-screen}

Enable a bounded overlay when the player or a tester needs to see recent game
messages without opening the editor:

```lua
function love.load()
  Log.configure({ console = false, screen = { lines = 8, maxBytes = 512 } })
end

function love.draw()
  -- Draw your game first; this overlay uses screen coordinates.
  Log.draw(8, 8)
end
```

`lines` is limited to 1–50 and `maxBytes` to 64–2048 per message. The default
is eight lines of up to 512 bytes each. `Log.clearScreen()` clears retained
messages. The overlay creates one LÖVE Text object on its first draw and
updates that object only after messages change. It draws only where you call
`Log.draw`; Tua adds no frame callback. Screen output can be combined with
console and file output in one `Log.configure` call. For example, omit
`console = false` to keep the VS Code Game Console populated, or set it to
`false` for an overlay-only session. Overlay-only logging truncates long
messages before escaping or formatting arguments beyond the visible limit.

`Log.configure` replaces the destination configuration. Put it in `love.load`
after choosing the game's save identity. If both file and screen output are
disabled and `console = false`, calls return before formatting their arguments
or collecting a source location. A configured destination still has
the cost of formatting, buffering, or drawing the messages you request.
