# Night Shift

Park a courier on a yellow pressure plate. Switch to the other courier with
**Space** and walk through the open gate. The mint arrow marks the courier
you control.

```sh
tua check
tua build
love build
```

Move with **WASD** or the **arrow keys**. Hold **Tab** for a second camera,
press **R** to rebuild the room from the loaded map, or **Esc** to quit.
After editing the map, run `tua build` again and restart the game.

![A courier holding the west gate open](../../../docs/assets/examples/night-shift.png)

## Follow one placement

1. [depot.json](maps/depot.json) selects entities from [depot.ldtk](maps/depot.ldtk).
   A switch points to a gate with its Door field. Drones supply Health and Speed.
2. [depot.tua](src/depot.tua) spawns the room as a child of its owner's scope.
   It creates doors first, indexes them by ID and connects the switches.
3. [fixtures.tua](src/fixtures.tua) defines inert crates, gates and pads.
   Use `Fixtures.crate` for independent removal or `Fixtures.crates` for a
   static group. Close the returned `life` in either case. A pad counts
   distinct owners. A gate waits for any courier in the doorway to leave.
4. [enemy.tua](src/enemy.tua) defines the typed enemy factory. One ECS system
   handles patrols. The stats pool outlives the room.
5. [main.tua](src/main.tua) owns the shared font, fixed clock and two cameras.
   It updates the patrol system once per world, then samples room fixtures.
   [paint.tua](src/paint.tua) draws the current state without stepping it.

## Verify the example

From this folder after building, check the emitted Lua and measure the factory.

```sh
(cd build && lua ../tests/lifecycle.lua)
(cd build && lua ../tests/benchmark.lua)
```

From the repository root, replay both switches, the zoom view, the second
courier waiting inside the east gate, the crossing and the room reload. Frame 48 supplies the
guide image. Choose a fresh output directory for each run.

```sh
python3 scripts/love_replay.py --project examples/framework/prefabs \
  --tua target/debug/tua --love love --scenario examples/framework/prefabs/tests/replay.lua \
  --frames 280 --fps 60 --seed 71 --capture --output /tmp/night-shift
```

Run the crate benchmark with LÖVE to compare manual cleanup, individual scopes
and a batch. Read CPU timings, live Lua memory, draw calls and texture memory
changes in the output folder's `runtime.log`.

```sh
python3 scripts/love_replay.py --project examples/framework/prefabs \
  --tua target/debug/tua --love love --scenario examples/framework/prefabs/tests/benchmark.lua \
  --frames 47 --fps 60 --seed 71 --output /tmp/night-shift-costs
```

The bundled Manrope typeface is licensed under the [SIL Open Font License](src/assets/manrope-OFL.txt).
