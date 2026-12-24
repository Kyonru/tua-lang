---
icon: lucide/file-text
---

# Save logs and draw an overlay

Keep a diagnostic history for long game sessions and builds that other
people play. You can also display recent messages inside a LÖVE window.

[← Game logging overview](index.md)

## Choose where messages go

| Destination | Best for | Default |
| --- | --- | --- |
| Console | Inspecting live prints and logger messages | Enabled |
| File | Collecting logs from players and retaining older messages | Disabled |
| Overlay | Seeing recent messages while playing | Disabled |

Configure destinations after LÖVE starts and after setting your game's save
identity. `Log.configure` replaces the entire destination configuration.
Omitted file and screen options disable those destinations, while the console
stays enabled unless `console = false`.

## Write logs to a file {#write-logs-to-a-file}

This complete LÖVE example configures a text log in the game's save directory.

```lua
function love.load()
  Log.configure({
    file = { path = "logs/game.log", bufferBytes = 8192 },
  })
  Log.info("Game started")
  print(love.filesystem.getSaveDirectory())
end

function love.quit()
  Log.close()
end
```

The path is relative to [LÖVE's save directory](https://www.love2d.org/wiki/love.filesystem),
typically a user-specific directory outside the source tree. The logger
creates missing parent directories. Print `love.filesystem.getSaveDirectory()`
to find the exact location on the current machine.

Logs use full buffering, so a normal message does not force a disk write.
Error-level logger messages flush the file immediately. Use `Log.flush()`
at a checkpoint when you need recent messages written before the buffer
fills. `Log.close()` flushes and closes the file.

### Choose a file format

=== "Readable text"

    ```lua
    Log.configure({
      file = { path = "logs/game.log" },
    })
    ```

    Each text message includes its level, scope and available source location.

=== "JSON Lines"

    ```lua
    Log.configure({
      file = { path = "logs/game.jsonl", format = "jsonl" },
    })
    ```

    Each `Log` occurrence becomes one versioned JSON object, including capture
    time and available source information. Structured events retain their fields.

Use a separate path for each format to keep an appended file consistent.
Plain `print()` is captured in the managed console or terminal. File logging
records calls to `Log`.

## Retain a bounded set of log files {#retain-a-bounded-set-of-log-files}

Add `maxBytes` and `maxFiles` to enable rotation. This configuration keeps
up to three files of at most 1 MiB each for new records.

```lua
Log.configure({
  file = {
    path = "logs/game.jsonl",
    format = "jsonl",
    maxBytes = 1024 * 1024,
    maxFiles = 3,
  },
})
```

With three retained files, successive rotations produce the following history.

| File | Before rotation | After rotation |
| --- | --- | --- |
| `game.jsonl` | Oldest | Removed |
| `game.tua-00000001.jsonl` | Retained | Oldest |
| `game.tua-00000002.jsonl` | Active | Retained |
| `game.tua-00000003.jsonl` | — | Active |

A new segment opens before the next record would exceed the size limit.
On the next launch, logging resumes at the newest retained segment.
Without `maxBytes`, the logger appends to a single file.

Use a distinct log path for each simultaneous multiplayer instance writing
to the same save directory. Each path has its own retention history.

See [file options and rotation behavior](reference.md#file-options) for
the supported ranges and failure handling.

## Inspect saved logs in Game Console {#inspect-saved-logs-in-game-console}

![Saved JSON Lines session in Game Console with a structured record, recovery warning and current-source notice](../../../assets/editor/game-console-saved-log.png)

1. Choose **Open log…** in Tua Console or **Tua: Open Log File**.
2. Select a text or JSON Lines file from the game's save directory.
   Open rotated segments individually.
3. Filter or search the captured messages and select an entry to inspect it.
4. Use **Open original** to open the file in the editor or **⋯** to export
   the filtered records, selected session or selected message.

Each file opens as a separate saved session. Opening it again refreshes its
snapshot. The console reads a bounded recent tail and retains malformed
records as raw warnings, including incomplete final JSON records.

Source links use the open project's current maps. The details pane identifies
revision uncertainty. Unknown timestamps are displayed as a dash.

## Show recent logs on screen {#show-recent-logs-on-screen}

Enable the overlay for testers who need to inspect recent diagnostic messages
while playing.

```lua
function love.load()
  Log.configure({
    screen = {
      lines = 8,
      maxBytes = 512,
      colors = true,
      timestamps = true,
    },
  })
  Log.info("Game started")
end

function love.draw()
  -- Draw the game first.
  Log.draw(8, 8)
end
```

![Real LÖVE logging playground showing timestamped and colored messages](../../../assets/editor/game-log-overlay.png)

`Log.draw(x, y)` uses screen coordinates and restores the surrounding
graphics state. The overlay is drawn only when this function is called,
so place it after game rendering. `Log.clearScreen()` clears retained
messages.

### Combine destinations

For a tester build, keep the console, a rotating JSON Lines file and the
overlay active together.

```lua
Log.configure({
  file = {
    path = "logs/tester.jsonl",
    format = "jsonl",
    maxBytes = 1024 * 1024,
    maxFiles = 3,
  },
  screen = { lines = 8, timestamps = true },
})
```

For an overlay-only session, configure `console = false` and omit the file
option. In that mode, structured events display their name without traversing
the field table. When console or file output is also enabled, the overlay
includes a shortened field summary.

[Logging reference →](reference.md)
