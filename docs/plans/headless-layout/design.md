---
icon: lucide/drafting-compass
---

# F8 · Layout design reference

**Design proposal.** [Rectangles, groups and incremental updates](../../features/layout.md) are implemented in Tua. The remaining APIs and performance goals are illustrative.
See the [F8 overview](index.md) for milestones and acceptance checks.

**Describe how things should be arranged. Draw them however you want.**
Start with one rectangle, keep a tree when the interface grows, and animate
only the parts that move. All three approaches should work in the same game.

## What the first five minutes should feel like

1. Use `Layout` directly in a Tua file. No package setup, global registration,
   scene, application object or initialization call should be necessary.
   Plain Lua should have an explicit import.
2. Give Layout the area available to the game. Center a panel and pass its
   coordinates to an existing drawing function. Try a resize.
3. Use those same bounds to test the pointer. Add a column of choices when
   the panel needs content. Keep drawing it with the game's own art.

Use ordinary typed calls and tables so the editor can suggest options, show
units and defaults on hover, and catch mistakes before launch. Keep the
runtime optional even in a project that uses other Tua helpers.

## 1. Position one rectangle {#rectangles}

Use logical viewport units and a top-left origin. A rectangle exposes
`x`, `y`, `width` and `height`. A caller can supply the full viewport,
a split-screen region or a safe area that excludes obstructed edges.

| Proposed operation | Result |
| --- | --- |
| `Layout.rect` | A reusable area defined by position and dimensions |
| `rect:inset` | The area remaining after applying edge spacing |
| `rect:center` | The center point as two numbers |
| `rect:align` | A child of a given size positioned within the area |
| `rect:split` | Two regions separated along an axis, with an optional gap |
| `rect:contains` | Whether a point lies inside the area |
| `rect:unpack` | Four Lua return values in drawing order, `x, y, width, height` |

**Worked pause panel.** In an 800 × 480 viewport, a 24-unit inset leaves
752 × 432 at (24, 24). Centering a 320 × 180 panel puts its top-left corner
at (240, 150). A game can use the four returned numbers as the last arguments
to `love.graphics.rectangle`. A pointer at (240, 150) is inside. A pointer
at (560, 150) is outside if we include the left and top edges and exclude
the right and bottom edges. That convention keeps adjacent cells unambiguous.

For the prototype, favor a convenient result for occasional calls and an
optional caller-owned output for hot loops. Test that repeating the operation
never changes the original viewport by accident. Document the lifetime and
ownership of any borrowed tree bounds before stabilizing the API.

## 2. Compose a menu {#containers}

Build the arrangement once, retain typed references to the parts and arrange
it against the current viewport. An ordinary Tua function can return a group
and its important children. A game can keep `inventory.description` even
when it inserts another row above the description. Names for debugging should
be optional. Avoid selectors, string paths and a global ID registry.

```text
Centered inventory panel · column
├── Header · row
│   ├── Portrait
│   ├── Character name
│   └── Currency
├── Content · row
│   ├── Inventory · grid
│   └── Item details · column
│       ├── Name
│       ├── Description
│       └── Attributes
└── Actions · row
    ├── Equip
    ├── Drop
    └── Back
```

| Proposed helper | Arrangement | Typical use | Priority |
| --- | --- | --- | --- |
| `Layout.row` | Left to right | Toolbars, stats, action buttons | Essential |
| `Layout.column` | Top to bottom | Menus, settings, dialogue choices | Essential |
| `Layout.stack` | Children sharing a region | Badges, overlays, modal content | Essential |
| `anchor` on a stack child | Align within the padded area to an edge, corner or center | HUD, floating panel | Essential |
| `Layout.grid` | Repeated cells with gaps | Inventory, shop, character selection | Essential |
| `Layout.wrap` | Start a new line when the next item cannot fit | Tags, abilities, variable-width items | High |
| `Layout.fan` | Overlapping items with rotation and pivots | A hand of cards | High |
| `Layout.arc` | Positions around an open arc or a full circle | Radial menu, ability wheel | High |

### Predictable sizing {#sizing}

Padding reserves space inside a container. Gaps separate participating
children. Alignment places a child inside its allotted space. Let a slot
grow while its icon stays centered at its original size. This distinction
also lets a game draw a small icon inside a larger selectable area.

