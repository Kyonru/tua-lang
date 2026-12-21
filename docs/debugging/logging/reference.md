---
icon: lucide/book-open
---

# Logging reference

Methods, configuration defaults, record formats, limits and editor settings.

[← Game logging overview](../logs.md)

## Logger methods

The global `Log` and each scoped logger expose the same message methods.
The unscoped logger uses `game` as its scope.

| Method | Behavior |
| --- | --- |
| `trace(message, ...)` | Emit a trace message |
| `debug(message, ...)` | Emit a debug message |
| `info(message, ...)` | Emit an informational message |
| `warn(message, ...)` | Emit a warning |
| `error(message, ...)` | Emit an error message, flushing an active file sink |
| `event(level, name, fields?)` | Emit a named structured event |
| `isEnabled(level)` | Return whether the level passes the current minimum and a destination is enabled |

Methods are called using dot syntax, such as `combat.info("hit", 10)`.
The message and additional arguments accept values converted with Lua's
`tostring`. Embedded CR and LF characters are escaped in text output.

### Global methods

| Method | Behavior |
| --- | --- |
| `Log.scope(name)` | Create a scoped logger |
| `Log.setLevel(level)` | Set the minimum inherited by all scopes |
| `Log.setScopeLevel(name, level?)` | Override a scope minimum. Omit the level or pass nil to inherit the current global minimum. |
| `Log.configure(options)` | Replace destination configuration |
| `Log.flush()` | Flush the configured file, if any |
| `Log.close()` | Flush and close the configured file, if any |
| `Log.draw(x?, y?)` | Draw the screen overlay at the supplied coordinates, defaulting to `8, 8` |
| `Log.clearScreen()` | Clear the overlay history |

A scope name must be nonempty and contain no control characters or `]`.
JSON records capture up to 128 bytes of the scope name. All instances of a
named scope share its level override.

### Levels

Valid levels, from lowest to highest, are `trace`, `debug`, `info`,
`warn` and `error`. The default minimum is `info` or a valid inherited
`TUA_LOG_LEVEL` value. Invalid environment values fall back to `info`.
Invalid levels passed to the configuration methods raise errors.

## Destination options

`Log.configure` accepts a table with the following fields.

| Field | Default | Behavior |
| --- | --- | --- |
| `console` | `true` | Emit messages to stdout |
| `file` | omitted | Enable a buffered LÖVE save-directory log with the options below |
| `screen` | omitted | Retain a bounded on-screen overlay with the options below |

Reconfiguring closes the previous file and resets the overlay. If all
destinations are disabled, accepted log methods return before formatting
arguments or collecting a source location. Lua still evaluates the call
arguments, so use `isEnabled` before expensive payload construction.

### File options {#file-options}

File output requires LÖVE filesystem support.

| Field | Type / range | Default |
| --- | --- | --- |
| `path` | Relative save-directory path | Required |
| `format` | `"text"` or `"jsonl"` | `"text"` |
| `bufferBytes` | Integer, 256–1,048,576 bytes | 8,192 |
| `maxBytes` | Integer, 16,384–1,073,741,824 bytes | Omitted, append-only |
| `maxFiles` | Integer, 1–50 including the active segment | 3 when rotation is enabled |

`maxFiles` requires `maxBytes`. Absolute paths, parent traversal, backslashes,
colons and control characters are rejected.

Rotation reserves names of the form `game.tua-00000001.jsonl`. The original
file is the initial segment. New segments open before an accepted record
would exceed the configured size. Older segments are pruned to enforce the
file count. A previously oversized file remains until the count limit
removes it.

Oversized rotating text records are shortened at a UTF-8 boundary. JSON
records remain complete. If an existing JSON Lines or rotating file ends
with an incomplete record, the logger repairs the missing newline when the
segment has room. If a write, rotation or retention operation fails, file
output stops and reports an error. Existing records remain available.

Invalid destination configuration raises an error. `Log.flush()` also
raises an error if the active file cannot be flushed. Error-level messages
request a flush during emission. Call `Log.close()` when shutting down a game.

### Screen options

| Field | Type / range | Default |
| --- | --- | --- |
| `lines` | Integer, 1–50 | 8 |
| `maxBytes` | Integer, 64–2,048 bytes per rendered message | 512 |
| `colors` | Boolean | `true` |
| `timestamps` | Boolean, local HH:MM:SS | `true` |

The byte limit includes the level, scope and timestamp. The overlay
uses a bounded ring of recent messages. It creates one LÖVE Text object
on its first draw and refreshes that object when messages change. Draw
it explicitly with `Log.draw`. The overlay-only path limits argument
formatting to visible content and structured events retain just their name.

