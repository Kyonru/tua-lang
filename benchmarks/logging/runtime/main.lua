-- Run with the absolute path to tualog.lua and an isolated save identity.
local Log
local scope
local samples = 7
local reports = {}
local accumulator = 0
local initial_heap
local fields = { id = 42, health = 85, alive = true, position = { x = 12.5, y = 24 } }

local function measure(label, iterations, callback, after)
  local timings = {}
  for sample = 1, samples + 1 do
    collectgarbage("collect")
    local start = love.timer.getTime()
    for index = 1, iterations do
      accumulator = (accumulator + index) % 100000
      callback(index)
    end
    if after then after() end
    if sample > 1 then
      timings[#timings + 1] = (love.timer.getTime() - start) * 1000000 / iterations
    end
  end
  table.sort(timings)
  reports[#reports + 1] = string.format("BENCH\t%s\t%d\t%.3f\t%.3f", label, iterations,
    timings[math.ceil(#timings / 2)], timings[math.ceil(#timings * 0.95)])
end

function love.load(args)
  local runtime = assert(args[1], "supply absolute path to tualog.lua")
  local identity = assert(args[2], "supply a fresh logging-benchmark identity")
  assert(identity:match("^tua%-logging%-bench%-%x+$"))
  love.filesystem.setIdentity(identity)
  print("BENCH_SAVE", love.filesystem.getSaveDirectory())
  io.stdout:flush()
  io.stdout:setvbuf("line")
  collectgarbage("collect")
  initial_heap = collectgarbage("count")
  measure("absent", 100000, function() end)
  Log = assert(loadfile(runtime))()
  scope = Log.scope("combat")
  Log.setLevel("info")
  measure("filtered", 100000, function(i) scope.debug("damage", i) end)
  measure("console text", 1000, function(i) scope.info("damage", i) end)
  measure("console event", 1000, function() scope.event("info", "enemy.spawned", fields) end)
  Log.configure({ console = false, file = { path = "benchmark.log", bufferBytes = 8192 } })
  measure("buffered file text", 2000, function(i) scope.info("damage", i) end, Log.flush)
  Log.configure({ console = false, file = { path = "benchmark.jsonl", format = "jsonl", bufferBytes = 8192 } })
  measure("buffered file event", 2000, function() scope.event("info", "enemy.spawned", fields) end, Log.flush)
  Log.configure({ console = false, screen = { lines = 8, timestamps = true } })
  measure("overlay log text", 10000, function(i) scope.info("damage", i) end)
end

function love.draw()
  Log.draw()
  measure("overlay cached draw", 1000, function() Log.draw() end)
  measure("overlay dirty draw", 200, function(i)
    scope.info("frame", i)
    Log.draw()
  end)
  Log.close()
  collectgarbage("collect")
  print("BENCH_HEAP_KIB", string.format("%.1f", collectgarbage("count") - initial_heap))
  print("BENCH_RUNTIME", _VERSION, tostring(jit and jit.version), love.getVersion())
  for _, report in ipairs(reports) do
    print(report)
  end
  print("BENCH_DONE", accumulator)
  love.event.quit(0)
end
