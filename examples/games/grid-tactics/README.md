# Grid tactics

Run the example with LÖVE 11 and Tua.

```sh
tua build
love build
```

Move three explorers across a generated square map to collect every gem.
Units move in eight directions. Floor costs one movement point and rubble
two, and diagonal steps cost about 1.4 times as much. Walls cannot be entered,
and a diagonal step cannot pass a wall's corner.

Units take turns in order of time. Ada acts every 3 time units and moves 5
points, Bram every 4 and moves 6, and Cyd every 5 and moves 8. Units that
share a time act in the order they were queued.

| Input | Action |
| --- | --- |
| Hover a cell | Preview the cheapest route and its cost |
| Click | Move along the route, or as far along it as the unit's points allow |
| Space or Enter | Wait: skip the active unit's move |
| N | Generate a new map |

`src/board.tua` holds the game state. A `PriorityQueue` holds the units by the
time of their next action. One `Grid.search` finds every cell the active unit
can reach, and a second plans routes beyond that range. A four-way search digs
passages through walls when the map is generated, so every gem can be reached.
`src/main.tua` draws the map and picks the cell under the pointer.

Set `TUA_GRID_SMOKE=1` when launching the built game to compare `Grid.search`
with `Rot.Path` on a 500 x 500 map and exit.

## Native replay

From the repository root, use the installed LÖVE executable and a fresh output
path to preview and take a diagonal route, plan a route beyond the movement
range, wait, and move another unit part of the way.

```sh
python3 scripts/love_replay.py --project examples/games/grid-tactics \
  --tua target/debug/tua --love /Applications/love.app/Contents/MacOS/love \
  --scenario examples/games/grid-tactics/tests/replay.lua \
  --frames 230 --fps 60 --output /tmp/tua-grid-tactics-replay
```

CI runs this replay on Linux. `make grid-tactics-replay LOVE=/path/to/love` runs
it locally.
