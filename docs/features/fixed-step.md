---
icon: lucide/gauge
---

# Fixed-step simulation

Run gameplay at a consistent rate, independent of how often a frame renders.
`FixedStep` handles the simulation clock, bounded catch-up, buffered input
edges and a fraction for interpolation. It works with ordinary Lua and LÖVE
games, and Tua bundles its runtime only when referenced.

`FixedStep` follows Glenn Fiedler's
[Fix Your Timestep!](https://gafferongames.com/post/fix_your_timestep/), the
usual reference for this technique. The article explains why a fixed step
keeps a simulation stable and repeatable, and builds the same loop step by
step: an accumulator of frame time spent in whole ticks, a limit on frame
time, and interpolation between the last two states.

## Start a simulation

```luau
local simulation = FixedStep.new(120)
local position = 0

local function step(dt: number)
  position += 180 * dt
end

function love.update(dt: number)
  simulation:update(dt, step)
end

function love.draw()
  love.graphics.circle("fill", position, 100, 12)
end
```

The callback always receives the same delta, here 1/120 second. A frame
may run zero, one or several simulation ticks.

| Rendering rate | Average ticks per frame at 120 Hz |
| --- | ---: |
| 30 FPS | 4 |
| 60 FPS | 2 |
| 120 FPS | 1 |
| 144 FPS | 0 or 1 |

`update` returns the number of ticks run. The callback receives
`(dt, tickIndex)`. The index counts ticks on the clock's timeline, so it
continues across updates: two updates of two ticks each pass 1, 2, 3 and 4.
It starts again at 1 after `reset()`. Pass extra arguments to `update` to
forward frame input or other values to a reusable callback.

## Preserve input between ticks

[Forward keyboard events](input.md#forward-events-manually) to catch a
tap between frames. Poll once per frame, then queue the action before
advancing the simulation. This preserves the press even if that frame runs
zero simulation ticks.

```luau
local simulation = FixedStep.new(120)
local controls = input({
  controls = {
    left = { "key:a" },
    right = { "key:d" },
    jump = { "key:space" },
  },
})
local x = 100

function love.keypressed(key: string, scancode: string, repeated: boolean)
  controls:keypressed(key, scancode, repeated)
end

function love.keyreleased(key: string, scancode: string)
  controls:keyreleased(key, scancode)
end

local function step(dt: number, _tick: number, direction: number)
  x += direction * 180 * dt
  if simulation:pressed("jump") then
    print("Jump")
  end
end

function love.update(dt: number)
  controls:update()
  if controls:pressed("jump") then
    simulation:queuePress("jump")
  end
  simulation:update(dt, step, controls:get("right") - controls:get("left"))
end
```

```mermaid
flowchart LR
    A["Frame 1: press Jump"] --> B["0 ticks: retain press"]
    B --> C["Frame 2: two ticks"]
    C --> D["Tick 1: Jump pressed"]
    D --> E["Tick 2: no Jump edge"]
```

If the game also needs releases, check `controls:released("jump")` in a
separate `if` and call `simulation:queueRelease("jump")`. Both edges can
occur in the same frame.

Multiple presses of the same action before a tick coalesce into one edge.
A press and release can both be visible in the same tick. Every system
reading an edge in that tick sees the same value until pause or reset. Edges queued from inside
a tick become available on the next tick. For an event count or ordered
payload stream, use your own queue.

You can also call `queuePress` or `queueRelease` from LÖVE's input
callbacks. Held input remains a game decision. Polling at different frame
rates may observe input at different times. A repeatable replay feeds
recorded commands to their simulation tick.

## Smooth drawing

Keep the previous and current simulation poses. Use the fraction of a
tick carried over to interpolate the drawing position. This is the final
step of [Fix Your Timestep!](https://gafferongames.com/post/fix_your_timestep/),
where `alpha` is the leftover time in the accumulator divided by the step.

```luau
local simulation = FixedStep.new(120)
local previous, current = 0, 0

local function step(dt: number)
  previous = current
  current += 180 * dt
end

function love.update(dt: number)
  simulation:update(dt, step)
end

function love.draw()
  local rendered = previous + (current - previous) * simulation:alpha()
  love.graphics.circle("fill", rendered, 100, 12)
end
```

Interpolation draws up to one tick behind the latest simulation pose.
When a character teleports, a screen changes, or a collision causes a
discontinuity, set both poses to the resolved position when appropriate.
The helper owns time, and your game owns the state being interpolated.

## Control catch-up, pause and speed

```luau
local simulation = FixedStep.new(120, {
  maxFrameDt = 0.1,
  maxTicksPerUpdate = 12,
  timeScale = 1,
})
```

| Option | Default | Meaning |
| --- | ---: | --- |
| `rate` (first argument) | Required | Positive integer ticks per simulated second |
| `maxFrameDt` | 0.25 s | Positive maximum real frame time admitted, before scaling |
| `maxTicksPerUpdate` | 8 | Positive integer maximum of ticks dispatched in one update |
| `timeScale` | 1 | Positive multiplier on admitted frame time |

`FixedStep.new` raises an error for an option name it does not know, such
as `maxTicks`, so a misspelled limit cannot silently fall back to its
default. Write the rate as an integer and derive the step from it:

```luau
local RATE = 120
local STEP = 1 / RATE
local simulation = FixedStep.new(RATE)
```

Computing the rate from a step does not always give an integer. For a
step of `1 / 99`, `1 / STEP` is 98.999999999999986, which `FixedStep.new`
rejects.

The clock skips real frame time beyond the frame limit, and drops whole
ticks that exceed the dispatch budget. The fractional remainder is kept.
`skippedTime()` and `lastSkippedTime()` report discarded **simulated
seconds**, including the time scale. This prevents a stall from causing
an unbounded catch-up loop, which
[Fix Your Timestep!](https://gafferongames.com/post/fix_your_timestep/) calls
the spiral of death: each slow frame owes more ticks, which make the next
frame slower still. The default `maxFrameDt` of 0.25 s is the limit the
article uses.

Use `setTimeScale(0.25)` for slow motion. Tick deltas remain constant;
fewer ticks run per frame. `pause()` stops ticks and clears pending input
edges, and paused frames contribute no time. `resume()` continues from the
retained fractional tick. `reset()` clears tick count, remainder, skipped
time and input, preserving configuration and pause state.

A reset or pause inside a tick stops the remaining dispatch after that
callback returns. An error propagates after the attempted tick advances
the clock and any remaining whole ticks are discarded. An error message
keeps the stack trace of the code that raised it inside the tick; other
error values propagate unchanged. Callbacks should run synchronously and
must not recursively update their clock.

## Combine with other game helpers

| Run inside the fixed callback | Run once per rendered frame |
| --- | --- |
| Physics and collision | Poll input and collect edges |
| Gameplay timers using `TimerGroup:update(dt)` | Menu timers, cosmetic tweening and camera smoothing |
| ECS movement, behavior trees and gameplay rules | Render interpolated poses and UI |

Each clock is independent. A [screen](screens.md) can create its own
simulation or reset the shared simulation when changing levels.
A fixed time step makes results easier to reproduce. Input order,
randomness and state updates also affect repeatability.

When using [hot reload](../tooling/hot-reload.md), keep the clock in a module table,
such as `return { simulation = FixedStep.new(120) }`, when the module that
updates it may be edited. A reload
[starts module-level locals again](../tooling/hot-reload.md), so an edited module
holding `local simulation = FixedStep.new(120)` would update a new clock.
Its tick count would start again at zero, and the old clock's pause state,
time scale and queued input would be lost.

## API reference

`FixedStep.new(rate, options)` returns a `FixedSimulation`. Its options
table has the type `FixedStepOptions`. Both names can annotate game code.
All instance methods use colon calls. For plain Lua,
`local FixedStep = require("tuafixedstep")` imports the same optional
runtime.

| Method | Result |
| --- | --- |
| `update(dt, tick, ...args)` | Number of ticks executed, including one that resets the clock |
| `tickRate()`, `stepSeconds()` | Tick frequency and fixed callback delta |
| `tickCount()`, `simulatedTime()` | Ticks on the current timeline and seconds simulated |
| `alpha()` | Fractional remainder between 0 and 1 after an update |
| `skippedTime()`, `lastSkippedTime()` | Total and latest discarded simulated seconds |
| `setTimeScale(scale)`, `timeScale()` | Set and read simulation speed |
| `pause()`, `resume()`, `isPaused()` | Stop and resume the clock |
| `reset()` | Start a clean timeline |
| `queuePress(name)`, `queueRelease(name)` | Hold input edges until the next tick, ignored while paused |
| `pressed(name)`, `released(name)` | Read the current tick's edges |

## Try it

The [fixed-step example](../getting-started/examples.md) draws raw and interpolated physics
poses. Press **H** to simulate a stall, **S** for slow motion, and
**P** to pause.

![Native fixed-step example showing the latest tick and interpolated pose on two lanes](../assets/features/fixed-step.png)

*Captured by the example’s automated 144 FPS replay.*

```sh
cd examples/framework/fixed-step
tua build
love build
```
