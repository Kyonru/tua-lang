---
icon: lucide/code-2
---

# Log from game code

Use the optional `Log` helper to give important messages severity, a named
scope and structured fields that can be searched in Game Console.

[← Game logging overview](../logs.md)

## Write your first messages

Use this as `src/main.tua` in a small LÖVE project, or add the body to
your existing `love.load` callback.

```lua
function love.load()
  local health = 20
  print("Game started")
  Log.info("Player ready", health)
  Log.warn("Low health", health)
  Log.error("Asset retry scheduled")
end
```

Run the game. The console shows the ordinary print and three severity-tagged
messages. `Log.error` records an error that the game can handle. Use Lua's
`error("message")` when you need to raise an exception.

In `.tua` and `.luau`, `Log` is built in and Tua copies its small
Lua-compatible runtime into the build when referenced. Plain Lua modules
that use the bundled runtime import it explicitly with
`local Log = require("tualog")`.

## Choose a severity

| Method | Use it for |
| --- | --- |
| `Log.trace(...)` | Very frequent, detailed diagnostic steps |
| `Log.debug(...)` | Development information such as decisions and calculated values |
| `Log.info(...)` | Gameplay milestones and ordinary status |
| `Log.warn(...)` | Recoverable unexpected conditions |
| `Log.error(...)` | Errors that need attention, including handled failures |

The default minimum is **info**, so trace and debug messages are filtered
until enabled. Arguments are converted to text, separated by tabs and have
newlines escaped to keep each call on one line.

## Control log levels by scope {#control-log-levels-by-scope}

Give subsystems their own scope so you can investigate one feature without
increasing noise from the rest of the game.

```lua
local combat = Log.scope("combat")
local inventory = Log.scope("inventory")

Log.setLevel("info")
Log.setScopeLevel("combat", "debug")

combat.debug("Attack resolved") -- visible
inventory.debug("Slot refreshed") -- filtered
inventory.info("Item added", "Potion")

-- Restore the inherited minimum when finished debugging.
Log.setScopeLevel("combat")
```

The minimum is shared by every logger instance with the same scope name.
The unscoped `Log` methods use the `game` scope.

```text
Log call
├─ Filtered or no destination → Return
└─ Enabled → Format or encode
             ├─ Console (when enabled)
             ├─ File (optional)
             └─ Overlay (optional)
```

The game-wide minimum starts at `info` or the valid
`TUA_LOG_LEVEL` environment value. **Tua › Console: Runtime Level**
sets that initial environment for new managed Run, Dev and Debug launches.
Calls to `Log.setLevel` override the initial default, and a scope override
takes precedence over the game-wide minimum.

## Record structured events {#record-structured-events}

For an event with several values, give it a stable name and pass a table of
fields. These fields remain searchable and type-aware in Game Console.

```lua
local combat = Log.scope("combat")

combat.event("info", "enemy.spawned", {
  enemyId = 42,
  health = 85,
  alive = true,
  position = { x = 12.5, y = 24 },
})
```

![Structured enemy.spawned event selected in Game Console with searchable typed fields](../../assets/editor/game-console-event.png)

Search for `enemy.spawned`, `42` or `position.x`. Select the event to
inspect its fields, use **Copy fields** to copy JSON, or open its source location.

Consecutive events with the same payload and source can collapse into one
row. Each retained occurrence still has its own sequence number in raw
output and exported records.

Names must be single-line strings of 1–128 bytes. Fields support strings,
numbers, booleans, nested string-keyed tables and dense arrays. Capture is
bounded to protect game performance. See [structured record limits](reference.md#structured-record-limits)
for exact behavior.

## Keep logging inexpensive

Make a level check before constructing an expensive payload. Lua evaluates
function arguments even when the logger subsequently filters a call.

```lua
local combat = Log.scope("combat")

if combat.isEnabled("debug") then
  combat.debug("Path", buildDebugPath(enemy))
end
```

Here `buildDebugPath` and `enemy` are values from your game. Turning off
debug output skips that calculation. Accepted messages still have the cost
of formatting, encoding and writing their enabled destinations. Log at
meaningful gameplay boundaries instead of emitting a message on every frame.

The runnable feature module `examples/features/src/logging.tua` demonstrates
scope toggling, file configuration and drawing recent logs. The
[logging playground](../logs.md#try-a-runtime-failure) combines these
workflows in a complete game.

ShaderScan also accepts a scoped logger, such as
`ShaderScan.new(Log.scope("shaders"))`. See [shader hot reload](../../shaders.md#split-shader-source-across-files).

[Save logs and draw an overlay →](destinations.md)
