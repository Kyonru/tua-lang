# Layout playground

See why the **Destination** box extends past its card. Resize the row, inspect
the children's constraints and compare the animated card with its target.

![The inspector reports a 260 px minimum with only 196 px available](../../../docs/assets/examples/layout-playground.png)

Run from this folder with LÖVE 11.5 installed.

```sh
tua check
tua build
love build
```

| Action | Control |
| --- | --- |
| Select a node | Click the artwork or a tree row, or use **Tab** |
| Change width | Drag the slider or press **Left** or **Right** |
| Switch between a narrow and wide card | **Space** |
| Clip the children to the card's inner rectangle | **C** or **Clip** |
| Force a new measurement | **R** with guides on |
| Toggle inspection | **D** or **Guides** |
| Exit | **Esc** |

## Follow the numbers

The 368 px row reserves 32 px for padding, 124 px for the landscape and
16 px for the gap. That leaves 196 px. The destination has a 260 px minimum,
so the row overflows by 64 px. Drag to **432 px** to fit it exactly.
Clipping hides the excess while keeping the original constraints.

[main.tua](src/main.tua) calls [`Layout.inspect`](../../../docs/features/layout.md#inspect-a-layout)
once per frame with guides enabled. Turning guides off releases the report
and uses ordinary `card:arrange`. The game owns the selection and labels in
[panel.tua](src/panel.tua), the animated width and the clipping rectangle.
[route.tua](src/route.tua) draws the art without reading the report.

[overlay.tua](src/overlay.tua) draws the root's spacing and overflow, the
selected bounds and anchor in cyan, and the moving edge in white. Recalculated
nodes flash gold for a quarter second. The counters describe only the latest
pass. A **Cached** row can still overflow.

## Inspect from VS Code or VSCodium

Choose **Tua: Run with Layout Inspector**. Press **D** to hide the in-game guides, then
choose **Pick in game** in the sidebar. Click **Pine Ridge** and open
**Creation site**. Press **Right** eight times in the game to clear the
64 px width warning. The [inspector guide](../../../docs/tooling/debugging/inspector.md#inspect-layouts)
explains how the game shares its animation and clip with the picker.

In `src/main.tua`, open Quick Fix on `local image = Layout.box(...)` and
choose **Inspect in running game**. Use **Try width…** to change 124 to 100.
Review **Apply to source…** before confirming. Undo reverses the buffer edit.
**Reset width** restores the live instance.

After building the example, run `node editors/vscode/scripts/layout-inspector-e2e.js`
from the repository root to replay this interaction with LÖVE. Set
`TUA_LOVE` to your LÖVE executable outside the default macOS installation.

## Capture the example

From the repository root, choose a new output directory. Frame 9 supplies
the guide image. The replay also tests clipping, selection, cache reuse,
invalidation, resizing and disabling inspection.

```sh
python3 scripts/love_replay.py --project examples/framework/layout-playground \
  --scenario examples/framework/layout-playground/tests/replay.lua --frames 60 \
  --fps 30 --tua target/debug/tua --love /Applications/love.app/Contents/MacOS/love \
  --capture --output target/layout-playground
```

The [Manrope](src/fonts/manrope-OFL.txt) and [Space Mono](src/fonts/spacemono-OFL.txt)
fonts use the SIL Open Font License. See the [font sources](../../dialogue/showcase/src/assets/fonts/README.md).
