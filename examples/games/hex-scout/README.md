# Hex scout

Run the example with LÖVE 11 and Tua.

```sh
tua build
love build
```

Walk a scout across a generated hex map to find and reach every tower. Each
turn gives six movement points. Roads cost half a point, grass one, forest two
and hills two, or three when climbing from lower ground. Crossing the river
costs two more, except on the road's bridge. Water cannot be entered.

The scout sees up to four cells away. Forests and hills block sight past
them. Cells it has never seen stay dark, cells out of sight are dimmed, and
routes go only through cells it has explored.

| Input | Action |
| --- | --- |
| Hover a cell | Preview the cheapest route and its cost |
| Click | Walk the route, or as far along it as this turn's points allow |
| Space or Enter | End the turn |
| F | Show the next step toward the hovered cell from every explored cell |
| N | Generate a new map |

`src/board.tua` holds the game state. One `Hex.search` finds every cell the
scout can reach this turn, and a second plans routes beyond that range. A
third searches outward from the hovered cell, so `search:previous` gives every
explored cell its next step toward it. `Hex.visible` decides what the scout
sees. The river is a set of `Hex.edgeKey` keys, and the movement cost adds the
crossing when a step crosses one. The map is built from offset rows and
columns, and `Hex.line` lays the road.

`src/main.tua` draws the cells with `layout:corners` and the river with
`layout:edge`, visits only the rows and columns that `layout:offsetBounds`
puts on screen, and picks the cell under the pointer with `layout:fromPixel`.

Cells appear in waves: every cell fades in a little above its place and then
drops into it. A new map appears from its center. The cells the scout sees
while walking stay under the fog until it stops, then appear in a wave from
where it landed. `src/reveal.tua` works out each cell's fade and drop from
one clock and the time its wave reaches it, which grows with the cell's
`Hex.distance` from where the wave starts. Clicks, Space and F wait until a
new map has appeared.

Set `TUA_HEX_SMOKE=1` when launching the built game to measure searches and
fields of view on 64 x 64 and 256 x 256 maps and exit.

## Native replay

From the repository root, use the installed LÖVE executable and a fresh output
path to watch the board appear, preview and walk a route, watch what the
scout saw appear where it landed, plan a route beyond the movement range, show
the flow toward it, end the turn and walk part of the way.

```sh
python3 scripts/love_replay.py --project examples/games/hex-scout \
  --tua target/debug/tua --love /Applications/love.app/Contents/MacOS/love \
  --scenario examples/games/hex-scout/tests/replay.lua \
  --frames 350 --fps 60 --output /tmp/tua-hex-scout-replay
```

CI runs this replay on Linux. `make hex-scout-replay LOVE=/path/to/love` runs it
locally.
