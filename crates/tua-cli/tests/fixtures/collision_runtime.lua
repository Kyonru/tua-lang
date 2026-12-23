local Collision = require("tuacollision")

local function world()
  return Collision.new({ layers = { "player", "wall", "sensor", "enemy" }, cellSize = 16 })
end

local function add(w, layer, x, y, width, height, sensor)
  return w:add({
    layer = layer,
    owner = { name = layer },
    x = x,
    y = y,
    width = width,
    height = height,
    sensor = sensor,
  })
end

local function closeTo(a, b)
  assert(math.abs(a - b) < 1e-8, tostring(a) .. " ~= " .. tostring(b))
end

-- Fast projectile crosses a sensor, stops at a thin wall, and cannot hit
-- the sensor beyond that wall.
local w = world()
local player = add(w, "player", 0, 0, 4, 4)
local first = add(w, "sensor", 30, 0, 4, 12, true)
local wall = add(w, "wall", 100, -10, 1, 30)
local beyond = add(w, "sensor", 120, 0, 4, 12, true)
local hits = {}
local x, y, result = w:move(player, 1000, 0, { response = "stop" }, hits)
closeTo(x, 96)
closeTo(y, 0)
assert(result == hits and #hits == 2)
assert(hits[1].collider == first and hits[1].response == "cross")
assert(hits[2].collider == wall and hits[2].normalX == -1)
closeTo(hits[2].time, 0.096)
local retained = hits[1]
w:update(player, 0, 0)
x, y = w:move(player, 1000, 0, { response = "cross" }, hits)
assert(x == 1000 and #hits == 3 and hits[3].collider == beyond)
assert(hits[1] == retained, "contact records should be reused")
w:update(player, 0, 0)
x, y = w:move(player, 1000, 0, { layers = { "sensor" }, response = "stop" }, hits)
assert(x == 1000 and #hits == 2)
w:update(player, 0, 0)
x, y = w:move(player, 1000, 0, { responses = { wall = "ignore", sensor = "ignore" } }, hits)
assert(x == 1000 and #hits == 0)
w:close()
assert(w:inspect().colliders == 0 and w:inspect().cells == 0)
w:close()

-- Sliding along a wall, platform support, exact touching, and initial overlap.
w = world()
player = add(w, "player", 0, 0, 10, 10)
wall = add(w, "wall", 50, -30, 10, 160)
local floor = add(w, "wall", -100, 80, 200, 10)
x, y = w:move(player, 100, 100, nil, hits)
closeTo(x, 40)
closeTo(y, 70)
assert(#hits == 2 and hits[1].collider == wall and hits[2].collider == floor)
assert(hits[2].normalY == -1)
x, y = w:move(player, 0, 70, nil, hits)
assert(x == 0 and y == 70 and #hits == 0)
x, y = w:move(player, 0, 200, nil, hits)
assert(x == 0 and y == 70 and #hits == 1 and hits[1].normalY == -1)
w:update(player, 45, 0)
x, y = w:move(player, 45, 0, nil, hits)
assert(x == 40 and y == 0 and hits[1].overlap)
w:update(player, 0, 0)
x, y = w:move(player, 40, 0, nil, hits)
assert(x == 40 and #hits == 1)
x, y = w:move(player, 40, -20, nil, hits)
assert(x == 40 and y == -20 and #hits == 0)
w:close()

-- A rounded impact fraction must never leave the next sweep behind a face.
for _, response in ipairs({ "slide", "stop" }) do
  w = world()
  player = add(w, "player", 0, 0, 1, 1)
  wall = add(w, "wall", 4, -10, 1, 20)
  for _ = 1, 3 do
    x, y = w:move(player, 187, 0, { response = response }, hits)
    assert(x == 3 and y == 0 and #hits == 1 and hits[1].collider == wall)
    assert(not hits[1].overlap)
  end
  w:update(wall, -10, 4, 20, 1)
  for _ = 1, 3 do
    x, y = w:move(player, 3, 187, { response = response }, hits)
    assert(x == 3 and y == 3 and #hits == 1 and hits[1].normalY == -1)
  end
  w:update(wall, 0.5, 0, 1, 10)
  w:update(player, 0.1, 0, 0.4, 1)
  x, y = w:move(player, 4, 0, { response = response }, hits)
  closeTo(x, 0.1)
  assert(#hits == 1 and hits[1].time == 0)
  w:close()
end

-- An adjacent tile corner must share the flat surface's normal.
for _, firstTile in ipairs({ 0, 50 }) do
  w = world()
  player = add(w, "player", 0, 0, 10, 10)
  add(w, "wall", firstTile, 50, 50, 10)
  add(w, "wall", 50 - firstTile, 50, 50, 10)
  x, y = w:move(player, 80, 80, nil, hits)
  assert(x == 80 and y == 40 and #hits == 2)
  assert(hits[1].normalY == -1 and hits[2].normalY == -1)
  w:clear()
  player = add(w, "player", 0, 0, 10, 10)
  add(w, "wall", 50, firstTile, 10, 50)
  add(w, "wall", 50, 50 - firstTile, 10, 50)
  x, y = w:move(player, 80, 80, nil, hits)
  assert(x == 40 and y == 80 and #hits == 2)
  assert(hits[1].normalX == -1 and hits[2].normalX == -1)
  w:close()
end

-- Simultaneous solid hits resolve a corner without depending on grid order.
w = world()
player = add(w, "player", 0, 0, 10, 10)
local vertical = add(w, "wall", 50, -20, 10, 100)
local horizontal = add(w, "wall", -20, 50, 100, 10)
x, y = w:move(player, 100, 100, nil, hits)
closeTo(x, 40)
closeTo(y, 40)
assert(#hits == 2 and hits[1].collider == vertical and hits[2].collider == horizontal)
closeTo(hits[1].time, hits[2].time)
for _, response in ipairs({ "slide", "stop" }) do
  w:update(player, 0, 0)
  x, y = w:move(player, 40, 40, { response = response }, hits)
  assert(x == 40 and y == 40 and #hits == 2)
  assert(hits[1].normalX == -1 and hits[2].normalY == -1)
  assert(hits[1].time == 1 and hits[2].time == 1)
end
w:close()

-- Sensor polling produces transitions for current overlaps; sweep-only
-- crossings are reported as contact hits. Removal cancels observations.
w = world()
player = add(w, "player", -20, -20, 8, 8)
local sensor = add(w, "sensor", 0, 0, 16, 16, true)
local obstacle = add(w, "wall", 30, 0, 2, 16)
x, y = w:move(sensor, 60, 0, { response = "stop" }, hits)
assert(x == 60 and #hits == 1 and hits[1].response == "cross" and hits[1].collider == obstacle)
x, y = w:move(sensor, 0, 0, { responses = { wall = "ignore" } }, hits)
assert(x == 0 and #hits == 0)
w:remove(obstacle)
local events = {}
assert(#w:sensorEvents(player, nil, events) == 0)
w:update(player, 1, 2)
assert(w:sensorEvents(player, nil, events) == events and events[1].kind == "enter")
assert(events[1].sensor == sensor)
assert(#w:sensorEvents(player, nil, events) == 0)
w:update(player, 30, 2)
assert(w:sensorEvents(player, nil, events)[1].kind == "exit")
w:update(player, -20, 2)
x, y = w:move(player, 40, 2, nil, hits)
assert(x == 40 and hits[1].collider == sensor and #w:sensorEvents(player, nil, events) == 0)
w:update(player, 2, 2)
w:sensorEvents(player, nil, events)
assert(w:remove(sensor) and not w:remove(sensor))
assert(#w:sensorEvents(player, nil, events) == 0)
assert(not w:contains(sensor))

-- Rectangle, point, segment ordering; reusable outputs and index changes.
local a = add(w, "wall", -100, 0, 11, 10)
local b = add(w, "wall", -30, 0, 11, 10)
local far = add(w, "wall", -2000, -2000, 5000, 10)
assert(w:inspect().large == 1)
local query = {}
assert(w:queryRect(-120, -10, 120, 40, { layers = { "wall" } }, query) == query)
assert(#query == 2 and query[1] == a and query[2] == b)
assert(w:queryPoint(-89, 10, nil, query)[1] == a and #query == 1)
local ray = {}
assert(w:querySegment(-150, 5, 0, 5, { layers = { "wall" } }, ray) == ray)
assert(#ray == 2 and ray[1].collider == a and ray[2].collider == b)
assert(ray[1].normalX == -1 and ray[1].x == -100)
closeTo(ray[1].time, 1 / 3)
assert(w:querySegment(-95, 5, -95, 5, nil, ray)[1].time == 0)
w:update(a, 400, 400, 12, 12)
assert(#w:queryPoint(-95, 5, nil, query) == 0)
assert(w:queryPoint(405, 405, nil, query)[1] == a)
assert(w:queryPoint(2000, -1995, nil, query)[1] == far)
assert(w:queryRect(-3000, -3000, 7000, 7000, nil, query)[1] == player)
local bad = pcall(w.add, w, { layer = "typo", owner = {}, x = 0, y = 0, width = 1, height = 1 })
assert(not bad)
bad = pcall(w.update, w, a, 0, 0, -1, 10)
assert(not bad and a.x == 400)
bad = pcall(w.queryRect, w, 0, 0, 5, 5, { layers = { "typo" } })
assert(not bad)
w:clear()
assert(w:inspect().colliders == 0 and w:inspect().large == 0 and w:inspect().cells == 0)
assert(not w:contains(a))
assert(add(w, "player", 0, 0, 1, 1).id > a.id)
w:close()
assert(not pcall(w.queryPoint, w, 0, 0))

-- Each span covers 2^32 cells. Their product wraps to zero on Lua 5.3/5.4.
-- Bound this regression even if the oversized-grid fallback breaks again.
w = Collision.new({ layers = { "wall" }, cellSize = 1 })
local span = 4294967295
if math.maxinteger then
  debug.sethook(function()
    error("oversized bounds exceeded the grid work limit")
  end, "", 100000)
end
wall = add(w, "wall", 0, 0, span, span)
assert(w:inspect().cells == 0 and w:inspect().large == 1)
assert(w:queryRect(0, 0, span, span)[1] == wall)
w:update(wall, 0, 0, 1, 1)
assert(w:inspect().large == 0 and w:queryRect(0, 0, span, span)[1] == wall)
if math.maxinteger then
  debug.sethook()
end
w:close()
print("COLLISION_RUNTIME_OK")
