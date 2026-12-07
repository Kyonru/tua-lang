# Relay Room

Take an access card from a maintenance bay and reach the green extraction pad
without raising the alarm. This is one original procedural stealth room inspired
by [Grand Heist](https://xagesx.itch.io/grand-heist).

From the repository root, run:

```sh
cd examples/scene3d-relay-room
tua build
love build
```

Use a Tua compiler built from this checkout and LÖVE 11.5. On macOS, you can
replace `love build` with `/Applications/love.app/Contents/MacOS/love build`.

| Input | Action |
| --- | --- |
| WASD or arrows | Move |
| Hold either Shift | Crouch |
| E | Use the door reader |
| R | Restart |
| Escape | Quit |

Hold Shift to pass under the low rack on the left. Releasing Shift under the rack
keeps you crouched until you have room to stand. Walk close to the amber card to
collect it, then use the reader by the east door. The amber floor rays show the
guard's facing and approximate sight lines at eye height. Watch the detection
meter when crossing an exposed lane. Break sight before it fills.

## Game rules

- [`room.tua`](src/room.tua) uses `SceneCharacter:tryHeight` and
  `SceneCharacter:move` for clearance and motion. It polls nonblocking
  keycard and extraction sensors and raises the visible door and its blocker
  using the same retained placement.
- [`vision.tua`](src/vision.tua) checks range and heading, then casts from the
  guard's eye to the player's upper body and torso. The game owns the patrol
  pattern, sample heights, suspicion rate, decay, alarm, and win conditions.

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

The native replay drives the game with keyboard inputs, then saves captures of
the low-clearance warning, extraction, and the alarm.
