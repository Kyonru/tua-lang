---
icon: lucide/layout-dashboard
---

# Layout rectangles

Use `Layout` to position a panel, divide a viewport or check whether a
pointer is inside a region. The same rectangle supplies the coordinates for
drawing and hit testing. The game owns rendering and input.

Tua bundles `tualayout.lua` when you use `Layout`. In plain Lua, use
`local Layout = require("tualayout")`. The helper works without LÖVE.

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