## Structured records

Structured console events use one `[tua-log:v1]` marker followed by a JSON
object. A `jsonl` file uses the same versioned object without the marker.
When both console and JSON Lines file output are active, an event is encoded
once and shares its sequence across both destinations.

Example decoded record:

```json
{
  "v": 1,
  "sequence": 1,
  "time": 1760000000000,
  "level": "info",
  "scope": "combat",
  "event": "enemy.spawned",
  "fields": {
    "enemyId": 42,
    "alive": true,
    "position": { "x": 12.5, "y": 24 }
  },
  "source": "main.lua",
  "line": 11
}
```

| Field | Meaning |
| --- | --- |
| `v` | Record version, currently 1 |
| `sequence` | Increasing occurrence number within the logger runtime |
| `time` | Unix milliseconds with whole-second precision. Older records may omit it. |
| `level`, `scope` | Message severity and named subsystem |
| `event`, `fields` | Structured event name and captured field table |
| `message` | Text of an ordinary logger call in JSON Lines output, up to 1,024 bytes |
| `source`, `line` | Optional generated Lua location, line number starting at one |
| `issues` | Optional list of capture limitations |

An event uses `event` and `fields`. A text record uses `message`.
Source paths longer than 1,024 bytes, invalid UTF-8 paths or paths containing
control characters are omitted. Source links resolve through the captured
or current project's Tua maps when available.

### Structured record limits {#structured-record-limits}

Event names are single-line strings of 1–128 bytes. The root fields table
uses string keys. Nested string-keyed tables and dense arrays are supported,
with array indices starting at one in the inspector.

| Limit | Behavior |
| --- | --- |
| 64 field entries across the record | Additional entries are omitted |
| Four nested table levels beyond the root | Deeper tables become `null` |
| 128-byte keys and 256-byte strings | Oversized keys are omitted and long values shortened |
| 8 KiB encoded field-content budget | Additional content is omitted or represented as `null` |
| Cycles, functions, userdata and non-finite numbers | Represented as `null` |
| Unsupported keys or invalid UTF-8 keys | Omitted |
| Invalid UTF-8 values | Replaced |

Fields are read from raw table entries without calling application
metamethods such as `__tostring` or `__pairs`. The console displays capture
issues in the event's details. Text logger calls retain positional argument
formatting.

## Editor settings {#editor-settings}

Change these settings in VS Code's Settings view or the project's
`.vscode/settings.json`.

| Setting | Default | Effect |
| --- | --- | --- |
| `tua.console.reveal` | `"launch"` | Open on game launch and first failure. Use `"error"` for failures only or `"manual"` to open it yourself. |
| `tua.console.runtimeLevel` | `"project"` | Preserve the inherited environment and project default. Set a level for new managed Run, Dev or Debug launches. |
| `tua.console.liveOutput` | `true` | Use the temporary line-buffered development launcher for managed Run and Dev sessions. |
| `tua.console.printSource` | `false` | Capture source links for ordinary prints in new managed Run or Dev sessions using the temporary launcher. |

Print-source capture forwards the original arguments, preserves multiline output
and rethrows print errors. Project print replacements continue to work and can
produce unlinked output. Partial, nested, failed and oversized captures retain
raw text when source attribution is uncertain. Debug sessions use available
debug-adapter source metadata.

The temporary managed launcher mirrors root build files and preserves the
game directory name and original configuration. Setting
`tua.console.liveOutput = false` allows ordinary Run and Dev launches
directly from the build when a project needs that path.

## Console retention and revisions {#console-retention-and-revisions}

| Limit | Value |
| --- | --- |
| Retained raw records per session | Up to 1,000 records or 2 MiB |
| Global retained raw records | Up to 2,000 records or 4 MiB |
| Saved file import | Recent tail, up to 2 MiB and 2,000 lines, subject to console retention |
| Raw message text | Up to 16,000 characters |
| Captured stack frames | Up to 64 frames |
| Dev source-map revision history per session | Up to 128 maps and 16 MiB of map contents |

The console derives duplicate presentation from retained raw records.
The status line reports evicted messages. Filtered and session exports
include every retained occurrence of collapsed duplicates. A selected-message
export includes that record.

Managed sessions use the launch's source maps. When source hashes differ
from current files, the inspector marks the earlier revision and opens
the current file without claiming that the old line is exact.
Verified Dev module chunks carry their own revision maps. Unverified
mappings and evicted revisions remain generated locations. Saved logs
use current project maps with a revision notice.

[← Game logging overview](../logs.md)
