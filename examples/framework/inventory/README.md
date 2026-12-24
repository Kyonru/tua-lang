# Mineral cabinet

Browse 10,000 synthetic gemstones with a scrollable grid and a fixed detail panel.
Only the visible stones and the selected specimen need to be drawn.

![The mineral cabinet with the third stone selected](../../../docs/assets/examples/mineral-cabinet.png)

```sh
tua check
tua build
love build
```

Click a stone or use the **arrow keys** or **D-pad** to select one.
Connect a gamepad before starting the example. It uses the first joystick
reported by LÖVE. Left and right stop at the row edges. Moving down to
a short final row selects the closest available column.
**Home** and **End** jump to the first and last stones. The **wheel** scrolls
without changing the selection. Resize the window to see the column count
change. **Esc** exits.

## Follow one selection

1. [main.tua](src/main.tua) creates a [Layout grid](../../../docs/features/layout.md#scroll-an-inventory)
   with a count, a cell size and a gap. A row gives the remaining width to the details.
2. `grid:indexAt` converts a pointer position to an item ID. The selection
   stays the same if the pointer is over a gap.
3. [`grid:neighbor`](../../../docs/features/layout.md#navigate-by-direction) finds
   the next stone for keyboard and D-pad input.
   `grid:reveal` supplies a vertical offset. The game applies it immediately
   and clips drawing to `grid.viewport`.
4. `grid:visibleRange` bounds the drawing loop. Each iteration reuses a single
   `LayoutRect`. [stones.tua](src/stones.tua) generates facets and labels from
   the item ID, so there is no table of 10,000 drawings.

The bundled [Lora](src/fonts/lora-OFL.txt) and [Space Mono](src/fonts/spacemono-OFL.txt)
fonts use the SIL Open Font License.

## Replay

After building, run `(cd build && lua ../tests/input.lua)` from this folder
to check mouse, keyboard and simulated D-pad transitions without a window.

Run this from the repository root with an installed LÖVE 11.5 executable.
Choose a new output directory each time. Frame 2 supplies the guide image.

```sh
python3 scripts/love_replay.py --project examples/framework/inventory \
  --scenario examples/framework/inventory/tests/replay.lua --frames 66 \
  --tua target/debug/tua --love /Applications/love.app/Contents/MacOS/love \
  --capture --output target/mineral-cabinet
```

On resize, `detail:setWidth(...)` changes only the sidebar width. Its height still fills the row.
