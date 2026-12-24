---
icon: lucide/activity
---

# Performance and input replay

Measure actual LÖVE frame behavior, record and replay inputs, and follow performance findings back to source.

[← Debugging overview](index.md)

## Capture LÖVE Performance {#capture-love-performance}

Open the **Run and Debug** sidebar and expand **Tua LOVE Game**, then select
the **Profile LOVE Game** pulse button. The same action is available in
**Tua → Run Configuration** and as **Tua: Profile LOVE Game** in the Command
Palette. The button changes to **Stop LOVE Profile Capture** while a capture
is being prepared or recorded. Stopping a capture leaves the game running.
The Tua view shares its configurations and selection with the Tua sidebar;
the ordinary VS Code debugger toolbar continues to control breakpoint
sessions.

Run the command in a trusted project workspace. Choose a 10- or
30-second capture, or **Until stopped**. Optionally select ECS systems,
behavior trees, signals, audio systems, or asset/shader creation for named
tracing, then enter a frame budget in milliseconds. Tua builds the project
and launches LÖVE from a private,
temporary development directory. **Tua: Stop LOVE Profile** ends a manual
capture after the current frame; the game keeps running.

The resulting view shows the median, 95th percentile, and worst **retained**
frame, plus frames over the chosen budget. It keeps the last 2,048 frames and
at most 512 distinct CPU stacks. Frame wall time includes the game loop and
sleep. The update and draw columns time those callbacks. The **Presentation**
column sums time inside `love.graphics.present()` for each frame, including any
display or driver wait in that call. A frame without a timed present shows a dash.
If a callback calls `present()` directly, its time appears in both columns. Draw-call
counts come from `love.graphics.getStats`, and the GC column counts LuaJIT
samples in GC state. These measurements help correlate a spike; they do not
prove that a particular callback caused it.

Captures record LÖVE, Lua and LuaJIT versions and the actual JIT enabled state
at capture start and end. Having LuaJIT or its profiler available does not mean
JIT compilation is enabled. The view and `.cpuprofile` export retain target,
build-manifest SHA-256 identity, duration, frame and sample counts, and available
revision/benchmark context. The manifest hash identifies the emitted file
manifest; it is not a compiler version or Git revision. Missing metadata in
older or non-Tua captures remains **unknown**.

GC policy is **unknown** unless the benchmark launcher explicitly supplies it.
Lua heap samples show retained/current heap size, not cumulative allocation.
Net heap growth with GC running differs from allocation measured in a separate
GC-stopped probe. GC samples indicate observed VM activity, not exact GC time.
Profiled captures include instrumentation overhead; compare performance using
separate uninstrumented runs. Benchmark callers can supply workload, warm-up
update count, repetitions and revision through the profiler launch context;
ordinary interactive captures do not invent these values.

For a repeatable profiler-overhead comparison, run
`TUA_LOVE=/path/to/love TUA_BENCH_OUTPUT=/tmp/profiler-benchmark.json npm --prefix editors/vscode run bench:profiler`.
This existing hidden-window fixture alternates three independent ordinary and
profiled runs, omits ten warm-up updates, and reports median/p95 values plus raw
trials and runtime, binary, harness and revision provenance. Its CPU column times
the workload block; the frame column uses LÖVE's complete-loop delta. It does
not measure allocated memory or establish a rendered game FPS improvement.


CPU stacks come from LuaJIT's statistical profiler. Click a mapped stack to
open its `.tua` line, or **Lua** to inspect the generated line. Enable
`emit_maps = true` for source links. Sampling may miss short work, and JIT
inlining can make line attribution approximate. A capture with no project
samples still shows frame data. If this LÖVE build lacks `jit.profile`, the
view states that CPU sampling was unavailable.

**Stack sample timeline** shows when each full LuaJIT stack was sampled.
Time since capture start runs from left to right. Rows are ranked by retained
sample count. Stronger color means more samples in that interval. Empty cells
have no retained samples. Select a cell to see its time range, sample count,
and full stack. Use the left and right arrow keys to move between sampled
cells in a row. **Open Tua source** takes you to the first mapped frame in the
selected stack. The heatmap counts each callback's samples at its timestamp.

