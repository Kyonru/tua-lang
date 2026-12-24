# Relay Room

Explore a dungeon, take the vault key, and unlock the extraction gate before
either guard raises the alarm. Reaching the green seal takes you to a new
dungeon. You start alone in a room that is outside the guards’ patrol route.

Build and launch from the repository root.

```sh
cd examples/3d/scene3d-relay-room
tua build
TUA_RELAY_SEED=71 love build
```

Use a Tua compiler built from this checkout, Python 3.9 or later for the
model importer, and LÖVE 11.5. On macOS, the LÖVE executable is
`/Applications/love.app/Contents/MacOS/love` for the usual installation.
Omit `TUA_RELAY_SEED` for a fresh layout. The HUD shows the current seed.

| Input | Action |
| --- | --- |
| WASD or arrows | Move relative to the camera |
| Hold either Shift | Crouch to reduce the guards’ detection range |
| Z / X | Ease the camera left / right by 45° |
| E | Unlock the extraction gate while near its lock |
| R | Retry the current dungeon and reset exploration |
| N | Generate the next dungeon |
| Escape | Quit |

Walk up to the gold key to collect it. Watch the two guards move between
rooms, sweep each interior, then leave through the corridors. Give them time
to pass or break line of sight behind a wall. Their cones show the approximate
standing detection area. The edges of the screen warm when a guard sees you.

The map draws only tiles you have seen. Bright cells are in view now and darker
cells are remembered. Gold and green mark discovered objectives. Red markers
show guards only while their tiles are currently visible. Opening the gate
reveals the vault beyond it.

The game uses [FixedStep](../../../docs/features/fixed-step.md) for its 120 Hz simulation
with a 100 ms frame clamp and up to 12 ticks per update.

## How it works

- [Astray](https://github.com/SiENcE/astray) supplies the maze, rooms, and
  door positions. [The generator adapter](src/maze.tua) checks that the
  start, key, and extraction occupy separate connected rooms. Extraction uses
  a single lockable entrance.
- [rotLove](https://github.com/paulofmandown/rotLove) supplies four-way A* for
  the room-to-room routes and Precise Shadowcasting for exploration.
  [The patrol controller](src/patrol.tua) owns the room order, local sweeps, and
  pause timings. [The exploration state](src/exploration.tua) remembers
  discovered tiles and refreshes sight after movement or when the gate opens.
- [Kenney’s Modular Dungeon Kit](https://kenney.nl/assets/modular-dungeon-kit)
  supplies the stone walls, floor, and animated gate. The gate’s imported
  animation and Scene3D blocker share one progress value. The animated
  characters still use [Kenney’s Mini Shop](https://kenney.nl/assets/mini-shop),
  since the dungeon kit supplies environment pieces.
- Scene3D handles 3D character movement, wall collision, guard vision raycasts,
  key and extraction sensors, and depth-aware drawing. The game controls
  detection range, alarm buildup, and extraction rules. See the
  [Scene3D reference](../../../docs/features/experimental-3d/reference.md).

The bundled asset notices are in [Dungeon Kit](models/dungeon/License.txt)
and [Mini Shop](models/mini-shop/License.txt). The vendored Lua versions
and licenses are recorded in [src/vendor](src/vendor/README.md).

The project uses standard Luau syntax. The paired `src/vendor/astray.d.luau`
and `src/vendor/rot.d.luau` files describe the portions of the vendored Lua
entry points used by this game; the original Lua libraries and their dynamic
internal imports remain unchanged. The declarations are analysis-only and
are never copied into the LÖVE package.

## Verify

Run the following checks from the example directory.

```sh
tua fmt --check
tua fmt --check tests/check.lua tests/replay.lua src/vendor/rot.lua
tua check --deny-warnings
tua build
(cd build && luajit ../tests/check.lua)
```

Run the native replay from the repository root with a new output directory.

```sh
TUA_RELAY_SEED=71 python3 scripts/love_replay.py --project examples/3d/scene3d-relay-room \
  --tua target/debug/tua --love /Applications/love.app/Contents/MacOS/love \
  --scenario examples/3d/scene3d-relay-room/tests/replay.lua \
  --frames 2400 --fps 60 --seed 71 --output /tmp/tua-relay-dungeon-replay
```
