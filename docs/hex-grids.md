---
icon: lucide/hexagon
---

# Hex grids

`Hex` extends the [game math helpers](vectors.md) to hexagonal maps. It
measures distance between cells, walks lines, rings and ranges, finds
movement ranges and cheapest routes over terrain costs, and converts between
cells, pixels and the offset coordinates of rectangular map files. Cells are
plain numbers, so the helpers allocate nothing and suit per-frame picking and
searches. `Hex` works in ordinary Lua and LÖVE games, and Tua
bundles its runtime only when referenced.

## Cells and directions

Each cell has two axial coordinates, `q` and `r`. On a pointy layout, moving
east adds 1 to `q` and moving southeast adds 1 to `r`. A third cube
coordinate, `s = -q - r`, is implied, which keeps distance a simple
calculation.

```luau
local steps = Hex.distance(0, 0, 3, -1) -- 3
local q, r = Hex.neighbor(0, 0, 1) -- 1, 0: the cell to the east
```

`Hex.neighbor(q, r, direction)` takes a direction from 1 to 6, running
counterclockwise:

| Layout | 1 | 2 | 3 | 4 | 5 | 6 |
| --- | --- | --- | --- | --- | --- | --- |
| Pointy | East | Northeast | Northwest | West | Southwest | Southeast |
| Flat | Southeast | Northeast | North | Northwest | Southwest | South |

Visit every neighbor with a loop:

```luau
for direction = 1, 6 do
  local nq, nr = Hex.neighbor(q, r, direction)
  -- ...
end
```

`Hex.direction(fromQ, fromR, toQ, toR)` returns the direction from a cell to
an adjacent one, or `nil` for any other cell, such as to face a unit along
its route. To turn a facing one step counterclockwise, use `facing % 6 + 1`;
clockwise is `(facing + 4) % 6 + 1`.

`Hex.rotate(q, r, turns, centerQ, centerR)` turns a cell around a center in
steps of 60 degrees. Positive turns go counterclockwise, the way the
direction numbers run, and the center defaults to cell `0, 0`. Rotate each
cell of a shape to aim it:

```luau
-- A cone that widens toward the east of cell 0, 0.
local CONE = { { 1, 0 }, { 2, -1 }, { 2, 0 }, { 1, 1 } }

for _, cell in ipairs(CONE) do
  local q, r = Hex.rotate(cell[1], cell[2], facing - 1)
  -- casterQ + q, casterR + r is inside the cone
end
```

## Store cells in tables

`Hex.key(q, r)` returns an integer for a cell, and `Hex.unkey(key)` returns
the cell. Use keys for map data, visited sets and search results instead of
building strings such as `q .. "," .. r`:

```luau
local terrain: { [number]: string } = {}
terrain[Hex.key(2, -1)] = "forest"

for key, kind in pairs(terrain) do
  local q, r = Hex.unkey(key)
  -- ...
end
```

Keys need whole-number coordinates between -33554431 and 33554431, and raise
an error otherwise.

## Lines, rings and ranges

`Hex.line`, `Hex.ring` and `Hex.range` call a function for each cell instead
of returning a list. Return `false` from the function to stop early; the
walk then returns `false`, and otherwise `true`.

| Walk | Cells visited |
| --- | --- |
| `Hex.line(fromQ, fromR, toQ, toR, visit)` | From the first cell to the second, both included, one step at a time |
| `Hex.ring(q, r, radius, visit)` | Every cell exactly `radius` steps away, from the east cell counterclockwise |
| `Hex.range(q, r, radius, visit)` | Every cell within `radius` steps, the center first and then each ring outward |

A line of sight stops at the first wall:

```luau
local walls: { [number]: boolean } = {}
local visible = Hex.line(unitQ, unitR, targetQ, targetR, function(q, r)
  return not walls[Hex.key(q, r)]
end)
```

Extra arguments after the function are passed to it after `q` and `r`. A
function defined once and given its data this way avoids creating a closure
on every call:

```luau
local function mark(q: number, r: number, cells: { [number]: boolean })
  cells[Hex.key(q, r)] = true
end

Hex.range(unitQ, unitR, 3, mark, highlighted)
```