| Proposed value or field | Meaning |
| --- | --- |
| `120` | Exactly 120 logical units |
| `Layout.fit` | Size to measured content, including applicable padding |
| `Layout.fill` | Take one share of the remaining space |
| `Layout.fill(2)` | Take two shares of the remaining space |
| `minWidth`, `maxWidth`, `minHeight`, `maxHeight` | Bound the resolved size |
| `Layout.percent(0.5)` | Candidate for half of a definite parent content dimension |
| `aspect` | Candidate width-to-height ratio when one dimension is known |

**Worked toolbar.** An 800-unit row with 16 units of padding on each end and
two 12-unit gaps has 744 units for children. The portrait uses 64. Suppose
the currency label measures 100. The name receives the remaining 580.

```text
16   Portrait   12   Character name    12   Currency   16
     fixed 64        fill 580               fit 100
```

If currency grows to 140, the name gets 540. If two flexible children share
those 540 units with weights 1 and 2, they get 180 and 360. A maximum of 300
on the second child leaves 240 for the first, assuming no other bounds.

Reserve minimums, respect fixed sizes and redistribute leftover space when
a flexible child reaches a limit. When there is too little space, expose
overflow so the game can wrap, clip, scroll or choose a compact arrangement.
Keep fixed sizes intact and dimensions nonnegative. Test hidden children,
including the gaps they leave behind.

**Open sizing decisions.** Try percentages only where the parent dimension is
known. Decide how to report a percentage inside a content-sized parent, an
aspect ratio with two fixed axes and contradictory minimums and maximums.
Keep these cases out of the initial sizing vocabulary until predictable
behavior can be demonstrated.

### Fit dialogue to its content {#measurement}

