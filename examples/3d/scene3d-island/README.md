# Scene3D island

A small low-poly island seen through a miniature lens. Walk a hiker across
the beach, along the trail and out onto the dock, past pines, round trees,
rocks and a cabin under a snowy peak. Everything is built in code from
flat-colored triangles. The scene shows the Scene3D
[pixel view, tilt-shift and depth of field](../../../docs/experimental-3d/lens.md),
and it plays with a keyboard and mouse or a gamepad, including on a handheld.

![The island in a pixel view with tilt-shift](../../../docs/assets/experimental-3d/lens/lens-tilt-shift.png)

## Run

From this directory, use a Tua build with Scene3D and LÖVE 11:

```sh
tua build
love build
```

When using a Tua compiler built in this checkout, run
`../../../target/debug/tua build` for the first command.

| Keyboard | Gamepad | Action |
| --- | --- | --- |
| Arrows or WASD | D-pad or left stick | Walk |
| Q, E | L2, R2 | Turn the camera around the hiker |
| P | L1 + left face button | Cycle the pixel view, then full resolution |
| T | L1 + top face button | Turn tilt-shift on or off |
| F | L1 + right face button | Turn depth of field on or off |
| Shift + arrows | R1 + D-pad | Move the sun around the island or up and down |
| Mouse wheel | L1 + D-pad up or down | Zoom |
| Tab | L1 + bottom face button | Hide or show the HUD |
| Esc | Menu, or L1 + Select | Quit |
| Click | — | Focus on the clicked point |
| H | — | Focus on the hiker again |
| Drag | — | Orbit and tilt the camera |

Face buttons go by position because controllers label them differently. The
pixel view uses a quarter, a third or half of the window height, so its
blocks stay square: 180, 240 and 360 lines at 720 pixels, or 120, 160 and 240
on a 640×480 handheld. The HUD shows the controls for the device in use and
the frame rate.

## Files

| File | Contents |
| --- | --- |
| `src/lowpoly.tua` | Builds faceted meshes: triangles, cones, boxes, roofs and lumpy blobs colored from a palette image |
| `src/island.tua` | Shapes the island, scatters trees and rocks, and adds the cabin, dock, hiker model, hidden colliders and water |
| `src/hiker.tua` | Walks the hiker's character capsule, turns it toward its heading and keeps it out of the sea |
| `src/lens.tua` | The lens settings |
| `src/sunlight.tua` | Moves the sun and warms its color near the horizon |
| `src/hud.tua` | Draws the settings panel, hint strip and frame counter |
| `src/main.tua` | Input, the camera that follows the hiker, and focus easing |

The terrain triangles split each cell the same way as `Scene3D.heightfield`.
A hidden heightfield with the same heights carries the hiker and answers
clicks, so a click focuses on the facet under the pointer. Hidden boxes block
the cabin, the trees and the rocks, and invisible rails along the dock keep
the hiker on its planks. A step counts only if it ends on support above the
water, so the hiker walks the beach but not into the sea.

## Test

From the repository root, `make scene3d-island-replay` replays the keyboard
and mouse controls in LÖVE. It opens a window. The replay also walks a hiker
to the shore, toward the cabin and to the end of the dock, and checks where
each walk stops. `python3 scripts/render-lens-figures.py` renders the figures
in the lens guide from `tests/figures.lua`.
