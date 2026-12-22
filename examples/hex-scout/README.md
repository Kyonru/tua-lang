# Hex scout

Run the example with LÖVE 11 and Tua.

```sh
tua build
love build
```

Walk a scout across a generated hex map to reach every tower. Each turn gives
six movement points. Roads cost half a point, grass one, forest two and hills
two, or three when climbing from lower ground. Water cannot be entered.

| Input | Action |
| --- | --- |
| Hover a cell | Preview the cheapest route and its cost |
| Click | Walk the route, or as far along it as this turn's points allow |
| Space or Enter | End the turn |
| N | Generate a new map |

`src/board.tua` holds the game state. One `Hex.search` finds every cell the
scout can reach this turn, and a second plans routes beyond that range. The
map is built from offset rows and columns, and `Hex.line` lays the road.
`src/main.tua` draws the map with `layout:corners` and picks the cell under
the pointer with `layout:fromPixel`.

Set `TUA_HEX_SMOKE=1` when launching the built game to measure searches on
64 x 64 and 256 x 256 maps and exit.

## Native replay

From the repository root, use the installed LÖVE executable and a fresh output
path to preview and walk a route, plan a route beyond the movement range, end
the turn and walk part of the way.

```sh
python3 scripts/love_replay.py --project examples/hex-scout \
  --tua target/debug/tua --love /Applications/love.app/Contents/MacOS/love \
  --scenario examples/hex-scout/tests/replay.lua \
  --frames 270 --fps 60 --output /tmp/tua-hex-scout-replay
```

CI runs this replay on Linux. `make hex-scout-replay LOVE=/path/to/love` runs it
locally.
