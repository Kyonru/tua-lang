---
icon: lucide/hexagon
---

# Hex grids

`Hex` extends the [game math helpers](vectors.md) to hexagonal maps. It
measures distance between cells, walks lines, rings and ranges, works out
what a unit can see, finds movement ranges and cheapest routes over terrain
costs, and converts between cells, pixels and the offset coordinates of
rectangular map files. Cells are
plain numbers, so the helpers allocate nothing and suit per-frame picking and
searches. `Hex` works in ordinary Lua and LÖVE games, and Tua
bundles its runtime only when referenced. [Square grids](square-grids.md)
offer the same searches on square maps.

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

`Hex.diagonal(q, r, index)` returns one of the six cells two steps away that
sit between two neighbors. Diagonal `index`, from 1 to 6, lies between
directions `index` and `index + 1`.

`Hex.reflect(q, r, axis, centerQ, centerR)` mirrors a cell across a line
through a center, which defaults to cell `0, 0`. `axis` is `"q"`, `"r"` or
`"s"`, the cube coordinate the mirror keeps. On a pointy layout, `"r"`
mirrors left and right; on a flat layout, `"q"` mirrors top and bottom. The
other two axes mirror across lines turned 60 degrees. To mirror the other
way, turn the reflected cell half a circle with `Hex.rotate(q, r, 3)`.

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

## Walls and rivers between cells

`Hex.edgeKey(q, r, direction)` returns an integer for the edge between a cell
and its neighbor in a direction. Both cells give the same key, so a wall or a
river stored once applies to moves in both directions:

```luau
local rivers: { [number]: boolean } = {}
rivers[Hex.edgeKey(2, 0, 6)] = true

local function enter(
  q: number,
  r: number,
  fromQ: number,
  fromR: number,
  rivers: { [number]: boolean }
): number?
  local direction = Hex.direction(fromQ, fromR, q, r)
  if direction ~= nil and rivers[Hex.edgeKey(fromQ, fromR, direction)] then
    return 3 -- wading across costs more
  end
  return 1
end
```

`Hex.unkeyEdge(key)` returns a cell and a direction from 1 to 3 that name the
edge. Edge keys never equal cell keys, so one table can hold both.
`layout:edge(q, r, direction)` returns the x and y of the edge's two ends,
ready for `love.graphics.line`:

```luau
for key in pairs(rivers) do
  local q, r, direction = Hex.unkeyEdge(key)
  love.graphics.line(layout:edge(q, r, direction))
end
```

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
on every call. The checker types `q` and `r` but not the extra arguments, so
annotate their parameters:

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

## Field of view

`Hex.visible(q, r, radius, blocks, visit, ...)` calls `visit` for each cell
within `radius` steps that a viewer on cell `q, r` can see. `blocks(q, r, ...)`
says whether a cell blocks sight. A blocking cell is seen itself but hides
the cells behind it. The viewer's cell comes first, then each ring outward.
Extra arguments go to both functions, and returning `false` from `visit`
stops early:

```luau
local function blocksSight(q: number, r: number, terrain: { [number]: string }): boolean
  return terrain[Hex.key(q, r)] == "forest"
end

local function reveal(
  q: number,
  r: number,
  _terrain: { [number]: string },
  explored: { [number]: boolean }
)
  explored[Hex.key(q, r)] = true
end

Hex.visible(unitQ, unitR, 4, blocksSight, reveal, terrain, explored)
```

A cell is visible when a straight line from the viewer's cell to it passes no
blocking cell. Where the line runs exactly between two cells, it counts as
clear if it is clear on either side. Sight is therefore symmetric: when one
open cell sees another, the other sees it too.

Each cell checks its own line, so the work grows with the cube of the radius.
In LÖVE on an Apple Silicon Mac, a radius of 10 took about 0.5 ms with
LuaJIT's compiler off, LÖVE's default there, and about 0.1 ms with it on.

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
| `search:previous(q, r)` | The cell before this one on its cheapest route, or `nil` for the start and cells not reached |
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

### Many units, one target

To send many units to one cell, search once outward from the target. Each
unit then reads `search:previous` on its own cell to find its next step, and
`search:costTo` gives its remaining cost. The search runs backward, so the
cost function returns the cost of the step a unit takes from `q, r` toward
`fromQ, fromR`, and `nil` when a unit cannot stand on `q, r`:

```luau
local flow = Hex.search()

local function toward(
  q: number,
  r: number,
  fromQ: number,
  fromR: number,
  terrain: { [number]: string }
): number?
  if enter(q, r, fromQ, fromR, terrain) == nil then
    return nil
  end
  return enter(fromQ, fromR, q, r, terrain)
end

flow:range(targetQ, targetR, math.huge, toward, terrain)

for _, unit in ipairs(units) do
  local nextQ, nextR = flow:previous(unit.q, unit.r)
  if nextQ ~= nil and nextR ~= nil then
    -- step the unit to nextQ, nextR
  end
end
```

When every step costs the same in both directions, the ordinary cost function
works unchanged.

In LÖVE on an Apple Silicon Mac, where LÖVE runs LuaJIT with its compiler
off, a 12-point movement range on a 256 by 256 map with random terrain costs
took about 0.5 ms. A route between opposite corners of that map took about
110 ms, or about 25 ms with the compiler on. Run the hex scout example with
`TUA_HEX_SMOKE=1` to measure on your own machine.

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
| `layout:edge(q, r, direction)` | Four numbers: the x and y of each end of the edge toward a neighbor |
| `layout:toOffset(q, r)` | Column and row of a cell |
| `layout:fromOffset(column, row)` | Cell at a column and row |
| `layout:offsetBounds(x, y, width, height)` | First column, first row, last column and last row that cover a rectangle of pixels |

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

`layout:offsetBounds(x, y, width, height)` returns the columns and rows that
cover a rectangle of pixels. Loop over those instead of the whole map to draw
only what is on screen:

```luau
local firstColumn, firstRow, lastColumn, lastRow =
  layout:offsetBounds(cameraX, cameraY, screenWidth, screenHeight)
for row = math.max(firstRow, 0), math.min(lastRow, rows - 1) do
  for column = math.max(firstColumn, 0), math.min(lastColumn, columns - 1) do
    local q, r = layout:fromOffset(column, row)
    -- draw cell q, r
  end
end
```

The bounds include a margin of one cell, so they cover every cell that
overlaps the rectangle. They can lie outside the map; limit them to the map,
as above.

## API reference

`Hex.layout(options)` returns a `HexLayout`. Its options table has the type
`HexLayoutOptions`, with `HexOrientation` and `HexStagger` for its two
choices. `HexAxis` names the axes of `Hex.reflect`. `Hex.search(options)` returns a `HexSearch`, with options of type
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
| `Hex.diagonal(q, r, index)` | Cell two steps away, between directions `index` and `index + 1` |
| `Hex.reflect(q, r, axis, centerQ, centerR)` | Cell mirrored across an axis through a center |
| `Hex.key(q, r)`, `Hex.unkey(key)` | Integer key for a cell, and the cell for a key |
| `Hex.edgeKey(q, r, direction)`, `Hex.unkeyEdge(key)` | Integer key for the edge between neighbors, and a cell and direction 1 to 3 for a key |
| `Hex.line`, `Hex.ring`, `Hex.range` | Call a function for each cell; `true` unless it returned `false` |
| `Hex.visible(q, r, radius, blocks, visit)` | Call a function for each cell in sight; `true` unless it returned `false` |
| `Hex.layout(options)` | Layout for pixels and offset coordinates |
| `Hex.search(options)` | Reusable search for movement ranges and routes |

Directions, diagonals, reflection axes, radii, keys, visit and blocking
functions, layout and search options, rectangles, search budgets and step
costs are checked, and invalid values raise an error
at the calling line. A search whose cost function raises an error keeps no
results. The pure coordinate functions
accept any numbers and do not check them.

## Try it

The hex scout example highlights a scout's movement range on terrain with
different costs and previews the cheapest route to the hovered cell. The
scout cannot see through forests and hills, and plans only through cells it
has explored. A river along cell edges costs extra to cross, except at the
road's bridge. Routes beyond this turn's moves are planned and walked as far
as the moves allow. Press F to show the next step toward the hovered cell
from every explored cell.

![Hex scout example showing explored terrain, a river, a planned route and arrows toward the hovered cell](assets/features/hex-grids.png)

*Captured by the example's automated replay.*

```sh
cd examples/hex-scout
tua build
love build
```

The [feature tour](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/hex.tua)
builds a layout, picks the cell under a point, marks a range, checks sight,
keys a river edge and finds a route.
