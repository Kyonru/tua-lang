---
icon: lucide/layout-dashboard
---

# F8 · Headless layout helpers

**Proposed for 1.1.0 or later.** This is the implementation plan for
[F8 on the framework roadmap](../framework-beyond-1.0.md#f8-headless-layout-helpers).
Tua implements [F8.1–F8.19](../../features/layout.md), from rectangles to animated hands, directional navigation and layout inspection.
The editor integration is [opt-in](../../tooling/debugging/inspector.md#inspect-layouts).
The [developer experience audit](audit.md) informs the
[F8.12–F8.19 milestones](#developer-experience).

Let a game describe where things belong and draw them however it likes.
The first useful result should be a centered pause panel that stays centered
after a resize. The same geometry should scale to a localized dialogue menu
or a hand of cards that spreads around the hovered card.

Use the [design reference](design.md) for the proposed API,
worked examples and decisions to test. Track implementation and evidence here.

## How a game would use Layout

| Task | What the developer does | What Layout returns |
| --- | --- | --- |
| [Position a panel](design.md#rectangles) | Inset the available area and center a fixed size | A reusable rectangle with drawing coordinates |
| [Build a menu](design.md#containers) | Compose rows and columns once, keep references to the parts and arrange them inside a viewport | Updated bounds for each part |
| [Draw a large inventory](design.md#direct) | Ask for the visible range, then request each cell by index | Cell bounds without an object per inventory item |
| [Animate a hand](design.md#animation) | Supply an ordered hand, an arc and the selected card | Target positions, rotations and pivots |

`Layout` is an opt-in built-in with typed completion, hover and an explicit
Lua import. A single rectangle needs no scene, root object or update loop.
Games can compose a tree with ordinary functions and typed references,
without string lookups or global registration.

Keep the core usable without graphics. The game owns drawing, fonts, input,
selection, animation timing and resource lifetimes. Defer widgets, themes,
markup, a visual authoring editor and a full CSS implementation.

## Milestones

Start with a small Lua prototype. Use the same geometry rules for direct
queries and retained trees. Compare both with handwritten positioning before
committing to a public API or considering a native dependency.

### F8.1 · Position one panel {#f8-1}

See the [rectangle guide](../../features/layout.md) and
[resizable pause panel](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/layout.tua).
The runtime suite checks bounds and output reuse. CLI and editor tests cover
typing, emitted Lua, completion and hover.

- [x] Define rectangles in logical units with a top-left origin, width and
  height. Cover insets, alignment, centering, splitting, containment and
  unpacking coordinates directly into LÖVE drawing calls.
- [x] Support reusable outputs. Document which operations mutate a rectangle
  and how long a returned result stays valid.
- [x] Center a pause panel inside a caller-supplied safe area. Resize it and
  test empty areas, excessive insets and adjacent rectangles. A shared edge
  should belong to exactly one rectangle.

### F8.2 · Compose a responsive HUD {#f8-2}

Use the [sizing rules and worked toolbar](design.md#sizing)
to test fixed, measured and flexible children together.

- [x] Add rows, columns, anchored stacks, padding, gaps and alignment.
  Keep references stable when siblings are inserted, removed or reordered.
- [x] Start with fixed sizes, content fit and weighted fill, bounded by
  minimums and maximums. Resolve fixed and fitted content first, then divide
  the remaining space among flexible children. Redistribute unused shares
  when a child reaches its maximum.
- [x] Report overflow when minimums cannot fit. Never produce negative
  dimensions. Test long labels, hidden children and narrow viewports.
  Evaluate percentages and aspect ratios separately, including a percentage
  inside a parent whose size depends on its children.

The [Beacon Run HUD](https://github.com/Kyonru/tua-lang/blob/main/examples/games/beacon-run/src/hud_layout.tua)
anchors two rows with flexible space between the controls. All 102 frames
of the 800 × 480 native replay matched the original hand-positioned version
byte for byte. The packaged smoke test also checks 960 × 540 and reports
overflow at 640 × 360. The game's canvas remains fixed at 800 × 480.

Use a child's `anchor` inside a stack and the parent's padding for offsets.
Defer percentages and aspect ratios. The HUD uses fixed, fitted and flexible
dimensions without either. A percentage of a parent sized by that same child
would have no independent base. For a sprite with a known width, the game
can calculate its height directly. Revisit these cases when a concrete
example needs additional sizing rules.

### F8.3 · Reuse unchanged geometry {#f8-3}

See [cache behavior and counters](../../features/layout.md#reuse-unchanged-layouts) and
the [benchmark results](#f83-measurements).

- [x] Make arranging the same tree every frame cheap. Track changes to
  children, constraints and measured content through typed updates. Provide
  explicit invalidation for external data such as a custom font cache.
- [x] Revisit dependent parents and siblings when a child's size changes.
  Skip clean branches with unchanged constraints. A tint change or visual
  offset alone should cause no layout work.
- [x] Compare every incremental result with a fresh calculation through
  scripted resizes, edits, reparenting and removal. Record the first
  [performance baseline](#performance) before adding more containers.

### F8.4 · Measure localized dialogue {#f8-4}

See [measured text](../../features/layout.md#measure-wrapped-text) and the
[translated choice example](design.md#measurement).
The [showcase recording test](https://github.com/Kyonru/tua-lang/blob/main/examples/dialogue/showcase/tests/layout.lua)
checks that 120 draws leave choices stationary with no further font measurements.
The rich replay resizes and switches to French mid-line.

- [x] Give a leaf a measurement callback that receives available space.
  Offer an optional LÖVE font adapter and allow custom text or sprite metrics.
  Reuse measurements until content, font metrics or relevant constraints change.
- [x] Use the [dialogue showcase presenter](https://github.com/Kyonru/tua-lang/blob/main/examples/dialogue/showcase/src/presenter.tua)
  to test wrapped choices, per-choice fonts and the extra reason shown for a
  disabled choice. Make the measured bounds available to the drawing code.
- [x] Switch languages and resize during [text reveal](../../features/dialogue/presentation.md).
  Measure the full line once per change. Revealing more characters should
  leave the choices stationary and trigger no new measurements.

### F8.5 · Lay out only the inventory cells in view {#f8-5}

See the [grid and wrapping guide](../../features/layout.md#scroll-an-inventory),
[playable mineral cabinet](https://github.com/Kyonru/tua-lang/tree/main/examples/framework/inventory)
and [scroll measurements](#f85-measurements).

- [x] Add uniform grids, wrapping groups, content extents, scroll limits
  and a query for the smallest offset that reveals a chosen item.
  The game decides when and how to scroll.
- [x] Provide constant-time index-to-cell and point-to-index queries for a
  uniform grid. Gaps and empty cells in a partial final row must return no item.
- [x] Compare direct and retained cell bounds. Exercise 10,000 items with
  only visible cells materialized. Verify first and last rows, a changing
  column count and a focused dialogue choice taller than its viewport.

### F8.6 · Arrange cards and radial menus {#f8-6}

See the [fan and arc guide](../../features/layout.md#fan-out-a-hand-of-cards) and
[Night Passage](https://github.com/Kyonru/tua-lang/tree/main/examples/framework/night-passage).
Its LÖVE replay covers a stationary pointer, overlapping cards,
dragging, keyboard reordering, all six sectors and a resize from 1100 × 720
to 720 × 680.

- [x] Compute arc and fan positions, angles and pivots for individual indices
  or a retained group. Define angle units, direction and endpoint spacing for
  open arcs and closed wheels.
- [x] Build a card table and radial ability wheel. Cover empty and single-item
  groups, uneven counts, a full circle and a hand wider than its panel.
- [x] Spread the neighboring cards around the selected card. Preserve card
  identity across reorderings and verify that a stationary pointer does not
  cause selection to oscillate as the hand opens.

### F8.7 · Animate without fighting layout {#f8-7}

See [Animate a layout](../../features/layout.md#animate-a-layout) and the
[headless screen test](https://github.com/Kyonru/tua-lang/blob/main/examples/framework/night-passage/tests/presentation.lua).
Night Passage uses a shared spring for all seven cards and a private tween
group for the wheel. The 132-frame native replay changes direction halfway
through a resize and picks moving items. The headless test closes the screen
during both transitions at 30, 60, 120 and 144 Hz.
[Update measurements](#f87-measurements) exclude drawing.

- [x] Keep target geometry separate from the transform currently drawn.
  Let games apply targets immediately or drive presentation with existing
  [Tween](../../features/tweening.md) groups or [Motion](../../features/motion/index.md) springs.
  Avoid allocating an animator per child.
- [x] Animate a panel and its children, then resize or reverse the transition
  halfway through. Retarget from the visible pose without snapping. Check
  scene teardown while the animation is active.

### F8.8 · Pick visible items and navigate by direction {#f8-8}

Use the [interaction examples](design.md#interaction) to
separate geometric queries from the game's selection policy.

- [x] Convert the pointer once with [Shöve](../../features/shove.md) when applicable.
  Ignore letterbox bars. Test the presented transform, including parent
  transforms, pivots, scale and rotation. Respect ancestor clips and pick
  the topmost eligible item in the game's drawing order.
- [x] Check overlapping cards and a clipped, scrolling choice list during
  animation. Evaluate whether Shöve layers and explicit order cover the
  examples before adding a layer helper.
- [x] Offer directional neighbor queries with deterministic ties, eligibility
  filters and explicit overrides. Use [Input](../../features/input.md) to demonstrate
  keyboard and controller navigation. The game owns focus, modal boundaries
  and activation. Test a sparse grid and removal of the focused item.

[Picking](../../features/layout.md#pick-a-visible-item) follows the last drawn pose.
Night Passage tests the raised card first. The dialogue showcase picks
visible replies during wheel scrolling and blocks input behind overlays.
Shöve layers separate the HUD, and the games already know the draw order
and modal boundaries. These cases need no additional layer helper.

[Navigation](../../features/layout.md#navigate-by-direction) uses transformed centers
for arbitrary targets and row arithmetic for grids. The inventory checks
mouse, keyboard and simulated D-pad transitions. Native replays cover
the hand, inventory, clipped replies and Shöve viewport edges.

### F8.9 · Explain unexpected geometry {#f8-9}

Start with the [sample inspection readout](design.md#debugging).

- [x] Provide optional debug drawing for bounds, padding, gaps, anchors,
  clips, overflow and current versus target positions. Highlight recalculated
  elements and show measurement counts.
- [x] In a layout playground, deliberately overflow a panel. A developer
  should be able to identify the child, its requested size, the available
  space and the limiting constraint without adding print statements.
- [x] Evaluate opt-in runtime inspector sampling separately. Label live
  values clearly and verify that disabled debugging performs no traversal
  or snapshot allocation.

The [layout playground](../../features/layout.md#inspect-a-layout) labels live geometry
and shows a 260 px minimum competing for 196 px of available space. Guides
use the same inspection pass that places the card. The native replay covers
the 64 px overflow, a clipped click, selection, animation, invalidation,
resizing and the switch to ordinary arrangement.

**Sampling decision.** Keep the full report in the game. The VS Code
[Live Runtime Inspector](../../tooling/debugging/inspector.md) samples bounded state.
A full inspection walks every visible retained node, copies geometry and
keeps live references. The [measured cost](#f89-measurements) makes that a
poor default for a polling transport. [F8.11](#f8-11) adds on-demand
inspection of selected nodes after the game arranges them.

### F8.10 · Qualify the complete workflow {#f8-10}

Use the [example catalogue](design.md#examples) to choose
scenarios and the [integration table](design.md#integration)
to check which helpers each one needs.

- [x] Use **one layout tree** in a playable workshop for the HUD, pause
  panel, inventory, dialogue choices and card hand. Keep all drawing in
  game code. Replay resize, locale change, scrolling, card hover and panel
  animation. Check drawn bounds and hit results at intermediate frames.
- [x] Verify implicit use, explicit imports, local shadowing, project module
  replacement and omission from unused builds. Check type errors, completion,
  hover, signature help and navigation. Exercise emitted Lua headlessly and
  run the workshop in stock LÖVE.
- [x] Publish a small runnable feature example, a guide starting with one
  panel and a reference covering sizing, invalidation, ownership, transforms
  and limits. Include the measured tradeoffs of direct and retained layouts.

**Evidence.** [Moonpost](../../features/layout.md#run-moonpost) uses a single stack
for all five parts of the screen. The [headless test](https://github.com/Kyonru/tua-lang/blob/main/examples/framework/moonpost/tests/board.lua)
checks four viewport sizes, 60 unchanged frames per size, all 48 stamp
positions and both languages on emitted Lua. The [90-frame replay](https://github.com/Kyonru/tua-lang/blob/main/examples/framework/moonpost/tests/replay.lua)
on LÖVE 11.5 clicks a moving card, a scrolling grid cell and a moving
pause button at coordinates recorded during drawing. It also changes the
window size and language, reverses the pause animation, delivers all three
letters and restarts the route.

The [CLI tests](https://github.com/Kyonru/tua-lang/blob/main/crates/tua-cli/tests/layout.rs)
exercise module selection and emitted behavior. The [language server tests](https://github.com/Kyonru/tua-lang/blob/main/crates/tua-lsp/src/server/tests/layout.rs)
check completion, hover, signature help and definition targets. Built-in
members open their declaring record. A local table named `Layout` still
opens its own source. See the [cost comparison](#f810-measurements).

### F8.11 · Inspect live layouts from the editor {#f8-11}

[Layouts in the Runtime Inspector](../../tooling/debugging/inspector.md#inspect-layouts)
is opt-in. The temporary LÖVE launcher handles picking, highlighting and
sampling. Standard builds use the unchanged Layout runtime.

- [x] Browse a live hierarchy of layout roots and children. Load branches
  on expansion and label sampled values with their frame or capture time.
- [x] Select a node in the tree to highlight it in the game. In picker mode,
  click a visible element in the game to select its tree row. Respect clips,
  draw order and animated positions when the game supplies them. Distinguish
  a layout target from its presented bounds.
- [x] Show a box model with bounds, padding, gaps, anchors and clipping.
  Compare requested, available and actual sizes with minimums, maximums
  and measurement counts. For overflow, identify the limiting constraint,
  the affected axis and how much space is missing.
- [x] Jump to the node's declaration when a source mapping is available.
  Clear stale selections and highlights on removal, reload or disconnect.
- [x] Sample only the selected node and requested branches with bounded
  payloads. Reading a sample must never arrange the tree or change its
  counters. Verify zero inspection traversal and snapshot allocation when
  disabled, and keep editor instrumentation out of release builds.

**Acceptance test.** Run the [playground](../../features/layout.md#inspect-a-layout)
with its own guides off. Pick **Destination** from the game, confirm the
editor explains the 260 px minimum, 196 px available and 64 px overflow,
then jump to its declaration. Widen the card to 432 px and verify the next
sample clears the warning. Repeat with inspection disabled to check that
the game receives normal input and does no inspection work.

**Evidence.** The [native replay](https://github.com/Kyonru/tua-lang/blob/main/editors/vscode/scripts/layout-inspector-e2e.js)
checks branch requests, picking with the guides off, source mapping, the
64 px shortfall and recovery. A VSCodium development host opened the correct
source line from the picked row. The [fixture](https://github.com/Kyonru/tua-lang/blob/main/editors/vscode/test/fixtures/layout-inspector.lua)
covers draw order, clips, input suppression, removal and a 1,000-child
column. With the category off, no layout sampler or constructor wrapper
loads. The ordinary 60-frame playground replay passed and its guide
frame matched the original capture byte for byte.

## Developer experience

**Implemented.** The [audit](audit.md)
records the starting point. Try the [inspector workflow](../../tooling/debugging/inspector.md#inspect-layouts)
and the [comparison cases](../../tooling/debugging/inspector.md#compare-responsive-layouts).
Width trials and literal edits are intentionally narrow. Testing on
lower-power hardware and with screen readers remains open.

### F8.12 · Explain sizing and keep source links accurate {#f8-12}

**Essential · Layout runtime and Runtime Inspector**

- [x] Distinguish required content, preferred size, assigned bounds and
  available space. Report the limiting constraint and the affected axis.
  Keep the calculation shared, read-only and bounded to the sampled nodes.
- [x] Show virtual counts and scroll extent separately from child count.
  Distinguish local overflow from a descendant's failed fit. Preserve
  `arrange` semantics and avoid materializing virtual cells.
- [x] Track the source version used for a run. Remap unambiguous edits
  and flag stale locations when the declaration cannot be identified.

**Verify** the playground's 368 px card needs 432 px, its 64 px warning
clears at that width, and inserting a line above the box never opens its
sibling. Test a measured fill box, fixed height, weighted siblings and
a 10,000-item inventory with a genuinely overflowing footer.

### F8.13 · Launch and inspect from source {#f8-13}

**Essential · VS Code extension and language server**

- [x] Offer **Run with Layout Inspector** for one session. Preserve user
  settings, reveal the group and explain when a restart is required.
  Distinguish disabled inspection, an unarranged tree and rectangles alone.
- [x] Offer **Inspect in running game** for compiler-confirmed constructors.
  Locate collapsed nodes with bounded requests and let the developer
  choose between repeated instances or players.

**Verify** a fresh profile can launch the playground, select a box from
source, pick it in game and return to the declaration. Test a shadowing
local, an unavailable player and a disconnected session.

### F8.14 · Catch mistakes while authoring {#f8-14}

**Essential · Shared analysis, language server and editor**

- [x] Diagnose misspelled and unsupported keys and contradictory literal
  options on confirmed built-ins. Offer targeted fixes such as `widht`
  to `width` and `spacing` to `gap`.
- [x] Explain fit, fill, fixed dimensions and the reset behavior of
  `setConstraints` in hover examples. Add optional snippets for the
  [common layout tasks](audit.md#show-the-consequences-of-an-edit).

**Verify** CLI and editor diagnostics agree for every audit probe. Preserve
shared records, dynamic inputs, project replacements and lexical shadows.

### F8.15 · Visualize the box model {#f8-15}

**High · Runtime Inspector and development overlay**

- [x] Keep the hierarchy navigable. Prioritize the cause, source action
  and box model. Collapse duplicate bounds and secondary counters.
- [x] Toggle guides for parent slots, bounds, padding, gaps, anchors,
  clips, overflow and presented positions. Show translated Moonpost
  panels using the game's actual presentation data.

**Verify** selection during animation, clipped controls, keyboard navigation,
high contrast and a 300 px sidebar. Sampling must leave layout counters intact.

### F8.16 · Evaluate names and partial updates {#f8-16}

**High · Layout API and editor**

- [x] Infer names from source first. Try optional debug labels for dynamic
  instances that share a constructor.
- [x] Prototype `setWidth`, `setHeight`, `setGap` and `setPadding` in a
  responsive HUD. Keep the existing full replacement behavior of
  `setConstraints` and document the distinction.

**Verify** a width-only edit preserves height and unrelated branches.
Compare allocation and measurement counts with the existing API. Keep
inspector-only metadata out of ordinary game builds.

**Measurement.** Run `benchmarks/layout-updates.lua` from the root.
On the development Mac with LÖVE's LuaJIT, 10,000 alternating widths after
200 warmup edits produced 20,000 measurement visits with either API.
The unchanged label needed no more callbacks. With garbage collection
stopped, fresh replacement tables grew the heap by 1,110 KiB and
`setWidth` by 0.74 KiB in this run. This measures heap growth, not exact
allocation counts. Reusing a constraints table also avoids a table per edit.

### F8.17 · Compare responsive layouts and locales {#f8-17}

**High · Editor previews and native replay tools**

- [x] Start with two read-only captures of the same scene at different
  viewport sizes. Add locale and font-scale comparisons with per-view
  overflow markers and a path to the affected node.
- [x] Use explicitly launched, isolated development scenarios and real
  runtime text measurement. Keep static source assistance independent.

**Verify** a wide and narrow localized dialogue, a longer translation
and a font change. Opening a source file alone must never run project code.

### F8.18 · Try temporary property changes {#f8-18}

**Medium · Development runtime and inspector**

- [x] Start with one dimension on a selected node. Display the original
  value, temporary override and **Reset**. Evaluate limits, padding, gaps,
  alignment, fill weight and visibility once reset works reliably.

**Verify** reset, reload and disconnect discard overrides without writing
source. Confirm ordinary releases contain no editing hooks.

**Scope decision.** Keep width trials as the first supported property.
Limits and fill weights require a mode-aware reset. Padding has four sides
and changes text wrapping. Gap and alignment affect multiple siblings.
Visibility needs a reset control outside the hidden subtree. Keep these
as follow-ups until each has a clear recovery path.

### F8.19 · Apply reviewed edits and check visual regressions {#f8-19}

**Medium · Editor workspace edits and replay tools**

- [x] Offer **Apply to source** only for unambiguous literals with a
  current source mapping. Preview the diff and support normal editor undo.
- [x] Compare reproducible captures across the viewport and locale cases
  from [F8.17](#f8-17). Retain evidence of changed bounds and visuals.

**Verify** applying and undoing one literal edit. Reject stale mappings,
computed expressions and ambiguous instances. Detect a deliberate layout
regression and confirm restoring the original clears the comparison.

**Evidence.** A fresh high-contrast VS Code development host applied
`image` width 124 → 100 and undid the edit. In an isolated Moonpost replay,
changing the note cap from 460 to 370 changed bounds and pixels only in
the wide case. Restoring 460 cleared the comparison in all four cases.

### First-use checks

Two agents independently tried the workflows below. These automated
simulations identify obstacles that can be reproduced. They do not
measure how quickly people learn the tools.

- **Build a HUD from scratch.** In a fresh project, a label needed 20 px
  more than a 144 px row could give it. The learner switched to a flexible
  width with an 80 px minimum, invalidated the text and checked that it
  wrapped. A contradictory fixed width and minimum only failed at runtime.
  The checker now flags that literal combination before launch. The guide
  includes a headless run command and explains how to read sizing details.
- **Find and fix a layout problem.** In a fresh VS Code profile, the
  learner picked Pine Ridge, widened the card, followed its creation site
  after moving the declaration, then tried, applied and undid an image
  width change. In a short sidebar the cause fell below the visible rows.
  The selected row now shows the shortfall. Repeated Moonpost comparisons
  reuse one panel and link changed cases to the affected boxes.

## Performance checks {#performance}

Repeat measurements as each milestone lands. Use identical content, viewport
changes and output checks for handwritten rectangles, direct helpers and
retained layouts. Report layout time separately from drawing and frame time.

| Workload | Evidence to collect |
| --- | --- |
| Build and first arrangement | Construction time, first calculation, retained memory and node count |
| Unchanged HUD and moving panel | Time per frame, visited nodes, measurements and allocations after warmup |
| One changed label | Remeasured leaves, affected branches and time compared with a full recalculation |
| Resize or switch language | Worst frames, overflow and agreement with fresh bounds |
| Scroll a large inventory | Visible versus total cells, lookup time and memory as item count grows |

Test small menus and large trees on LuaJIT. Record hardware, runtime, JIT
settings, warmup, sample count, median and 95th percentile. Verify display
and interaction on a lower-power target. Report any unmeasured costs explicitly.
Stable heap size alone does not establish zero allocations.

Aim for **zero repeat measurements, geometry recalculations and temporary
layout allocations** on unchanged frames after warmup. Record any misses
and their cost before deciding whether the added convenience is worth it.

### F8.3 measurements {#f83-measurements}

Run `luajit benchmarks/layout.lua` from the project root, or use `lua` for
an interpreter run. The [benchmark](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/layout.lua)
builds a column with 4 or 256 toolbars, each containing three boxes. It
checks the same output against hand-positioned rectangles and direct
`rect:split` calls. Both alternatives track input changes manually.

Local run on Apple M3 Max, macOS arm64, LÖVE's LuaJIT 2.1.1700008891.
JIT compilation was enabled for the workload and disabled for the driver
loop to prevent hoisting repeated calls. Each cell shows **median / p95 CPU
microseconds per update** over 51 batch averages after 200 warmup calls.
Batches contained 1,000 updates for 17 nodes and 200 for 1,025 nodes.
These timings include input updates and exclude rendering.

| Approach | Size | Unchanged | One label | Width change |
| --- | ---: | ---: | ---: | ---: |
| F8.2 full calculation | 17 | 1.301 / 1.331 | 1.282 / 1.311 | 1.293 / 1.317 |
| F8.3 cached tree | 17 | 0.115 / 0.116 | 0.521 / 0.564 | 0.703 / 0.721 |
| F8.2 full calculation | 1,025 | 99.750 / 100.370 | 99.410 / 102.375 | 98.915 / 103.020 |
| F8.3 cached tree | 1,025 | 0.110 / 0.115 | 0.515 / 0.520 | 43.055 / 43.580 |
| Direct rectangle helpers | 256 rows | 0.030 / 0.035 | 0.210 / 0.215 | 8.525 / 8.565 |
| Hand-positioned | 256 rows | 0.030 / 0.035 | 0.100 / 0.100 | 3.770 / 3.800 |

An unchanged tree visited only the root. The label edit visited five nodes,
measured three and arranged three at both sizes. Changing the width of all
256 rows visited 1,025 nodes and placed 769 without remeasuring content.
The warm heap check with collection stopped reported 0.00 bytes per update.
Native allocation counts and lower-power hardware remain unmeasured.

The large cached tree cost 875 µs to construct and 91 µs to arrange initially
at the median, retaining about 1,088 KiB. The earlier tree took 638 µs and
103 µs respectively, retaining about 1,090 KiB. Direct helpers took 80 µs
and 9 µs, retaining 163 KiB. Build a tree once and keep it. Use direct
geometry for repeated cells where the game already knows their dimensions.

The permanent regression compares bounds, overflow and fit with fresh trees
through 500 deterministic edit batches. A longer local run passed 50,000
batches. The saved F8.2 and F8.3 runtime SHA-256 prefixes were `80955d0c8242`
and `55edebafd9c9`. The benchmark prefix was `71609b092fa7`.

### F8.5 measurements {#f85-measurements}

Run `luajit benchmarks/layout-grid.lua` from the repository root. The
[benchmark](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/layout-grid.lua)
uses a 648 × 510 viewport, seven columns, 84 × 86 cells and a gap of 10.
Each scroll computes the visible range, writes each visible cell into one
reused rectangle and queries a pointer. No draw calls run. All three sizes
visited at most 49 cells.

| Items | Median / p95 CPU per scroll | Approximate Lua heap per grid |
| ---: | ---: | ---: |
| 100 | 0.686 / 0.766 µs | 2.41 KiB |
| 10,000 | 0.688 / 0.730 µs | 1.95 KiB |
| 1,000,000 | 0.698 / 0.720 µs | 1.95 KiB |

Local Apple M3 Max, macOS arm64, LÖVE LuaJIT 2.1.1700008891. JIT enabled
except for the driver loop. Each result uses 51 batches of 500 scrolls after
200 warmup calls. Heap estimates average 128 grids with collection before
and after construction. Warm heap growth with collection stopped measured
0.00 bytes per scroll. This excludes native allocations, rendering and
lower-power devices. Runtime and benchmark SHA-256 prefixes were
`d420769d357f` and `e364897627e3`.

### F8.7 measurements {#f87-measurements}

Build [Night Passage](https://github.com/Kyonru/tua-lang/tree/main/examples/framework/night-passage)
first. Run `luajit benchmarks/layout-motion.lua` from the repository root.
The [benchmark](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/layout-motion.lua)
updates the emitted presentation at a simulated 60 Hz, then reads one card
and the wheel offset. Each active workload changes its target every 12 ticks.
Times include arranging the tree on a change. Across 60 additional updates
with fixed targets, layout measured and arranged zero nodes.

| Workload | Median / p95 CPU per tick | Observed Lua heap growth per tick |
| --- | ---: | ---: |
| Resting hand | 0.052 / 0.054 µs | 0.00 B |
| Alternate focus between two cards | 0.241 / 0.258 µs | 0.00 B |
| Alternate between 840 and 1100 units wide | 0.322 / 0.395 µs | 84.60 B |

Each resize starts one new panel tween. Local Apple M3 Max, macOS arm64,
LÖVE LuaJIT 2.1.1700008891, JIT enabled except for the driver loop. Each row
uses 51 batches of 1,200 ticks after 1,200 warmup ticks. Heap growth was
sampled over a separate batch with collection stopped. This excludes input,
canvas recreation, native allocations, rendering and lower-power hardware.
Benchmark and emitted presentation SHA-256 prefixes were `038797aedc0d` and
`4273f8336df3`.

### F8.9 measurements {#f89-measurements}

Run `luajit benchmarks/layout-inspect.lua` from the repository root. This
[benchmark](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/layout-inspect.lua)
uses one wrap and 1,000 retained children. Each arrangement hits the cache
and visits only the root. Inspection then copies all 1,001 visible entries.

| Pass | Median / p95 CPU | Median Lua heap growth |
| --- | ---: | ---: |
| Cached arrangement | 0.022 / 0.022 µs | 0 B |
| Inspect the cached tree | 173.625 / 187.875 µs | 1,290,104 B |
| Cached arrangement after inspection | 0.021 / 0.022 µs | 0 B |

Local Apple M3 Max, macOS arm64, LÖVE LuaJIT 2.1.1700008891. The driver
loop runs interpreted. Each case warms up for 100 passes, then runs 31
batches of 100,000 ordinary passes or eight inspection passes. Collection
stops during each batch. Measurements include the loop and assertions and
exclude rendering, native allocations, transport and collection time.
Runtime and benchmark SHA-256 prefixes were `bacd251bf21c` and `b8b67128d5b5`.

### F8.10 measurements {#f810-measurements}

Repeat of the [F8.3 benchmark](#f83-measurements) on Apple M3 Max, macOS
arm64 and LuaJIT 2.1.1700008891 with the JIT enabled for layout. Each cell
shows median / p95 CPU microseconds per update over 51 batches of 200
updates after 200 warmups. Each approach positions the same 256 toolbars.

| Approach | Unchanged | One label | Width change | Retained memory |
| --- | ---: | ---: | ---: | ---: |
| Hand-positioned | 0.020 / 0.030 | 0.070 / 0.085 | 2.735 / 2.860 | 163 KiB |
| Reused rectangles | 0.020 / 0.025 | 0.150 / 0.160 | 6.150 / 6.895 | 163 KiB |
| Cached tree | 0.070 / 0.075 | 0.315 / 0.340 | 33.765 / 36.175 | 1,088 KiB |

A width change visited all 1,025 nodes. A single label change visited five
and measured three. Unchanged updates visited only the root. The separate
GC-stopped batch measured 0 B/update for all three approaches. These
measurements exclude rendering and the game's input and animation code.
Lower-power hardware remains untested.

## Design references

- [Flutter Inspector](https://docs.flutter.dev/tools/devtools/inspector)
  for selecting a node and reading its constraints, and [Chrome DevTools](https://developer.chrome.com/docs/devtools/css/flexbox)
  for toggling spacing guides on the running layout.

- [SUIT layouts](https://suit.readthedocs.io/en/latest/layout.html) and
  [libGDX Table](https://libgdx.com/wiki/graphics/2d/scene2d/table) for
  drawing from calculated bounds, spacing and visual debugging.
- [Yoga incremental layout](https://www.yogalayout.dev/docs/advanced/incremental-layout)
  and [external measurement](https://www.yogalayout.dev/docs/advanced/external-layout-systems)
  for deciding when to revisit a subtree or remeasure content.
- [Clay](https://github.com/nicbarker/clay) and
  [Godot containers](https://docs.godotengine.org/en/stable/tutorials/ui/gui_containers.html)
  for composing sizing rules and defining who controls child geometry.