When timed CPU samples are available, **Open flame chart** opens a converted
`.cpuprofile` in the optional [Flame Chart Visualizer for JavaScript Profiles](https://marketplace.visualstudio.com/items?itemName=ms-vscode.vscode-js-profile-flame).
If it is missing, Tua offers to install it.

**Export .cpuprofile** in the capture
view, or **Tua: Export Last LOVE CPU Profile** in the Command Palette, saves a
copy at a location you choose. The command uses the most recently completed
capture and explains when it has no timed CPU samples. Open the saved file later
in VS Code or VSCodium to inspect it.

The export has one timeline point per
LuaJIT profiler callback, retaining the latest 4,096 callbacks. A callback may
represent several samples without separate timestamps, so the flame timeline
and source lines are approximate.

If a capture exceeds the callback limit, the heatmap and flame chart start at
the earliest retained callback. The results view shows how many callbacks were
evicted. Both views require timed samples. The export contains a CPU sample
profile.

Named traces time selected runtime boundaries and show call count, total time,
and slowest call. Their totals overlap when one boundary invokes another; do
not add them together as whole-frame time. Trace wrappers are installed only
for selected categories and restored when capture ends.

The latest 32
completed traced calls are retained for failure context, without event
payloads. A failure capture also links the LÖVE traceback to Tua source when
the generated line has a source-map entry. Recent calls are context, not proof
that any one call caused the failure.

Errors while loading the game's main module also produce a failure report;
CPU sampling has not begun at that point, so those reports have no CPU samples.

The profiler shim is loaded only by the temporary launcher. Ordinary runs,
builds, and packaged games contain no profiler code or per-frame profiler
branch. Captures have measurement overhead; compare runs with and without
capture before using a small timing difference as evidence.

For a reproducible fixture-based overhead comparison on a machine with LÖVE,
run `npm --prefix editors/vscode run bench:profiler` from the Tua repository.
It runs three ordinary/capture pairs and reports median and 95th-percentile
CPU-loop and frame intervals. Those host-specific figures are a probe of the
profiler, not a correction factor for your game.

### Record and replay input {#record-and-replay-input}

For a repeatable test with scripted inputs and assertions, use
[Gameplay replay](../replay.md). The CLI takes a scenario file and cannot
import a profiler recording.

Select **Record keyboard and mouse input for replay** when starting a capture.
The report keeps at most 4,096 key, text, mouse, and wheel events with their
frame numbers; it excludes file drops, joystick objects, and arbitrary event
payloads. A generated seed initializes Lua and LÖVE random generators before
the game loads. The report shows the event count and whether the limit was
reached.

Use **Replay with current build** in the result or **Tua: Replay Last LOVE Input
Capture**. Tua rebuilds the same project and launches it from another temporary
directory. Live keyboard and mouse events are ignored during replay, except a
window quit.

Replay uses the recorded frame order and seed, but it does not
reproduce frame durations, wall-clock time, external I/O, network events,
arbitrary Lua state, or seeds set later by game code.

If any supported input
event was dropped, replay is unavailable. Treat it as a debugging aid, not a
determinism guarantee. The recording is held only in the current editor
session and is not added to the game build.

### Navigate between source and runtime {#navigate-between-source-and-runtime}

Use the inline **Go to Runtime Object Creation Site** action or
**Details → Creation site**. Source maps lead to Tua; otherwise the link opens
generated Lua. Names such as `player` come from recognizable source bindings.
Ambiguous bindings keep their runtime label; duplicate names include an ID.

To go the other way, place the cursor inside a local `store`, `stateMachine`, or
`objectPool` declaration and choose **Inspect Runtime Instance…** from the
lightbulb menu. Multiple matches open a player/instance picker. These links identify
creation sites, not every subsequent assignment. Restart after moving declarations.

### Troubleshoot {#troubleshoot}

| Symptom | What to check |
| --- | --- |
| No connection after enabling | Restart the game through a Tua run command |
| Cannot find Enable after disabling | Use the plug icon in the inspector toolbar |
| No objects or a missing category | Objects must be alive and use Tua's built-in runtimes |
| Data stopped updating | Check Pause, debugger state, and the selected player's status |
| Source opens generated Lua | Enable `emit_maps`, rebuild, and restart |
| No matching instance from a declaration | Check the selected run, source maps, and whether source lines moved |
| Launcher warning | Check symbolic-link permissions; the game can still run without inspection |

### Limits and development-only behavior {#limits-and-development-only-behavior}

Inspection samples up to 128 objects, 100 entities and 32 component stores per
world, and 3,000 serialized values per snapshot. Field-watcher counts sample up
to 128 watched keys. Truncation is marked; the view is not a complete memory dump.
Custom runtime implementations and arbitrary user tables are not discovered.
The standard LÖVE loop and custom loops returning a frame function are supported.

An extension-owned shim runs through a temporary launcher outside the project.
Each player uses authenticated, non-blocking localhost TCP. It uploads no data,
collects no telemetry, and evaluates no runtime expressions. Source files,
compiler runtimes, normal build output, and packaged games remain unchanged.
Disabling inspection disconnects immediately; the launcher stays until game exit
so asset loading continues. Save identity and player arguments are preserved.

The State Machine preview can show the last sampled current state when opened
from a selected inspected instance. Its routes still come from source analysis;
the runtime state is labeled with its session and sample age. This overlay is
available only in the development editor session.

For extension development, `npm run test:inspector` checks two native LÖVE players
and inspector-free packaging. `TUA_INSPECTOR_TEST=1 npm run test:multiplayer`
also checks hot reload and independent debug sessions with inspection enabled.
