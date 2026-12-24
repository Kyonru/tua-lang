---
icon: lucide/terminal
---

# Runtime logging and Game Console plan

**Status: L1–L6 implemented and follow-ups completed. Qualification results are recorded below.** Make it easy to run a Tua game, find its output, understand
a failure and navigate to the exact authored code responsible. The first
deliverable is a better debugging workflow for ordinary Lua and LÖVE programs,
including projects that never import a logging helper.

## Current inventory

The [game logs guide](../tooling/debugging/logging/index.md) describes the implemented behavior.
This inventory records the starting point before L1–L3. The current UI and settings are described in the game logs guide.

| Surface | Tua today | Planned improvement |
| --- | --- | --- |
| Game output | Run and Dev stream output to a terminal and Game Console. Debug adapters also forward output. | Common capture, ordering, source attribution and session identity. |
| Ordinary print | Captured as plain text during managed runs. | Searchable entries, reliable multiline and partial output. |
| Log | Opt-in levels, scopes, call-site tags and console, file and screen destinations. | Preserve the API. Add scoped filtering and structured events after the console workflow is usable. |
| Game Console | Bottom-panel tree view, latest 2,000 messages, consecutive duplicate counts and Quick Pick filters. | Dedicated searchable console with visible controls, full message details, stack frames and session navigation. |
| Runtime errors | Individual traceback lines can map generated Lua to Tua. | Group frames under one failure, retain raw traceback and distinguish logged errors from game failures. |
| Debug sessions | VS Code debugger and Tua session tracking. | Capture adapter output and exception stops accurately, with actions leading to live state. |
| Build and reload | Run activity tracks phases and the editor publishes compiler diagnostics. | Concise build/reload entries linking to relevant diagnostics and original output. |
| Error assistance | Source jumps, compiler code actions and editor agent debug-context tool. | Source-backed explanations, corrective actions and optional selected-failure sharing with the agent. |

## Reference applications and direction

