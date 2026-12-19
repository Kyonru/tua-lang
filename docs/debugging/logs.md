---
icon: lucide/terminal
---

# Game logs and runtime errors

Follow runtime messages back to your authored code and collect logs in a file or on screen.

[← Debugging overview](../debugging.md)

## Find game logs and runtime errors {#find-game-logs-and-runtime-errors}

Run output appears in the bottom-panel **Tua Console → Game Console**. After a
run starts, the status bar also shows **Game Logs**; click it to reopen the
console. The Run configuration opens it automatically. A failed normal run
opens it as the game exits. Debug sessions also write to VS Code's **Debug
Console**.
When a game is running, the console header also has **Stop Session**.

The Game Console keeps the latest 2,000 messages, collapses consecutive
duplicates, and can filter by level, scope, or run session. A mapped message
shows `file.tua:line` beside it. Click the row to open that line. For generated
Lua traceback lines, keep `emit_maps = true` so Tua can map them to `.tua`.
When a generated line has no exact map, Tua leaves it unlinked rather than
guessing a source line; inspect the full traceback in the run terminal or
Debug Console.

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
