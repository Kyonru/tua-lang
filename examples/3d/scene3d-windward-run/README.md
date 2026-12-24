# Windward Run

Windward Run is a 3D platformer built with typed Tua and Kenney's Platformer Kit. In Standard, follow the floating islands to the gold star. The first level has five islands, and each star loads a level with one more. Challenge keeps generating islands as long as you keep landing.

The game uses [FixedStep](../../../docs/features/fixed-step.md) for its 120 Hz simulation
with a 100 ms frame clamp and up to 12 ticks per update.

## Play

From this directory, use a Tua build with Scene3D and LÖVE 11:

```sh
tua build
love build
```

When using a Tua compiler built in this checkout, run `../../../target/debug/tua build` for the first command.

| Control | Action |
| --- | --- |
| WASD or arrow keys | Move relative to the camera |
| Space | Tap to jump. Hold to fire the jetpack. Base ignition delay is 0.18 seconds. |
| F | Use your equipped midair skill once per landing |
| Q / E | Rotate the camera left or right by 22.5° per press |
| Tab | Toggle automatic camera aim toward the next island |
| C | Switch between Standard and Endless Challenge |
| R | Return to the latest checkpoint in Standard or the furthest island reached in Challenge |
| N | Generate a new course at the current level |
| Click or 1–3 | Choose an upgrade after the goal star turns into cards |
| Esc | Quit |

With auto-aim on, the camera turns toward the next island after each landing and keeps any Q/E rotation you added. With auto-aim off, the camera keeps its current heading and turns when you use Q/E. Line up from the middle of your island before leaving the edge. Tap Space for a regular jump. For a higher island, hold Space through takeoff and release around the halfway mark on the fuel gauge. Walk off the edge toward a lower island when the HUD calls for a drop.

Gold platforms travel horizontally, vertically, or diagonally, with different distances and speeds. Their corner markers show the dock position. Jump to or from a platform during the shared docking window. You can also ride it through the entire trip.

In Endless Challenge, each new landing reveals one island ahead with a spring animation. Once ten slots are in use, the oldest island shrinks away and its slot reappears ahead. The HUD counts the furthest island reached. Press N to start another endless route from island one.

In Standard, touch the gold star on foot or in the air to clear the level. Shortcuts count. The star turns into up to three randomized upgrade cards. Choose a card to apply its upgrade and fade into the next level. An extra jump always trades away some fuel, increases gravity, or reduces run speed. Tap Space again in midair to use the extra jump. Air jumps refill on landing. The flag saves a checkpoint along the route.

Other drafts can offer a higher jump with heavier gravity, a faster refill with less fuel, or stronger thrust with less fuel. Quick ignition trades a shorter boost delay for a slower refill. Edge Grace gives you more time to jump after leaving an edge but delays boost ignition. Landing Buffer lets you press jump earlier before landing and lengthens fuel refill time.

Soft Landing caps fall speed in exchange for run speed. Rest Charge refills faster while standing still and slower while moving. Landing Charge restores 12% fuel on landing and slows continuous refill. You can equip one F skill. Air Dash moves in the direction of input, Air Brake slows a fall, and Dive sends Oopi down quickly. Each spends fuel and has one charge that refills on landing. Equipping a different skill replaces the current one.

Upgrades carry forward through Standard levels and retries. Drafts limit both stacked flight power and the mobility a trade-off can remove. Later Standard courses can place islands farther apart within the current loadout's reach. The generator sizes required transfers without relying on F skills. On a long boost transfer that needs an extra jump, the HUD prompts you to tap Space again near the top. Endless Challenge uses the original flight stats.

The base jetpack has 0.4 seconds of thrust and refills in about two seconds while your feet are on an island. Release Space to save the remaining fuel. Watch the fuel gauge in the upper right.

The level and seed in the HUD identify the layout. To start level one with a specific seed, run `TUA_WINDWARD_SEED=71 love build` from this directory. Seeds are whole numbers from 1 to 2147483646.

## How the platformer works

