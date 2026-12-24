---
icon: lucide/layout-dashboard
---

# Layout

Use `Layout` to position a panel, [arrange a toolbar](#arrange-a-toolbar),
[wrap dialogue](#measure-wrapped-text), [scroll an inventory](#scroll-an-inventory),
[fan out cards](#fan-out-a-hand-of-cards), [arrange a wheel](#arrange-a-radial-menu),
[pick a visible item](#pick-a-visible-item), [navigate by direction](#navigate-by-direction)
or [anchor an overlay](#position-groups-and-overlays).
The same rectangle supplies the coordinates for
drawing and hit testing. The game owns rendering and input.
[Inspect a layout](#inspect-a-layout) to find out why a panel overflows.
[Run Moonpost](#run-moonpost) to try these techniques in one game.

Tua bundles `tualayout.lua` when you use `Layout`. In plain Lua, use
`local Layout = require("tualayout")`. The helper works without LÖVE.
If your project supplies its own `tualayout.lua`, the implicit `Layout`
and an explicit `require("tualayout")` use that module's interface.

Choose a rectangle for a single panel. Use a [tree](#arrange-a-toolbar)
when changing a label should move its neighbors. To try the first example
without LÖVE, put it in `src/main.tua` in a [Tua project](../tooling/cli.md#init)
with `out = "build"`. Run from the output directory so Lua can find the
bundled module.

```sh
tua build
(cd build && lua main.lua)
```

The assertions pass silently. Try changing the expected center to see a failure.

## Center a pause panel

```tua
local screen = Layout.rect(0, 0, 800, 480)
local panel = screen:inset(24):align(320, 180)
local x, y = panel:center()
assert(x == 400 and y == 240)
assert(panel:contains(240, 150))
```

`align` keeps the requested size even if the panel extends beyond its parent.
For a panel that must fit, cap its dimensions at the available space as in
[the resizable pause panel](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/layout.tua).

Use `love.graphics.rectangle("fill", panel:unpack())` to draw the panel.
Pass pointer coordinates in the same units to `panel:contains(x, y)`.
With a [virtual viewport](shove.md), convert the pointer with
`Shove.screenToViewport` first and ignore positions outside the viewport.

## Divide a region

```tua
local screen = Layout.rect(0, 0, 800, 480)
local safe = screen:inset({ left = 16, right = 16, top = 24 })
local header, content = safe:split("y", 48, 8)
local sidebar, body = content:split("x", 160, 12)
assert(header.height == 48 and sidebar.width == 160)
assert(body.x == 188 and body.y == 80)
```

`"x"` takes the first region from the left. `"y"` takes it from the top.
The first region takes up to the available length. The gap uses up to
what remains. The second region can be empty. Points in the gap belong to
neither region.

## Arrange a toolbar

Use a tree when one element's size affects its neighbors. A **box** holds a
place for something you draw. A **group** positions its children. Build the
tree once and keep the boxes you need for drawing or hit testing.

```tua
local portrait = Layout.box({ width = 64 })
local name = Layout.box({ minWidth = 80 })
local coins = Layout.box({ width = Layout.fit })
coins:setContentSize(100, 20)

local bar = Layout.row({
  padding = 16,
  gap = 12,
  children = { portrait, name, coins },
})
local screen = Layout.rect(0, 0, 800, 96)
assert(bar:arrange(screen))
assert(name.bounds.width == 580)

coins:setContentSize(140, 20)
assert(bar:arrange(screen))
assert(name.bounds.width == 540)
```

The row has 744 units left after padding and two gaps. At first, the
portrait takes 64 and the coin label takes 100. The name fills the remaining
580. A longer label takes 40 more units, so the name gets 40 fewer.

For a label, supply its size or [measure it with your font](#measure-wrapped-text). Use
`name.bounds:unpack()` to draw a background or `name.bounds:contains(x, y)`
to check a pointer. Keep the same `bounds` reference across arrangements.
Treat it as read-only and use your own rectangle for temporary calculations.

See [the toolbar example](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/layout.tua)
and [Beacon Run's HUD](https://github.com/Kyonru/tua-lang/blob/main/examples/games/beacon-run/src/hud_layout.tua).
Beacon Run anchors two rows on its fixed canvas and arranges them once per
level visit. For a resizable game, arrange again when the logical area changes.

## Check layout options

In VS Code, type `layout` and open completion for `layouthud`, `layoutpanel`,
`layouttext`, `layoutgrid`, `layoutchoices`, `layouthand` or `layoutoverlay`.
Tab through the suggested values and connect them to your game.

`tua check` and the language server report `TL5013` for unsupported fields in
direct built-in constructors and contradictions such as a fixed width below
its minimum. Use Quick Fix for common misspellings like `widht` or `spacing`
on a row. Only rows, columns, wraps and grids use `gap`. A fan uses
`spacing` and allows a signed tilt. Literal negative fan spacing, sweeps
beyond one turn in either direction and conflicting limits in
`setConstraints` are also checked. Use `anchor` on a box and `align`
on its group. A grid takes a virtual count or retained children.

Shared tables and computed values keep their normal Luau types and runtime
validation. Project replacements and local helpers own their own options.

## Measure wrapped text

For a dialogue choice, let the number keep its width and the reply fill the
remaining space. Set the reply's **height** to `Layout.fit` so a longer
translation pushes the next row down.

```tua
local font = love.graphics.newFont(18)
local message = "Open the gate"
local reply = Layout.box({
  height = Layout.fit,
  measure = function(width: number?, _height: number?): (number, number)
    return Layout.measureText(font, message, width)
  end,
})
local choice = Layout.row({
  height = Layout.fit,
  gap = 8,
  children = { Layout.box({ width = 32 }), reply },
})
local area = Layout.rect(20, 20, 240, 160)
choice:arrange(area)

message = "Ouvrir la grande porte de la ville"
reply:invalidate()
choice:arrange(area)
function love.draw()
  local bounds = reply.bounds
  love.graphics.setFont(font)
  love.graphics.printf(message, bounds.x, bounds.y, bounds.width)
end

function love.quit()
  font:release()
end
```

Here the reply gets 200 units after the number and gap. In a game, create
the font and tree once, draw inside `love.draw` and release the font when
the screen closes. Use `choice.bounds` for the whole highlight.

**When to measure again**

| Change | Action |
| --- | --- |
| Available width, siblings or padding in the parent area | Arrange again. Layout passes the new inner width when it changes |
| Translation, font metrics, spacing or other values read by the callback | Call `reply:invalidate()` and arrange again |
| Reveal, scroll, tint or motion | Reuse the full text's measured bounds. Draw just the visible part |

The [dialogue showcase](dialogue/showcase.md#use-layout-for-a-dialogue-screen) keeps rich glyph positions,
choice labels and the selected disabled reason in one column. It uses the
same measured rows for highlights and scrolling. The
[panel row](https://github.com/Kyonru/tua-lang/blob/main/examples/dialogue/showcase/src/panel_layout.tua)
allocates the available width to the
[text column](https://github.com/Kyonru/tua-lang/blob/main/examples/dialogue/showcase/src/text_layout.tua)
after reserving any portrait space.

### Measurement reference

`Layout.box({ measure = callback })` calls the function with two limits
after padding. Return the content width and height as finite, nonnegative
numbers, excluding padding. A sprite, custom text renderer or plain Lua
project can supply its own metrics. Keep any wrapped lines or glyph positions
in game-owned storage. Avoid editing the tree inside a callback.
If a measurement raises an error, the next arrangement rebuilds the tree's
measurements, even when you restore the previous viewport.

| Dimension | Limit passed to the callback |
| --- | --- |
| Fixed | Fixed size minus padding, at least zero |
| Fit | Maximum minus padding, or `nil` when uncapped |
| Fill | Allocated size minus padding, at least zero |

Layout resolves widths first. When an intrinsic fit width depends on the
callback, the final fill height is still unknown. In that case the height
argument is its maximum after padding, or `nil`. A zero limit means no space
is available. It differs from an unbounded limit.

`Layout.measureText(font, text, width?, lineHeight?)` uses the supplied
font's `getWrap` and returns the widest line and total height. Omit width
for explicit line breaks only. The optional fourth argument is the advance
per line in logical units. It defaults to `font:getHeight() * font:getLineHeight()`.
Custom fonts must implement `getWrap(text, limit)` and return the widest
line's width followed by an array of line strings. Layout never loads or
releases fonts.

## Scroll an inventory

[The mineral cabinet](https://github.com/Kyonru/tua-lang/tree/main/examples/framework/inventory)
lets you select any of 10,000 stones. It keeps one grid and reuses one rectangle
to draw the visible cells. Try **End** to reach the last row, then resize the window.

![A seven-column inventory with the selected aquamarine enlarged at right](../assets/examples/mineral-cabinet.png)

Give `Layout.grid` a count for a large collection. Cell dimensions are
positive numbers. Columns fill from left to right, then top to bottom.
The available width determines how many columns fit.

```tua
local grid = Layout.grid({ count = 10000, cellWidth = 40, cellHeight = 40, gap = 4 })
local window = Layout.rect(8, 8, 172, 84)
grid:arrange(window)
local scroll = grid:reveal(10000)
local first, last = grid:visibleRange(scroll)
assert(first == 9993 and last == 10000)

local slot = Layout.rect(0, 0, 0, 0)
for index = first, last do
  grid:cell(index, scroll, slot)
  -- Draw this item here, before the next iteration overwrites slot.
  local x, y = slot:center()
  assert(grid:indexAt(x, y, scroll) == index)
end
```

The grid fits four columns and two rows on screen. Its content overflows
vertically, so `arrange` returns `false` as expected. Layout keeps the full
extent and leaves clipping, input and scrolling to the game. In LÖVE, use
`love.graphics.setScissor(grid.viewport:unpack())` before the loop and restore
the previous clip afterwards. See [the running example](https://github.com/Kyonru/tua-lang/blob/main/examples/framework/inventory/src/main.tua).

### Grid reference

After arrangement, `grid.viewport` is the inner rectangle after padding.
`columns` is the number of slots per row, with at least one column even if
a cell is wider than the viewport. `rows` and `count` describe all items.
`contentWidth` and `contentHeight` exclude padding and trailing gaps.
Indices start at one. All grid queries below take constant time.

| Query | Result |
| --- | --- |
| `grid:visibleRange(scroll?)` | First and last indices, inclusive. Includes partially visible rows. Returns `1, 0` for an empty range |
| `grid:cell(index, scroll?, out?)` | Full slot in screen coordinates. An invalid index is an error |
| `grid:indexAt(x, y, scroll?)` | Index or `nil` outside the clip, in a gap or beyond the last item |
| `grid:neighbor(index, direction, eligible?, override?)` | [Next item in a direction](#navigate-by-direction), or `nil` at an edge |
| `grid:scrollLimit()` | Largest vertical offset, or zero when everything fits |
| `grid:reveal(index, scroll?)` | Closest offset that shows the whole cell. A cell taller than the viewport aligns at the top |
| `grid:setCount(n)` | Replace the nonnegative integer count of a count-based grid. Arrange again before querying |

Offsets default to zero and clamp to the scroll range. Use **the same offset**
for drawing and picking. Keep the returned offset in game state. Scrolling
alone requires no new arrangement.

For a small collection, pass `children` instead of `count`. Each visible child
occupies one cell. Fixed-size children can use an `anchor` inside the cell.
Hidden children leave no gap in the sequence. Retained bounds stay at the
unscrolled positions, so subtract the offset once when drawing. A retained
grid visits its children during layout. A count-based grid needs no child per
item and cannot accept `insert`.

### Reveal a variable-height choice

For a list of measured rows, use the same queries on its clipping rectangle.
Supply the **unscrolled** item bounds and the full content height. If the
selected row is taller than the viewport, show its beginning. Let the player
scroll the rest by hand.

```tua
local clip = Layout.rect(50, 100, 300, 60)
local choice = Layout.rect(50, 140, 300, 90)
assert(clip:scrollLimit(200) == 140)
assert(clip:reveal(choice, 200, 80) == 40)
```

Call `reveal` when focus or geometry changes. Calling it every frame would
override manual scrolling. The [dialogue presenter](https://github.com/Kyonru/tua-lang/blob/main/examples/dialogue/showcase/src/presenter.tua)
uses this pattern for replies with a disabled reason.

## Wrap variable-width items

Use `Layout.wrap` for labels or abilities that need different widths.
Children keep their order. A new line starts when the next preferred width
and gap would exceed the inner width. Each line divides its spare space
among fill children like a row. Give a flexible item a minimum width if it
should force a break.

```tua
local first = Layout.box({ width = 52, height = 20 })
local second = Layout.box({ width = 80, height = 20 })
local tags = Layout.wrap({
  height = Layout.fit,
  gap = 4,
  children = { first, second },
})
assert(tags:arrange(Layout.rect(0, 0, 120, 64)))
assert(second.bounds.y == 24 and tags.contentHeight == 44)
assert(tags:arrange(Layout.rect(0, 0, 136, 64)))
assert(second.bounds.y == 0 and tags.contentHeight == 20)
```

The tallest preferred child sets each line's height. The same gap separates
lines and items. A single oversized item keeps its width and reports overflow.
An uncapped fit width requests one unbroken line. Use a fill width or set
`maxWidth` to let the available width control wrapping.

## Fan out a hand of cards

In [Night Passage](https://github.com/Kyonru/tua-lang/tree/main/examples/framework/night-passage),
hover over a card to raise it, then drag it to change the order. Click the
wheel to give the selected card a new ability. [See how the hand moves](#animate-a-layout).

![A curved hand of seven landscape cards with The Tide raised below a six-ability wheel](../assets/examples/night-passage.png)

Start with a count if you only need positions. Give the fan the size of one
card and the distance between neighboring centers. It reduces that distance
when the hand gets too wide.

```tua
local hand = Layout.fan({
  count = 5,
  itemWidth = 80,
  itemHeight = 120,
  spacing = 60,
  spread = 16,
  lift = 24,
})
hand:setFocus(3)
assert(hand:arrange(Layout.rect(0, 0, 400, 180)))

local x, y, angle, ox, oy = hand:pose(3)
assert(x == 200 and angle == 0 and ox == 40 and oy == 60)
local _, restingY = hand:pose(3, true)
assert(y == restingY - 24)
```

For an 80 × 120 image, draw with
`love.graphics.draw(image, x, y, angle, 1, 1, ox, oy)`. The first two
values place its center in the viewport. The last two locate the pivot
inside the image. Angles are in radians, positive clockwise with y down.

### Keep focus when the order changes

Use child nodes when identity matters. A retained fan takes **the child**
as its focus. Moving it with `insert` keeps the same card raised.

```tua
local ace = Layout.box()
local hand = Layout.fan({
  itemWidth = 80,
  itemHeight = 120,
  children = { ace, Layout.box(), Layout.box() },
  lift = 20,
})
hand:setFocus(ace)
hand:insert(ace, 2)
hand:arrange(Layout.rect(0, 0, 300, 180))
local x, y, _, ox, oy = hand:pose(2)
assert(ace.bounds.x == x - ox and ace.bounds.y == y - oy)
```

Draw the focused card last. When the pointer moves, test cards in reverse
drawing order and undo the rotation around each pivot. Picking every frame
can make a newly raised card lose focus just because it moved. During a
drag, compare against `hand:pose(i, true)` to ignore lift and spread.
See the [picking and reordering code](https://github.com/Kyonru/tua-lang/blob/main/examples/framework/night-passage/src/main.tua).

### Fan reference

| Option | Meaning | Default |
| --- | --- | --- |
| `itemWidth`, `itemHeight` | Unrotated size of each slot | Both required |
| `spacing` | Preferred horizontal distance between centers | 60% of the width |
| `tilt` | Rotation of the rightmost card, mirrored on the left | π / 12 |
| `curve` | How far the ends drop below the middle | 15% of the height |
| `lift` | Distance the focused card rises as it straightens | 0 |
| `spread` | Extra space requested on either side of the focused card | 0 |

The fan reserves height for lift and curvature. A single card sits on the
centerline without tilt or curvature. The focused center keeps its x position.
Neighbors use the spare margins first, then compress the other gaps by at
most half. Allow padding for rotated corners. Fit and overflow use unrotated
slots. A fan narrower than one card reports overflow.

Clear focus with `hand:setFocus(nil)`. Hiding a focused child suspends its
focus until shown. Removing it clears focus. For a count, reducing the count
below the selected index clears focus too.

## Arrange a radial menu

Use `Layout.arc` for a complete wheel or part of a circle. A wheel starts
at the top and runs clockwise. Its last item stops one step before the first.

```tua
local wheel = Layout.arc({ count = 4, radius = 60 })
assert(wheel:arrange(Layout.rect(0, 0, 200, 200)))
local x, y, direction = wheel:pose(2)
assert(x == 160 and y == 100 and direction == 0)
```

The direction points away from the center. Zero points right. Use it for a
pointer or ignore it to keep icons upright. To place three icons along the
upper semicircle from left to right, set `startAngle = -math.pi` and
`sweep = math.pi`.

| Option | Meaning |
| --- | --- |
| `startAngle` | First direction in radians. Defaults to `-math.pi / 2` |
| `sweep` | Signed angle up to one turn. Defaults to `2 * math.pi`. Negative runs counterclockwise |
| `radius` | Distance to item centers. Omit to fit a circle inside the padded area after reserving the slot size |
| `itemWidth`, `itemHeight` | Unrotated slot size. Both default to zero for points |

Open arcs include both endpoints. A single item takes the midpoint on an
open arc and the start direction on a full wheel. An explicit radius reserves
the full circle even on a partial arc. An automatic radius needs available
space to expand, so give the group a fixed or fill size.

### Shared pose rules

- Supply `count` or `children`. A count needs no node per item. Update it
  with `setCount(n)`. Retained groups use visible children in order.
- Arrange the root after changes. Read `group.count` and call `group:pose(i)`
  for indices 1 through that count. An empty group has no valid index.
  Queries return five numbers directly, with no pose table.
- Child bounds stay axis-aligned inside each slot. A child's `anchor` or
  the group's `align` places a smaller child. The game applies any rotation.

## Animate a layout

[Watch the five-second hand replay](../assets/examples/night-passage.mp4).
The selected card follows the pointer during a drag. Its neighbors move
toward their new slots. On release, the card settles from the point where
the player let go.

Keep **where an item belongs** separate from **where it is drawn**.
Use `bounds` or `pose(i)` directly for instant placement. To animate, keep
the displayed position in game state. Use it for drawing and picking.

### Slide a panel with one tween

Move a whole panel by the difference between its visible center and its
layout center. Apply that offset once to the parent when drawing. Subtract
the same offset from pointer coordinates before testing its children.

```tua
local ui = Tween.group()
local menu = Layout.arc({ count = 6, radius = 90 })
menu:arrange(Layout.rect(0, 0, 800, 300))
local x, y = menu.bounds:center()
local shown = { x = x, y = y }
local slide: Tween? = nil

local function resize(width: number)
  menu:arrange(Layout.rect(0, 0, width, 300))
  local cx, cy = menu.bounds:center()
  if slide then
    slide:stop()
  end
  slide = ui:to(shown, 0.2, { x = cx, y = cy }):ease("quadout")
end

resize(600)
ui:update(0.1)
assert(shown.x == 325)
resize(800)
assert(shown.x == 325)
ui:update(0.2)
assert(shown.x == 400)
```

Advance the [tween group](tweening.md#groups) once per frame. Stopping a
slide leaves the current position intact, so the next slide can start
there. Stop any active slide when the screen closes. If a
[screen visit](screens.md) owns the presentation, register its cleanup
with `visit:defer`.

### Move a hand with one spring

The [Night Passage presentation code](https://github.com/Kyonru/tua-lang/blob/main/examples/framework/night-passage/src/presentation.tua)
keeps one set of coordinates per card ID and shares a single
[Motion spring](motion/springs.md) across all seven cards.

1. On a focus change, reorder or resize, arrange the tree and save each
   card's displayed center and angle. Reset the spring to zero and set
   its target to one.
2. Each frame, use the spring value to interpolate from those saved values
   to the new poses. Skip the held card so it tracks the pointer directly.
3. On release, save the current poses again. Once the spring sleeps, the
   hand needs no more updates until something changes.

This approach preserves position on interruption and restarts the shared
spring's velocity. For a single continuously moving target where momentum
matters, use `Motion.spring2` and change its target without resetting it.

## Pick a visible item

Pass `Layout.pick` the targets in drawing order, back to front. It returns
the **last** matching index, or `nil` if nothing was hit. Use the positions
you last drew, even while a spring or tween is still moving.

Here a scaled tile sits on top of a panel. At x = 150 the tile wins. At
x = 170 the pointer still overlaps the tile, but the parent clips it at
x = 160, so the panel wins.

```tua
local parent: LayoutTransform = { x = 100, y = 20, clip = Layout.rect(0, 0, 60, 60) }
local child: LayoutTransform = { parent = parent, x = 40, scaleX = 2 }
local targets: { LayoutTarget } = {
  { bounds = Layout.rect(100, 20, 100, 60) },
  { bounds = Layout.rect(0, 0, 25, 25), transform = child },
}
local lx, ly = Layout.toLocal(150, 30, child)
assert(lx == 5 and ly == 5)
assert(Layout.pick(targets, 150, 30) == 2)
assert(Layout.pick(targets, 170, 30) == 1)
assert(Layout.neighbor(targets, 1, "right") == 2)
```

Each `LayoutTarget` has local `bounds` and optional `transform` and `visible`
fields. Picking skips hidden targets (`visible = false`), empty rectangles
and collapsed transforms. The left and top edges count as hits. The right
and bottom edges belong to the next rectangle. To skip disabled items,
pass a function that returns a boolean to `Layout.pick(targets, x, y, eligible)`.
It receives the one-based index.

### Match the drawing transform

For a custom shape or drawing order, call `Layout.toLocal(x, y, transform)`
and test the returned point yourself. It returns `nil, nil` outside any clip
or at zero scale on either axis. A parent cycle raises an error.

All fields of `LayoutTransform` are optional. Drawing subtracts the pivot,
scales, rotates and finally places the pivot at `x, y` in the parent.

| Fields | Meaning | Default |
| --- | --- | --- |
| `x`, `y` | Pivot position in the parent | 0, 0 |
| `pivotX`, `pivotY` | Pivot in local coordinates | 0, 0 |
| `scaleX`, `scaleY` | Horizontal and vertical scale. Negative values mirror the shape | 1, same as `scaleX` |
| `angle` | Radians, clockwise when y increases downwards | 0 |
| `clip` | A `LayoutRect` in this transform's local coordinates | No clipping |
| `parent` | Another transform whose clip also applies | Root coordinates |

With [Shöve](shove.md#convert-pointer-coordinates), convert the pointer once
before picking and ignore the bars. [Night Passage](#animate-a-layout)
checks the raised card first. The [dialogue showcase](dialogue/showcase.md)
checks the viewport, adds the last drawn scroll offset to y and picks from
the same rows it drew. It lets a disabled reply explain itself.

## Navigate by direction

Use `grid:neighbor` for a regular grid. Here nine items fit into four
columns. Moving down from item 6 lands on the only item in the last row.
When item 6 is locked, moving down from 2 picks 5 over 7 to break the tie.

```tua
local shelf = Layout.grid({ count = 9, cellWidth = 20, cellHeight = 20 })
shelf:arrange(Layout.rect(0, 0, 80, 40))
assert(shelf:neighbor(6, "down") == 9)
assert(shelf:neighbor(9, "left") == nil)
local function unlocked(index: number): boolean
  return index ~= 6
end
assert(shelf:neighbor(2, "down", unlocked) == 5)
assert(shelf:neighbor(2, "down", unlocked, 7) == 7)
assert(shelf:neighbor(2, "down", nil, false) == nil)
```

For irregular layouts use `Layout.neighbor(targets, index, direction, eligible?, override?)`.
Both queries accept `"left"`, `"right"`, `"up"` or `"down"` and return a
one-based index or `nil`. An out-of-range starting index returns `nil`.

| Query | How it chooses the next item |
| --- | --- |
| Grid, left or right | Stay in the current row. Stop at the edge |
| Grid, up or down | Find the first row with an eligible item. Prefer the nearest column, then the lower index |
| Targets | Compare transformed centers strictly in that direction. Prefer the shortest distance, then the smallest sideways offset, then the lower index |

- **Filter** with `eligible(index)`. Return `false` to skip a destination.
  Unfiltered grid moves take constant time, even in a virtual grid. A filter
  can require scanning all remaining items.
- **Override** a move with an eligible destination index, for example to wrap
  around. Pass `false` to block a move or `nil` to search. An invalid or
  ineligible override returns `nil` without a fallback search.
- **Reveal** the result with `grid:reveal` or your own scrolling code. Target
  navigation skips hidden, empty and collapsed destinations but ignores
  clips so the next item can be offscreen.

The game decides when to move focus or activate an item. Keep a stable ID
when items reorder. If the selected item disappears, choose a fallback or
clear focus before the next move. The [mineral cabinet](https://github.com/Kyonru/tua-lang/tree/main/examples/framework/inventory)
maps arrows and the D-pad to the same [Input](input.md) actions.

## Position groups and overlays

| Constructor | Arrangement |
| --- | --- |
| `Layout.box(options?)` | One leaf. Supply a natural size or a [measurement callback](#measurement-reference) |
| `Layout.row(options?)` | Children run left to right |
| `Layout.column(options?)` | Children run top to bottom |
| `Layout.stack(options?)` | Each child uses the same inner region. Children can overlap |
| [`Layout.grid(options)`](#scroll-an-inventory) | Equal cells in rows, with either a count or children |
| [`Layout.wrap(options?)`](#wrap-variable-width-items) | Variable-width children in as many rows as needed |
| [`Layout.fan(options)`](#fan-out-a-hand-of-cards) | Overlapping cards with focus, lift and spread |
| [`Layout.arc(options)`](#arrange-a-radial-menu) | An open arc or a closed wheel |

Groups take an ordered `children` array. `padding` works like `rect:inset`.
A row or column adds `gap` between visible children. A stack has no gaps.

```tua
local status = Layout.box({ height = 24 })
local hint = Layout.box({ height = 16 })
local tray = Layout.column({
  width = 160,
  height = Layout.fit,
  gap = 8,
  anchor = "bottomRight",
  children = { status, hint },
})
local hud = Layout.stack({ padding = 12, children = { tray } })
local screen = Layout.rect(0, 0, 800, 480)
assert(hud:arrange(screen))
assert(tray.bounds.x == 628 and tray.bounds.y == 420)

hint:setVisible(false)
assert(hud:arrange(screen))
assert(tray.bounds.y == 444)
```

Use the [nine anchor names](#rectangle-reference) for a group's `align`
or a child's `anchor`. Both default to top left when the parent supplies
no alignment. A stack aligns each child independently. A row uses `align`
to position the whole run horizontally and each child vertically. A child's
`anchor` overrides the vertical placement. Columns reverse those axes.
A root's `anchor` positions it inside the viewport.

### Choose dimensions

Set `width` and `height` independently. All sizes use logical units.

| Value | Behavior |
| --- | --- |
| A number | Keep that size, including padding |
| `Layout.fit` | Fit the supplied content or the group's children, gaps and padding |
| `Layout.fill` or omitted | Start at the minimum, then take one share of free space |
| `Layout.fill(2)` | Take two shares of free space. The weight must be finite and positive |

Set `minWidth`, `maxWidth`, `minHeight` or `maxHeight` to bound a dimension.
A fixed size outside those limits is an error. Minimums default to zero.
Maximums default to unbounded.

A row reserves fixed sizes, fitted sizes and flexible minimums before dividing
space by weight. If a child reaches its maximum, the row redistributes the
surplus to the remaining flexible children. Columns do this vertically.
Along the other axis and in a stack, each flexible dimension fills the
available space up to its limit. A fitted parent counts only the minimum
of a flexible child on the fitted axis, avoiding a circular calculation.

### Update an existing tree

| Operation | Effect on the next arrangement |
| --- | --- |
| `box:setContentSize(w, h)` | Supply a size for a box without a callback. Defaults to zero |
| `node:setWidth(value, minimum?, maximum?)` | Replace the width and its limits. Keep the height |
| `node:setHeight(value, minimum?, maximum?)` | Replace the height and its limits. Keep the width |
| `node:setPadding(padding)` | Replace all four edges with a number or [insets](#divide-a-region) |
| `group:setGap(gap)` | Change spacing in a row, column, wrap or grid |
| `node:setConstraints(options)` | Replace the width, height and their minimum and maximum limits |
| `node:invalidate()` | Recalculate a subtree using the latest supplied sizes |
| `node:setVisible(false)` | Exclude the subtree and its gap, and clear its bounds to zero |
| `group:insert(child, index?)` | Append or move to a one-based final position, detaching from the previous parent |
| `group:remove(child)` | Detach a direct child. Keep its last bounds until arranged again |

A node has one parent. Constructors require distinct, unattached children.
Inserting an ancestor into its own subtree fails. Change the group using
its methods, since it copies the original list during construction.

Call `root:arrange(viewport)` after edits. The result is
`true` when everything fits. On `false`, the new bounds are still usable.
Inspect `overflowX` and `overflowY` on individual nodes for the local excess
in each direction. A child can overflow while its parent fits. Layout keeps
fixed sizes and minimums. The game decides whether to hide an optional item,
use a compact arrangement, scroll or clip. [Inspect the tree](#inspect-a-layout)
to see how much space each child requested.

### Reuse unchanged layouts

Keep the tree across frames. Calling `root:arrange(viewport)` again with
the same coordinates and no edits returns the cached fit result, including
`false` for overflow. Reusing a viewport rectangle is safe. Layout compares
its coordinates and dimensions each time.

An edit marks the path to the root for measurement. When the edited branch
still occupies the same space, Layout can skip its siblings. Resizing or
moving the viewport updates positions. A callback runs again only when its
limits change or you invalidate it. Draw-only
changes such as tint, opacity or animation offsets need no invalidation.

```tua
local icon = Layout.box({ width = 48 })
local text = Layout.box()
local header = Layout.row({ gap = 8, children = { icon, text } })
local area = Layout.rect(0, 0, 320, 64)
local stats: LayoutStats = { visited = 0, measured = 0, arranged = 0 }

assert(header:arrange(area))
assert(header:arrange(area, stats))
assert(stats.measured == 0 and stats.arranged == 0)

icon:setConstraints({ width = 32 })
assert(header:arrange(area, stats))
assert(text.bounds.x == 40)
```

Use `icon:setWidth(32)` to keep the height unchanged. For a flexible label
that needs at least 80 px, use `label:setWidth(Layout.fill, 80)`.
`label:setWidth(80, 100)` would fix the width at 80 while requiring at least
100. The checker flags this contradiction when both values are literals.

`setWidth(value, minimum?, maximum?)`
and `setHeight(value, minimum?, maximum?)` replace one axis, including its
limits. Pass `Layout.fill` to restore fill. `header:setGap(12)` changes
spacing in a row, column, wrap or grid. For a fan use `spacing` at creation.
`header:setPadding({ left = 12 })` replaces all four sides, with omitted
sides returning to zero. Arrange again after edits. Repeating an identical
value keeps cached measurements.

`setConstraints` replaces the six dimension settings. Omitted dimensions
return to fill and omitted limits return to their defaults. Padding, anchors,
visibility and the children stay the same. If the new limits conflict, the
previous settings remain in effect.

Use `node:invalidate()` to force a fresh calculation of a branch and its
dependent ancestors. A group invalidates all its descendants too. Layout
keeps the most recent result per measured leaf. A box with a manual size
needs a new `box:setContentSize` when its metrics change.

The optional `LayoutStats` table is reset on each call. `visited` counts
nodes checked for placement or clearing, including branches skipped at their
root. `measured` counts measurement visits, including a second pass when
wrapping changes a size. It can differ from callback calls. `arranged` counts
nodes whose bounds were written by placement. A cache hit visits only the
root. Omit the table when you don't need counters.

### Choose rectangles or a tree

Use rectangles when you can describe the positions with a few splits
and know exactly when to update them. Keep a tree when a change in one
place affects other parts of the screen, such as a translated clue pushing
two replies down. Build it once and let `arrange` skip unchanged branches.

Here is the cost of positioning 256 rows of three boxes each on an Apple
M3 Max with LuaJIT 2.1. The [benchmark](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/layout.lua)
checks identical geometry. The direct version tracks changes in game code.

| Approach | Unchanged | One label changes width | All rows resize | Retained memory |
| --- | ---: | ---: | ---: | ---: |
| Reused rectangles | 0.020 µs | 0.150 µs | 6.150 µs | 163 KiB |
| Cached tree | 0.070 µs | 0.315 µs | 33.765 µs | 1,088 KiB |

These are median CPU times per update across 51 batches, excluding drawing.
The tree visited one node on an unchanged update and five for one label
change. For long lists of equal-sized items, [use a grid](#scroll-an-inventory)
to avoid keeping a node for every item.

## Inspect a layout

In VS Code or VSCodium, choose [Run with Layout Inspector](../tooling/debugging/inspector.md#inspect-layouts)
to pick a box in the game and see which constraint caused an overflow.
[Layout Properties](../tooling/debugging/inspector.md#layout-properties) follows the
selection. Drag a value to try a different size, gap or padding in the game.

To check one box after `root:arrange(viewport)`, call `node:describe()`.
It returns `nil` for an unarranged node and never calls your measurement
function. For example, after the [toolbar arrangement](#arrange-a-toolbar),
read `local info = name:describe()`. If `info` exists, `info.width.assigned`
is the label's actual width. Check `info.width.shortfall` for a local problem.

For a report in game code, call `Layout.inspect(root, viewport)` **in place of**
`root:arrange(viewport)` for that pass. It arranges the tree and returns
a report. Calling both in sequence measures the second, usually cached pass.

[![Layout playground showing a 260 px destination in 196 px of available space](../assets/examples/layout-playground.png)](../assets/examples/layout-playground.png)

Run the [layout playground](https://github.com/Kyonru/tua-lang/tree/main/examples/framework/layout-playground)
and click **Destination**. Its 260 px minimum exceeds the available 196 px.
The orange hatching marks the 64 px overflow. Drag the slider to **432 px**
to make the row fit, or press **Space** to watch it expand. The cyan outline
marks the selected target and the white line follows the animation.

```tua
local landscape = Layout.box({ width = 124 })
local destination = Layout.box({ minWidth = 260 })
local card = Layout.row({
  padding = 16,
  gap = 16,
  children = { landscape, destination },
})
local report = Layout.inspect(card, Layout.rect(0, 0, 368, 156))
local row = report.entries[1]
local label = report.entries[3]
assert(label.node == destination and label.width.minimum == 260)
assert(label.width.available == 196)
assert(not report.fits and row.overflowX == 64)
```

The landscape, gap and two padded edges take 172 px. To keep a narrower
card, reduce the minimum or change the arrangement. Press **C** to see how
clipping hides excess content while leaving the same overflow in the report.

### Read the report

`report.fits` is the normal arrangement result. `report.stats` holds the
[work counters](#reuse-unchanged-layouts). `report.entries` lists visible
nodes in tree order, parent before children. Hidden branches are omitted.
A count-based grid, fan or arc has one entry for the container, regardless
of its item count.

| Entry fields | What to check |
| --- | --- |
| `node`, `kind`, `parentIndex` | Original node reference, layout kind and one-based parent index. The root has no parent index |
| `bounds`, `inner`, `gap` | Copied outer and padded rectangles, plus the configured gap |
| `anchorX`, `anchorY` | Anchor in viewport coordinates. Along a row or column's running axis this marks the start of the child |
| `width`, `height` | Each axis has `mode` (fixed, fit or fill), `minimum`, optional `maximum` and fill `weight` |
| `width.required`, `width.requested` | Content with padding and preferred width before distributing remaining space |
| `width.assigned`, `width.available` | Actual width and space after sibling reservations |
| `width.shortfall`, `width.limit` | Positive local excess and its cause. Check the limit only when shortfall is positive. Height has the same fields |
| `overflowX`, `overflowY` | Local excess on each axis. Check the parent when a child's minimum forces the whole row to overflow |
| `measured`, `arranged` | Number of measurement visits and whether placement wrote this node's bounds during this pass |

**Requested** is the preferred size before sharing spare space. Fill starts
at the minimum, which can be zero. **Available** starts at the viewport or
parent's inner size. Rows and columns subtract sibling requests and gaps on
their running axis. Grid, fan and arc children use slot dimensions. Wrapped
items use the assigned share capped at the inner width and the line height.
The `limit` field distinguishes a reservation that exceeds available space
(`available`) from content constrained by a fixed value (`fixed`), cap
(`maximum`), weighted allocation (`share`) or the assigned box (`assigned`).
Read `bounds` for the actual result after allocation.

Press **R** to invalidate the playground tree. Recalculated nodes flash gold.
A cached result can still overflow. **D** returns to ordinary arrangement.
Inspection copies visible geometry even on cache hits and retains references
to the live nodes. Release old reports and sample large trees sparingly.
The guide overlay runs in the example. It sends no reports to VS Code.

## Run Moonpost

In [Moonpost](https://github.com/Kyonru/tua-lang/tree/main/examples/framework/moonpost),
an owl needs help delivering three letters. Open `examples/framework/moonpost`
and run `tua dev`. Pick a postcard that matches the clue, then press
**Enter** to send the letter. Press **H** for another clue.

[![Moonpost showing an owl, a clue and five destination cards with Wildwood selected](../assets/examples/moonpost.png)](../assets/examples/moonpost.png)

One `Layout.stack` holds the desk and two hidden panels. Try these changes
while the game runs.

| Try it | What to look for | Source |
| --- | --- | --- |
| Press **L** and narrow the window | The longer French clue wraps. The replies move down and the selected card stays stamped. | [Measure the clue](https://github.com/Kyonru/tua-lang/blob/main/examples/framework/moonpost/src/main.tua) and [keep the dialogue state](https://github.com/Kyonru/tua-lang/blob/main/examples/framework/moonpost/src/letters.tua) |
| Click a card as it rises | `Layout.toLocal` maps the pointer into the pose you saw on the last frame. The front card gets the first chance to handle the click. | [Pick a card](https://github.com/Kyonru/tua-lang/blob/main/examples/framework/moonpost/src/board.tua) |
| Press **I** and scroll | The [stamp book](../assets/examples/moonpost-stamps.png) clips the grid to its viewport. Drawing and picking use the same scroll position. | [Scroll an inventory](#scroll-an-inventory) |
| Close the book and press **Esc** twice | The pause panel reverses mid-slide. A single offset moves the panel and all its hit areas together. | [Match the drawing transform](#match-the-drawing-transform) |

In the editor, use **Go to Definition** on `arrange` in
`root:arrange(...)` to read the built-in `LayoutNode` declaration.
Use it on `root` to find the stack in the game source.

## Rectangle reference

Coordinates start at the top left and grow right and down. Use finite
numbers. Width, height, padding, split amount and gap must be nonnegative.
Fractional coordinates are preserved.

| Call | Result |
| --- | --- |
| `Layout.rect(x, y, width, height, out?)` | A `LayoutRect` with read-only `x`, `y`, `width` and `height` fields in typed code |
| `rect:unpack()` | Four return values in the same order, suitable as the final arguments to a drawing call |
| `rect:center()` | Center coordinates `x, y` |
| `rect:contains(x, y)` | Includes the top and left edges and excludes the bottom and right. Empty rectangles contain no points |
| `rect:inset(padding, out?)` | A smaller area. Give one number for every side or a table of `left`, `right`, `top` and `bottom`. Missing sides default to zero |
| `rect:align(width, height, anchor?, out?)` | A fixed-size child aligned to the chosen anchor. Defaults to `"center"` |
| `rect:split(axis, amount, gap?, firstOut?, restOut?)` | Two rectangles separated by an optional gap that defaults to zero |

If opposite insets meet or cross, that dimension becomes zero at the
midpoint of the two inset edges, clamped to the original rectangle.
An equal inset on both sides therefore collapses at the center.

Choose an anchor by its position in this table.

| Left | Middle | Right |
| --- | --- | --- |
| `"topLeft"` | `"top"` | `"topRight"` |
| `"left"` | `"center"` | `"right"` |
| `"bottomLeft"` | `"bottom"` | `"bottomRight"` |

## Reuse a rectangle

By default, every returned rectangle is independent. Keep it as long as
you need it. To reuse storage, pass a previous `LayoutRect` in an output
position. The operation overwrites that rectangle and returns it. Other
references to it see the new bounds.

```tua
local screen = Layout.rect(0, 0, 800, 480)
local panel = screen:align(320, 180)
Layout.rect(0, 0, 960, 540, screen)
screen:align(320, 180, "center", panel)
assert(panel.x == 320 and panel.y == 180)
```

The input itself can serve as an output. For example,
`local header, rest = screen:split("y", 48, 8, nil, screen)` replaces
`screen` with the remainder. The two split outputs must be distinct.
