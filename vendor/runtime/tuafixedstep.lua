---Independent fixed-rate simulation clocks with bounded catch-up and input edges.
local FixedStep = {}
local Simulation = {}
Simulation.__index = Simulation

local MAX_INTEGER = 9007199254740991
local unpack = table.unpack or unpack
-- In tick units. Absorb rounding at exact frame boundaries (e.g. 144 Hz).
local EPSILON = 0.000000001

local function finite(value)
  return type(value) == "number" and value >= 0 and value < math.huge
end

local function positiveInteger(value)
  return finite(value) and value >= 1 and value <= MAX_INTEGER and value % 1 == 0
end

local function clear(entries)
  for name in pairs(entries) do
    entries[name] = nil
  end
end

local function clearInput(self)
  clear(self.pendingPresses)
  clear(self.pendingReleases)
  clear(self.tickPresses)
  clear(self.tickReleases)
end

local OPTIONS = { maxFrameDt = true, maxTicksPerUpdate = true, timeScale = true }

local function describe(value)
  -- Full precision: `1 / (1 / 99)` must not print as 99.
  return type(value) == "number" and string.format("%.17g", value) or tostring(value)
end

function FixedStep.new(rate, options)
  if not positiveInteger(rate) then
    error("fixed step rate must be a positive integer, got " .. describe(rate), 2)
  end
  options = options or {}
  assert(type(options) == "table", "fixed step options must be a table")
  -- A misspelled limit would otherwise fall back to its default silently.
  for name in pairs(options) do
    if not OPTIONS[name] then
      error(
        "unknown fixed step option "
          .. describe(name)
          .. "; expected maxFrameDt, maxTicksPerUpdate or timeScale",
        2
      )
    end
  end
  local maxFrameDt = options.maxFrameDt
  if maxFrameDt == nil then
    maxFrameDt = 0.25
  end
  local maxTicks = options.maxTicksPerUpdate
  if maxTicks == nil then
    maxTicks = 8
  end
  local scale = options.timeScale
  if scale == nil then
    scale = 1
  end
  assert(
    finite(maxFrameDt) and maxFrameDt > 0,
    "fixed step frame limit must be finite and positive"
  )
  assert(positiveInteger(maxTicks), "fixed step tick limit must be a positive integer")
  assert(finite(scale) and scale > 0, "fixed step time scale must be finite and positive")
  local simulation = setmetatable({
    rate = rate,
    step = 1 / rate,
    maxFrameDt = maxFrameDt,
    maxTicks = maxTicks,
    scale = scale,
    remainder = 0,
    ticks = 0,
    skipped = 0,
    lastSkipped = 0,
    paused = false,
    updating = false,
    interrupted = false,
    pendingPresses = {},
    pendingReleases = {},
    tickPresses = {},
    tickReleases = {},
  }, Simulation)
  return simulation
end

function Simulation:tickRate()
  return self.rate
end

function Simulation:stepSeconds()
  return self.step
end

function Simulation:tickCount()
  return self.ticks
end

function Simulation:simulatedTime()
  return self.ticks * self.step
end

function Simulation:alpha()
  -- During a callback there can still be whole ticks waiting to run.
  return math.min(1, self.remainder)
end

function Simulation:skippedTime()
  return self.skipped
end

function Simulation:lastSkippedTime()
  return self.lastSkipped
end

function Simulation:timeScale()
  return self.scale
end

function Simulation:setTimeScale(scale)
  assert(finite(scale) and scale > 0, "fixed step time scale must be finite and positive")
  self.scale = scale
end

function Simulation:isPaused()
  return self.paused
end

function Simulation:pause()
  self.paused = true
  self.interrupted = true
  clearInput(self)
end

function Simulation:resume()
  self.paused = false
end

---Start a fresh simulation timeline, including any pending input.
function Simulation:reset()
  self.remainder = 0
  self.ticks = 0
  self.skipped = 0
  self.lastSkipped = 0
  self.interrupted = true
  clearInput(self)
end

function Simulation:queuePress(name)
  assert(type(name) == "string" and name ~= "", "expected an input action name")
  if not self.paused then
    self.pendingPresses[name] = true
  end
end

