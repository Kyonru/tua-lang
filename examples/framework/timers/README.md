# Timers — waves, cooldowns and pause animation

This example uses independent timer groups to play a scripted briefing, spawn
five waves, enforce a shot cooldown and animate a pause menu. Scene visits own
their scheduled callbacks.

| File | Job |
| --- | --- |
| `src/main.tua` | Registers the screens and forwards LÖVE callbacks. |
| `src/flow.tua` | Owns the stack and decides which screen comes next. |
| `src/screens/` | One file per screen: briefing, playing and paused. |
| `src/clocks.tua` | The timer and tween groups the screens advance. |
| `src/session.tua` | Round data shared by the screens. It survives a hot reload. |
| `src/smoke.tua` | The automatic run described below. |

The groups live in a module table, so they also survive a hot reload. Run
`tua dev` and edit `src/screens/playing.tua` during a round: the waves and the
cooldown keep running.

```sh
tua check
tua build
love build
```

- **Space** skips the briefing, then fires when the cooldown is ready.
- **Escape** pauses gameplay. The menu's timer and Tween group continue.
- **Escape** or **Enter** resumes gameplay without replaying paused time.
- **R** restarts the round and clears the old scheduled work.

## Verify

```sh
tua fmt --check
tua build
TUA_TIMER_SMOKE=1 love build
```

The native smoke path verifies the briefing script, wave timing, cooldown,
independent menu timing, pause animation, restart and cleanup. It exits after a
successful run.

## Measure dispatch

`tests/benchmark.lua` compares steady-state timer groups with a simple countdown
loop at empty, normal and large populations, including recurring callbacks.
It runs five alternating trials after warmup and reports median update time
and measured Lua heap change while GC is stopped. The direct loop is a lower
bound that omits cancellation, lifecycle and error recovery.

Run it using the generated runtime and a local LuaJIT or Lua interpreter.

```sh
cd build
luajit ../tests/benchmark.lua
```

For native LÖVE, copy `tests/benchmark.lua` as `main.lua` with the generated
`tuatimer.lua` into a disposable directory and run `love` on that directory.

See the [Timers guide](../../../docs/features/timers.md) for scheduling and ownership rules.
