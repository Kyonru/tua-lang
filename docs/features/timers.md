---
icon: lucide/timer
---

# Timers and scheduling

Use `Timer` to schedule gameplay actions after a delay, repeat them at an
interval, or run a callback for a limited duration. Each group advances when
you call `update(dt)`, so gameplay and menus can keep independent clocks.

Inspired by [HUMP Timer](https://hump.readthedocs.io/en/latest/timer.html),
the optional runtime is bundled when referenced. Plain Lua projects can use
`require("tuatimer")`.

## Start with a delay

```luau
local timers = Timer.new()
local ready = false

function love.load()
  timers:after(2, function()
    ready = true
  end)
end

function love.update(dt: number)
  timers:update(dt)
end

function love.draw()
  love.graphics.print(if ready then "Ready!" else "Loading…", 32, 32)
end
```

All durations and update values are in seconds. `Timer.new()` creates an
independent `TimerGroup`. The game chooses when to advance it. In a
[fixed-step simulation](fixed-step.md), advance gameplay timers inside the
tick and menu or presentation timers once per frame.

## Schedule waves and cooldowns

```luau
local timers = Timer.new()
local waves = 0
local ready = true

-- Spawn a wave every two seconds, five times.
local wavesTimer = timers:every(2, function()
  waves += 1
end, 5)

local function fire()
  if not ready then
    return
  end
  ready = false
  timers:after(0.5, function()
    ready = true
  end)
end

function love.update(dt: number)
  timers:update(dt)
end

function love.keypressed(key: string)
  if key == "space" then
    fire()
  elseif key == "escape" then
    wavesTimer:cancel()
  end
end
```

Omit the third argument to `every` for an indefinite recurring timer. The
callback receives its `TimerHandle`, which can cancel subsequent occurrences.
Callbacks may ignore that argument.

## Advance an effect for a duration

`during` passes the portion of each update used by the effect, total elapsed
time and normalized progress. Its optional final callback runs when the
duration completes successfully.

```luau
local timers = Timer.new()
local progress = 0

timers:during(1.5, function(_dt, _elapsed, amount)
  progress = amount
end, function()
  print("Finished")
end)

function love.update(dt: number)
  timers:update(dt)
end

function love.draw()
  love.graphics.rectangle("fill", 32, 32, 200 * progress, 8)
end
```

The final step is clipped to the remaining duration. The step receives the
handle as its fourth argument and can stop the effect. Use [Tween](tweening.md)
for easing, interpolation and animation chains.

## Write a sequence as one function

`script` runs a function that can pause with `wait(seconds)`. Use it for a
cutscene, a tutorial or a scripted wave, where steps read better top to bottom
than as nested callbacks. It returns an ordinary handle, so a screen can cancel
it when the visit ends:

```luau
local timers = Timer.new()
local stack = Screens.new()
local caption = ""

local level: Screen<> = {}

local intro: Screen<> = {
  enter = function(visit: ScreenVisit)
    local cutscene = timers:script(function(wait)
      caption = "The gate is open."
      wait(2)
      caption = "Hold the line."
      wait(1.5)
      stack:switch(level)
    end)
    visit:defer(function()
      cutscene:cancel()
    end)
  end,
  update = function(dt: number)
    timers:update(dt)
  end,
  draw = function()
    love.graphics.print(caption, 32, 32)
  end,
}
```

The function starts on the next update. Each `wait` counts from the update after
it is called, like `after`, and `wait(0)` waits one update. One update finishes
at most one wait, so a long frame delays the rest of the script rather than
running several steps at once. The handle stays active until the function
returns, fails or is cancelled.

Cancelling, clearing the group or ending the visit stops the script at its
current `wait`. Code between a cancellation and the next `wait` still runs, so
put a screen change last or follow it with `wait`. Call `wait` only from inside
its own script. A running script keeps the function it started with; after a
[hot reload](../tooling/hot-reload.md), only scripts started later use the edited code.

## Give gameplay and menus separate clocks

```luau
local gameplay = Timer.new()
local menu = Timer.new()
local paused = false

function love.update(dt: number)
  menu:update(dt)
  if not paused then
    gameplay:update(dt)
  end
end

function love.keypressed(key: string)
  if key == "escape" then
    paused = not paused
  end
end
```

Alternatively, call `gameplay:pause()` and `gameplay:resume()` for an explicit
pause state. Both approaches stop elapsed time from accumulating in that group.
Pass a scaled `dt` for slow motion.

### Own timers with a scene visit

```luau
local timers = Timer.new()
local waves = 0

local level: Screen<> = {
  enter = function(visit: ScreenVisit)
    waves = 0
    visit:defer(function()
      timers:clear()
    end)
    timers:every(2, function()
      waves += 1
    end)
  end,
  update = function(dt: number)
    timers:update(dt)
  end,
}

local screens = Screens.new()
screens:switch(level)
```

The [screen stack](screens.md) only updates the active gameplay screen by
default. On exit, the visit's cleanup stops its timers. An independent
[cleanup scope](scope.md) can register the same cleanup function.

Clear a group on exit only when one screen owns it. By default, `switch` and
`reset` enter the next screen before the current one leaves, so clearing a
shared group would also cancel the timers the next screen just scheduled. Set
[`leaveFirst = true`](screens.md#leave-before-the-next-screen-enters) on the
screen that clears the group, or register a cleanup that cancels just its
handle:

```luau
local shared = Timer.new()

local level: Screen<> = {
  enter = function(visit: ScreenVisit)
    local spawner = shared:every(2, function()
      print("spawn")
    end)
    visit:defer(function()
      spawner:cancel()
    end)
  end,
}
```

## API reference

| Operation | Behavior |
| --- | --- |
| `Timer.new()` | Create a `TimerGroup`, initially running and empty. |
| `group:after(delay, callback)` | Run the callback once after `delay`. |
| `group:every(interval, callback, count?)` | Run at a positive interval. The optional count limits actual firings. |
| `group:during(duration, step, complete?)` | Call `step(dt, elapsed, progress, handle)` during the duration, then optionally call `complete()`. |
| `group:script(function(wait) ... end)` | Run the function from the next update. `wait(seconds)` pauses it until that much later. |
| `group:update(dt)` | Advance the group by the supplied elapsed time. |
| `group:count()` | Count active scheduled handles. |
| `group:pause()` / `group:resume()` | Stop or resume advancing elapsed time. |
| `group:isPaused()` | Report the group's pause state. |
| `group:clear()` | Cancel every currently scheduled handle. The group can be reused. |
| `handle:cancel()` | Cancel a scheduled callback and return whether it was active. |
| `handle:isActive()` | Report whether a handle has pending work. |

`after`, `every` and `during` return a `TimerHandle`. Canceling or finishing a
handle releases its callback references. A handle is inactive when its final
`after`, `every`, or completion callback runs, or when its script returns. Repeated cancellation returns
`false`. Clearing a group preserves its pause state.

### Dispatch, long frames and errors

- Each update visits the jobs present at its start in registration order. Each
  recurring job finishes its catch-up work before the next job is visited.
- Registration order holds even when one long update makes several jobs due
  at different times. If a 0.9-second timer is added before a 0.1-second timer,
  one 1-second update runs the 0.9-second callback first.
- A recurring timer executes up to eight overdue callbacks on one update.
  Additional overdue occurrences are skipped while the original interval phase
  is preserved. A finite repeat count counts actual dispatches.
- A script resumes at most once per update, keeping its registration slot. A
  wait that ends in the middle of a long update does not carry the remainder
  into the next wait.
- `after(0, callback)` runs on the next update, even with zero `dt`.
  `during(0, step, complete)` calls only the completion callback on the next
  update. Recurring intervals must be positive. All delays, durations and update
  values must be finite and nonnegative. Optional counts must be positive safe
  integers (at most 2⁵³ − 1).
- Newly registered callbacks wait until the next update. Canceling or clearing
  during dispatch prevents remaining canceled callbacks from running, including
  a canceled `during` completion callback.
- Pause and resume affect subsequent updates. A callback cannot recursively
  update its own group. It can update a different independent group.
- If a callback raises an error, its handle is canceled and other jobs continue.
  Accumulated error messages are reported after dispatch, and a subsequent update
  can proceed normally.
- Floating-point comparisons use a small relative tolerance at interval and
  duration boundaries. Callbacks other than scripts must finish synchronously.
  Return values are ignored.

When using [hot reload](../tooling/hot-reload.md), pending timers retain their callbacks.
For a scheduled action that should pick up edits to an exported module method,
look up that method in a callback instead of storing the method function itself.

Keep a timer group in a module table, such as `return { gameplay = Timer.new() }`,
when the module that updates it may be edited. A reload
[starts module-level locals again](../tooling/hot-reload.md), so an edited screen holding
`local timers = Timer.new()` would update a new, empty group, and the timers in
the old group would stop.

## Try the example

Open [examples/framework/timers](https://github.com/Kyonru/tua-lang/tree/main/examples/framework/timers)
to play timed waves, fire with a cooldown, pause gameplay while the menu animates,
and restart the scene. The feature tour includes a
[headless timer sample](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/timers.tua).

```sh
cd examples/framework/timers
tua build
love build
```
