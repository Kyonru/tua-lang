local Collision = require("tuacollision")
local function world(size)
  return Collision.new({ layers = { "body" }, cellSize = size or 16 })
end

local function box(w, x, y, width, height, kind, group)
  return w:add({
    layer = "body",
    owner = {},
    x = x,
    y = y,
    width = width,
    height = height,
    rider = kind == "rider",
    oneWay = kind == "lift",
    sensor = kind == "sensor",
    group = group,
  })
end

-- Discovery includes exact edge contact, automatic characters and opt-in
-- cargo. Plain scenery is still an obstacle, never an implicit passenger.
local w = world()
local lift = box(w, 0, 16, 48, 4, "lift", "team")
local actor = box(w, 0, 8, 8, 8)
local cargo = box(w, 12, 8, 8, 8, "rider")
local ally = box(w, 24, 8, 8, 8, "rider", "team")
local wall = box(w, 36, 8, 8, 8)
local controller = w:character(actor, { speed = 100, gravity = 900, jumpSpeed = 430 })
local x, y, count = w:movePlatform(lift, 0, 10)
assert(y == 16 and count == 2 and wall.y == 8)
w:remove(wall)
x, y, count = w:movePlatform(lift, 0, 10)
assert(y == 10 and count == 2 and cargo.y == 2 and actor.y == 2 and ally.y == 8)
x, y, count = w:movePlatform(lift, 1, 10, {})
assert(count == 0 and actor.x == 0 and cargo.x == 12)
x, y, count = w:movePlatform(lift, 2, 10, { cargo, cargo })
assert(count == 1 and actor.x == 0 and cargo.x == 13)
controller:step(1 / 120, 0, false, true)
x, y, count = w:movePlatform(lift, 2, 11)
assert(count == 1 and not controller.grounded)
w:remove(cargo)
x, y, count = w:movePlatform(lift, 2, 12)
assert(count == 0)
w:close()

-- Subtracting a fractional height then adding it back can put the feet
-- one rounding step below the grid index of the platform top.
w = world(64)
lift = box(w, 0, -64, 64, 4, "lift")
actor = box(w, 1, lift.y - 64.3, 6, 64.3)
assert(actor.y + actor.height < lift.y)
controller = w:character(actor, { speed = 100, gravity = 900, jumpSpeed = 430 })
assert(controller.ground == lift)
x, y, count = w:movePlatform(lift, 1, -64)
assert(count == 1 and actor.x == 2)
w:update(actor, actor.x, actor.y - 1e-11)
x, y, count = w:movePlatform(lift, 2, -64)
assert(count == 0 and actor.x == 2)
w:close()

-- A sweep beyond the grid lookup limit must find a rider in the middle.
w = world()
lift = box(w, -16, 10000, 32, 1, "lift")
actor = box(w, 0, -8, 8, 8, "rider")
x, y, count = w:movePlatform(lift, -16, -10000)
assert(y == 0 and count == 0)
x, y, count = w:movePlatform(lift, -16, -10000)
assert(y == -10000 and count == 1 and actor.y == -10008)
assert(w:inspectSpatial().fallbackQueries > 0)
w:close()

-- A tall rider outside the platform's cells limits the common sweep.
-- A listed non-passenger is still an obstacle to other riders.
for _, crowded in ipairs({ false, true }) do
  w = world()
  lift = box(w, 0, 0, 64, 2, "lift")
  local riders = {}
  for i = 1, 8 do
    local height = i == 1 and 40 or 8
    riders[i] = box(w, (i - 1) * 8, -height, 6, height, "rider")
  end
  if crowded then
    for i = 1, 20 do
      box(w, i + 16, -35, 1, 1, "sensor")
    end
  end
  local ceiling = box(w, 0, -45, 5, 2)
  local events = {}
  local scanner = box(w, 55, -10, 8, 1, "sensor")
  x, y, count = w:movePlatform(lift, 0, -16, nil, events)
  assert(count == 8 and y == -3 and riders[1].y == -43)
  assert(#events == 1 and events[1].sensor == scanner and events[1].body == riders[8])
  if not crowded then
    assert(w:inspectSpatial().queries == 2)
  end
  w:remove(ceiling)
  local obstacle = box(w, 67, -10, 2, 2, "rider")
  x, y, count = w:movePlatform(lift, 20, -3)
  assert(x == 5 and count == 8 and obstacle.x == 67)
  w:close()
end

-- Repeated quiet ticks must not retain owners. Separate output arrays
-- must never borrow one another's live records.
w = world()
actor = box(w, 0, 0, 4, 4)
local sensor = box(w, 0, 0, 4, 4, "sensor")
local events, other = {}, {}
local first = w:sensorEvents(actor, nil, events)[1]
assert(first.kind == "enter")
assert(#w:sensorEvents(actor, nil, events) == 0)
w:update(actor, 8, 0)
assert(w:sensorEvents(actor, nil, other)[1] ~= first)
w:update(actor, 0, 0)
assert(w:sensorEvents(actor, nil, events)[1] == first and other[1].kind == "exit")
assert(#w:sensorEvents(actor, nil, events) == 0)
assert(#w:sensorEvents(actor, nil, other) == 0)
local owners = setmetatable({ sensor.owner }, { __mode = "v" })
w:remove(sensor)
sensor = nil
collectgarbage("collect")
collectgarbage("collect")
assert(owners[1] == nil)
w:close()

-- Occupancy counts grid entries. Query totals count distinct colliders
-- per lookup. Equal hot cells use lexicographic coordinates.
w = world()
box(w, -16, 0, 20, 4)
box(w, -16, 0, 20, 4)
box(w, -5000, 0, 10000, 4)
assert(#w:queryRect(-16, 0, 20, 4) == 3)
local stats = w:inspectSpatial(true)
assert(stats.cellEntries == 4 and stats.maxCellOccupancy == 2)
assert(stats.busiestCellX == -1 and stats.busiestCellY == 0)
assert(stats.queries == 1 and stats.candidates == 3 and stats.maxCandidates == 3)
assert(stats.fallbackQueries == 0 and w:inspect().large == 1)
stats = w:inspectSpatial()
assert(stats.queries == 0 and stats.candidates == 0 and stats.maxCandidates == 0)
assert(stats.maxCellOccupancy == 2)
w:queryPoint(0, 0)
w:clear()
stats = w:inspectSpatial()
assert(stats.queries == 0 and stats.cellEntries == 0 and stats.busiestCellX == nil)
assert(not pcall(w.add, w, {
  layer = "body",
  owner = 1,
  x = 0,
  y = 0,
  width = 4,
  height = 4,
  sensor = true,
  rider = true,
}))
w:close()
print("COLLISION_PLATFORMS_OK")