The [measurement callback](../../features/layout.md#measurement-reference) receives inner
width and height limits for text, sprites or other content. Use
`Layout.measureText` with a game-supplied LÖVE font for ordinary text.
Custom renderers can keep wrapped lines, run metrics, baselines and line
spacing for drawing.

```text
Short choice               Longer localized choice
┌───────────────────┐      ┌───────────────────┐
│ Open the gate     │      │ Open the ancient  │
├───────────────────┤      │ gate to the city  │
│ Leave             │      ├───────────────────┤
└───────────────────┘      │ Leave             │
                           └───────────────────┘
```

Resolve the width available after the choice number and padding. Measure
the **entire** translated text in the resolved font at that width. Include
the disabled reason when the game shows it. Use the resulting height to
position the next row, draw the highlight and calculate how far to scroll
to reveal the selection.

Cache by content, available space and relevant font or style revisions.
Invalidate when a translation, font, text scale, line spacing or wrapping
width changes. During typewriter reveal, draw only the visible clusters.
The choices should stay put. The renderer keeps responsibility for glyphs,
shaping, rich effects and assets, as in [dialogue presentation](../../features/dialogue/presentation.md).

## 3. Animate a layout {#animation}

Keep two answers to the question “Where is this card?” The **target** is
where layout places it. The **presented pose** is what the player sees now,
including position, size, scale, rotation, pivot and parent transforms.

```mermaid
flowchart LR
    A[Constraints and content] --> B[Target geometry]
    B -->|Apply immediately| D[Presented pose]
    B --> C[Game, Motion or Tween]
    C --> D
    D --> E[Game drawing]
    D --> F[Hit testing]
    D --> G[Debug overlay]
```

**Flagship example — card table**

1. Arrange a hand by available width, card size, curvature and spacing.
   Compute each card's position, rotation and pivot. For a single card,
   use the middle of the fan.
2. Pick the foremost visible card. The game selects it, raises its draw
   order and requests extra spacing around it. Its neighbors receive new
   targets. Hover scale alone should leave the arrangement intact.
3. Move neighbors with springs. Keep a stable selection region while the
   hand opens so cards moving under a stationary pointer cannot steal hover
   back and forth. Check both entry and exit at the edges of the hand.
4. Drag and reorder the selected card. The game owns pointer capture.
   Track each card by identity across the reorder. On release, animate from
   its last drawn pose to its new slot.

Also try timed entrances and exits, expanding ability bars, animated inventory
reordering, party formations, floating contextual menus, choices appearing in
sequence and a character carousel. Move a whole panel with one parent transform.
Let the game use its own interpolation, apply changes immediately or opt into
existing animation groups. Avoid a new scheduler or an animator on every child.

## Interaction and navigation {#interaction}

| Question | Geometry Layout could provide | Game decision |
| --- | --- | --- |
| What is under the pointer? | Point containment and topmost visible hit | Hover, select, drag or ignore |
| Where can a drop land? | Overlap and nearest eligible element | Accept, reject or snap |
| Where does pressing down lead? | Directional neighbor and explicit overrides | Change focus, wrap or stay put |
| Can the selection be seen? | Ancestor clips, scroll range and minimum reveal offset | Scroll immediately or animate |

For pointer input, convert window coordinates to logical units once. Reject
letterbox bars. Traverse candidates in reverse drawing order, reject points
outside ancestor clips and map the pointer through the inverse presented
transform for a local containment test. Include scrolling and rotation.
An axis-aligned bounding box alone can select empty space beside a tilted card.

**Controller example.** In a four-column inventory, moving down from slot 6
normally leads to slot 10. If the final row contains only slot 9, try the
nearest eligible candidate in the requested direction. Let the game override
that link or keep focus in place. Test ties, disabled slots, switching between
pointer and controller and removal of the focused item.

The game decides which items qualify, whether a modal blocks other layers,
what counts as activation and which sound to play. Keep navigation queries
independent of input bindings and event delivery.

## Cost and ownership

### Choose direct queries or a retained tree {#direct}

| Approach | Good fit | What the game keeps |
| --- | --- | --- |
| Direct geometry | One aligned rectangle, a grid cell by index, one pose on a fan | Input dimensions and optional reusable outputs |
| Retained layout | A menu with nested groups, changing labels and dependent positions | A tree, stable child references and cached measurements |

Use both in the same inventory. The tree determines the panel, details area
and grid viewport. For a 10,000-item uniform grid, calculate the visible
row range from the scroll offset, cell pitch and clip. Visit only intersecting
rows, including partial rows. Resolve a pointer to a candidate cell by its
row and column, then reject gaps and indices beyond the last item.

Aim for constant-time uniform cell lookup in either direction. Variable-height
dialogue choices need their measured extents. Qualify those separately.
Both paths should agree on bounds, spacing and edge behavior.

### Which changes require new geometry? {#updates}

Keep the tree across frames and draw it from game code each frame. Allow
the game to request arrangement every frame with a cheap exit when inputs
are unchanged. Use typed updates to mark changes, plus explicit invalidation
for data the tree cannot observe. Revisit dependent ancestors and siblings
when measurements change. Skip unaffected branches with unchanged constraints.

| Change | Expected work after warmup |
| --- | --- |
| Unchanged HUD | Reuse bounds and measurements |
| Button tint, opacity or text reveal | Drawing only |
| Card rotates or panel slides | Update presented transforms and picking |
| Card selection changes spacing | Update affected fan poses |
| Inventory selection changes highlight | Redraw the highlight, adjust scrolling only if needed |
| A label changes | Measure it again and update geometry that depends on its size |
| Window resizes | Revisit changed logical constraints. A fixed virtual viewport may remain identical |
| Locale or font changes | Invalidate affected measurements and reposition dependent groups |

Target zero temporary layout allocations in steady, unchanged frames. Avoid
mandatory per-element updates, signals, lifecycle objects and hidden animation
state. Keep graphics dependencies outside the core. Prototype in portable Lua
and measure LuaJIT before considering a native library. Use the
[benchmark plan](index.md#performance) to compare speed, memory
and allocation counts against direct game code. These are design targets.

## Explain a layout decision {#debugging}

Offer an optional overlay with container and content bounds, padding, gaps,
anchor points, clips and overflow. Show the hovered element, distinguish
target from presented bounds and highlight what recalculated this frame.
Let a developer inspect one element to understand why it has that size.

**Illustrative readout**

```text
Inventory / Details / Description

Position            476, 132
Size                284 × 96
Width               Fill, 284 available
Height              Fit content
Padding             12 on each edge
Content             260 × 72
Text                3 lines × 24
Layout              Cached
Measurements        0 this frame
```

In the playground, narrow the parent until a minimum prevents the child
from fitting. Identify the constraint, available width and overflow amount.
Expose the same information to a game-authored diagnostic view. Evaluate
sampling it in VS Code after the overlay proves useful. Keep sampled live
geometry separate from static editor assistance.

## Optional Tua integrations {#integration}

Each row describes a proposed use of an existing helper. A game should
be able to arrange a grid with none of them loaded.

| Existing helper | How a game could combine it with Layout |
| --- | --- |
| [Shöve](../../features/shove.md) | Supply the logical viewport, convert the pointer and order render layers |
| [Typed input](../../features/input.md) | Bind movement and confirmation with `input()`, then query neighbors |
| [Tween](../../features/tweening.md) | Time panel transitions and animate changes of position or size |
| [Motion](../../features/motion/index.md) | Follow moving targets with springs and add hover effects |
| [Dialogue](../../features/dialogue/presentation.md) | Measure resolved text and options, then reveal them without reflow |
| [Screens](../../features/screens.md) | Own a menu tree for a screen visit and clear transition state on exit |
| [Resources](../../features/resources.md) | Supply fonts and image dimensions from game-owned `Assets` views |
| [Prefabs](../../features/levels/prefabs.md) | Build reusable game-specific groups through typed factories |
| [Live Runtime Inspector](../../tooling/debugging/inspector.md) | Explore opt-in samples of bounds, constraints and measurement counts |
| [Logging](../../tooling/debugging/logging/runtime.md) | Report invalid constraints and overflow through `Log` when requested |

## Examples to build {#examples}

Start the guide with the pause menu. Use the card table to demonstrate
animation and the dialogue showcase to test real measurement behavior.
These scenarios can share a workshop. The [integration milestone](index.md#f8-10)
also checks that five of them work together in a single tree.

| Proposed example | What a developer should be able to try |
| --- | --- |
| Pause menu | Center a panel, add a column, slide it in and reverse the transition |
| Responsive HUD | Change aspect ratio and safe area while labels stay anchored |
| RPG inventory | Scroll a large grid, inspect item details and navigate with a controller |
| Dialogue showcase | Change language or font, reveal a line and expand a disabled reason |
| Card table | Hover, fan, drag, reorder and spring cards into place |
| Radial ability wheel | Pick by direction, expand on an arc and animate a selection |
| Layout playground | Change constraints and inspect overflow and cache behavior live |

### Existing examples to compare

| Source | Current work to compare with the prototype |
| --- | --- |
| [Beacon Run](https://github.com/Kyonru/tua-lang/blob/main/examples/games/beacon-run/src/deck.tua) | Position HUD labels and calculate offsets from measured key names |
| [First Conversation](https://github.com/Kyonru/tua-lang/blob/main/examples/dialogue/first-conversation/src/main.tua) | Space choices at fixed intervals while the text can wrap |
| [Dialogue Showcase](https://github.com/Kyonru/tua-lang/blob/main/examples/dialogue/showcase/src/presenter.tua) | Measure options, accumulate heights and scroll the focused choice into view |
| [Starfall](https://github.com/Kyonru/tua-lang/blob/main/examples/games/starfall/src/hud.tua) | Center animated titles and banners using the screen width |
| [Screens](https://github.com/Kyonru/tua-lang/blob/main/examples/framework/screens/src/ui.tua) | Place headings and hints at fixed offsets |

## Scope and open decisions

Leave buttons, sliders, checkboxes, skins, themes, CSS parsing, full Flexbox
or CSS Grid compatibility, a virtual DOM, reactive components, dedicated UI
markup, a mandatory renderer, automatic event dispatch and a visual UI editor
outside F8. Games remain free to build these on top of the geometry helpers.

Before stabilizing the design, use the examples to answer four questions.

1. Can direct results and retained bounds share a clear ownership convention
   without hidden copying or stale references?
2. Do percentages and aspect ratios solve cases the initial sizing rules
   cannot express cleanly?
3. Do explicit draw order and Shöve layers cover picking across overlays,
   or is a small ordering helper useful?
4. Which debugging information is worth sampling in the runtime inspector
   after the in-game overlay is available?

See the [design influences](index.md#design-references) for the
library references behind these choices.
