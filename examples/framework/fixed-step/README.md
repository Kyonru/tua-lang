# Fixed-step simulation

Run the example with LÖVE 11 and Tua.

```sh
tua build
love build
```

The top lane draws the latest physics tick. The lower lane interpolates between
the previous and current poses. Both use a single 120 Hz simulation.
The keyboard callbacks forward both halves of a tap to `input()`.
The next update queues Jump for the first available simulation tick,
even if you released Space before that update.

| Key | Action |
| --- | --- |
| A/D or arrows | Move |
| Space | Jump, buffered until a simulation tick |
| P | Pause or resume |
| S | Toggle quarter-speed slow motion |
| H | Add a synthetic half-second stall to the next update |
| R | Reset the clock and both poses |

The time and skipped-time counters show how the catch-up budget responds to
the artificial stall. Set `TUA_FIXED_STEP_SMOKE=1` when launching the built
game to run a fixed-step dispatch benchmark and exit.

## Native replay

From the repository root, use the installed LÖVE executable and a fresh
output path to exercise a buffered jump, smooth drawing at 144 FPS, pause,
and reset.

```sh
python3 scripts/love_replay.py --project examples/framework/fixed-step \
  --tua target/debug/tua --love /Applications/love.app/Contents/MacOS/love \
  --scenario examples/framework/fixed-step/tests/replay.lua \
  --frames 120 --fps 144 --output /tmp/tua-fixed-step-replay
```

CI runs this replay on Linux. `make fixed-step-replays LOVE=/path/to/love`
runs it together with the replays of the three 3D games that use FixedStep.
