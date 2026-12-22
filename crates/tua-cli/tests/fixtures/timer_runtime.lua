local Timer = require("tuatimer")
local group = Timer.new()
local events = {}
local function record(name)
  events[#events + 1] = name
end

local first = group:after(1, function()
  record("first")
end)
local second = group:after(1, function()
  record("second")
end)
local zero = group:after(0, function()
  record("zero")
end)
assert(group:count() == 3 and first:isActive() and zero:isActive())
group:update(0)
assert(table.concat(events, ",") == "zero")
group:update(0.5)
group:pause()
group:update(10)
assert(group:isPaused() and #events == 1 and group:count() == 2)
group:resume()
group:update(0.5)
assert(table.concat(events, ",") == "zero,first,second")
assert(not first:isActive() and not second:isActive() and group:count() == 0)
assert(not first:cancel())

local repeatCount = 0
local repeating = group:every(0.1, function(handle)
  repeatCount = repeatCount + 1
  assert(handle:isActive() == (repeatCount < 3))
end, 3)
group:update(0.3)
assert(repeatCount == 3 and not repeating:isActive())

local caughtUp = 0
local recurring = group:every(0.1, function()
  caughtUp = caughtUp + 1
end, 10)
group:update(10.05)
assert(caughtUp == 8 and recurring:isActive())
group:update(0.04)
assert(caughtUp == 8)
group:update(0.01)
assert(caughtUp == 9)
group:update(0.1)
assert(caughtUp == 10 and not recurring:isActive())

local elapsed = 0
local done = false
local duration = group:during(0.3, function(dt, total, progress, handle)
  elapsed = elapsed + dt
  assert(math.abs(elapsed - total) < 1e-10 and progress <= 1 and handle:isActive())
end, function()
  done = true
end)
group:update(0.1)
group:update(9)
assert(math.abs(elapsed - 0.3) < 1e-10 and done and not duration:isActive())

local zeroDuring = group:during(0, function()
  error("zero-duration step")
end, function()
  record("complete")
end)
group:update(0)
assert(not zeroDuring:isActive() and events[#events] == "complete")

-- A callback may cancel later jobs and append work for the next update.
local victim
group:after(0, function()
  record("before")
  assert(victim:cancel())
  group:after(0, function()
    record("next")
  end)
end)
victim = group:after(0, function()
  error("cancelled callback ran")
end)
group:update(0)
assert(events[#events] == "before" and group:count() == 1)
group:update(0)
assert(events[#events] == "next" and group:count() == 0)

local cancelled = 0
group:every(1, function(handle)
  cancelled = cancelled + 1
  handle:cancel()
end)
group:update(20)
assert(cancelled == 1 and group:count() == 0)

local suppressed = group:during(1, function(_, _, _, handle)
  handle:cancel()
end, function()
  error("cancelled duration completed")
end)
group:update(1)
assert(not suppressed:isActive())

group:after(0, function()
  group:clear()
  group:after(0, function()
    record("after clear")
  end)
end)
local cleared = group:every(1, function()
  error("cleared callback ran")
end)
group:update(2)
assert(not cleared:isActive() and group:count() == 1)
group:update(0)
assert(events[#events] == "after clear")

-- Errors cancel the offending job. Other scheduled callbacks still run.
local broken = group:every(1, function()
  error("broken timer")
end)
group:after(0, function()
  group:update(0)
end)
group:after(0, function()
  record("survived")
end)
local ok, message = pcall(group.update, group, 1)
assert(not ok and message:find("broken timer", 1, true) and message:find("own callback", 1, true))
assert(not broken:isActive() and events[#events] == "survived" and group:count() == 0)
group:after(0, function()
  record("recovered")
end)
group:update(0)
assert(events[#events] == "recovered")

group:after(0, function()
  error(setmetatable({}, {
    __tostring = function()
      error("formatting failure")
    end,
  }))
end)
group:after(0, function()
  record("unreadable error recovery")
end)
ok, message = pcall(group.update, group, 0)
assert(not ok and message:find("unreadable error value", 1, true))
assert(events[#events] == "unreadable error recovery" and group:count() == 0)

group:after(0, function()
  group:pause()
end)
group:after(0, function()
  record("same update")
end)
group:after(1, function()
  record("resumed")
end)
group:update(0)
assert(group:isPaused() and events[#events] == "same update")
group:update(5)
assert(group:count() == 1)
group:resume()
group:update(1)
assert(events[#events] == "resumed" and group:count() == 0)

local other = Timer.new()
other:after(1, function()
  record("independent")
end)
group:update(8)
assert(other:count() == 1)
other:update(1)
assert(events[#events] == "independent")

-- Cancellation releases captured state even when the handle is retained.
local weak = setmetatable({}, { __mode = "v" })
local retained
do
  local state = {}
  weak[1] = state
  retained = group:after(100, function()
    return state
  end)
end
assert(retained:cancel())
collectgarbage("collect")
assert(weak[1] == nil and not retained:isActive())

local large = 0
local tiny = group:every(1e-100, function()
  large = large + 1
end)
group:update(1e100)
assert(large == 8 and tiny:isActive())
group:clear()

-- A script starts on the next update, and each wait counts from the next update.
local steps = {}
local sequence = group:script(function(wait)
  steps[#steps + 1] = "start"
  wait(1)
  steps[#steps + 1] = "middle"
  wait(0)
  steps[#steps + 1] = "end"
  return "ignored"
end)
assert(#steps == 0 and sequence:isActive() and group:count() == 1)
group:update(0)
assert(table.concat(steps, ",") == "start")
group:update(0.6)
assert(#steps == 1)
group:update(0.4)
assert(table.concat(steps, ",") == "start,middle" and sequence:isActive())
group:update(0)
assert(table.concat(steps, ",") == "start,middle,end")
assert(not sequence:isActive() and group:count() == 0)

-- A long update finishes one wait; it does not run several waits at once.
local beats = 0
local rhythm = group:script(function(wait)
  for _ = 1, 3 do
    wait(1)
    beats = beats + 1
  end
end)
group:update(0)
group:update(5)
assert(beats == 1 and rhythm:isActive())
group:update(1)
group:update(1)
assert(beats == 3 and not rhythm:isActive())

-- Scripts keep their registration slot among other jobs.
local slots = {}
group:after(0, function()
  slots[#slots + 1] = "before"
end)
group:script(function(wait)
  slots[#slots + 1] = "script"
  wait(0)
  slots[#slots + 1] = "script again"
end)
group:every(0.5, function(handle)
  slots[#slots + 1] = "after"
  handle:cancel()
end)
group:update(0.5)
group:update(0)
assert(table.concat(slots, ",") == "before,script,after,script again", table.concat(slots, ","))

-- Cancelling a waiting script stops it and releases what it captured.
local scriptWeak = setmetatable({}, { __mode = "v" })
local resumed = false
local waiting
do
  local state = {}
  scriptWeak[1] = state
  waiting = group:script(function(wait)
    wait(1)
    resumed = state ~= nil
  end)
end
group:update(0)
assert(waiting:cancel() and not waiting:cancel())
group:update(5)
collectgarbage("collect")
assert(not resumed and scriptWeak[1] == nil and group:count() == 0)

-- A script that cancels itself, for example through a screen change it
-- caused, runs to its next wait and is never resumed.
local continued = false
local selfCancel
selfCancel = group:script(function(wait)
  assert(selfCancel:cancel())
  wait(0)
  continued = true
end)
group:update(0)
group:update(0)
assert(not continued and group:count() == 0)

-- Clearing the group stops a waiting script.
local clearedRan = false
group:script(function(wait)
  wait(1)
  clearedRan = true
end)
group:update(0)
group:clear()
group:update(5)
assert(not clearedRan)

-- A failing script is cancelled and reported after the other jobs run.
group:script(function(wait)
  wait(0)
  error("script failure")
end)
group:script(function(wait)
  wait(-1)
end)
group:after(0, function()
  record("beside script")
end)
ok, message = pcall(group.update, group, 0)
assert(not ok and message:find("script wait must be finite", 1, true), message)
assert(events[#events] == "beside script" and group:count() == 1)
ok, message = pcall(group.update, group, 0)
assert(not ok and message:find("script failure", 1, true) and group:count() == 0)

-- wait belongs to its own script.
local leaked
group:script(function(wait)
  leaked = wait
end)
group:update(0)
assert(not pcall(leaked, 1) and group:count() == 0)

local noop = function() end
for _, invalid in ipairs({ -1, math.huge, 0 / 0, "invalid" }) do
  assert(not pcall(group.after, group, invalid, noop))
  assert(not pcall(group.every, group, invalid, noop))
  assert(not pcall(group.during, group, invalid, noop))
  assert(not pcall(group.update, group, invalid))
end
assert(not pcall(group.every, group, 0, noop))
for _, invalid in ipairs({ 0, -1, 1.5, 1e100, math.huge, 0 / 0 }) do
  assert(not pcall(group.every, group, 1, noop, invalid))
end
assert(not pcall(group.after, group, 1, false))
assert(not pcall(group.during, group, 1, noop, true))
assert(not pcall(group.script, group, 42))
assert(group:count() == 0)

print("Timer runtime checks passed")
