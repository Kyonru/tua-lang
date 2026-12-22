---Independent, explicitly updated timer groups.
local Timer = {}
local Group = {}
Group.__index = Group
local Handle = {}
Handle.__index = Handle

-- A slow frame must not turn one repeating timer into unbounded work.
local MAX_CATCH_UP = 8
local MAX_COUNT = 9007199254740991

local function nonnegative(value)
  return type(value) == "number" and value >= 0 and value < math.huge
end

local function compact(group)
  local entries = group.entries
  local size = 0
  for index = 1, #entries do
    local handle = entries[index]
    if handle.owner then
      size = size + 1
      entries[size] = handle
    end
  end
  for index = size + 1, #entries do
    entries[index] = nil
  end
end

function Handle:isActive()
  return self.owner ~= nil
end

function Handle:cancel()
  local group = self.owner
  if not group then
    return false
  end
  -- An externally retained handle must release the group and its callbacks.
  self.owner = nil
  self.callback = nil
  self.complete = nil
  self.thread = nil
  group.active = group.active - 1
  if not group.updating then
    if group.active == 0 then
      group.entries = {}
    elseif #group.entries - group.active >= math.max(32, group.active) then
      compact(group)
    end
  end
  return true
end

local function schedule(group, kind, delay, callback, count, complete)
  local handle = setmetatable({
    owner = group,
    kind = kind,
    remaining = delay,
    duration = delay,
    callback = callback,
    count = count,
    complete = complete,
  }, Handle)
  local entries = group.entries
  entries[#entries + 1] = handle
  group.active = group.active + 1
  return handle
end

function Group:after(delay, callback)
  assert(nonnegative(delay), "timer delay must be finite and nonnegative")
  assert(type(callback) == "function", "expected a timer callback")
  return schedule(self, "after", delay, callback)
end

function Group:every(interval, callback, count)
  assert(nonnegative(interval) and interval > 0, "timer interval must be finite and positive")
  assert(type(callback) == "function", "expected a timer callback")
  assert(
    count == nil or (nonnegative(count) and count >= 1 and count <= MAX_COUNT and count % 1 == 0),
    "timer count must be a positive safe integer"
  )
  return schedule(self, "every", interval, callback, count)
end

function Group:during(duration, callback, complete)
  assert(nonnegative(duration), "timer duration must be finite and nonnegative")
  assert(type(callback) == "function", "expected a timer callback")
  assert(complete == nil or type(complete) == "function", "expected a completion callback")
  return schedule(self, "during", duration, callback, nil, complete)
end

-- A script runs as a coroutine from the next update. Each wait behaves like
-- `after`: it counts update time from the next update.
function Group:script(body)
  assert(type(body) == "function", "expected a script function")
  local handle = schedule(self, "script", 0)
  local thread
  local function wait(seconds)
    assert(nonnegative(seconds), "script wait must be finite and nonnegative")
    assert(coroutine.running() == thread, "call wait inside its own script")
    handle.remaining = seconds
    handle.duration = seconds
    coroutine.yield()
  end
  thread = coroutine.create(function()
    body(wait)
  end)
  handle.thread = thread
  return handle
end

function Group:count()
  return self.active
end

function Group:isPaused()
  return self.paused
end

function Group:pause()
  self.paused = true
end

function Group:resume()
  self.paused = false
end

function Group:clear()
  local entries = self.entries
  for index = 1, #entries do
    local handle = entries[index]
    handle.owner = nil
    handle.callback = nil
    handle.complete = nil
    handle.thread = nil
  end
  self.entries = {}
  self.active = 0
end

local function fail(handle, errors, message)
  handle:cancel()
  errors = errors or {}
  local formatted, description = pcall(tostring, message)
  errors[#errors + 1] = formatted and type(description) == "string" and description
    or "timer callback raised an unreadable error value"
  return errors
end

local function call(handle, errors, callback, ...)
  local ok, message = pcall(callback, ...)
  if not ok then
    errors = fail(handle, errors, message)
  end
  return errors
end

local function updateAfter(handle, dt, errors)
  handle.remaining = handle.remaining - dt
  if handle.remaining <= math.min(dt, handle.duration) * 1e-12 then
    local callback = handle.callback
    handle:cancel()
    errors = call(handle, errors, callback)
  end
  return errors
end

local function updateEvery(handle, dt, errors)
  handle.remaining = handle.remaining - dt
  local interval = handle.duration
  local tolerance = math.min(dt, interval) * 1e-12
  local fired = 0
  while handle.owner and handle.remaining <= tolerance and fired < MAX_CATCH_UP do
    if handle.remaining > 0 then
      handle.remaining = 0
    end
    handle.remaining = handle.remaining + interval
    fired = fired + 1
    local callback = handle.callback
    if handle.count then
      handle.count = handle.count - 1
      if handle.count == 0 then
        handle:cancel()
      end
    end
    errors = call(handle, errors, callback, handle)
  end
  if handle.owner and handle.remaining <= tolerance then
    -- Skip excess overdue occurrences, but retain the original interval phase.
    -- fmod handles a very large elapsed time without an overflowing quotient.
    handle.remaining = interval - math.fmod(math.max(0, -handle.remaining), interval)
    if handle.remaining <= tolerance then
      handle.remaining = interval
    end
  end
  return errors
end

local function updateDuring(handle, dt, errors)
  local remaining = handle.remaining
  local step = math.min(dt, remaining)
  if remaining - step <= math.min(dt, handle.duration) * 1e-12 then
    step = remaining
  end
  handle.remaining = handle.remaining - step
  if step > 0 then
    local elapsed = handle.duration - handle.remaining
    errors = call(handle, errors, handle.callback, step, elapsed, elapsed / handle.duration, handle)
  end
  if handle.owner and handle.remaining == 0 then
    local complete = handle.complete
    handle:cancel()
    if complete then
      errors = call(handle, errors, complete)
    end
  end
  return errors
end

-- A script cancelled while it runs, for example by a screen change it caused,
-- stops at its next wait and is never resumed.
local function updateScript(handle, dt, errors)
  handle.remaining = handle.remaining - dt
  if handle.remaining > math.min(dt, handle.duration) * 1e-12 then
    return errors
  end
  local thread = handle.thread
  local ok, message = coroutine.resume(thread)
  if not ok then
    errors = fail(handle, errors, message)
  elseif coroutine.status(thread) == "dead" then
    handle:cancel()
  end
  return errors
end

local updates = {
  after = updateAfter,
  every = updateEvery,
  during = updateDuring,
  script = updateScript,
}

function Group:update(dt)
  assert(nonnegative(dt), "timer dt must be finite and nonnegative")
  assert(not self.updating, "cannot update a timer group from its own callback")
  if self.paused or self.active == 0 then
    return
  end

  local entries = self.entries
  -- Snapshot the boundary so callbacks can schedule work for the next update.
  local boundary = #entries
  local errors
  self.updating = true
  for index = 1, boundary do
    local handle = entries[index]
    if handle.owner then
      errors = updates[handle.kind](handle, dt, errors)
    end
  end
  self.updating = false
  if #self.entries ~= self.active then
    compact(self)
  end
  if errors then
    error(table.concat(errors, "\n"), 0)
  end
end

function Timer.new()
  return setmetatable({ entries = {}, active = 0, updating = false, paused = false }, Group)
end

return Timer