A range of radius `n` holds `1 + 3 * n * (n + 1)` cells. It counts steps and
ignores terrain; for movement costs and blocked cells, use a
[search](#movement-ranges-and-routes).

`Hex.round(q, r)` returns the cell nearest to fractional axial coordinates,
such as a position between two cell centers.

## Movement ranges and routes

`Hex.search()` creates a search that finds the cheapest routes across cells
with different movement costs. Give it a function that returns the cost of
moving into a cell, or `nil` for a cell that cannot be entered:

```luau
local MOVE_COST: { [string]: number } = {
  road = 0.5,
  grass = 1,
  forest = 2,
}

local function enter(
  q: number,
  r: number,
  fromQ: number,
  fromR: number,
  terrain: { [number]: string }
): number?
  local kind: string? = terrain[Hex.key(q, r)]
  if kind == nil or kind == "water" then
    return nil
  end
  return MOVE_COST[kind]
end
```

The function receives the cell entered, the cell moved from and any extra
arguments given to the search, here the terrain table. The cell moved from
allows costs such as climbing onto higher ground or crossing a river edge.
Costs must be positive numbers. Return `nil` for cells outside the map:
a search ends only when it runs out of budget or of cells it can enter.

`search:range(q, r, budget, cost, ...)` finds every cell reachable from a
start for at most `budget`, such as a unit's movement points, and returns how
many it found. The start counts, at cost 0. Afterwards the search answers
questions about the result without searching again:

```luau
local reach = Hex.search()
reach:range(unitQ, unitR, movesLeft, enter, terrain)

function love.draw()
  reach:each(function(q, r)
    love.graphics.polygon("fill", layout:corners(q, r))
  end)
end

function love.mousepressed(x, y)
  local q, r = layout:fromPixel(x, y)
  local route = {}
  if reach:path(q, r, function(stepQ, stepR)
    table.insert(route, { stepQ, stepR })
  end) then
    movesLeft -= reach:costTo(q, r) or 0
    -- walk the unit along route, which starts at its own cell
  end
end
```

| Method | Result |
| --- | --- |
| `search:reached(q, r)` | Whether the last search reached a cell |
| `search:costTo(q, r)` | Cheapest cost to reach a cell, or `nil` |
| `search:path(q, r, visit, ...)` | Visits the route from the start to a reached cell, start first; `false` if the cell was not reached |
| `search:each(visit, ...)` | Visits each reached cell with its cost, cheapest first |
| `search:count()` | Number of cells reached |

`search:find(q, r, goalQ, goalR, budget, cost, ...)` finds the cheapest route
to one cell and returns whether it found one. Pass `math.huge` as the budget
to search the whole map. It estimates the remaining cost from the distance to
the goal, so it searches toward the goal and settles fewer cells than a range.
The estimate assumes each step costs at least `minStepCost`, 1 by default.
When cheaper steps exist, such as roads at 0.5, create the search with
`Hex.search({ minStepCost = 0.5 })`; a cheaper step raises an error, because
the estimate could then miss the cheapest route. `minStepCost = 0` turns the
estimate off. Ranges ignore `minStepCost`.

A search keeps its results until its next `range` or `find` and then reuses
its tables, so repeating a search allocates nothing once its tables have grown
to fit. Use one search for each
result you keep, such as one for the selected unit's range and another for a
route beyond it. Do not start a new search on the same object from inside
its `path` or `each` function.

Zones of control, occupied cells and other unit rules stay in game code.
Express them in the cost function, which can read the extra arguments.

In LÖVE on an Apple Silicon Mac, where LÖVE runs LuaJIT with its compiler
off, a 12-point movement range on a 256 by 256 map with random terrain costs
took about 0.5 ms. A route between opposite corners of that map took about
100 ms, or about 30 ms with the compiler on. Run the hex scout example with `TUA_HEX_SMOKE=1` to measure
on your own machine.

## Draw a grid and pick a cell

`Hex.layout` describes how cells sit on screen. Give either `size`, the
distance from a cell's center to a corner, or `width` and `height`, the
pixel size of a cell's bounding box, such as the size of its sprite:

```luau
local layout: HexLayout = Hex.layout({
  size = 32,
  orientation = "pointy",
  originX = 400,
  originY = 300,
})

function love.draw()
  Hex.range(0, 0, 4, function(q, r)
    love.graphics.polygon("line", layout:corners(q, r))
  end)
  local q, r = layout:fromPixel(love.mouse.getPosition())
  love.graphics.polygon("fill", layout:corners(q, r))
end
```

`orientation` is `"pointy"`, with a corner at the top and rows of cells, or
`"flat"`, with a flat top and columns of cells. It defaults to `"pointy"`.
`originX` and `originY` give the pixel center of cell `0, 0` and default to 0.

| Method | Result |
| --- | --- |
| `layout:toPixel(q, r)` | Pixel center of a cell |
| `layout:fromPixel(x, y)` | Cell under a pixel |
| `layout:corners(q, r)` | Twelve numbers: the x and y of each corner, ready for `love.graphics.polygon` |
| `layout:toOffset(q, r)` | Column and row of a cell |
| `layout:fromOffset(column, row)` | Cell at a column and row |

With `width` and `height`, cell spacing matches the sprite exactly. A pointy
layout places cells `width` apart in a row and rows `height * 0.75` apart; a
flat layout places columns `width * 0.75` apart and cells `height` apart in a
column. Unequal width and height also suit squashed or isometric-looking
maps.

`fromPixel` expects positions in the layout's own coordinates. When drawing
through a [camera](camera.md) or a [virtual resolution](shove.md), convert the
pointer to world coordinates first.

## Rectangular maps and offset coordinates

Map editors and 2D arrays store a hex map as rows and columns in which every
other row, or every other column, is shifted by half a cell. A pointy layout
shifts rows and a flat layout shifts columns. `stagger` says which ones:
`"odd"`, the default, shifts odd rows right or odd columns down; `"even"`
shifts even ones. Rows and columns count from 0. In Tiled, a stagger axis
of Y is a pointy layout and X is a flat one, and the stagger index matches
`stagger`.

```luau
local layout = Hex.layout({
  width = 32,
  height = 28,
  stagger = "odd",
})

for row = 0, rows - 1 do
  for column = 0, columns - 1 do
    local q, r = layout:fromOffset(column, row)
    terrain[Hex.key(q, r)] = map[row + 1][column + 1]
  end
end
```

Convert to axial coordinates for distance, neighbors and walks, which are
simpler there, and back with `layout:toOffset(q, r)` to read the map again.
Subtract 1 from Lua's 1-based array indices before converting, as above, so
that the odd and even rows stay the same.

## API reference

`Hex.layout(options)` returns a `HexLayout`. Its options table has the type
`HexLayoutOptions`, with `HexOrientation` and `HexStagger` for its two
choices. `Hex.search(options)` returns a `HexSearch`, with options of type
`HexSearchOptions`. Each name can annotate game code. Layout and search
methods use colon calls.
For plain Lua, `local Hex = require("tuahex")` imports the same optional
runtime.

| Function | Result |
| --- | --- |
| `Hex.distance(fromQ, fromR, toQ, toR)` | Steps between two cells |
| `Hex.neighbor(q, r, direction)` | Adjacent cell in direction 1 to 6 |
| `Hex.round(q, r)` | Nearest cell to fractional coordinates |
| `Hex.direction(fromQ, fromR, toQ, toR)` | Direction 1 to 6 to an adjacent cell, or `nil` |
| `Hex.rotate(q, r, turns, centerQ, centerR)` | Cell turned counterclockwise in 60 degree steps |
| `Hex.key(q, r)`, `Hex.unkey(key)` | Integer key for a cell, and the cell for a key |
| `Hex.line`, `Hex.ring`, `Hex.range` | Call a function for each cell; `true` unless it returned `false` |
| `Hex.layout(options)` | Layout for pixels and offset coordinates |
| `Hex.search(options)` | Reusable search for movement ranges and routes |

Directions, radii, keys, visit functions, layout and search options,
search budgets and step costs are checked, and invalid values raise an error
at the calling line. A search whose cost function raises an error keeps no
results. The pure coordinate functions
accept any numbers and do not check them.

## Try it

The hex scout example highlights a scout's movement range on terrain with
different costs and previews the cheapest route to the hovered cell. Routes
beyond this turn's moves are planned and walked as far as the moves allow.

![Hex scout example showing a highlighted movement range and a route preview](assets/features/hex-grids.png)

*Captured by the example's automated replay.*

```sh
cd examples/hex-scout
tua build
love build
```

The [feature tour](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/hex.tua)
builds a layout, picks the cell under a point, marks a range and finds a
route.
