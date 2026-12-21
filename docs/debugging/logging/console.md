---
icon: lucide/terminal-square
---

# Game Console

Find the messages that matter, open their source and investigate errors while
a game is running or after it ends.

[← Game logging overview](../logs.md)

## Where output appears

Managed Run, Dev and Debug sessions capture ordinary stdout, stderr,
`Log` messages and available debugger output in **Tua Console**, beside
VS Code's other bottom-panel views.

| View | Use it for |
| --- | --- |
| **Tua Console** | Game prints, warnings, errors, tests, tracebacks and session controls |
| **Problems** | Current compiler, type and asset diagnostics |
| **Output → tua** | Language-server operations and tooling diagnostics |
| **Terminal** | Shell commands, raw task output and independent CLI runs |
| **Debug Console** | Debugger output and expression evaluation |
| **Run and Debug** | Breakpoints, paused variables, watches and live call stacks |

By default, the panel opens when a managed game starts and on its first
confirmed failure. Choose `error` or `manual` in
[Console: Reveal](reference.md#editor-settings) to control automatic opening.

## Find a message {#find-a-message}

1. Choose a session, including an individual multiplayer instance, or
   **All sessions**.
2. Select severity filters and a scope, or type into **Search messages or
   fields**.
3. Select a row to see its full message, source location or structured fields.

Use search for text, event names, field values or nested field paths such as
`position.x`. Severity filters affect captured results immediately. Change
the [runtime level](runtime.md#control-log-levels-by-scope) to control what
the logger emits in the first place.

| Control | Behavior |
| --- | --- |
| **Collapse** | Combine consecutive duplicates in the selected stream |
| **Follow** | Scroll to new output. Selecting or scrolling back pauses following. |
| **New messages ↓** | Return to the end of the stream |
| **Clear** | Remove retained output for the selected session, or clear all when **All sessions** is selected |
| **Stop** | Stop the selected running instance or session |
| **Restart** | Rebuild and restart a managed Run or Dev configuration when available |
| **⋯** | Copy filtered output or export filtered messages, the selected session or the selected message |

The console retains a bounded recent history. Evictions are reported in the
status line. See [console limits](reference.md#console-retention-and-revisions)
for record and byte limits. Use [file logging](destinations.md) for a longer
history.

## Investigate a runtime failure {#investigate-a-runtime-failure}

![Runtime failure inspector with the original error, a named nil value, the source line and stack frames](../../assets/editor/game-console-failure.png)

1. Select the error row. A recognized failure is selected automatically
   when the console reveals it.
2. Read **What happened?** and the suggested investigation. For known
   error families, Tua identifies values or functions named in Lua's error.
3. Choose **Open source** to navigate to the failing line. Use the call
   stack to see which function called it.
4. Inspect **Problems** or **Show code actions** when relevant diagnostics
   and fixes are available.
5. Correct the code and restart, or save the fix in a Dev session.

| Failure | What to check |
| --- | --- |
| Nil index or call | Initialize the named value, inspect the owner or guard an optional value |
| Unexpected argument | Compare the argument with the required type and API signature |
| Missing module or asset | Check its spelling, case, source root and emitted build |
| Shader compilation failure | Inspect the reported shader stage, line and GLSL diagnostics |
| Game or tool launch failure | Check the configured executable and terminal output |
| Assertion failure | Inspect the condition or the actual and expected test values |

When the compiled source contains a visible nil initialization, the inspector
cites that line. For relevant LÖVE API errors, the offline reference is
available directly from the inspector.

Use **Copy error context** to collect the selected failure and recent output
for sharing. The editor agent can request that selected failure through the
existing consent-gated debug-context tool. During a paused Debug session,
use [Run and Debug](../../debugging.md) to inspect live variables and the stack.

Custom application error handlers can keep the game running on an error
screen. The console captures emitted failure evidence or a debugger
exception. A silent handler relies on observable exit or debugger information.

## Jump to the correct source

Keep `emit_maps = true` in `tua.toml`. This maps generated Lua locations
back to authored `.tua` or `.luau` lines.

| Message origin | Source availability |
| --- | --- |
| `Log.info` and other logger methods | Generated call site when the debug library supplies it |
| Traceback | Mapped frames when the source map contains the line |
| Debugger | Available adapter source metadata and mapped stack frames |
| Plain `print()` | Optional call-site capture in temporary managed Run and Dev launches |
| Saved file | Current project maps with a revision notice |

Enable **Tua › Console: Print Source** (`tua.console.printSource`) to
capture ordinary print locations for new managed Run and Dev launches.

Builds fingerprint the authored source. If the current file differs from the
captured revision, the inspector warns you and offers **Open current source**.
During Dev, verified loaded modules carry their source-map revision, so an
older closure can still refer to the correct earlier line. Unverified or
evicted revisions retain the generated location.

See [source revisions and capture limits](reference.md#console-retention-and-revisions)
for the exact boundaries.

## Inspect unit test output {#inspect-unit-test-output}

Run **Tua: Run Unit Tests** to create a test session. You can search ordinary
test prints, select failed assertions and see expected and actual values.
Source links use Tua's Busted report, including specs outside `src/`.

Use [Testing](../../testing.md) for per-test results, test selection and
coverage. Running `tua test` directly in a shell displays the mapped CLI
report there.

## Use the console with a keyboard {#use-the-console-with-a-keyboard}

| Key | Action |
| --- | --- |
| ↑ / ↓, Page Up / Page Down | Select messages |
| Home / End | Jump to the first or last message |
| Enter | Open the selected source location |
| Space | Focus the selected message details |
| Ctrl / Cmd + F, or type in the list | Focus search |
| Escape | Close an open menu or details, or clear search |
| ← / → on the detail separator | Resize the details pane |
| Home / End on the separator | Set minimum or maximum width |

The list exposes message positions, severity and occurrence counts to
assistive technology. Changing filters announces the result count. On a
narrow panel the message details stack below the list.

## Troubleshooting

| Symptom | Check |
| --- | --- |
| No messages are visible | Select the correct session, choose **All** severities and clear search |
| Debug messages are absent | The runtime minimum may be `info`. Enable `debug` for the scope before running again. |
| Prints arrive only when the game ends | Enable **Console: Live Output** for line-buffered managed Run and Dev launches. |
| A plain print has no source | Enable **Console: Print Source** before launching a new temporary Run or Dev session. |
| A traceback only shows Lua | Check `emit_maps`, available generated-line mappings and source revision notices. |
| A session was launched from a shell | Look in that terminal, or [open a saved log](destinations.md#inspect-saved-logs-in-game-console). |

[Log from game code →](runtime.md)
