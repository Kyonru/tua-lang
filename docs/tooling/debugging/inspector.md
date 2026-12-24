---
icon: lucide/scan-eye
---

# Live Runtime Inspector {#live-runtime-inspector}

Sample opted-in state from a running development game. Explore object values, updates and causal traces.

[← Debugging overview](index.md)

Inspect live game state in the Tua sidebar without adding inspector code to your
release build. Use it alongside breakpoints and the static project explorers.

## Enable and connect {#enable-and-connect}

1. Open **Tua → Runtime Inspector** in a trusted workspace.
2. Click **Enable Runtime Inspection**.
3. Start a new Tua **Run**, **Hot reload**, or **Debug** session. Existing games
   need a restart.
4. Use **Select Runtime Player** when running multiple players.

A normal **Run** started with the Play button belongs to the editor session.
Reloading or closing the editor stops that game before removing its temporary
inspector files. Stop/restart also waits for process exit; a game that ignores
termination is forced to exit after a short grace period. Start a new Run after
reloading the editor. In-game LÖVE restarts keep the same inspector folder while
the process remains alive.

Inspection is off by default (`tua.runtimeInspector.enabled = false`). Custom
Lua debug configurations need `tuaProject: true` for Tua launch preparation.

## Read an object {#read-an-object}

[![Runtime Inspector showing current state, object pool counts, store values and input state from a running game](../../assets/editor/runtime-inspector.png)](../../assets/editor/runtime-inspector.png)

*The live inspector samples a running development game. Expand a row for its current data. Click the screenshot for its original size.*

Object rows show a name and a short summary. Expand one to inspect its data;
**Details** contains bookkeeping and source information. Empty categories are
hidden until supported objects appear.
For source-mapped state machines, signals, ECS worlds, and object pools, open
the corresponding static diagram or explorer from **Details**. The inspector
continues to show live values; these other views show declared relationships,
not runtime progress.

