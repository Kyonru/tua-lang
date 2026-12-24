# Salvage Yard

Roll a salvage ball through a cargo yard. Start with teal scrap, work up to amber
and red, then roll up the ramp and onto the green delivery dock. Deliver a ball
with a radius of at least 1 m before the two-minute shift ends. The level, ball,
cargo and textures are procedural. The collection mechanic takes inspiration from
[Rollorama](https://billyeatcookies.itch.io/rollorama).

From the repository root, run:

```sh
cd examples/3d/scene3d-salvage-yard
tua dev
```

Use LÖVE 11.5 and a Tua compiler built from this checkout for the Scene3D
annotations. The supplied `tua.toml` enables experimental Scene3D. If the macOS
app is installed in `/Applications` and LÖVE is unavailable on your shell path,
run `tua dev --love /Applications/love.app/Contents/MacOS/love`.

| Input | Action |
| --- | --- |
| Enter | Start the shift |
| WASD / arrows | Steer relative to the view |
| Hold Space | Boost |
| Hold Q / E | Orbit the camera left or right |
| V | Toggle VSync |
| R | Reset the yard and timer |
| Escape | Quit |

The FPS counter shows whether VSync is on. Use **V** to compare frame pacing
without restarting the yard. VSync is on at launch.

Small scraps are easiest to collect in the starting area. Boost into a large
crate early to see it deflect the ball, then return after collecting smaller
scrap. Use the middle entrance to reach the ramp when the narrow covered passage
gets too tight. If growth would put the ball inside a wall or beam, the scrap
stays in place so you can try it from a clearer approach.

The game uses [FixedStep](../../../docs/features/fixed-step.md) for its 120 Hz simulation
with a 100 ms frame clamp and up to 12 ticks per update.

## What the game does

[`yard.tua`](src/yard.tua) owns velocity, gravity, rebound, size rules and the
contact loop. Each 120 Hz simulation step sweeps to the first collision. When
scrap qualifies, the game checks clearance with the proposed radius and excludes
only that scrap. A successful pickup removes the collider, grows the ball and
sweeps any remaining time at the new radius. A blocked pickup leaves the scrap
and radius unchanged.

[`view.tua`](src/view.tua) draws the rolling ball and attached scrap from the
same pose. Each collected piece keeps a direction relative to the ball and uses
a shared mesh for its grade. The visible pieces fit within the spherical
collision envelope. The follow camera sphere-sweeps toward its preferred eye
and tries a steeper eye when a nearby wall would push it into the ball.
The view blends the ball pose and orbit angle between the 120 Hz physics ticks
to keep motion smooth when render frames land unevenly.
Loose scrap uses the same shared box meshes and separate colliders. Picking up
scrap or restarting a shift keeps the static yard mesh and renderer cached.

## Scene3D API findings

The public sphere queries provide hit fractions, normals, overlap clearance and
placement identities. They support this game loop without runtime changes.
[Scene3D movement guide](../../../docs/features/experimental-3d/movement.md) ·
[API reference](../../../docs/features/experimental-3d/reference.md#sceneworld)

- **Sphere movement.** The API supplies individual queries. Callers own the
  remaining-time loop, separation and contact-budget behavior. A reusable helper
  would need to let the game change the radius and world placements between hits.
- **Attachments.** Mesh submissions take world poses. The game composes attachment
  positions and orientation and translates its quaternion into the pose's Euler
  angles. Local transforms or a quaternion pose would remove that translation.

## Verify

From this example's directory, format-check, check and build. Run the headless
assertions against the emitted Lua:

```sh
tua fmt --check
tua fmt --check tests/check.lua tests/replay.lua
tua check --deny-warnings
tua build
(cd build && luajit ../tests/check.lua)
```

The assertions cover a boosted thin-wall rebound, the same crate blocking and
later being absorbed, blocked growth beside a wall and under a beam, attachment
poses, camera clearance and the ramp seam. The tight-corner fixture also exercises
pickup and the new-radius rebound in a single step at the game's 15 m/s boost
speed. The old-radius sweep in that fixture would miss the wall.

From the repository root, run a native replay with a fresh output directory:

```sh
python3 scripts/love_replay.py --project examples/3d/scene3d-salvage-yard \
  --tua target/release/tua --love /Applications/love.app/Contents/MacOS/love \
  --scenario examples/3d/scene3d-salvage-yard/tests/replay.lua \
  --frames 520 --fps 60 --seed 71 --output /tmp/tua-salvage-replay
```

The replay steers the full route with keyboard inputs, passes a wall that
retracts the camera, completes delivery and resets. It records screenshots of
the obstructed camera view and successful delivery. Build output and replay
evidence stay out of version control.
