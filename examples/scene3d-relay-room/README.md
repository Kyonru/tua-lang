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
| Z / X | Rotate the camera left / right by 45° |
| E | Use the door reader |
| R | Restart |
| Escape | Quit |

Hold Shift to pass under the low rack between the starting bay and the keycard.
Releasing Shift under the rack keeps you crouched until you have room to stand.
Walk close to the amber card to collect it, then use the reader by the extraction
door. The animated cone on the floor shows the guard's approximate sight line
at eye height. The edges of the screen warm when you are spotted and fade when
you break sight. Keep the detection meter from filling.

## Game rules

- [`view.tua`](src/view.tua) gives the room an orthographic camera with eight
  fixed headings. The diagonal views are isometric and movement follows the
  screen axes at each heading.
- [`art.tua`](src/art.tua) tiles the shop floor and fits the visual modules to
  the collision boxes. Both actors share the Mini Shop employee model and
  have independent animation players. The courier plays the crouch clip and
  scales to fit under the rack.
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
  --frames 1200 --fps 60 --seed 71 --output /tmp/tua-relay-replay
```

The native replay drives the game with keyboard inputs. It checks camera
rotation, the warning vignette, and its recovery after breaking sight. It
saves captures of the camera views, keycard sparks, extraction, and the alarm.