| Category | Main data | Additional detail |
| --- | --- | --- |
| Stores | State fields, with added/changed/removed markers | Updates, last update, subscribers, field watchers |
| State machines | Current state and pending transition | Async phase |
| Entities and components | Entity IDs and component values | Counts represent sampled entities |
| Signals | Listeners and recent events, newest first | Latest 20 event names; no payloads |
| Dialogue players and actions | Current player state and action-handle status | Waits, issue codes and ignored completion counters; no text or payloads |
| Object pools | Active, available, and capacity counts | Peak simultaneous active count and rejected releases since creation; creation site and runtime ID |
| [Layouts](#inspect-layouts) | Arranged roots and expanded branches | Pick in game, overflow, box dimensions and creation site |
| Resource managers | Loaded paths, types, parameters and owner counts | Owner names, sharing mode, replacement revision; up to 64 sampled records |

Store changes compare consecutive snapshots. Update counters count successful
`set`/`update` calls; direct mutations through `get()` change the displayed state
but do not increment that counter. A new connection starts a fresh comparison.

To inspect the sequence of store updates, enable **Store change history** in
**Configure Runtime Inspection** or set `tua.runtimeInspector.storeHistory` to
`true`, then start a new run. The inspector keeps the latest 20 successful
`set`/`update` calls per store, with a bounded copy of the resulting state.
History is off by default and does not retain references to game tables.

Pool pressure counts are lifetime values for each inspected pool. A rejected
release is a `release` call that returned `false`, including a foreign or
already released object; a call that raises an error is not counted.

Dialogue players show sampled state, current node/document IDs, generation/visit,
suspension, wait duration/elapsed/remaining time, action ID/name and whether a
completion handle is attached, plus the current issue code. **Runtime issue**
shows its node/action identity and, for automatic-transition exhaustion, the configured
transition budget. Inspect the named branch/fallback loop before increasing the limit;
no private issue message is transmitted. A handle being attached
does not say whether it has settled; the player observes that on its next action
poll. Sampling never advances the player or invokes resolvers/handlers. Dialogue
text, facts, locals, action/event payloads, error messages and transcript contents
are omitted. These are bounded current-state samples, not a complete event trace:
short-lived states may fall between samples. A complete chronological event trace
is not collected yet.

**Translation provenance** reads the current presentation's resolver metadata for
lines, visible choices and disabled-choice reasons (at most 64 fields, with a
truncation flag). It shows requested and resolved locales, text IDs and plural
variants, never templates or substituted arguments. A reported locale distinguishes
requested-locale matches from locale fallback. With the direct built-in
`I18n.dialogueTemplate` resolver, missing locale metadata identifies authored-source
fallback. Plain-string resolvers and custom resolvers that omit provenance show
**Unknown provenance**; no resolver shows **No resolver**. Sampling does not resolve
again or inspect catalogs. This is current presentation metadata, not a translation
coverage audit or historical fallback trace. Speaker-name resolution has no rich
provenance and is not included.

Public `Dialogue.actionHandle` objects also appear under **Dialogue players and
actions**. They show current status, a handle ID, ignored `resolve`/`reject` counts,
how many were ignored after cancellation, and whether the cancellation callback
failed (without its error message). Counters accumulate even between snapshots;
invalid arguments still raise normally and do not count as ignored completions.
An ignored attempt can be a duplicate, not necessarily a stale callback. The
inspector preserves the original method result and never settles a handle itself.

An attached public handle's ID also appears in the player's action data and optional
sampled history, so you can correlate the records. Runtime-internal deferred handles
are not wrapped and may have no inspector handle ID. Sampling reads the captured
built-in handle metadata method, never a replacement supplied by the game. Counters
remain until the handle is collected; they retain neither the player nor callbacks.

Enable **Dialogue sampled history** in **Configure Runtime Inspection**, or set
`tua.runtimeInspector.dialogueHistory` to `true`, then restart the game. It is off
by default. Each player retains at most 20 sampled changes, newest first, including
the initial sample. A record is added when sampled lifecycle identity, node/action,
suspension or issue code changes; elapsed wait time alone does not add a record.
Records include generation and visit IDs to distinguish restarts and repeat visits.
Strings are capped at 240 bytes with a truncation flag. Text, context, payloads and
error messages remain omitted, and collected players are not retained by history.
Pausing inspection pauses collection too. History cannot recover intermediate
states or action settlements that occur between samples.

## Inspect a layout in the game {#inspect-layouts}

Use **Layouts** to find out why a button extends beyond its panel or why
a label moves when the window shrinks. The inspector reads the last
arrangement of a [retained Layout tree](../../features/layout.md#arrange-a-toolbar).
You can keep the game's own debug guides off.

1. In a trusted project, run **Tua: Run with Layout Inspector**.
   This enables Layouts for the new run without changing settings.
   To include layouts in regular launches, enable Runtime Inspection and
   add **Layouts** in **Configure Runtime Inspection**, then restart.
2. Expand a root under **Layouts**, then click a node to outline it in
   the game. Cyan marks the box. Gold marks the inside edge of its padding.
3. To work in the other direction, choose **Pick in game** and click a
   box in the game window. The inspector consumes that primary click,
   expands the branch and selects the row. Use **Cancel picking** or
   **Clear highlight** to return to normal interaction.
4. Open **Creation site** to jump to the constructor. Enable
   `emit_maps = true` in `tua.toml` to navigate to the original source.

For a direct local declaration such as `local hud = Layout.row(...)`, open
Quick Fix and choose **Inspect in running game**. Pick a player or instance
if several match. The inspector searches up to 80 arranged nodes per player,
including collapsed branches. For a larger scene use **Pick in game**.
A rectangle has no retained tree. Construct a box or group and call
`root:arrange(viewport)` before inspecting it.

### Edit a box in Layout Properties {#layout-properties}

Pick **Stamps** in [Moonpost](../../features/layout.md#run-moonpost). **Layout Properties**
opens in the secondary sidebar on supported editors. Use **Tua: Open Layout
Properties** to bring it back. Keep **Runtime Inspector** visible while editing.

1. Check the name `book` and the source link to `board.tua`. Hover over the
   diagram to highlight the slot, padding or content in the game. Hover over
   **Assigned** to see the whole box. Move away to restore your usual guides.
2. Drag the **Width** number from 144 to 200 or double-click it, type `200`
   and press Enter. Arrow keys adjust by one. Hold Shift for steps of ten.
   Use **Reset** to undo all trials on this box.
3. Select a group such as `hud` to change its **Gap**. Uncheck **Link sides**
   to edit one padding edge. A box with no children may draw exactly as before
   if the game draws against its full bounds. Check the inner **Content** size.
4. In **Computed**, compare required, preferred, available and assigned
   sizes. A red shortfall shows how much room is missing. Hover over the
   warning to locate it in the game.

**Fixed** uses pixels. **Fill** shares space by weight. **Fit** uses measured
content. Expand **Limits** on a flexible axis to try a minimum or maximum.
Unchecking a limit removes it for the trial. Trials accept whole numbers up
to 65535, with a minimum of one for weights and zero for pixel values.

### Diagnose a narrow card

Open the [layout playground](https://github.com/Kyonru/tua-lang/tree/main/examples/framework/layout-playground).
Press **D** to hide its guides and pick **Pine Ridge**. The selected
`destination` box needs at least 260 px. The card leaves 196 px after
padding, the image and the gap. **Width +64 px** shows the shortfall.
Press **Right** eight times to widen the card from 368 to 432 px and
watch the warning disappear. If only a few rows fit, look for **W +64 px**
on the selected row. Scroll down to see the cause and source action, or
drag the inspector's top edge up to make more room.

[![VS Code showing the destination box, 260 px minimum, 196 px available and a 64 px shortfall](../../assets/examples/layout-inspector.png){ width="300" }](../../assets/examples/layout-inspector.png)

**Required** includes padding and measured content. **Preferred** reserves
space before fill weights divide the remainder. **Assigned** is the actual
size. A fixed size or maximum can constrain content even when the parent has
space left. **Check children** means the failure is below this node. A
virtual grid reports items and scroll range separately from retained boxes.
A scroll range alone does not tell the editor whether scrolling is enabled.

**Creation site** follows a unique unchanged declaration after line edits.
Calls such as `Layout.fill(2)` inside a box keep their source link. Hot
reload links use the verified module revision and are read-only. If the
editor cannot identify the declaration safely, restart with fresh maps.

Expand **Box model** for sizes, padding and the last pass. In **Layout guides…**
use Space to toggle guides and Enter to confirm. Green shows the parent slot,
cyan the bounds, gold the padding or gaps between siblings in a row, column
or wrap line, white the anchor, pink the clip and red the shortfall.
Switch off **Presented position** to inspect the target during translation.
[Moonpost](../../features/layout.md#run-moonpost) supplies moving menu and album rectangles.

**Layout** is the target box. **On screen** reports a supplied presentation
rectangle when it differs. Press **Space** in the playground to animate between widths.
The **Last root pass** counts belong to the whole arrangement. A cache hit
can still report overflow. The group shows the sample frame. Hover over a
node to see which frame last arranged its root.

### Try a different width

Select the playground's `image` box and choose **Try width…**. Enter
`100` to give the destination 24 more pixels. **Temporary width** shows
the original assigned width, sizing mode and trial value. **Reset width**
restores the mode and both limits. Width trials accept whole numbers from
0 to 65535.

Each player can have several temporary changes on one box. Selecting another
box, clearing the selection, hiding Runtime Inspector, disconnecting or
reloading discards them. Game calls take precedence even if they assign
the same value. For example, `setWidth` takes back the width alone,
`setConstraints` takes back both axes and `setPadding` takes back all four sides.
Only explicit edits and resets trigger an extra arrangement.

### Review a change in source

With the playground's `image` at a temporary width of 100, choose
**Apply to source…**. Review the 124 → 100 diff and confirm **Apply to
source**. The editor makes one undoable change in the buffer. Save and
rerun to use it in a fresh game. Reset only affects the current player.

This action needs a current map and a single inspected player. If a module
loads from a different build during a run, restart to refresh its source links.

The editor can replace existing numeric literals for fixed width, fixed height,
uniform padding and gap in a one-line local constructor with simple scalar
fields. An axis with explicit limits stays read-only. Every changed field
must qualify for the same diff. Mode changes, individual padding edges,
repeated sites, computed expressions, changed documents and ambiguous mappings
stay preview-only. The editor checks the built-in definition again before applying.

### Compare responsive layouts

Open [Moonpost](../../features/layout.md#run-moonpost) and run **Tua: Compare Layouts**
in a trusted workspace. It builds once, then runs a private copy in a fresh
LÖVE process per case. If a source file, project configuration or preview
input has unsaved edits, choose **Save and compare**, **Compare saved version**
or **Cancel**. A saved-only comparison flags the excluded edits.
Each read-only frame uses real fonts and actual drawing.
Dashed outlines link to the overflowing box paths. Expand the list below a
frame to compare positions and sizes. A visible text effect or custom draw
outside a box can still escape geometry checks.

To add cases to a project, copy the
[case list](https://github.com/Kyonru/tua-lang/blob/main/examples/framework/moonpost/tests/layout-preview.json)
and [scenario](https://github.com/Kyonru/tua-lang/blob/main/examples/framework/moonpost/tests/layout-preview.lua)
into `tests/`, outside the game source. Provide 2–8 entries with unique
lowercase IDs, dimensions from 64 to 2048, a locale and a scale from 0.5 to 4.
The Lua function receives the case and a loader for the emitted main module.
It applies the locale and font policy and returns the game, a retained root
and optional short names keyed by node. Use names with letters, digits,
hyphens or underscores. The runner calls `love.load`, `love.update(0)` and
`love.draw` once with audio disabled and a temporary configuration.
Arrange a visible tree of up to 512 nodes and 32 levels. Opening a file
or requesting completion never runs this code.

### Check for regressions

Repeat **Compare Layouts** in the same project to see changes from the
first capture in this editor session. The same panel updates in place.
Follow a changed case to see each affected box’s path, bounds and overflow
before and after the change. Switching comparison projects or reloading
the editor resets the baseline. For persistent evidence, use
the [Moonpost regression workflow](https://github.com/Kyonru/tua-lang/blob/main/examples/framework/moonpost/README.md#check-layout-regressions).
Compare on the same host, LÖVE version, fonts and renderer. Pixel changes
can come from rendering differences even when all bounds match.

### Match a moving or clipped box

The picker assumes window coordinates, with later children in front of
earlier ones. It can only see retained nodes. For example, a virtual
inventory has a grid node and no individual cell nodes.

If the game already tracks animated rectangles, return a `layoutPresentation`
table keyed by node from `main.tua`. Each entry can supply `bounds` and
`clip` as axis-aligned screen rectangles, plus a numeric `order` for overlapping
boxes. Higher values win. For repeated instances, provide a short `label` in the
entry, for example `{ label = "Player 2" }`. The source variable stays first.
Labels longer than 96 bytes are ignored. The default order is zero. Reuse the same rectangles
for drawing and update them as the game moves. See the
[playground's destination view](https://github.com/Kyonru/tua-lang/blob/main/examples/framework/layout-playground/src/main.tua).
Arbitrary drawing transforms and shader effects are invisible to the picker.

The editor samples up to 16 roots, 80 visible rows and 24 levels, with a
512-node traversal limit per sample or pick. Hidden roots release their
slots. Collapse unused branches to fit more rows in a sample. Picking searches
front to back. **Pick search limited** means some boxes were skipped, so an
unvisited box may have a higher draw order. Only the selected node sends
the full box details. Sampling never calls `arrange` or `Layout.inspect`. With **Layouts**
disabled at launch, the editor installs no layout hooks.

## Control updates {#control-updates}

| Action | Effect |
| --- | --- |
| Pause / Resume Inspector Updates | Freeze or resume the view; the game keeps running |
| Refresh Runtime Snapshot | Request one snapshot, including while paused |
| Disable Runtime Inspection | Disconnect; retain the last snapshot |
| Enable Runtime Inspection (plug icon) | Enable inspection for the next run |

Use **Configure Runtime Inspection** (gear) to choose categories and update
frequency. `tua.runtimeInspector.categories` accepts `ecs`, `states`, `signals`,
`pools`, `stores`, `inputs`, `behaviors`, `audio`, `dialogues`, `resources` and
`layouts`. All except `layouts` are selected by default when inspection is
enabled. Restart running games to apply category changes. An empty array
skips the shim entirely on new launches.

The Input category samples each Baton's active device, configured control
sources, post-deadzone values, directional pairs, and pointer position when
enabled. Values are sampled at the inspector interval, so one-frame press and
release edges may fall between snapshots. No input data is collected unless
runtime inspection is enabled for a development run.

The Behavior runners category samples active node paths after each runner tick
and keeps the latest 20 root results with step counts. A completed tree has no
active nodes; the history still shows its result. This is sampled runtime state,
not a trace of every node visited during a tick. The shim wraps runners only
in the temporary editor launcher and never changes packaged games.

The Audio systems category shows effective bus gains, voice counts, music
state, started/stolen/rejected totals, and up to 64 active cue records. The
source-linked **Open static Audio Workbench** action shows authored cues and
scenes separately. The inspector retains no LÖVE Source objects.

`tua.runtimeInspector.updateInterval` sets milliseconds between snapshots:
100–10,000, default 500 (twice per second). Changes apply to connected players
immediately and survive reconnects. Faster updates increase collection cost.
Pause and manual refresh still work at every interval.

Unexpected connection loss retries automatically; explicit Disable stops the
connection. Disabling an existing game leaves wrappers until that game exits.
Debugger pauses also pause snapshots.
Ended or disconnected players retain their last data with a status and age.

## Causal traces in the Runtime Inspector {#causal-traces-in-the-runtime-inspector}

To answer “which attack created this effect, and why was it suppressed?”, opt a
normal store into the **Causal trace** presentation by adding
`inspectionKind = "causal-trace/v1"` to its state. Enable runtime inspection and
its Stores category, then expand that store. This is a presentation convention,
not a new runtime dependency or automatic gameplay event recorder.

The state contains `epoch` (increment on reset), `enabled`, `overwritten`, and
an `events` array. Each event supplies nonnegative integer `sequence` and
`parentId` (zero means no parent), positive integer `attackId` and `rootId`,
and optional `phase`, `reason`, `sourceKind`, `sourceId`, `targetId` and `value`.
`phase = "suppressed"` highlights a rejected trigger. Grouping follows only
these recorded root/parent relationships. It does not infer damage or causality
from source code or event order. The existing creation-site action still opens
the store's source; the raw fields remain available underneath the trace.

Optional `stats` is an array of provenance strings, with `statRootId` and
`weaponId` identifying that snapshot's root and source. Keep this evidence
bounded and copy scalars; do not retain pooled attacks or ECS component tables.
See the runnable store example in `examples/features/src/store.tua`.

The view uses native VS Code tree controls, keyboard navigation, theme icons and
high-contrast support. Pause, refresh, session selection and ended/stale snapshot
labels remain the existing inspector controls.

At most 128 events and 32 stat
lines are presented. Parent traversal is bounded to 16 nodes. Missing parents,
conflicting evidence, cycles, retention overwrites and invalid/omitted entries
are labeled explicitly; the runtime transport's existing sampling limits still
apply. An absent event is not proof that it never occurred.

Disable tracing in
the game to avoid producing diagnostic events; disabling the inspector alone
does not change gameplay or stop a game's own recorder.
