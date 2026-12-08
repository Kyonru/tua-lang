# Relay Room

Take an access card from a maintenance bay and reach the green extraction pad
without raising the alarm. This original stealth room was inspired by
[Grand Heist](https://xagesx.itch.io/grand-heist). The shop and both characters use
[Kenney's Mini Shop](https://kenney.nl/assets/mini-shop). The security props use
[Kenney's Prototype Kit](https://kenney.nl/assets/prototype-kit).

From the repository root, run:

```sh
cd examples/scene3d-relay-room
tua build
love build
```

Use a Tua compiler built from this checkout, Python 3.9 or later for importing
the models, and LÖVE 11.5. On macOS, you can replace `love build` with
`/Applications/love.app/Contents/MacOS/love build`.

| Input | Action |
| --- | --- |
| WASD or arrows | Move relative to the camera |
| Hold either Shift | Crouch |
| Z / X | Ease the camera left / right by 45° |
| E | Use the door reader |
| R | Retry the current layout |
| N | Generate a new layout |
| Escape | Quit |

Hold Shift to pass under the low rack between the starting bay and the keycard.
Releasing Shift under the rack keeps you crouched until you have room to stand.
Walk close to the amber card to collect it, then use the reader by the extraction
door. The animated cone on the floor shows the guard's approximate sight line
at eye height. The edges of the screen warm when you are spotted and fade when
you break sight. Keep the detection meter from filling. Enter the green
extraction pad to advance automatically after a short pause.

The room number is its seed. A maze connects the keycard bay to the
extraction door. Its center is cleared into an open floor where the guard
patrols, with maze corridors around it. To replay a specific layout later, set
`TUA_RELAY_SEED` when launching from this project's directory:

```sh
TUA_RELAY_SEED=614 love build
```

## Game rules

- [`maze.tua`](src/maze.tua) generates a seeded sidewinder maze using `Rot`,
  carves the central floor, and keeps a route around it.
  [`layout.tua`](src/layout.tua) turns the remaining wall cells into 3D
  placements and puts the guard's patrol inside the clearing.
- [`view.tua`](src/view.tua) eases the orthographic camera between eight fixed
  headings at a 28° downward angle. Movement follows the screen axes
  throughout each turn.
- [`art.tua`](src/art.tua) tiles the shop floor and fits the visual modules to
  the collision boxes. Both actors share the Mini Shop employee model and
  have independent animation players. The courier holds the crouch pose at
  rest and plays a slower walk cycle at crouch height while moving.
- [`effects.tua`](src/effects.tua) draws a shader-driven floor plane against
  scene depth and composites the animated vignette before drawing the HUD.
  World-space sparks mark keycard pickup and the alarm.
- [`room.tua`](src/room.tua) uses `SceneCharacter:tryHeight` and
  `SceneCharacter:move` for clearance and motion. It polls nonblocking
  keycard and extraction sensors and raises the door's collision box. The
  imported door model follows the same lift distance.
- [`vision.tua`](src/vision.tua) checks range and heading, then casts from the
  guard's eye to the player's upper body and torso. The game owns the patrol
  pattern, sample heights, suspicion rate, decay, alarm, and win conditions.

The bundled GLBs and their textures come from the `Models/GLB format`
directories. The [Mini Shop 2.1 license](models/mini-shop/License.txt) and
[Prototype Kit 1.0 license](models/License.txt) are both CC0.

## Scene3D findings

- The raycast and actor hitboxes support occlusion. A reusable visibility
  query could handle a set of target samples and their aggregation. The game
  still chooses detection thresholds and suspicion rules.
- Sphere queries can select sensors. The available overlap and monitor calls
  use a sphere, while the player moves as a capsule. Relay Room chooses a
  deliberate pickup radius. A capsule monitor could track exact body entry
  and exit for games that need it.
- The public runtime supplies the ray, filter, and moving placement contracts
  through inferred calls. Verified explicit annotations for `SceneRay`,
  `SceneQueryFilter`, and `ScenePrimitiveInstance` still report `TL1001` on
  this checkout. This example uses explicit world and character annotations and
  infers those three boundaries.

[Scene3D movement and sensors](../../docs/experimental-3d/movement.md) ·
[Scene3D reference](../../docs/experimental-3d/reference.md)

## Verify

From this example's directory:

```sh
tua fmt --check
tua fmt --check tests/check.lua tests/replay.lua
tua check --deny-warnings
tua build
(cd build && luajit ../tests/check.lua)
```

From the repository root, run a native replay with a new output directory:

```sh
python3 scripts/love_replay.py --project examples/scene3d-relay-room \
  --tua target/debug/tua --love /Applications/love.app/Contents/MacOS/love \
  --scenario examples/scene3d-relay-room/tests/replay.lua \
  --frames 2600 --fps 60 --seed 71 --output /tmp/tua-relay-replay
```

The headless check plays through generated layouts with the guard active.
The native replay checks the fixed room and then completes a generated layout.
It verifies that retry keeps the seed, new-room input changes the shop, and
extraction advances automatically.