- **Unity Console** combines message filtering, duplicate collapse,
  a selected message detail area and navigable stack frames. Adopt the
  list-plus-details interaction.
  [Unity Console reference](https://docs.unity.com/en-us/engine/6000.0/manual/unity-editor/editor-windows-views-reference/console-window/console)
- **Godot Output** places project output in its bottom panel with severity
  controls and text filtering. Its logging settings support retained files.
  Adopt the compact placement, visible filters and configurable session clearing.
  [Godot Output panel](https://docs.godotengine.org/en/stable/tutorials/scripting/debug/output_panel.html)
  [Godot logging](https://docs.godotengine.org/en/stable/tutorials/scripting/logging.html)
- **VS Code** has a configurable panel region and a Run and Debug view for
  paused variables, watches, call stacks and breakpoints. Its Debug Console
  supports debugger-specific evaluation. Preserve these roles and connect to
  them from game output.
  [VS Code layout](https://code.visualstudio.com/docs/configure/custom-layout)
  [VS Code debugging](https://code.visualstudio.com/docs/debugtest/debugging)

## Where it belongs

Keep the current **Tua Console** contribution in the standard VS Code bottom
panel, beside Problems, Output, Debug Console and Terminal. Retain the
`tua-console` container, `tua.console` view identity and Game Logs
status-bar command. The console follows the user's panel position and size.

| UI surface | Purpose |
| --- | --- |
| **Tua Console** | Default place for game prints, log messages, warnings, failures and debugger output. |
| **Problems** | Current compiler, type, syntax and asset diagnostics, linked from relevant build entries. |
| **Output → tua** | Language-server and extension operation details, build commands and tool troubleshooting. |
| **Debug Console** | Evaluating expressions and reading adapter-specific output during a debug session. |
| **Terminal** | Shell commands, raw process output and direct CLI interaction. |
| **Run and Debug** side bar | Live call stack, variables, watches, breakpoints and execution controls. |
| **Tua** side bar and status bar | Active project runs, multiplayer instances, phase and console shortcuts. |

Default to revealing Tua Console once when a managed Run, Dev or Debug
session starts and again on its first confirmed failure if the panel is hidden.
Offer launch, failure-only and manual reveal preferences, and respect the
user's choice to inspect another native view. Select the failure when the
console is revealed for it. A warning or handled `Log.error` remains visible in the stream.
A subsequent output burst preserves the user's scroll position and selection.

## Console layout

Use a webview view in the existing panel container. The custom list, selection
details and integrated filters need a richer view than the current tree. Adapt
Tua's theme and VS Code colors to a terminal-like, monospace, selectable
message list. The extension host owns captured records and source-navigation
commands. [VS Code webview views](https://code.visualstudio.com/api/ux-guidelines/webviews)

```text
┌─ TUA CONSOLE ───────────────────────────────────────────────────────┐
│ Playing: Harbor ▾   All scopes ▾   Search output…       ■ Stop    │
│ [All] [Info 18] [Warning 2] [Error 1] [Debug 6]   ↧ Follow  Clear  │
├───────────────────────────────────────────────────────────────────┤
│ TIME           LEVEL  MESSAGE     │ Runtime failure               │
│ 12:42:06.114   INFO   Loaded save │ player.tua:42                  │
│ 12:42:06.309   DEBUG  Damage: 12  │ player.inventory:add(item)     │
│ 12:42:06.321   WARN   Fallback ×3 │                               │
│ 12:42:07.002   ERROR  index nil › │ 1  updateInventory  :42        │
│                                  │ 2  love.update       :98        │
│                                  │ [Open source] [Explain] [Copy]  │
└──────────────────────────────────┴────────────────────────────────┘
```

The drawing is an interaction sketch. In a wide, short bottom panel, place
details beside the message list. A narrow or vertically positioned panel
uses an expandable detail region below the selected entry. Make details
resizable and collapsible.

- The session picker includes project, Run/Dev/Debug mode, multiplayer
  instance, start time and phase. Default to the most recently started relevant
  session. Support pinning the selected session and an All sessions view.
- Put severity controls with counts, scope and search filters, follow-tail,
  duplicate collapse, clear and stop/restart on a compact toolbar. Show
  trace/debug when captured. Keep secondary commands in a menu.
- Render timestamp, severity/origin, scope, message and source location.
  Identify severity with text and icons alongside theme colors. Use compact
  rows, optional wrapping, repeated-message counts and a visible dropped-entry
  notice when retention limits are reached.
- Clicking a row opens details. Its source link opens mapped authored code.
  Enter opens the primary source location, and keyboard navigation retains
  selection. Copy selected text, raw traceback or filtered output; export a
  session on demand.
- Following output keeps the latest entry visible. Selecting or scrolling into
  older output pauses follow. A new-message count provides a way back to the
  tail. Filtering, clearing and reopening preserve appropriate selection and
  workspace preferences.

## Error details and solving a failure

Prioritize trustworthy capture and navigation before explanations.

| Detail | Behavior |
| --- | --- |
| Error summary | Original message, run phase, affected process or debug instance, and occurrence count. |
| Location | Authored path and line from the exact run's source map or debugger information. |
| Call stack | Group frames in captured order. Every mapped frame is a source link. Retain generated paths and unknown frames in raw details. |
| Code context | Show a small source excerpt associated with the mapped location. Label source that changed since the run and offer the current source. |
| Relevant diagnostics | Link present diagnostics and available code actions for the same source and range. |
| Explanation | Local explanations of recognized failures, with a useful investigation step and the evidence used. |
| Debugging | Open the native debugger view or corresponding Debug Console. While paused, lead to the live stack frame and inspection controls using supported adapter capabilities. |
| AI assistance | Optional **Ask Agent** action reusing the existing editor agent debug-context tool and its explicit sharing controls. Include the selected failure and bounded surrounding output. |
| Raw output | Exact message and captured traceback, copied or saved on request. |

For example, an actual `attempt to index a nil value` at
`player.tua:42` can identify the expression involved from the captured line,
explain that a value used as a table is nil, and suggest inspecting the
variable at the assignment or breakpoint. Source analysis may establish a
more specific cause. When source mapping or evidence is incomplete, display
the original failure and available frames.

Start with common Lua/Luau/LÖVE failure families: indexing or calling nil,
wrong argument types, arithmetic on nil, failed module resolution, missing
assets, shader compilation errors and project launch failures. Associate
explanations with recognized messages and actual project facts. Apply a code
change through an existing validated code action or an explicitly reviewed
agent edit.

Keep the meanings of ordinary `print`, tagged `Log.error` messages, compiler
errors, debugger exception stops and unhandled game failures. A logged error can
occur during a successful run. A LÖVE error may leave the error screen active.
Classify failures from actual runtime or adapter evidence and keep Stop and
Restart available.

## Implementation milestones

### L1 — Reliable capture and session model

- [x] Inventory managed Run, Dev, Debug, multiplayer, Busted/CLI and direct
  LÖVE launch behavior. Qualify the supported capture boundaries using real
  projects and hosts. External terminal launches retain their raw output; add
  saved-log inspection for those sessions in L5.
- [x] Consolidate record ingestion in the existing run activity store and
  console buffer. Preserve origin, stream, project, instance, session,
  sequence, timestamp, severity, raw message and optional mapped location.
- [x] Fix streaming boundaries. Decode split UTF-8 correctly, preserve
  partial and multiline messages, distinguish stdout and stderr, drain both
  streams before marking a process finished and handle debugger chunks
  consistently. Keep terminal output intact.
- [x] Classify explicitly tagged entries, adapter and process metadata,
  known traceback formats and unclassified raw output. Group genuine
  traceback blocks without combining unrelated prints or concurrent instances.
- [x] Capture exits, signals, build/reload failures, debugger exception stops
  and termination. Report unknown exit status accurately. Verify the LÖVE
  error-screen path in a real host, including project-defined error handlers
  and an error screen that stays open. Preserve application handlers and
  normal game behavior. Qualify the development launch path for capturing
  uncaught failures before proposing any extra runtime instrumentation.
- [x] Retain source-map and revision identity per run/reload segment to resolve
  captured locations correctly after source edits or debug snapshot removal.
  Use the existing exact source-map resolver. Ordinary stdout provides text
  with limited call-site data. Show location when the runtime tag, debugger
  metadata or a verified traceback supplies it. Investigate opt-in development
  print call-site capture in a launch snapshot once the basic workflow passes;
  preserve print arguments, output, errors and project overrides.

**Acceptance:** A fixture emits fragmented UTF-8 and mixed messages, handles
one logged error, then fails with nested calls. Normal Run, Dev and Debug show
the expected output. The failure has the correct session and mapped source.

### L2 — The Game Console panel

- [x] Replace the tree-only rendering with the console layout in the existing
  panel contribution. Preserve commands, status bar and session stop behavior.
- [x] Implement visible severity and scope filters, text search, session
  selection, follow-tail, duplicate collapse/expand, clear and copy.
- [x] Use bounded per-session and global retention with byte limits. Retain
  raw history within those limits and derive duplicate presentation. Disclose
  evictions and retain counts.
- [x] Send bounded batches or incremental updates from the extension host,
  virtualize long lists and maintain selected details as output arrives.
  Restore the current buffer and filters on reveal.
- [x] Honor reveal behavior, panel position, editor theme, keyboard navigation,
  screen reader labels and narrow layouts.

**Acceptance:** A real VSCodium session runs two instances producing mixed
output. Filter by instance, severity and text, scroll back while output
continues, select and copy entries, stop the correct instance, and reopen the
panel with retained history. Review dark, light and high-contrast themes.

### L3 — Runtime failure inspector

- [x] Present failure records with grouped frames and raw output. Preserve
  exact source links and identify unknown or stale source data.
- [x] Connect error details to the editor, Problems diagnostics and native
  Run and Debug view. Use supported debugger events and capabilities for live
  exceptions and stack frames.
- [x] Add local source-aware explanations for the failure families above.
  Reuse diagnostics, code actions and installed documentation.
- [x] Reuse the existing editor debug-context tool for optional agent help
  scoped to the selected session and explicit sharing action. The console
  provides Copy error context, and the existing agent tool can request the
  selected entry. A dedicated Ask Agent action remains optional.
- [x] Reveal and select the first confirmed failure according to user
  preference. Support restart and jumping back to the failing frame.

**Acceptance:** A beginner can run a game with a nil-index failure, locate
the source line and caller, understand the error, make a fix, rerun the game
and compare the result from the console. An experienced developer can inspect
and copy the full original traceback, including unmapped frames.

### L1–L3 qualification results

The native `game-console` integration suite runs a real LÖVE fixture in
VSCodium. It verifies live stdout, tagged warnings and handled errors,
an unhandled nil-index exception, traceback grouping, a mapped source excerpt
and source navigation, text search, independent multiplayer stop, managed Dev
output and mapped Dev failure details, and debugger output with Second Local Lua Debugger installed. The suite
also captures the panel in dark, light and high-contrast themes.

The underlying capture and retention logic has focused unit coverage for
split UTF-8, fragmented lines, duplicate counts, session filters, traceback
frames, debug adapter output and process lifecycle. Later qualification is recorded under L6 and its completed follow-ups.

### L4 — Optional structured game logging

Keep the current `Log.info`, `Log.warn`, `Log.error`, `Log.scope`,
`Log.setLevel`, `Log.configure` and plain `print` workflows. Add richer
records once L1–L3 establish the capture and display contract.

Implemented API:

```lua
local combat = Log.scope("combat")
Log.setLevel("info")
Log.setScopeLevel("combat", "debug")
combat.event("info", "enemy.spawned", {
  enemyId = enemy.id,
  health = enemy.health,
})
if combat.isEnabled("trace") then
  combat.trace("path", buildDebugPath(enemy))
end
```

- [x] Define typed event names, bounded record fields, per-scope level
  overrides and a way to restore inherited levels. Preserve positional
  argument formatting for existing log methods.
- [x] Introduce a versioned structured record format for managed editor
  sessions and optional JSON Lines file output. Preserve recognizable text
  output and ordinary printed messages. Record sequence, severity, scope,
  event, fields and available call-site information.
- [x] Display structured fields in the console details region with type-aware
  values, selection and field search. Handle truncation, cycles, malformed
  records and unsupported values explicitly.
- [x] Keep the helper optional, Lua 5.1/LuaJIT compatible and emitted only when
  referenced. Generate API definitions and completion from the runtime contract.

**Acceptance:** The logging runtime tests cover scope inheritance, filtered
events, nested fields, cycles, invalid UTF-8, byte and field limits, and
JSON Lines output. The compiler integration checks bundled and unused
runtimes, generated type contracts, JSON output and its call site. The native
Game Console fixture emits ordinary prints, legacy logs and duplicate
structured events with searchable nested fields. The selected event exposes
typed values, available source links and a copyable field table.

Structured stdout uses the documented version 1 marker. The editor validates
each record and retains invalid or unknown versions as raw warnings. JSON
Lines file output is opt-in, including ordinary `Log` messages. File rotation
and opening previously recorded log files remain in L5.

The first native LÖVE/VSCodium run verified the structured event list,
nested field filtering, duplicate collapse, typed detail table and source
mapping in Run and Dev. Later native launches stalled before any game
output, including an independent, headless LÖVE application with no Tua
code, so native Debug qualification was deferred until L6. The DAP regression
verifies fragmented structured output, session identity and mapped event
locations independently.

The bundled runtime suite passed both stock Lua 5.4 and the LuaJIT 2.1
library shipped with the installed LÖVE 11.5. A local microbenchmark with
a stubbed print sink, five measured samples after warmup, reported about
0.69 µs per accepted legacy message before L4 and 0.68 µs after L4. A
structured event with seven scalar fields in nested tables took about
11.3 µs. The JIT eliminated disabled calls in the synthetic filtered loop.
These figures measure runtime formatting and encoding without I/O, game
frame timing or editor paint latency. Broader workload measurements remain
in L6.

### L5 — Files and on-screen logs

- [x] Extend the existing buffered file sink with optional size and retained
  file limits, text/JSON Lines output and safe rotation inside the LÖVE save
  directory. Preserve append mode with the current default configuration.
- [x] Add Open log file and Export selected/filtered session commands.
  Recover usable records from a truncated final line.
- [x] Improve the optional game overlay's level colors, compact timestamps
  and retained-message settings. Keep explicit `Log.draw` calls, bounded
  data and cached LÖVE Text updates.
- [x] Qualify run-level filters and local development preferences against
  launch and runtime semantics. Add optional scoped diagnostics from Tua
  helpers through the existing logger where explicitly enabled.

**Implementation:** Optional maximum segment size and file count keep log
rotation in the LÖVE save directory. Numbered append-only segments avoid
synchronous copying and renaming. Existing default append mode is preserved.
Use separate paths for concurrent game writers. The saved-log console reader
opens a bounded tail as a separate session, retains incomplete records as
raw warnings, shows recorded time when available, and supports exporting
filtered output, the selected session, or one message. Source links use the
current project's maps with an explicit revision notice.

The console's runtime-level setting applies to new managed launches as an
initial default, while code can override the global and scope minimums.
ShaderScan can receive an explicitly configured scoped logger. Hot reload
control messages retain their existing output protocol.

**Acceptance:** Runtime tests exercise segment size, retained count,
append recovery, retention failure and cached colored overlay updates.
The native saved-log suite exercises JSON Lines import, partial record
recovery, nested-field filtering, current source navigation, reopening and
opening the original log file. Selected, filtered and full session export
are covered by the extension unit tests. The runtime suite passed against
stock Lua 5.4 and the LuaJIT library shipped with the installed LÖVE 11.5.
Native LÖVE launches previously stalled before game initialization, including
an independent minimal project with no Tua code. L6 completed native game,
overlay and file rotation qualification after the host recovered.

In the local LuaJIT formatting-only microbenchmark (five measured samples,
stubbed print destination), accepted legacy text had a median of
0.65 µs before L5 and 0.67 µs after L5. Structured events measured 11.64 µs
before and 11.91 µs after adding recorded time. Screen-only messages
without timestamps measured 0.36 µs in both versions. Formatting a local
timestamp on every message took about 187 µs per call on this host; reusing
the formatted timestamp within the same second reduced the measured cost
to 0.42 µs. Overlay Text layout remains cached until its retained entries
change. These are synthetic runtime measurements with no disk I/O or GPU
paint cost.

The layout follows the file access pattern of the
[Unity Console](https://docs.unity.com/en-us/engine/6000.7/manual/unity-editor/editor-windows-views-reference/console-window/console),
the configurable retention in [Godot logging](https://docs.godotengine.org/en/latest/tutorials/scripting/logging.html)
and [Unreal's on-screen diagnostics](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/UKismetSystemLibrary/PrintString).


### L6 — Qualification and documentation

- [x] Add focused Lua runtime, compiler bundling, generated type, source-map,
  capture/buffer and native Run/Dev/Debug, multiplayer and failure recovery
  regressions.
- [x] Create a runnable logging and failure example with deliberately
  triggered errors and ordinary, uninstrumented `print` messages. Exercise
  changed source, disabled maps, unavailable debugger capabilities and panel
  reopening. Compare captured records with real output and source links.
- [x] Measure runtime call cost with logging absent, filtered, console-only,
  buffered file and overlay enabled. Include burst traffic, duplicate-heavy
  output and long sessions. Record editor response and visible paint latency,
  memory and typing/scrolling responsiveness separately. Set budgets from
  measured baselines.
- [x] Update [Game logs and runtime errors](../tooling/debugging/logging/index.md), the
  debugging overview, settings and runnable examples. Capture real console
  and failure-inspector screenshots.

#### L6 qualification results

Native VSCodium with LÖVE 11.5 and Second Local Lua Debugger passed managed
Run, Dev and Debug output, real exceptions and mapped frames, nested field
search, independent multiplayer stop, source edits, disabled maps, a changed module during live hot reload, and
panel reopening. The saved-log suite also passed imported events, partial record
recovery, nested-field search and opening the original file. The [logging playground](../tooling/debugging/logging/index.md#try-a-runtime-failure)
runs ordinary prints, handled errors, deliberate exceptions, rotating JSON
Lines files and the on-screen overlay. Its isolated smoke test verified 117
retained records in three real files. The guide contains actual native console
and failure detail screenshots.

The compiler now records SHA-256 hashes of the authored input and generated
Lua in Tua's source maps. The console checks the source fingerprint when
displaying excerpts and opening locations. While Dev builds or applies a
reload, mapping is suspended. Once the build is known, unchanged untagged maps can be restored. Managed
Dev loads tag verified module chunks with their exact map revision and
send the map before execution. Old closures retain their earlier map; new
closures use the revised map. Untagged, unverified or evicted revisions
retain their generated locations. The unit suite
covers this conservative reconciliation, interleaved duplicate collapse, and
missing or late debugger stack responses. The native reload test confirmed
both an older cached closure and a newly reloaded closure map to their
respective authored revisions. The console bounds revision-map history
to 128 maps and 16 MiB of map contents per session.

Real Busted output is captured with mapped assertion and error locations,
and the custom LÖVE error-handler fixture verifies that an application-owned
error loop remains active until stopped. Stopping the last player marks the
group stopped and preserves the original failure selection.
Keyboard and assistive-technology semantics follow the [WAI listbox](https://www.w3.org/WAI/ARIA/apg/patterns/listbox/)
and [window splitter](https://www.w3.org/WAI/ARIA/apg/patterns/windowsplitter/)
patterns. Native qualification checks keyboard navigation, focus restoration,
virtualized option positions, announcements, the Chromium accessibility tree,
and a narrow right-side panel. Dark, light and high-contrast themes remain
covered by the main console suite.

The inspector names the values or functions identified by Lua error messages,
offers concrete guards and initialization checks, cites verified nil
declarations, and explains Busted comparisons. It reuses existing Problems,
code actions and the offline LÖVE API reference.
Optional plain-print source capture uses a per-launch token and byte-delimited
metadata around the original print call in managed Run and Dev launchers.
Native qualification covers argument conversion, multiline output, partial
writes, caught print errors, application overrides, a versioned module and
the disabled setting. The game build and packaged runtime are unaffected.
Debug sessions continue to use the debugger's own source metadata. The runtime now observes Lua searchers during Dev so modules first required
from `love.load` or later callbacks are tracked before their first edit.

#### Performance baselines and budgets

Measured on an Apple M3 Max with LÖVE 11.5 / LuaJIT 2.1. Each runtime
measurement uses seven samples after warmup. Buffered file measurements
include flushing to the LÖVE filesystem. Draw timings measure CPU submission
of real overlay graphics calls, without GPU completion synchronization.

| Runtime operation | Median µs/call | p95 µs/call | Target p95 µs/call |
| --- | ---: | ---: | ---: |
| Loop without logging | 0.009 | 0.009 | 0.05 |
| Filtered text | 0.053 | 0.054 | 0.2 |
| Console text | 1.65 | 1.73 | 5 |
| Console event | 9.82 | 10.23 | 20 |
| Buffered file text | 1.25 | 1.29 | 5 |
| Buffered JSON Lines event | 8.08 | 9.95 | 20 |
| Overlay text update | 0.87 | 0.89 | 3 |
| Cached overlay draw | 5.18 | 13.76 | 30 |
| Changed overlay draw with text update | 24.44 | 31.99 | 60 |

The runtime harness measured 48 KiB of additional retained Lua heap after
collection, including the loaded logger and benchmark state. A Node 24
buffer benchmark processed 50,000 interleaved records over two sessions,
retaining 2,000 records and 72,960 raw bytes. Post-GC heap growth was about
0.95 MiB, with 47.5 MiB RSS growth including allocator overhead.

The native console trial sent 11,011 messages in bursts of 1,001, including
structured events and duplicate-heavy prints. The renderer kept only 19
visible rows instantiated. Timings include the game's trigger polling,
capture, projection and two animation-frame callbacks for visible updates.
Input and scrolling use synthetic DOM events, and filter timing includes
the intentional search debounce and test polling. Extension host memory
includes the whole test host, without forcing garbage collection.

| Editor measurement | Measured p95 | Budget |
| --- | ---: | ---: |
| Buffer ingestion, 500 records | 3.36 ms | 10 ms |
| Session projection | 0.09 ms | 2 ms |
| Nested-field search | 0.41 ms | 5 ms |
| Live burst to visible frames | 139 ms | 250 ms |
| Input to visible frames | 17 ms | 50 ms |
| Filter to matching visible rows | 187 ms | 300 ms |
| Scroll to visible frames | 17 ms | 50 ms |

Across two runs, extension-host heap grew by about 13–14 MiB and RSS by
5–15 MiB. The renderer reported 1.7 MiB used JavaScript heap. Memory targets
for this workload are below 4 MiB for post-GC buffer heap growth, 32 MiB
for extension-host heap growth and 8 MiB for renderer JavaScript heap.
The retained-record and byte limits are enforced independently of these
measurements.
These local baselines are practical regression targets; measure again on the
same host when changing capture, serialization or rendering. Hardware,
runtime sinks, scheduling and frame timing affect results.

After the six follow-up fixes, the native 11,011-message trial recorded
140.2 ms p95 burst-to-visible latency, 17.3 ms input latency, 200.1 ms
filter latency and 10.1 ms scrolling latency. Host heap grew by 14.8 MiB,
renderer JavaScript heap was 1.3 MiB, and 19 rows were instantiated.
All measured editor performance budgets remained satisfied.

Reproduce the measurements from the repository root.

```sh
python3 benchmarks/logging/run-runtime.py --love /path/to/love
node --expose-gc benchmarks/logging/console-buffer.js
npm --prefix editors/vscode run build
VSCODE_EXECUTABLE_PATH=/path/to/codium \
  TUA_REAL_SERVER_PATH="$PWD/target/debug/tua" \
  TUA_REAL_SERVER_SUITE=game-console-benchmark \
  node editors/vscode/test/real-server/run.js
```

## Ownership and performance

The runtime owns emitted log events and optional sinks. The extension host
owns run identity, ingestion, source mapping, retention and editor commands.
The panel presents captured records and sends bounded selection/filter actions.
Reuse `ActivityStore`, `ConsoleBuffer`, `runtimeOutputLocation`, the existing
debug adapter integration and `tua_get_debug_context`.

Preserve ordinary Lua and the optional-helper behavior for production builds.
Filtered calls return before formatting, source collection, serialization and
sink work. Lua evaluates arguments at the call site, so provide a cheap enabled
check for expensive payloads. Keep explicit drawing, buffered writes and bounded
overlay state. Measure synchronous console and file costs at realistic volumes.

Keep logs local by default. Export and agent sharing follow explicit user
actions. Respect project and source-map ownership, escape untrusted message
text and preserve generated locations when exact authored locations are
unavailable.

## Implementation order

Start with L1 and L2. The first native trial should let an ordinary print
plus a real runtime error appear in one searchable panel with correct source
navigation. Complete L3 before adding new runtime APIs. L4 and L5 extend the
same console; L6 qualifies each milestone as it lands.
