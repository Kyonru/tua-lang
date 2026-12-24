---
icon: lucide/grid-3x3
---

# Square grids

`Grid` finds movement ranges and cheapest routes on square maps with
different movement costs, in four or eight directions. It also measures
distance between cells, names the direction between neighbors and turns
cells into integer table keys. Cells are plain `x, y` numbers, so the helpers
allocate nothing and suit per-frame picking and searches. `Grid` works in
ordinary Lua and LÖVE games, and Tua bundles its runtime only when referenced.
[Hex grids](hex-grids.md) offer the same searches on hexagonal maps.

Red Blob Games' [grid parts](https://www.redblobgames.com/grids/parts/#squares)
page describes the cells, edges and corners of square grids, and its
[introduction to A\*](https://www.redblobgames.com/pathfinding/a-star/introduction.html)
explains the searches. The figures on this page are drawn with `Grid` itself
by `scripts/render-grid-figures.py`.

## Cells and directions

A cell is a column `x` and a row `y`, with `y` growing downward as on the
screen. Coordinates can be negative and can start at 0 or 1, whichever suits
the map.

```luau
local x, y = Grid.neighbor(4, 4, 2) -- 5, 3: the cell to the northeast
local facing = Grid.direction(4, 4, 5, 3) -- 2
local steps = Grid.distance(0, 0, 3, 4) -- 7 with four-way movement
local kingSteps = Grid.distance(0, 0, 3, 4, true) -- 4 with diagonal steps
```

`Grid.neighbor(x, y, direction)` takes a direction from 1 to 8, running
counterclockwise from east. Odd directions are orthogonal and even directions
are diagonal, so `for direction = 1, 8, 2` visits the four orthogonal
neighbors:

| 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| East | Northeast | North | Northwest | West | Southwest | South | Southeast |

![Left: the eight neighbors of a cell numbered 1 to 8 counterclockwise from east, with their x, y offsets. Right: a cell owns its north and west edges, and its east and south neighbors own the other two](../assets/features/grids/grid-directions.png)

`Grid.direction(fromX, fromY, toX, toY)` returns the direction from one cell
to an adjacent cell, or `nil` when the cells are not neighbors.

## Store cells in tables

`Grid.key(x, y)` returns an integer for a cell, and `Grid.unkey(key)` returns
the cell. Use keys for map data, visited sets and search results instead of
building strings such as `x .. "," .. y`:

```luau
local terrain: { [number]: string } = {}
terrain[Grid.key(2, 5)] = "rubble"

for key, kind in pairs(terrain) do
  local x, y = Grid.unkey(key)
  -- ...
end
```

Keys need whole-number coordinates between -33554431 and 33554431, and raise
an error otherwise. A map stored in a flat array, such as a Tiled layer, can
keep its own `(y - 1) * width + x` index; the search only needs the cost
function described below.

## Walls between cells

`Grid.edgeKey(x, y, direction)` returns an integer for the edge between a cell
and its east, north, west or south neighbor, directions 1, 3, 5 and 7. Both
cells give the same key, so a wall or a door stored once applies to moves in
both directions. Every edge belongs to one of its two cells: as on the grid
parts page, a cell owns its north and west edges, and `Grid.unkeyEdge(key)`
returns the owning cell and direction 3 or 5. Edge keys never equal cell
keys, so one table can hold both:

```luau
local walls: { [number]: boolean } = {}
walls[Grid.edgeKey(3, 4, 1)] = true -- a wall on the east side of cell 3, 4

local function enter(
  x: number,
  y: number,
  fromX: number,
  fromY: number,
  walls: { [number]: boolean }
): number?
  local direction = Grid.direction(fromX, fromY, x, y)
  if direction ~= nil and direction % 2 == 1 and walls[Grid.edgeKey(fromX, fromY, direction)] then
    return nil
  end
  return 1
end
```

A diagonal step has no edge of its own; decide in the cost function which
edges it must pass, or allow only four-way movement.

![Rooms separated by walls drawn on cell edges, with doors left open. A route from start to goal passes through the doors](../assets/features/grids/grid-walls.png)

To draw the walls, turn each key back into its cell and side. Direction 3 is
the top of the cell and direction 5 its left side:

```luau
local CELL = 32

for key in pairs(walls) do
  local x, y, direction = Grid.unkeyEdge(key)
  if direction == 3 then
    love.graphics.line(x * CELL, y * CELL, (x + 1) * CELL, y * CELL)
  else
    love.graphics.line(x * CELL, y * CELL, x * CELL, (y + 1) * CELL)
  end
end
```

## Movement ranges and routes

`Grid.search()` creates a search that finds the cheapest routes across cells
with different movement costs. Give it a function that returns the cost of
moving into a cell, or `nil` for a cell that cannot be entered:

```luau
local MOVE_COST: { [string]: number } = {
  floor = 1,
  rubble = 2,
}

local function enter(
  x: number,
  y: number,
  fromX: number,
  fromY: number,
  terrain: { [number]: string }
): number?
  local kind: string? = terrain[Grid.key(x, y)]
  if kind == nil or kind == "wall" then
    return nil
  end
  return MOVE_COST[kind]
end
```

The function receives the cell entered, the cell moved from and any extra
arguments given to the search, here the terrain table. The checker types the
cells but not the extra arguments, so annotate their parameters. The cell moved from
allows costs such as climbing a ledge or crossing a fence. Costs must be
positive numbers. Return `nil` for cells outside the map: a search ends only
when it runs out of budget or of cells it can enter.

`search:range(x, y, budget, cost, ...)` finds every cell reachable from a
start for at most `budget`, such as a unit's movement points, and returns how
many it found. The start counts, at cost 0. Afterwards the search answers
questions about the result without searching again:

```luau
local reach = Grid.search({
  diagonals = true,
})
reach:range(unitX, unitY, movesLeft, enter, terrain)

function love.draw()
  reach:each(function(x, y)
    love.graphics.rectangle("fill", x * 32, y * 32, 32, 32)
  end)
end

function love.mousepressed(screenX, screenY)
  local x = math.floor(screenX / 32)
  local y = math.floor(screenY / 32)
  local route = {}
  if reach:path(x, y, function(stepX, stepY)
    table.insert(route, { stepX, stepY })
  end) then
    movesLeft -= reach:costTo(x, y) or 0
    -- walk the unit along route, which starts at its own cell
  end
end
```

| Method | Result |
| --- | --- |
| `search:reached(x, y)` | Whether the last search reached a cell |
| `search:costTo(x, y)` | Cheapest cost to reach a cell, or `nil` |
| `search:path(x, y, visit, ...)` | Visits the route from the start to a reached cell, start first; `false` if the cell was not reached |
| `search:each(visit, ...)` | Visits each reached cell with its cost, cheapest first |
| `search:previous(x, y)` | The cell before this one on its cheapest route, or `nil` for the start and cells not reached |
| `search:count()` | Number of cells reached |

`search:find(x, y, goalX, goalY, budget, cost, ...)` finds the cheapest route
to one cell and returns whether it found one. Pass `math.huge` as the budget
to search the whole map. It estimates the remaining cost from the distance to
the goal, so it searches toward the goal and settles far fewer cells than a
range. The estimate assumes each step costs at least `minStepCost`, 1 by
default. When cheaper steps exist, such as roads at 0.5, create the search
with `Grid.search({ minStepCost = 0.5 })`; a cheaper step raises an error,
because the estimate could then miss the cheapest route. `minStepCost = 0`
turns the estimate off. Ranges ignore `minStepCost`.

`range` is Dijkstra's algorithm and `find` is A\*, with the Manhattan
distance as the estimate for four-way movement and the octile distance,
which counts diagonal steps at `diagonalCost`, for eight-way movement. The
[introduction to A\*](https://www.redblobgames.com/pathfinding/a-star/introduction.html#astar)
shows how the estimate steers the search.

A search keeps its results until its next `range` or `find` and then reuses
its tables, so repeating a search allocates nothing once its tables have grown
to fit. Use one search for each result you keep, such as one for the selected
unit's range and another for a route beyond it. Do not start a new search on
the same object from inside its `path` or `each` function.

Zones of control, occupied cells and other unit rules stay in game code.
Express them in the cost function, which can read the extra arguments.

To send many units to one cell, search once outward from the target and let
each unit follow `search:previous` from its own cell, a
[flow field](https://www.redblobgames.com/pathfinding/a-star/introduction.html#breadth-first-search).
The [hex grids guide](hex-grids.md#many-units-one-target) shows the cost
function for a search that runs backward and an animation of units following
it; it is the same on square cells.

## Diagonal movement

`Grid.search()` moves in four directions. `Grid.search({ diagonals = true })`
adds the four diagonal steps:

![The same map searched three ways. Four-way movement takes 13 steps around the walls; with diagonals, 9 steps that still go around a wall's corner; with cutCorners, 6 steps that squeeze between two walls that touch at a corner](../assets/features/grids/grid-movement.png)

| Option | Default | Effect |
| --- | --- | --- |
| `diagonals` | `false` | Move in eight directions instead of four |
| `diagonalCost` | `math.sqrt(2)` | Multiplies the cost of a diagonal step; from 1 to 2 |
| `cutCorners` | `false` | Allow a diagonal step past cells that cannot be entered |
| `minStepCost` | `1` | The cheapest possible step, used by `find` |

A diagonal step costs the entered cell's cost times `diagonalCost`, so a
diagonal step onto rubble that costs 2 costs about 2.83. Use 1 for movement
where every step counts the same, or 1.5 for costs that add up to round
halves.

By default, a diagonal step needs both cells beside it to be enterable from
the cell moved from, so units cannot squeeze between two walls or clip a
wall's corner. The cost function decides what can be entered, so occupied
cells also block the corners next to them. With `cutCorners = true`, the cells
beside the step do not matter.

## Draw a grid and pick a cell

Square cells need no layout object. Multiply by the cell size to draw, and
divide and round down to pick:

```luau
local CELL = 32
local ORIGIN_X = 40
local ORIGIN_Y = 72

local function cellAt(screenX: number, screenY: number): (number, number)
  return math.floor((screenX - ORIGIN_X) / CELL), math.floor((screenY - ORIGIN_Y) / CELL)
end

local function center(x: number, y: number): (number, number)
  return ORIGIN_X + (x + 0.5) * CELL, ORIGIN_Y + (y + 0.5) * CELL
end
```

With a [camera](camera.md), convert the pointer to world coordinates first.

## Compared with Rot.Path

[`Rot.Path`](roguelike.md#maps-and-paths) finds one four-way route through a
`Rot.Map` grid where every step costs 1, and returns a new array of points.
`Grid.search` adds movement costs, movement ranges, eight-way movement, maps
of any size and reusable results. Use `Rot.Path` for quick prototypes on
generated mazes, and `Grid.search` for movement rules in a game.

On a 500 by 500 map, the largest `Rot.Path` accepts, with one cell in ten
walled, both found a route of the same length between opposite corners. In
LÖVE on an Apple Silicon Mac, where LÖVE runs LuaJIT with its compiler off:

| Search | Time | Allocated per search |
| --- | --- | --- |
| `Rot.Path.astar` | 400 ms | 33 MiB |
| `Rot.Path.dijkstra` | 570 ms | 40 MiB |
| `Grid.search():find` | 25 ms | under 1 KiB |
| `Grid.search({ minStepCost = 0 }):find`, with no estimate | 440 ms | under 1 KiB |

With the compiler on, the same searches took about 95 ms, 155 ms, 3 ms and
65 ms.

On the same map with terrain costs from 1 to 3 and eight-way movement, a
12-point movement range took about 0.5 ms, and a route between opposite
corners about 450 ms, or about 95 ms with the compiler on. Run the grid
tactics example with `TUA_GRID_SMOKE=1` to measure on your own machine.

## API reference

`Grid.search(options)` returns a `GridSearch`, with options of type
`GridSearchOptions`. Both names can annotate game code. Search methods use
colon calls. For plain Lua, `local Grid = require("tuagrid")` imports the same
optional runtime.

| Function | Result |
| --- | --- |
| `Grid.distance(fromX, fromY, toX, toY, diagonals)` | Steps between two cells: four-way, or eight-way when `diagonals` is `true` |
| `Grid.neighbor(x, y, direction)` | Adjacent cell in direction 1 to 8 |
| `Grid.direction(fromX, fromY, toX, toY)` | Direction 1 to 8 to an adjacent cell, or `nil` |
| `Grid.key(x, y)`, `Grid.unkey(key)` | Integer key for a cell, and the cell for a key |
| `Grid.edgeKey(x, y, direction)`, `Grid.unkeyEdge(key)` | Integer key for the edge toward an orthogonal neighbor, and the owning cell and direction 3 or 5 for a key |
| `Grid.search(options)` | Reusable search for movement ranges and routes |

Directions, keys, visit functions, search options, budgets and step costs are
checked, and invalid values raise an error at the calling line. A search
whose cost function raises an error keeps no results. `Grid.distance`
accepts any numbers and does not check them.

## Try it

The grid tactics example moves three explorers across a square map with walls
and rubble. A [priority queue](data-structures/priority-queues.md) decides whose turn is next.
The active unit's movement range is highlighted, and hovering a cell previews
the cheapest route, including routes beyond this turn's moves.

![Grid tactics example showing a highlighted movement range and a diagonal route preview](../assets/features/square-grids.png)

*Captured by the example's automated replay.*

```sh
cd examples/games/grid-tactics
tua build
love build
```

The [feature tour](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/grid.tua)
finds an eight-way range and route around a wall and compares four-way
movement.
