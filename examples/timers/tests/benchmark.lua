-- Compare steady-state dispatch with the equivalent handwritten countdown loop.
local Timer = require("tuatimer")
local clock = love and love.timer.getTime or os.clock
local dt = 1 / 60

local function setup(size, recurring, managed)
  local fired = 0
  local function callback()
    fired = fired + 1
  end
  if managed then
    local group = Timer.new()
    for _ = 1, size do
      if recurring then
        group:every(dt, callback)
      else
        group:after(1000000, callback)
      end
    end
    return function()
      group:update(dt)
    end, function()
      return fired
    end
  end
  local remaining = {}
  for index = 1, size do
    remaining[index] = recurring and dt or 1000000
  end
  return function()
    for index = 1, size do
      remaining[index] = remaining[index] - dt
      if remaining[index] <= 0 then
        callback()
        remaining[index] = remaining[index] + dt
      end
    end
  end, function()
    return fired
  end
end

local function measure(size, recurring, frames, managed)
  local update, count = setup(size, recurring, managed)
  for _ = 1, 30 do
    update()
  end
  collectgarbage("collect")
  collectgarbage("stop")
  local heap = collectgarbage("count")
  local start = clock()
  for _ = 1, frames do
    update()
  end
  local milliseconds = (clock() - start) * 1000 / frames
  local allocated = collectgarbage("count") - heap
  collectgarbage("restart")
  assert(count() == (recurring and size * (frames + 30) or 0))
  return milliseconds, allocated
end

local function run()
  local cases = {
    { size = 0, frames = 100000 },
    { size = 32, frames = 10000 },
    { size = 10000, frames = 500 },
    { size = 32, frames = 10000, recurring = true },
    { size = 10000, frames = 100, recurring = true },
  }
  for _, case in ipairs(cases) do
    local times = { {}, {} }
    local heaps = { {}, {} }
    for trial = 1, 5 do
      for offset = 0, 1 do
        local mode = (trial + offset) % 2 + 1
        local time, heap = measure(case.size, case.recurring, case.frames, mode == 2)
        times[mode][trial] = time
        heaps[mode][trial] = heap
      end
    end
    for mode = 1, 2 do
      table.sort(times[mode])
      table.sort(heaps[mode])
      print(
        string.format(
          "%5d %-9s %-7s %.6f ms/update, %.3f KiB heap change over %d frames",
          case.size,
          case.recurring and "recurring" or "idle",
          mode == 1 and "direct" or "timer",
          times[mode][3],
          heaps[mode][3],
          case.frames
        )
      )
    end
  end
end

if love then
  function love.load()
    run()
    love.event.quit()
  end
else
  run()
end
