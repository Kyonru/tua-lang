# Scene3D island

A small low-poly island seen through a miniature lens. The island has a beach,
a hill with a snowy peak, pines, round trees, rocks, a cabin, a dock and a
hiker resting by the trail. Everything is built in code from flat-colored
triangles. The scene shows the Scene3D
[pixel view, tilt-shift and depth of field](../../../docs/experimental-3d/lens.md).

![The island in a pixel view with tilt-shift](../../../docs/assets/experimental-3d/lens/lens-tilt-shift.png)

## Run

From this directory, use a Tua build with Scene3D and LÖVE 11:

```sh
tua build
love build
```

When using a Tua compiler built in this checkout, run
`../../../target/debug/tua build` for the first command.

| Control | Action |
| --- | --- |
| P | Cycle the pixel view: 180, 240 and 360 lines, then full resolution |
| T | Turn tilt-shift on or off |
| F | Turn depth of field on or off |
| Click | Focus on the clicked point and move the tilt-shift band to it |
| H | Focus on the hiker again |
| Drag | Orbit the island |
| Mouse wheel | Zoom |
| Space | Pause the slow turn |
| Esc | Quit |

## Files

| File | Contents |
| --- | --- |
| `src/lowpoly.tua` | Builds faceted meshes: triangles, cones, boxes, roofs and lumpy blobs colored from a palette image |
| `src/island.tua` | Shapes the island, scatters trees and rocks, and adds the cabin, dock, hiker, hidden colliders and water |
| `src/lens.tua` | The lens settings and the keys that change them |
| `src/main.tua` | The orbiting camera, input, focus easing and HUD |

The terrain triangles split each cell the same way as `Scene3D.heightfield`.
A hidden heightfield with the same heights answers clicks on the ground, so a
click focuses on the facet under the pointer. Hidden boxes cover the cabin and
the hiker. Trees and rocks have no colliders, so a click on one focuses on the
ground behind it.

## Test

From the repository root, `make scene3d-island-replay` replays the controls in
LÖVE. It opens a window. `python3 scripts/render-lens-figures.py` renders the
figures in the lens guide from `tests/figures.lua`.