[`layout.tua`](src/layout.tua) samples a bearing around each island, measures both radii along that bearing, and stretches the base edge gap by a factor from one to two. It checks the footprints swept by moving platforms and keeps the flight paths between docks clear. [`flight.tua`](src/flight.tua) uses the current loadout to estimate range for a walk-off drop, a jump, or a half-tank boost. The generator uses that estimate to extend gaps as perks accumulate. Endless routes wind forward along a seeded direction so their active islands leave room for each addition.

[`lifts.tua`](src/lifts.tua) moves a platform from its generated dock to a second point and back. The course moves each box with `translateWithRiders` after resolving the player's jump, and the renderer places the mesh at the same offset as the collider.

[`course.tua`](src/course.tua) owns jump velocity, gravity, jump buffering, checkpoints, and star collection. Scene3D resolves displacement with `body:move`, provides ground support, and lets the game check whether the star's pickup sphere overlaps Oopi's capsule.

[`upgrades.tua`](src/upgrades.tua) drafts distinct upgrades from the course seed. [`draft_view.tua`](src/draft_view.tua) animates the cards from the star's screen position and uses the same card bounds for drawing and mouse selection.

In Challenge, the course owns up to ten reusable collision boxes. It moves the oldest box out of play while its mesh scales down. Once the exit animation ends, the same box moves ahead and takes the next island's dimensions. The art scales the incoming mesh around its top surface while the full-size collider keeps the landing surface stable.

[`main.tua`](src/main.tua) reads controls, runs the course at 120 simulation steps per second, and follows the resolved feet with a perspective camera. [`art.tua`](src/art.tua) fits the imported meshes to the island collision boxes, then selects Oopi's idle, sprint, jump or fall animation from the resolved movement. The capsule in the course is the player's collision shape.

The first frame uses `camera:screenRay` to set the sun's direction in the world. Each frame projects that direction from the current camera position. Turning with Q/E or auto-aim moves the sun across the sky. Walking and jumping alone leave it in place. The [sky shader](src/shaders/sky.glsl) hides the disc and glow when the sun is behind the camera.

The shared [type declarations](src/types.d.luau) describe flight stats, upgrade cards, layout and run state. These standard Luau type-only imports are erased; the game does not load a declaration module at runtime.

The course adds thrust before moving the capsule and recharges fuel after checking ground support. [`jetpack.tua`](src/jetpack.tua) uses the resolved pose to place the twin nozzles and emit downward smoke that drifts and fades in world space.

[Scene3D movement](../../../docs/features/experimental-3d/movement.md) · [Scene3D reference](../../../docs/features/experimental-3d/reference.md)

The build imports the bundled Platformer Kit 4.1 GLBs and color texture through Tua's `scene3d-model` pipeline. It generates the Lua modules locally, including Oopi's animation clips. [Kenney Platformer Kit](https://kenney.nl/assets/platformer-kit) · [Bundled CC0 license](models/License.txt)

## Verify

After building, run the gameplay assertions from this directory. The replay tests all 16 cards, different track speeds and distances, and courses generated after aggressively stacking upgrades. It also follows 12 Challenge seeds through island 65. The desktop run checks the card selection, active skill, moving platforms, level fades, and Challenge slot reuse.

```sh
(cd build && luajit ../tests/replay.lua)
```

The same scenario drives keyboard input through desktop LÖVE and captures the jetpack exhaust. From the repository root:

```sh
TUA_WINDWARD_SEED=71 python3 scripts/love_replay.py \
  --project examples/3d/scene3d-windward-run --tua target/debug/tua --love love \
  --scenario examples/3d/scene3d-windward-run/tests/replay.lua \
  --frames 5700 --fps 60 --output /tmp/tua-windward-replay
```

To check the rendered sun at the opening angle, after one turn, facing away and back again, run the shorter camera replay.

```sh
TUA_WINDWARD_SEED=71 python3 scripts/love_replay.py \
  --project examples/3d/scene3d-windward-run --tua target/debug/tua --love love \
  --scenario examples/3d/scene3d-windward-run/tests/sky.lua \
  --frames 200 --fps 60 --output /tmp/tua-windward-sky
```
