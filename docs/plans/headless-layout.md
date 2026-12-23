---
icon: lucide/layout-dashboard
---

# F8 · Headless layout helpers

**Proposed for 1.1.0 or later.** This is the implementation plan for
[F8 on the framework roadmap](framework-beyond-1.0.md#f8-headless-layout-helpers).
[F8.1 rectangles](../layout.md) are implemented on the feature branch.
The remaining milestones, sizing rules and performance targets are proposals.

Let a game describe where things belong and draw them however it likes.
The first useful result should be a centered pause panel that stays centered
after a resize. The same geometry should scale to a localized dialogue menu
or a hand of cards that spreads around the hovered card.

Use the [design reference](headless-layout-design.md) for the proposed API,
worked examples and decisions to test. Track implementation and evidence here.

## How a game would use Layout

| Task | What the developer does | What Layout returns |
| --- | --- | --- |
| [Position a panel](headless-layout-design.md#rectangles) | Inset the available area and center a fixed size | A reusable rectangle with drawing coordinates |
| [Build a menu](headless-layout-design.md#containers) | Compose rows and columns once, keep references to the parts and arrange them inside a viewport | Updated bounds for each part |
| [Draw a large inventory](headless-layout-design.md#direct) | Ask for the visible range, then request each cell by index | Cell bounds without an object per inventory item |
| [Animate a hand](headless-layout-design.md#animation) | Supply an ordered hand, an arc and the selected card | Target positions, rotations and pivots |

Propose an opt-in `Layout` built-in with typed completion, hover and ordinary
Lua imports. A single rectangle should need no scene, root object or update
loop. A game that needs a tree should be able to compose it with ordinary
functions and typed references, without string lookups or global registration.

Keep the core usable without graphics. The game owns drawing, fonts, input,
selection, animation timing and resource lifetimes. Defer widgets, themes,
markup, a visual authoring editor and a full CSS implementation.

## Milestones

Start with a small Lua prototype. Use the same geometry rules for direct
queries and retained trees. Compare both with handwritten positioning before
committing to a public API or considering a native dependency.

### F8.1 · Position one panel {#f8-1}

See the [rectangle guide](../layout.md) and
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

Use the [sizing rules and worked toolbar](headless-layout-design.md#sizing)
to test fixed, measured and flexible children together.

- [ ] Add rows, columns, anchored stacks, padding, gaps and alignment.
  Keep references stable when siblings are inserted, removed or reordered.
- [ ] Start with fixed sizes, content fit and weighted fill, bounded by
  minimums and maximums. Resolve fixed and fitted content first, then divide
  the remaining space among flexible children. Redistribute unused shares
  when a child reaches its maximum.
- [ ] Report overflow when minimums cannot fit. Never produce negative
  dimensions. Test long labels, hidden children and narrow viewports.
  Evaluate percentages and aspect ratios separately, including a percentage
  inside a parent whose size depends on its children.

Recreate the [Beacon Run HUD](https://github.com/Kyonru/tua-lang/blob/main/examples/games/beacon-run/src/deck.tua)
with a flexible middle area and anchored controls. Preserve the game's artwork.
Compare the result with direct positioning at the original resolution.

### F8.3 · Reuse unchanged geometry {#f8-3}

Check [which changes require new geometry](headless-layout-design.md#updates)
before optimizing any individual container.

- [ ] Make arranging the same tree every frame cheap. Track changes to
  children, constraints and measured content through typed updates. Provide
  explicit invalidation for external data such as a custom font cache.
- [ ] Revisit dependent parents and siblings when a child's size changes.
  Skip clean branches with unchanged constraints. A tint change or visual
  offset alone should cause no layout work.
- [ ] Compare every incremental result with a fresh calculation through
  scripted resizes, edits, reparenting and removal. Record the first
  [performance baseline](#performance) before adding more containers.

### F8.4 · Measure localized dialogue {#f8-4}

Follow the [translated choice example](headless-layout-design.md#measurement)
from text measurement through scrolling and reveal.

- [ ] Give a leaf a measurement callback that receives available space.
  Offer an optional LÖVE font adapter and allow custom text or sprite metrics.
  Reuse measurements until content, font metrics or relevant constraints change.
- [ ] Use the [dialogue showcase presenter](https://github.com/Kyonru/tua-lang/blob/main/examples/dialogue/showcase/src/presenter.tua)
  to test wrapped choices, per-choice fonts and the extra reason shown for a
  disabled choice. Make the measured bounds available to the drawing code.
- [ ] Switch languages and resize during [text reveal](../dialogue/presentation.md).
  Measure the full line once per change. Revealing more characters should
  leave the choices stationary and trigger no new measurements.

### F8.5 · Lay out only the inventory cells in view {#f8-5}

- [ ] Add uniform grids, wrapping groups, content extents, scroll limits
  and a query for the smallest offset that reveals a chosen item.
  The game decides when and how to scroll.
- [ ] Provide constant-time index-to-cell and point-to-index queries for a
  uniform grid. Gaps and empty cells in a partial final row must return no item.
- [ ] Compare direct and retained cell bounds. Exercise 10,000 items with
  only visible cells materialized. Verify first and last rows, a changing
  column count and a focused dialogue choice taller than its viewport.

### F8.6 · Arrange cards and radial menus {#f8-6}

- [ ] Compute arc and fan positions, angles and pivots for individual indices
  or a retained group. Define angle units, direction and endpoint spacing for
  open arcs and closed wheels.
- [ ] Build a card table and radial ability wheel. Cover empty and single-item
  groups, uneven counts, a full circle and a hand wider than its panel.
- [ ] Spread the neighboring cards around the selected card. Preserve card
  identity across reorderings and verify that a stationary pointer does not
  cause selection to oscillate as the hand opens.

### F8.7 · Animate without fighting layout {#f8-7}

- [ ] Keep target geometry separate from the transform currently drawn.
  Let games apply targets immediately or drive presentation with existing
  [Tween](../tweening.md) groups or [Motion](../motion/index.md) springs.
  Avoid allocating an animator per child.
- [ ] Animate a panel and its children, then resize or reverse the transition
  halfway through. Retarget from the visible pose without snapping. Check
  scene teardown while the animation is active.

### F8.8 · Pick visible items and navigate by direction {#f8-8}

Use the [interaction examples](headless-layout-design.md#interaction) to
separate geometric queries from the game's selection policy.

- [ ] Convert the pointer once with [Shöve](../shove.md) when applicable.
  Ignore letterbox bars. Test the presented transform, including parent
  transforms, pivots, scale and rotation. Respect ancestor clips and pick
  the topmost eligible item in the game's drawing order.
- [ ] Check overlapping cards and a clipped, scrolling choice list during
  animation. Evaluate whether Shöve layers and explicit order cover the
  examples before adding a layer helper.
- [ ] Offer directional neighbor queries with deterministic ties, eligibility
  filters and explicit overrides. Use [Input](../input.md) to demonstrate
  keyboard and controller navigation. The game owns focus, modal boundaries
  and activation. Test a sparse grid and removal of the focused item.

### F8.9 · Explain unexpected geometry {#f8-9}

Start with the [sample inspection readout](headless-layout-design.md#debugging).

- [ ] Provide optional debug drawing for bounds, padding, gaps, anchors,
  clips, overflow and current versus target positions. Highlight recalculated
  elements and show measurement counts.
- [ ] In a layout playground, deliberately overflow a panel. A developer
  should be able to identify the child, its requested size, the available
  space and the limiting constraint without adding print statements.
- [ ] Evaluate opt-in runtime inspector sampling separately. Label live
  values clearly and verify that disabled debugging performs no traversal
  or snapshot allocation.

### F8.10 · Qualify the complete workflow {#f8-10}

Use the [example catalogue](headless-layout-design.md#examples) to choose
scenarios and the [integration table](headless-layout-design.md#integration)
to check which helpers each one needs.

- [ ] Use **one layout tree** in a playable workshop for the HUD, pause
  panel, inventory, dialogue choices and card hand. Keep all drawing in
  game code. Replay resize, locale change, scrolling, card hover and panel
  animation. Check drawn bounds and hit results at intermediate frames.
- [ ] Verify implicit use, explicit imports, local shadowing, project module
  replacement and omission from unused builds. Check type errors, completion,
  hover, signature help and navigation. Exercise emitted Lua headlessly and
  run the workshop in stock LÖVE.
- [ ] Publish a small runnable feature example, a guide starting with one
  panel and a reference covering sizing, invalidation, ownership, transforms
  and limits. Include the measured tradeoffs of direct and retained layouts.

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

## Design references

- [SUIT layouts](https://suit.readthedocs.io/en/latest/layout.html) and
  [libGDX Table](https://libgdx.com/wiki/graphics/2d/scene2d/table) for
  drawing from calculated bounds, spacing and visual debugging.
- [Yoga incremental layout](https://www.yogalayout.dev/docs/advanced/incremental-layout)
  and [external measurement](https://www.yogalayout.dev/docs/advanced/external-layout-systems)
  for deciding when to revisit a subtree or remeasure content.
- [Clay](https://github.com/nicbarker/clay) and
  [Godot containers](https://docs.godotengine.org/en/stable/tutorials/ui/gui_containers.html)
  for composing sizing rules and defining who controls child geometry.
