---
icon: lucide/film
---

# Gameplay replay

Use `tua replay` to reproduce an input bug and turn it into a test. A scenario
sends keyboard or mouse input on specific frames, then checks what the game did.
It runs the actual game in native LÖVE, including its update and draw callbacks.

You need the [standalone CLI](../getting-started/installation.md#standalone-cli-release)
and LÖVE 11.x. Run commands in the folder containing `tua.toml`. The runner is
built into the CLI. Python, Busted and a Tua checkout are optional.

## Test a Space press

In an empty folder, run `tua init` and create a `tests` directory. Replace
`src/main.tua` with a small game that counts jumps using [named input](../features/input.md).

```tua
local game = { jumps = 0 }
local controls = input({
  controls = {
    jump = { "key:space" },
  },
})

function love.load()
  controls:attach()
end

function love.update()
  controls:update()
  if controls:pressed("jump") then
    game.jumps += 1
  end
end

function love.draw()
  love.graphics.print("Jumps " .. game.jumps, 20, 20)
end

return game
```

Save this scenario as `tests/jump.lua`. Holding Space for several frames
should count as a single jump.

```lua
return {
  beforeFrame = function(ctx)
    if ctx.frame == 2 then
      ctx.key("space", true)
    elseif ctx.frame == 6 then
      ctx.key("space", false)
    end
  end,
  verify = function(ctx)
    assert(ctx.game.jumps == 1, "expected one jump per press")
  end,
}
```

```sh
tua replay tests/jump.lua --frames 120 --fps 60
```

The window closes after 120 frames. A passing run prints the output directory
and exits with status zero. Try changing `pressed` to `down` in the game.
The counter now advances on all four held frames and verification fails.

The runner exposes the value returned by the game's entry module as `ctx.game`.
Return a model or a small table of queries to make outcomes observable. If the
entry returns nothing, `ctx.game` is `nil`. You can still assert on a shared
module or other observable behavior.

## Write a typed scenario

In the existing `[test]` section of `tua.toml`, set `source = "tests"`. This
keeps test code out of production builds. Use a separate name from Busted's
`*_spec` files. Save the following as `tests/held.tua` or `tests/held.luau`.

```tua
type Game = { jumps: number }

local scenario: ReplayScenario<Game> = {
  beforeFrame = function(ctx: ReplayContext<Game>)
    ctx.key("space", ctx.frame >= 2 and ctx.frame < 6)
  end,
  verify = function(ctx: ReplayContext<Game>)
    assert(ctx.game.jumps == 1, "expected one jump per press")
  end,
}

return scenario
```

```sh
tua replay tests/held.tua --frames 120 --fps 60 --seed 71
```

LÖVE projects provide both type aliases automatically. Choose `Game` to match
your entry's return value. If your game returns a shared module, use
`typeof(model)` as in the [pause menu example](https://github.com/Kyonru/tua-lang/blob/main/examples/framework/pause-input/tests/first-shot.tua).
Tua checks the scenario against that type. The runner passes the actual return
value without runtime type validation.

Plain `.lua` scenarios can live anywhere. Typed scenarios must be under a project
source root or the configured test root. Files in the production source tree
follow the normal build rules. Only the selected scenario runs automatically.

## Hooks and input

Return a table with these functions. Use `assert` or `error` to fail a run.
Returning `false` from a hook has no effect.

| Hook | When it runs |
| --- | --- |
| `setup(ctx)` | Once after `love.load`, at frame 0 |
| `beforeFrame(ctx)` | Before each `love.update`, starting at frame 1 |
| `afterFrame(ctx)` | After that update, before `love.draw` |
| `verify(ctx)` **required** | Once after the final draw and any requested screenshot |

- `ctx.frame` counts updates. `ctx.dt` is `1 / fps` in seconds and `ctx.time` is
  `ctx.frame * ctx.dt`. The runner supplies this timestep to `love.update` and
  overrides `love.timer.getDelta()` and `love.timer.getTime()`.
- `ctx.seed` is the initial seed for Lua and LÖVE random functions.
- `ctx.key("space", true)` presses Space. Pass `false` to release it. Use a LÖVE
  key name, even when the game maps that key to a named action. The same name
  supplies the scancode. Polling reflects the held state. Callbacks fire on
  transitions, so repeating `true` keeps the key held.
- `ctx.pointer(120, 80, true)` moves the mouse to that position and holds button 1.
  Call `ctx.pointer(120, 80, false)` to release it. Each call sends movement
  before any button transition and updates mouse polling.

Call these functions with a dot. A press and release in one hook will reach
event callbacks, while polling in the next update sees the released state.

## Capture and review a run

```sh
tua replay tests/jump.lua --frames 120 --fps 60 --capture
tua replay tests/jump.lua --frames 120 --fps 60 --video --output artifacts/jump
```

| Option | Effect |
| --- | --- |
| `--frames N` | 1–18,000 updates and draws, default 180 |
| `--fps N` | 1–240 simulated frames per second, default 30 |
| `--seed N` | 0–2,147,483,647, default 1 |
| `--timeout N` | Positive whole seconds per LÖVE or FFmpeg process, default 60 |
| `--love PATH` | Select the LÖVE executable. By default Tua uses `TUA_LOVE` or searches for `love`. |
| `--output DIR` | A new directory outside source and build output. Defaults to `.tua/replays/<run>`. |
| `--capture` | Keep every rendered frame as a PNG starting at `frames/000001.png`. |
| `--video` | Keep the PNGs and encode a silent H.264 `replay.mp4`. Requires FFmpeg with libx264. |
| `--ffmpeg PATH` | Select the encoder executable, default `ffmpeg` on PATH. |

Look in the printed directory for `build.log`, `runtime.log` once LÖVE starts,
and `ffmpeg.log` for video. The runner writes its version and verification
records to `runtime.tsv` separately from the game's console output.
`provenance.json` records status, timing, seed,
compiler identity, scenario hash and available runtime versions. A build error,
failed assertion, early exit, timeout, missing verification or incomplete
capture returns a nonzero exit code. In Linux CI with a virtual display, use
`xvfb-run -a tua replay tests/jump.lua --frames 120 --fps 60`.

## Scope and isolation

Tua compiles a temporary copy with a `main.lua` entry point and leaves the
configured build directory alone. Configured asset pipelines can still generate
files. The runner redirects LÖVE save identity changes to a fresh identity
from the start of `conf.lua` and cleans up temporary saves on supported hosts.
Run only trusted projects and scenarios. They retain file and network access.

Use the standard LÖVE update/draw loop with an active window. You can register
`love.update` and `love.draw` in `love.load`. The runner wraps them after
`setup`, so keep those callbacks installed for the rest of the run.
Physical input callbacks are filtered.
Controller polling, touch, wheel and text entry are outside the scripted input
API. Closing the window or requesting exit before verification fails the run.
The runner overrides `love.quit`, so put any final checks in `verify`.

Fixed time and seeded randomness help reproduce failures. Asynchronous work,
physics and GPU results can still vary. For timing measurements or replaying
an interactive recording, use the [VS Code profiler](debugging/profiling.md#record-and-replay-input).
The CLI accepts authored scenarios only.
