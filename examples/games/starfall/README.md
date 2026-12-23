# Starfall

Collect stars, dodge meteors. A small complete LOVE game written in Tua:

- `main.tua` wires the scenes with `stateMachine`, follows the ship with the
  built-in `Camera`, and saves the best score.
- `player.tua` defines keyboard, mouse and gamepad bindings and steers with
  frame-rate independent smoothing. `love.load` calls `player.controls:attach()`
  to capture quick taps. The main loop polls the controls before checking Start.
- `world.tua` keeps stars and pooled meteors (`objectPool`) in a world larger
  than the screen.
- `hud.tua` animates the title, score, and banners with the built-in `tween`.
- `save.tua` stores the high score in LOVE's save directory.

From this directory:

```bash
tua dev        # play with hot reload: edit world.tua or hud.tua while it runs
tua package    # write dist/starfall.love
love build --smoke   # after a build: play a scripted round and quit
```

Move with the arrow keys, WASD or a gamepad stick. Click or press Enter,
Space or gamepad A to start.

From the repository root, replay a quick click, simulated gamepad button,
keyboard tap and fractional scroll through the game's attached callbacks.

```sh
python3 scripts/love_replay.py --project examples/games/starfall \
  --tua target/debug/tua --love love --scenario examples/games/starfall/tests/input.lua \
  --frames 8 --fps 60 --output /tmp/tua-starfall-input
```
