-- Run from the checkout root with make collision-stress, or use
-- TUA_COLLISION_STRESS=full love benchmarks/collision-love.
local smoke = ... == "smoke"
package.path = "vendor/runtime/?.lua;" .. package.path
local Collision = require("tuacollision")
local now = love and love.timer.getTime or os.clock
local dt = 1 / 120
local tuning = {
  speed = 205,
  gravity = 900,
  jumpSpeed = 430,
  coyoteTime = 0.08,
  jumpBuffer = 0.1,
}

local function world(cellSize)
  return Collision.new({
    layers = { "lift", "floor", "actor", "sensor" },
    cellSize = cellSize,
  })
end

local function add(w, layer, x, y, width, height)
  return w:add({
    x = x,
    y = y,
    width = width,
    height = height,
    layer = layer,
    owner = layer,
    sensor = layer == "sensor",
    oneWay = layer == "lift",
  })
end

-- All lanes use the same motion. The crowded layout fits every rider
-- side by side on one 64-unit deck without initial overlap.
local function scene(layout, n, cellSize)
  local shared = layout == "crowded" or layout == "spaced"
  local pitch = layout == "crowded" and 64 / n or 32
  local width = shared and pitch * n or 96
  local w = world(cellSize)
  local lanes, actors, all = {}, {}, {}
  for i = 1, shared and 1 or n do
    local x, y = (i - 1) % 32 * 256, math.floor((i - 1) / 32) * 256
    local lift = add(w, "lift", x, y, width, 8)
    add(w, "floor", x, y + 48, width, 8)
    add(w, "sensor", x + 30, y - 56, 20, 64)
    local lane = {
      lift = lift,
      x = x,
      y = y,
      phase = (i * 13) % 128,
      crossings = layout == "crossings" and {} or nil,
    }
    lanes[i] = lane
    for j = 1, shared and n or 1 do
      local offset = shared and (j - 0.75) * pitch or 28
      local a = add(w, "actor", x + offset, y - 20, shared and pitch / 2 or 16, 20)
      all[#all + 1] = a
      actors[#actors + 1] = {
        character = w:character(a, tuning),
        lift = lift,
        offset = offset,
        events = {},
      }
      if layout == "known" then
        lane.riders = { a }
      elseif layout == "global" then
        lane.riders = all
      end
    end
  end
  local function step(tick)
    local carried = 0
    for _, lane in ipairs(lanes) do
      local phase = (tick + lane.phase) % 128
      local rise = math.min(phase, 128 - phase)
      local x, y = lane.x + math.max(0, rise - 32), lane.y - rise
      local px, py, count = w:movePlatform(lane.lift, x, y, lane.riders, lane.crossings)
      assert(px == x and py == y, "unobstructed platform stopped")
      carried = carried + count
    end
    assert(carried == n, "wrong passenger count")
    for _, actor in ipairs(actors) do
      local c = actor.character
      c:step(dt, 0)
      assert(c.ground == actor.lift, "lost platform support")
      assert(c.collider.x - actor.lift.x == actor.offset, "rider drift")
      w:sensorEvents(c.collider, nil, actor.events)
    end
  end
  return w, step
end

local function measure(layout, n, cellSize)
  cellSize = cellSize or 64
  local w, step = scene(layout, n, cellSize)
  local samples = smoke and 16 or 256
  local times = {}
  for i = 1, smoke and 8 or 128 do
    step(i)
  end
  w:inspectSpatial(true)
  collectgarbage("collect")
  for i = 1, samples do
    local start = now()
    step(i + (smoke and 8 or 128))
    times[i] = (now() - start) * 1000
  end
  local stats = w:inspectSpatial()
  assert(stats.fallbackQueries == 0)
  if layout == "auto" then
    assert(stats.maxCandidates <= 4, "unrelated lanes entered the lookup")
    assert(stats.queries <= 7 * n * samples, "excess rider lookups")
  elseif layout == "crowded" then
    assert(stats.queries <= (2 + 4 * n) * samples, "riders repeated the deck sweep")
    assert(stats.candidates <= 48 * n * samples, "excess crowd candidates")
  end
  table.sort(times)
  print(
    string.format(
      "%-10s %4d riders   cell size %3d   p50 %7.3f   p95 %7.3f   p99 %7.3f ms   candidates/tick %8.1f   busiest cell %d",
      layout,
      n,
      cellSize,
      times[samples / 2],
      times[math.ceil(samples * 0.95)],
      times[math.ceil(samples * 0.99)],
      stats.candidates / samples,
      stats.maxCellOccupancy
    )
  )
  w:close()
end

local function soak()
  local w = world(64)
  local a = add(w, "actor", 350, 245, 26, 26)
  local lift = add(w, "lift", 300, 300, 148, 12)
  add(w, "sensor", 434, 142, 54, 56)
  add(w, "lift", 216, 360, 248, 12)
  local c = w:character(a, tuning)
  local events, crossings = {}, {}
  local enters, exits = 0, 0
  local function cycle()
    for tick = 1, 240 do
      local rise = math.min(tick, 240 - tick)
      w:movePlatform(lift, 300 + 2 * math.max(0, rise - 72), 300 - rise, nil, crossings)
      c:step(dt, 0)
      if tick > 24 then
        assert(c.ground == lift and a.y + a.height == lift.y and a.x - lift.x == 50)
      end
      for _, event in ipairs(w:sensorEvents(a, nil, events)) do
        if event.kind == "enter" then
          enters = enters + 1
        else
          exits = exits + 1
        end
      end
    end
  end
  cycle()
  local cycles = smoke and 5 or 4200
  enters, exits = 0, 0
  collectgarbage("collect")
  local before = collectgarbage("count")
  for _ = 1, cycles do
    cycle()
  end
  assert(enters == cycles and exits == cycles)
  collectgarbage("collect")
  local retained = collectgarbage("count") - before
  collectgarbage("stop")
  local start = collectgarbage("count")
  for _ = 1, 10 do
    cycle()
  end
  local bytes = (collectgarbage("count") - start) * 1024 / 2400
  collectgarbage("restart")
  print(
    string.format(
      "Ride: %d ticks, %.2f KiB retained, %.1f bytes/tick allocated",
      cycles * 240,
      retained,
      bytes
    )
  )
  w:close()
end

-- Replay the same scene with a hand-picked list and with grid discovery.
-- Vary cell boundaries, crowd size, obstacles and sensor crossings.
local function compareDiscovery()
  local seed = 71
  local function pick(n)
    seed = seed * 16807 % 2147483647
    return seed % n
  end
  local trials = smoke and 64 or 10000
  for trial = 1, trials do
    local w = world(8 * 2 ^ pick(5))
    local x, y = pick(128) - 64, pick(128) - 64
    local lift = add(w, "lift", x, y, 96, 4)
    local riders = {}
    for i = 1, 1 + pick(12) do
      local height = 4 + pick(20)
      local a = add(w, "actor", x + (i - 1) * 8, y - height, 6, height)
      w:character(a, tuning)
      riders[i] = a
    end
    add(w, "floor", x + pick(96), y - 26 - pick(16), 12, 2)
    add(w, "sensor", x + pick(128) - 16, y - 32, 4, 48)
    local gx, gy = x + pick(81) - 40, y + pick(65) - 48
    local expected, actual, positions = {}, {}, {}
    local px, py, count = w:movePlatform(lift, gx, gy, riders, expected)
    w:update(lift, x, y)
    for i, a in ipairs(riders) do
      positions[i] = { a.x, a.y }
      w:update(a, x + (i - 1) * 8, y - a.height)
    end
    local ax, ay, carried = w:movePlatform(lift, gx, gy, nil, actual)
    assert(ax == px and ay == py and carried == count and #actual == #expected, trial)
    for i, a in ipairs(riders) do
      assert(a.x == positions[i][1] and a.y == positions[i][2], trial)
    end
    for i, event in ipairs(expected) do
      local other = actual[i]
      assert(
        event.body == other.body and event.sensor == other.sensor and event.time == other.time,
        trial
      )
    end
    w:close()
  end
  print("Matched explicit rider lists", trials)
end

local function churn()
  local worlds = smoke and 8 or 5000
  for _ = 1, worlds do
    local w = world(64)
    local crossings, events = {}, {}
    for i = 1, 32 do
      local x = i * 50
      local a = add(w, "actor", x, 0, 10, 10)
      local lift = add(w, "lift", x, 10, 20, 3)
      local sensor = add(w, "sensor", x + 2, 0, 10, 10)
      w:character(a, tuning)
      w:movePlatform(lift, x + 4, 10, nil, crossings)
      assert(w:sensorEvents(a, nil, events)[1].sensor == sensor)
      assert(w:remove(sensor) and w:remove(a) and w:remove(lift))
    end
    local stats = w:inspect()
    assert(stats.colliders == 0 and stats.cells == 0 and stats.large == 0)
    w:close()
  end
  print("Cleaned up worlds", worlds)
end

print("Platform stress", jit and jit.version or _VERSION, love and "wall time" or "CPU time")
for _, n in ipairs(smoke and { 1, 64 } or { 1, 16, 64, 128, 256, 512, 1024 }) do
  measure("auto", n)
end
measure("crowded", 128)
if not smoke then
  measure("crowded", 256)
  measure("crowded", 256, 8)
  measure("spaced", 128)
  measure("known", 256)
  measure("global", 128)
  measure("coarse", 256, 512)
  measure("crossings", 256)
end
soak()
compareDiscovery()
churn()
