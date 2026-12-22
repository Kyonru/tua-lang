local FixedStep = require("tuafixedstep")

local function near(actual, expected)
  assert(math.abs(actual - expected) < 1e-9, tostring(actual) .. " != " .. tostring(expected))
end

local function advance(state, dt, tick)
  local direction = tick % 90 < 45 and 1 or -1
  if tick % 71 == 0 then
    state.velocity = state.velocity + 12
  end
  state.velocity = state.velocity + direction * 3 * dt
  state.x = state.x + state.velocity * dt
end

-- Each recorded command is keyed by simulation tick. Compare every tick,
-- rather than merely checking the final pose or elapsed frame time.
local reference = {}
local state = { x = 0, velocity = 0 }
for tick = 1, 1200 do
  advance(state, 1 / 120, tick)
  reference[tick] = { x = state.x, velocity = state.velocity }
end

local function replay(deltas, frames)
  local clock = FixedStep.new(120, { maxFrameDt = 0.1, maxTicksPerUpdate = 12 })
  local actual = { x = 0, velocity = 0 }
  local frame = 0
  local function step(dt, tick)
    advance(actual, dt, tick)
    if reference[tick] then
      near(actual.x, reference[tick].x)
      near(actual.velocity, reference[tick].velocity)
    end
  end
  while (frames and frame < frames) or (not frames and clock:tickCount() < #reference) do
    frame = frame + 1
    assert(frame < 10000)
    clock:update(deltas[(frame - 1) % #deltas + 1], step)
    assert(clock:alpha() >= 0 and clock:alpha() < 1)
  end
  near(clock:simulatedTime(), clock:tickCount() / 120)
  return clock
end

for _, fps in ipairs({ 30, 60, 120, 144 }) do
  local clock = replay({ 1 / fps }, fps * 10)
  assert(clock:tickCount() == 1200)
  near(clock:skippedTime(), 0)
  near(clock:alpha(), 0)
end

local variable = replay({ 1 / 240, 0.023, 0.003, 0.05, 0.36, 1 / 144 })
assert(variable:tickCount() >= 1200 and variable:skippedTime() > 0)

local clock = FixedStep.new(120, { maxFrameDt = 0.1, maxTicksPerUpdate = 8 })
assert(clock:tickRate() == 120)
near(clock:stepSeconds(), 1 / 120)
local calls = 0
local function tick()
  calls = calls + 1
end
assert(clock:update(1 / 240, tick) == 0)
near(clock:alpha(), 0.5)
assert(clock:update(0.5, tick) == 8 and calls == 8)
near(clock:alpha(), 0.5)
near(clock:lastSkippedTime(), 0.4 + 4 / 120)
near(clock:skippedTime(), clock:lastSkippedTime())

-- A press and release survive a zero-tick frame, but are visible to every
-- system in just one tick. A press queued from inside that tick is next-tick input.
clock:reset()
clock:queuePress("jump")
clock:queuePress("jump")
clock:queueRelease("jump")
assert(not clock:pressed("jump"))
assert(clock:update(1 / 240, tick) == 0)
local delivered = 0
assert(clock:update(3.5 / 120, function(_, index)
  if clock:pressed("jump") then
    delivered = delivered + 1
    assert(index == 1 and clock:pressed("jump") and clock:released("jump"))
    clock:queuePress("combo")
  end
  assert(clock:pressed("combo") == (index == 2))
  assert(clock:released("jump") == (index == 1))
end) == 4)
assert(delivered == 1 and not clock:pressed("jump") and not clock:released("jump"))

clock:queuePress("jump")
clock:update(1 / 240, tick)
clock:pause()
clock:queuePress("jump")
assert(clock:isPaused() and clock:update(1, tick) == 0)
near(clock:alpha(), 0.5)
near(clock:lastSkippedTime(), 0)
clock:resume()
assert(clock:update(1 / 240, function()
  assert(not clock:pressed("jump"))
end) == 1)

-- Slow motion changes elapsed simulation time, never the fixed callback delta.
clock:reset()
clock:setTimeScale(0.5)
assert(clock:timeScale() == 0.5)
assert(clock:update(1 / 60, function(dt, index)
  near(dt, 1 / 120)
  assert(index == 1)
end) == 1)
clock:setTimeScale(1)
clock:queuePress("old")
assert(clock:update(1 / 30, function()
  assert(clock:pressed("old"))
  clock:reset()
end) == 1)
assert(clock:tickCount() == 0 and clock:alpha() == 0)
assert(clock:update(1 / 240, tick) == 0)
assert(clock:update(1 / 240, function()
  assert(not clock:pressed("old"))
end) == 1)

-- Pausing during dispatch stops catch-up even if immediately resumed.
clock:reset()
assert(clock:update(1 / 30, function()
  clock:pause()
  clock:resume()
end) == 1)
near(clock:skippedTime(), 3 / 120)
assert(clock:alpha() == 0 and not clock:isPaused())

clock:reset()
local ok, message = pcall(function()
  clock:update(1 / 30, function()
    clock:update(1 / 120, tick)
  end)
end)
assert(not ok and tostring(message):find("recursively", 1, true))
assert(clock:tickCount() == 1 and clock:alpha() == 0)
near(clock:lastSkippedTime(), 3 / 120)
assert(clock:update(1 / 120, tick) == 1)

-- A tick error keeps the stack of the code that raised it. Other error values
-- pass through unchanged.
local function failingSystem()
  error("system failed")
end
local traced = FixedStep.new(60)
local failed, trace = pcall(function()
  traced:update(1 / 60, function()
    failingSystem()
  end)
end)
assert(not failed and trace:find("system failed", 1, true), trace)
assert(trace:find("failingSystem", 1, true), trace)
assert(traced:tickCount() == 1)
local payload = {}
local _, caught = pcall(function()
  traced:update(1 / 60, function()
    error(payload)
  end)
end)
assert(caught == payload)

-- Forwarded values arrive in order, nil included, and are not kept afterwards.
local forward = FixedStep.new(60)
local first, second, third
forward:update(1 / 60, function(_, _, a, b, c)
  first, second, third = a, b, c
end, "a", nil, 3)
assert(first == "a" and second == nil and third == 3)
local held = setmetatable({}, { __mode = "v" })
local function forwardTemporary()
  local value = {}
  held[1] = value
  forward:update(1 / 60, function() end, value)
end
forwardTemporary()
collectgarbage()
collectgarbage()
assert(held[1] == nil, "a forwarded value was retained")

local function checkDispatch(Runtime, holdsArguments)
  local clock = Runtime.new(60)
  local a, b, c
  assert(clock:update(1 / 60, function(_, _, first, second, third)
    a, b, c = first, second, third
  end, "a", nil, 3) == 1)
  assert(a == "a" and b == nil and c == 3)
  -- Only the Lua 5.1 path keeps a per-clock argument table.
  assert((rawget(clock, "heldArguments") ~= nil) == holdsArguments)

  local ok, message = pcall(function()
    clock:update(1 / 60, function()
      failingSystem()
    end)
  end)
  assert(not ok and message:find("failingSystem", 1, true), message)
  assert(clock:tickCount() == 2)

  local retained = setmetatable({}, { __mode = "v" })
  local function forwardOnce()
    local value = {}
    retained[1] = value
    clock:update(1 / 60, function() end, value)
  end
  forwardOnce()
  collectgarbage()
  collectgarbage()
  assert(retained[1] == nil, "a forwarded value was retained")

  -- Warm the actual measured loop so LuaJIT's first trace compilation is
  -- outside the steady-state allocation check. A full collection can shrink
  -- the call stack, so run the loop again before taking the baseline.
  local function noop() end
  local function dispatchLoop()
    for _ = 1, 1000 do
      clock:update(1 / 60, noop, 1, 2)
    end
  end
  dispatchLoop()
  dispatchLoop()
  collectgarbage()
  collectgarbage("stop")
  dispatchLoop()
  local before = collectgarbage("count")
  dispatchLoop()
  local allocated = collectgarbage("count") - before
  collectgarbage("restart")
  assert(allocated == 0, "fixed step updates allocated " .. allocated .. " KiB")
end

checkDispatch(FixedStep, false)

-- Lua 5.1's xpcall passes no extra arguments to the function. Load a second
-- copy of the runtime with that behavior and repeat the dispatch checks.
local forwardingXpcall = xpcall
xpcall = function(f, handler)
  return forwardingXpcall(f, handler)
end
package.loaded.tuafixedstep = nil
local HeldFixedStep = require("tuafixedstep")
package.loaded.tuafixedstep = FixedStep
assert(HeldFixedStep ~= FixedStep)
checkDispatch(HeldFixedStep, true)
xpcall = forwardingXpcall

for _, invalid in ipairs({ -1, math.huge, 0 / 0 }) do
  assert(not pcall(function()
    clock:update(invalid, tick)
  end))
  assert(not pcall(function()
    FixedStep.new(invalid)
  end))
end
assert(not pcall(function()
  FixedStep.new(0)
end))
assert(not pcall(function()
  FixedStep.new(120, { maxTicksPerUpdate = 0 })
end))
assert(not pcall(function()
  FixedStep.new(120, { maxFrameDt = -1 })
end))
-- A zero frame limit would freeze the clock, and a misspelled option would
-- fall back to its default.
assert(not pcall(function()
  FixedStep.new(120, { maxFrameDt = 0 })
end))
local misspelled, misspelling = pcall(function()
  FixedStep.new(120, { maxTicks = 4 })
end)
assert(
  not misspelled and misspelling:find("unknown fixed step option maxTicks", 1, true),
  misspelling
)
assert(not pcall(function()
  FixedStep.new(120, 0.1)
end))
-- A rate computed as `1 / (1 / 99)` is 98.999999999999986; the error says so.
local inexact, rateError = pcall(function()
  FixedStep.new(1 / (1 / 99))
end)
assert(not inexact and rateError:find("got 98.99999999999998", 1, true), rateError)
assert(not pcall(function()
  clock:setTimeScale(0)
end))

-- Interpolation is continuous at tick boundaries for constant velocity. Draw
-- one simulated tick behind the latest pose, with no dependence on frame rate.
local renderClock = FixedStep.new(120)
local previous, current = 0, 0
local frames = { 1 / 144, 1 / 60, 1 / 240, 1 / 30 }
local elapsed = 0
for frame = 1, 400 do
  local dt = frames[(frame - 1) % #frames + 1]
  elapsed = elapsed + dt
  renderClock:update(dt, function(step)
    previous = current
    current = current + step * 90
  end)
  local rendered = previous + (current - previous) * renderClock:alpha()
  near(rendered, math.max(0, elapsed - 1 / 120) * 90)
end
print("Fixed-step replay, input, pause, reset, stall and interpolation passed")
