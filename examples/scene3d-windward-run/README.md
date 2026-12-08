# Windward Run

Windward Run is a short 3D platformer built with typed Tua and Kenney's Platformer Kit. Jump across two raised decks, board the air ferry, and reach the gold star. Landing on the deck with the flag saves a checkpoint for the rest of the run.

## Play

From this directory, use a Tua build with Scene3D and LÖVE 11:

```sh
tua build
love build
```

When using a Tua compiler built in this checkout, run `../../target/debug/tua build` for the first command.

| Control | Action |
| --- | --- |
| WASD or arrow keys | Move relative to the camera |
| Space | Tap to jump. Hold for 0.18 seconds in the air to fire the jetpack. |
| R | Retry from the checkpoint, or start a fresh run after reaching the summit |
| Esc | Quit |

At the checkpoint, line up with the ferry and wait for it to stop. Jump aboard, release the movement keys while it carries you, then jump to the far deck once it docks. Aim for the gold star on the snowy summit.

The jetpack has 0.4 seconds of thrust. Release Space to save the remaining fuel. A depleted pack takes about two seconds to refill while your feet are on a platform or the ferry. Watch the fuel gauge in the upper right.

## How the platformer works

[`course.tua`](src/course.tua) owns the course, jump velocity, gravity, jump buffering, and checkpoint rules. Scene3D resolves displacement with `body:move` and provides ground support. The course advances the ferry along its track with `translateWithRiders`. The call carries eligible characters, clips their travel against obstacles, and reports the fraction of the requested displacement it applied. The game resolves jumps first so a jumping character leaves the ferry immediately.

[`main.tua`](src/main.tua) reads controls, runs the course at 120 simulation steps per second, and follows the resolved feet with a perspective camera. [`art.tua`](src/art.tua) fits the imported meshes to the deck and ferry collision boxes, then selects Oopi's idle, sprint, jump or fall animation from the resolved movement. The capsule in the course is the player's collision shape.

The course adds thrust before moving the capsule and recharges fuel after checking ground support. [`jetpack.tua`](src/jetpack.tua) uses the resolved pose to place the twin nozzles and emit downward smoke that drifts and fades in world space.

[Scene3D movement](../../docs/experimental-3d/movement.md) · [Scene3D reference](../../docs/experimental-3d/reference.md)

The build imports the bundled Platformer Kit 4.1 GLBs and color texture through Tua's `scene3d-model` pipeline. It generates the Lua modules locally, including Oopi's animation clips. [Kenney Platformer Kit](https://kenney.nl/assets/platformer-kit) · [Bundled CC0 license](models/License.txt)

## Verify

After building, run the gameplay assertions from this directory:

```sh
(cd build && luajit ../tests/replay.lua)
```

The same scenario drives keyboard input through desktop LÖVE and captures the jetpack exhaust. From the repository root:

```sh
python3 scripts/love_replay.py \
  --project examples/scene3d-windward-run --tua target/debug/tua --love love \
  --scenario examples/scene3d-windward-run/tests/replay.lua \
  --frames 1200 --fps 60 --output /tmp/tua-windward-replay
```