function Simulation:queueRelease(name)
  assert(type(name) == "string" and name ~= "", "expected an input action name")
  if not self.paused then
    self.pendingReleases[name] = true
  end
end

function Simulation:pressed(name)
  return self.tickPresses[name] == true
end

function Simulation:released(name)
  return self.tickReleases[name] == true
end

local function runTicks(self, callback, count, ...)
  local ran = 0
  for _ = 1, count do
    self.remainder = math.max(0, self.remainder - 1)
    self.ticks = self.ticks + 1
    ran = ran + 1

    -- Swap reusable tables so an edge queued inside a tick belongs to the next.
    self.pendingPresses, self.tickPresses = self.tickPresses, self.pendingPresses
    self.pendingReleases, self.tickReleases = self.tickReleases, self.pendingReleases
    callback(self.step, self.ticks, ...)
    clear(self.tickPresses)
    clear(self.tickReleases)
    if self.interrupted then
      break
    end
  end
  return ran
end

-- Runs inside xpcall, before the stack unwinds, so the trace still includes
-- the tick callback and everything it called.
local function withTraceback(message)
  if type(message) == "string" then
    return debug.traceback(message, 2)
  end
  return message
end

-- LuaJIT and Lua 5.2+ pass extra xpcall arguments to the function.
local XPCALL_FORWARDS = select(
  2,
  xpcall(function(value)
    return value
  end, function() end, true)
) == true

-- Lua 5.1 cannot pass them. Each clock then makes one dispatcher and argument
-- table on its first update, so later updates do not allocate. Forwarded
-- values are held only for the call.
local function dispatchHeld(self, callback, count, ...)
  local arguments = self.heldArguments
  if not arguments then
    arguments = {}
    self.heldArguments = arguments
    self.heldDispatch = function()
      return runTicks(
        self,
        self.heldCallback,
        self.heldCount,
        unpack(arguments, 1, self.heldArgumentCount)
      )
    end
  end
  local argumentCount = select("#", ...)
  for index = 1, argumentCount do
    arguments[index] = (select(index, ...))
  end
  self.heldArgumentCount = argumentCount
  self.heldCallback = callback
  self.heldCount = count
  local ok, result = xpcall(self.heldDispatch, withTraceback)
  self.heldCallback = nil
  for index = 1, argumentCount do
    arguments[index] = nil
  end
  return ok, result
end

function Simulation:update(dt, callback, ...)
  assert(not self.updating, "cannot update a fixed step recursively")
  assert(finite(dt), "frame delta must be finite and nonnegative")
  assert(type(callback) == "function", "expected a fixed step callback")
  if self.paused then
    self.lastSkipped = 0
    return 0
  end

  local clamped = math.min(dt, self.maxFrameDt)
  local admitted = clamped * self.scale * self.rate
  local lost = (dt - clamped) * self.scale
  assert(
    finite(lost) and finite(admitted) and admitted < MAX_INTEGER,
    "scaled frame delta exceeds fixed step range"
  )
  self.remainder = self.remainder + admitted
  self.lastSkipped = lost
  self.skipped = self.skipped + lost
  local available = math.floor(self.remainder + EPSILON)
  local count = math.min(available, self.maxTicks)
  local ran = 0
  local ok, result
  if count > 0 then
    self.updating = true
    self.interrupted = false
    if XPCALL_FORWARDS then
      ok, result = xpcall(runTicks, withTraceback, self, callback, count, ...)
    else
      ok, result = dispatchHeld(self, callback, count, ...)
    end
    self.updating = false
    if ok then
      ran = result
    else
      -- The attempted tick already advanced the clock. A caller may recover or reset.
      clear(self.tickPresses)
      clear(self.tickReleases)
    end
  end

  -- Bound catch-up work, including an interrupted or failed dispatch. Keep only
  -- the fractional tick so later frames never inherit an unbounded backlog.
  local excess = math.floor(self.remainder + EPSILON)
  if excess > 0 then
    self.remainder = math.max(0, self.remainder - excess)
    local skipped = excess * self.step
    self.lastSkipped = self.lastSkipped + skipped
    self.skipped = self.skipped + skipped
  end
  if ok == false then
    error(result, 0)
  end
  return ran
end

return FixedStep
