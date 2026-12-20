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

## Log messages in game code

Tua provides an optional `Log` global for messages with severity and scope.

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

### Control log levels by scope

By default all scopes inherit `info`. Change the default with
`Log.setLevel`, or override a specific subsystem without increasing output
from the rest of your game.

```lua
local combat = Log.scope("combat")
Log.setLevel("info")
Log.setScopeLevel("combat", "debug")

combat.debug("attack resolved")
Log.debug("this game-wide message is filtered")

-- Check before constructing an expensive debug message.
if combat.isEnabled("debug") then
  combat.debug("path", buildDebugPath(enemy))
end

-- Restore the inherited level.
Log.setScopeLevel("combat")
```

| Function | Behavior |
| --- | --- |
| `Log.setLevel(level)` | Change the default minimum for all scopes that inherit it |
| `Log.setScopeLevel(name, level)` | Set a minimum for a named scope, including existing logger instances |
| `Log.setScopeLevel(name)` | Restore the current default for that scope |
| `Log.isEnabled(level)` | Check whether the default `game` scope accepts a level and has an active output destination |
| `combat.isEnabled(level)` | Check the same conditions for the named scope |

Filtered calls return before formatting messages or inspecting fields.
Use `isEnabled` before computing values because Lua evaluates function
arguments before invoking the logger.

### Record structured events

When a message describes a gameplay event with several values, give it a name
and pass a table of fields. The Game Console shows the event name in the stream
and the captured field names, types and values in the selected entry's details.

```lua
local combat = Log.scope("combat")
combat.event("info", "enemy.spawned", {
  enemyId = enemy.id,
  health = enemy.health,
  alive = true,
  position = { x = enemy.x, y = enemy.y },
})
```

Search for the event name, a field value, or a nested field path such as
`position.x`. Click the source link to reach the event call. **Copy fields**
copies the captured field table as JSON, and **Raw output** contains the full
versioned record. Same-payload consecutive events collapse into one row while
each retained occurrence has its own sequence number. An `error`-level event
is a logged event and does not interrupt the game.

`Log.event(level, name, fields?)` uses the default `game` scope. The scoped
logger has the same method. Names are single-line strings of 1–128 bytes.
Field tables use string keys, with nested string-keyed tables and dense arrays
supported. Array indices in the console start at one.

| Capture limit | Behavior |
| --- | --- |
| 64 field entries across the record | Additional entries are omitted |
| Four nested table levels beyond the root | Deeper tables become `null` |
| 128-byte field keys, 256-byte field strings | Oversized keys are omitted; long values are shortened |
| 8 KiB encoded field-content budget | Additional content is omitted or represented as `null` |
| Cycles, functions, userdata, non-finite numbers | Represented as `null`; invalid keys are omitted |
| Invalid UTF-8 | Replaced in values; invalid keys are omitted |

The details panel reports record limits and unsupported values when they
occur. Fields are captured from raw table entries without calling
`__tostring`, `__pairs` or other application metamethods. Ordinary log calls
retain their positional argument formatting. Structured events use a
`[tua-log:v1]` JSON record in raw stdout, carrying the level, scope, event,
sequence, fields and available caller information. Each runtime has its own
sequence.

The feature project includes a runnable logging module in
`examples/features/src/logging.tua`.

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

For machine-readable files, choose JSON Lines, with one versioned record for
each `Log` call. The default file format is text.

```lua
Log.configure({
  file = { path = "logs/game.jsonl", format = "jsonl" },
})
```

JSON Lines records include ordinary logger messages as well as structured
events. Legacy messages are represented by the `message` field, with a
1,024-byte message capture limit; event records use `event` and `fields`.
Choose a separate file for each format to keep appended records consistent.
Game Console output and file output use the same encoded event occurrence
when both destinations are enabled.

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
In overlay-only mode, structured events display their name without walking
the field table. With console or file output enabled, the overlay includes
a shortened field summary.

`Log.configure` replaces the destination configuration. Put it in `love.load`
after choosing the game's save identity. If both file and screen output are
disabled and `console = false`, calls return before formatting their arguments
or collecting a source location. A configured destination still has
the cost of formatting, buffering, or drawing the messages you request.
