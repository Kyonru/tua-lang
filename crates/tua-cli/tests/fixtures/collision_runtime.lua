local Collision = require("tuacollision")

local function world()
  return Collision.new({ layers = { "player", "wall", "sensor", "enemy" }, cellSize = 16 })
end

local function add(w, layer, x, y, width, height, sensor, oneWay)
  return w:add({
    layer = layer,
    owner = { name = layer },
    x = x,
    y = y,
    width = width,
    height = height,
    sensor = sensor,
    oneWay = oneWay,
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
-- One-way tops accept downward sweeps, including fast diagonal landings.
w = world()
player = add(w, "player", 10, 80, 10, 10)
local lift = w:add({
  layer = "wall",
  owner = "lift",
  oneWay = true,
  x = 0,
  y = 50,
  width = 80,
  height = 4,
})
x, y = w:move(player, 10, 0, nil, hits)
assert(y == 0 and #hits == 0)
x, y = w:move(player, 40, 200, nil, hits)
assert(y == 40 and x == 40 and hits[1].normalY == -1)
closeTo(hits[1].time, 0.2)
x, y = w:move(player, 40, 42, { dropThrough = true }, hits)
assert(y == 42 and #hits == 0)
x, y = w:move(player, 40, 100, nil, hits)
assert(y == 100 and #hits == 0)
w:update(player, -30, 46)
x, y = w:move(player, 30, 46, nil, hits)
assert(x == 30 and y == 46 and #hits == 0)
w:update(player, -50, 0)
x, y = w:move(player, 0, 100, nil, hits)
assert(y == 100 and #hits == 0)
assert(w:queryPoint(30, 52)[1] == lift)

-- Carry several riders once. The first obstruction limits the whole group.
w:update(player, 10, 40)
local buddy = add(w, "player", 40, 40, 10, 10)
local riders = { player, buddy, player }
local ceiling = add(w, "wall", 40, 15, 40, 10)
local carried
x, y, carried = w:movePlatform(lift, 0, -100, riders)
assert(x == 0 and y == 35 and carried == 2)
assert(player.y == 25 and buddy.y == 25)
w:remove(ceiling)
local barrier = add(w, "wall", 70, 20, 1, 14)
x, y, carried = w:movePlatform(lift, 200, 35, riders)
assert(x == 20 and buddy.x == 60 and player.x == 30)
assert(w:queryPoint(65, 30)[1] == buddy)
w:remove(barrier)
x, y = w:movePlatform(lift, 35, 60, riders)
assert(x == 35 and y == 60 and player.x == 45 and buddy.y == 50)
w:remove(buddy)
assert(not pcall(w.movePlatform, w, lift, 55, 60, riders))
assert(lift.x == 35 and player.x == 45)
w:update(player, 45, 10)
x, y, carried = w:movePlatform(lift, 35, 0, { player })
assert(y == 20 and carried == 0 and player.y == 10)
x, y, carried = w:movePlatform(lift, 35, 0, { player })
assert(y == 0 and carried == 1 and player.y == -10)
w:close()

w = world()
lift = add(w, "wall", 0, 10, 1, 1)
player = add(w, "player", 0, 9, 1, 1)
add(w, "wall", 4, 9, 1, 1)
for _ = 1, 3 do
  x, y = w:movePlatform(lift, 187, 10, { player })
  assert(x == 3 and player.x == 3)
end
w:close()

-- Pair rules apply symmetrically to movement, sensors and carrying.
w = world()
local function grouped(layer, left, group, mask, trigger)
  return w:add({
    layer = layer,
    owner = layer,
    group = group,
    collidesWith = mask,
    sensor = trigger,
    x = left,
    y = 0,
    width = 10,
    height = 10,
  })
end
player = grouped("player", 0, "team", { "wall", "sensor" })
local ally = grouped("wall", 20, "team")
grouped("wall", 40, nil, {})
grouped("enemy", 60)
grouped("sensor", 20, "team", nil, true)
wall = grouped("wall", 80)
x, y = w:move(player, 100, 0, nil, hits)
assert(x == 70 and #hits == 1 and hits[1].collider == wall)
w:update(player, 20, 0)
assert(#w:sensorEvents(player) == 0)
assert(#w:queryPoint(25, 5) == 3 and #w:queryPoint(25, 5, { excludeGroup = "team" }) == 0)
w:update(player, 20, -10)
w:movePlatform(ally, 25, 0, { player })
assert(player.x == 20)
assert(not pcall(grouped, "wall", 100, nil, { "unknown" }))
assert(not pcall(grouped, "wall", 100, ""))
w:close()

-- Character state, coyote time, buffered input, ceiling and wall contacts.
w = world()
player = add(w, "player", 0, 0, 10, 10)
floor = add(w, "wall", 0, 10, 10, 10)
local character = w:character(player, {
  speed = 100,
  jumpSpeed = 50,
  gravity = 100,
  maxFallSpeed = 25,
  coyoteTime = 0.18,
  jumpBuffer = 0.16,
})
assert(character.grounded and character.ground == floor)
local contacts = character:step(0.1, 1)
assert(not character.grounded)
assert(character:step(0.1, 0, true) == contacts)
assert(character.velocityY == -40 and player.y == -4)
character:step(0.1, 0, true)
assert(character.velocityY == -30)
ceiling = add(w, "wall", 5, -19, 30, 11)
wall = add(w, "wall", 23, -10, 10, 20)
character:step(0.1, 1)
assert(character.hitCeiling and character.velocityY == 0 and character.wallNormalX == -1)
w:remove(ceiling)
w:remove(wall)
floor = add(w, "wall", 10, 8, 30, 10)
character:step(0.1, 0)
character:step(0.1, 0)
character:step(0.1, 0, true)
assert(character.velocityY == 25)
character:step(0.05, 0)
assert(character.grounded and character.ground == floor)
character:step(0.05, 0)
assert(character.velocityY < 0 and not character.grounded)
w:remove(player)
assert(not pcall(character.step, character, 0.1, 0))
w:close()

-- A drop cancels both jump windows. A solid floor still catches the fall.
w = world()
player = add(w, "player", 0, 0, 10, 10)
lift =
  w:add({ layer = "wall", owner = "top", x = 0, y = 10, width = 40, height = 4, oneWay = true })
floor = add(w, "wall", 0, 18, 40, 4)
character = w:character(player, { speed = 10, jumpSpeed = 50, gravity = 100, coyoteTime = 0.25 })
assert(character.ground == lift)
character:step(0.1, 0, true, true)
assert(not character.grounded and player.y == 1)
character:step(0.1, 0, true)
assert(player.y == 3)
character:step(0.3, 0)
assert(character.ground == floor)
character:step(0.1, 0, false, true)
assert(character.ground == floor)
w:close()

-- A long sweep must preserve the exact face for pickup on the next tick.
for _, oneWay in ipairs({ true, false }) do
  w = world()
  player = add(w, "player", 0, 0.1, 1, 1)
  lift = add(w, "wall", 0, 100, 10, 1, false, oneWay)
  x, y, carried = w:movePlatform(lift, 0, -10, { player })
  assert(y == player.y + player.height and carried == 0)
  x, y, carried = w:movePlatform(lift, 0, -10, { player })
  assert(y == -10 and player.y == -11 and carried == 1)
  w:close()

  -- Grazing a fractional side is not a pickup, whichever body moves.
  w = world()
  player = add(w, "player", 0.01 - 1, 0, 1, 1)
  lift = add(w, "wall", 0.01, 1, 1, 1, false, oneWay)
  x, y, carried = w:movePlatform(lift, lift.x, -2, { player })
  assert(y == -2 and carried == 0)
  w:update(lift, lift.x, 1)
  x, y = w:move(player, player.x, 2)
  assert(y == 2)
  w:close()

  -- An inward corner contact lifts vertically until there is overlap.
  for _, side in ipairs({ -1, 1 }) do
    w = world()
    local offset = 0.13
    local goal = side * offset
    player = add(w, "player", goal, offset, 1, 1)
    lift = add(w, "wall", side * 100, 100, 1, 1, false, oneWay)
    x, y, carried = w:movePlatform(lift, goal, offset, { player })
    assert(x == side * (offset + 1) and y == offset + 1 and carried == 0)
    x, y, carried = w:movePlatform(lift, goal, offset, { player })
    assert(x == goal and y == offset and carried == 1 and player.x == goal)
    assert(player.y == offset - 1)
    w:movePlatform(lift, 3, -2, { player })
    closeTo(player.x, 3)
    assert(player.y == -3)
    w:close()
  end
end

-- At a corner the standing rider travels sideways, but the new rider
-- initially moves only up. Neither may pass through the other.
for _, side in ipairs({ -1, 1 }) do
  w = world()
  lift = add(w, "wall", 0, 10, 20, 2, false, true)
  player = add(w, "player", 5 + side * 3, 0, 10, 10)
  buddy = add(w, "player", 5 + side * 15, 0, 10, 10)
  x, y, carried = w:movePlatform(lift, side * 8, 2, { player, buddy })
  assert(x == side * 2 and y == 8 and carried == 2)
  assert(math.abs(buddy.x - player.x) == 10 and buddy.y == player.y)
  -- Once both riders stand on the deck, they can move together.
  x, y, carried = w:movePlatform(lift, side * 8, 2, { buddy, player })
  assert(x == side * 8 and y == 2 and math.abs(buddy.x - player.x) == 10)
  w:close()
end

-- A long diagonal step cannot sweep the entire deck past a corner rider.
w = world()
lift = add(w, "wall", 0, 10, 6, 2, false, true)
player = add(w, "player", 6, 0, 4, 10)
x, y = w:movePlatform(lift, 24, -2, { player })
assert(x == 4 and y == 8 and player.x == 6 and player.y == -2)
x, y = w:movePlatform(lift, 24, -2, { player })
assert(x == 24 and y == -2 and player.x == 26 and player.y == -12)
w:close()

-- Keep the rider's own blocking faces when recovering its coordinates
-- from the platform position would round into a wall or ceiling.
w = world()
player = add(w, "player", 100, 100, 1, 1)
lift = add(w, "wall", 100, 101, 1, 1, false, true)
wall = add(w, "wall", -0.87, 100, 1, 1)
ceiling = add(w, "wall", 0, -0.87, 2, 1)
w:movePlatform(lift, -10, 101, { player })
assert(player.x == wall.x + wall.width)
w:movePlatform(lift, player.x, -10, { player })
assert(player.y == ceiling.y + ceiling.height)
w:movePlatform(lift, 4, lift.y, { player })
assert(player.x == 4 and player.y == ceiling.y + ceiling.height)
w:close()

-- Only reachable crossings survive a wall stop, even if a different
-- member of the group encountered the wall. Reuse the same output.
w = world()
player = add(w, "player", 0, 0, 10, 10)
lift = add(w, "wall", 0, 10, 20, 2, false, true)
local upper = add(w, "sensor", 11, 0, 1, 8, true)
local lower = add(w, "sensor", 21, 10, 1, 2, true)
add(w, "sensor", 45, 10, 1, 2, true)
add(w, "wall", 32, 0, 1, 8)
local crossings = {}
x, y, carried = w:movePlatform(lift, 50, 10, { player }, crossings)
assert(x == 22 and carried == 1 and #crossings == 2)
assert(crossings[1].body == player and crossings[1].sensor == upper)
assert(crossings[2].body == lift and crossings[2].sensor == lower)
closeTo(crossings[1].time, 0.02)
w:movePlatform(lift, 50, 10, { player }, crossings)
assert(#crossings == 0)
w:close()

-- Feet aligned from below must not grant a jump or a free ride.
w = world()
player = add(w, "player", 0, 0, 10, 10)
add(w, "wall", 0, 10, 40, 8)
lift = add(w, "wall", 0, 6, 40, 1, false, true)
character = w:character(player, { speed = 100, jumpSpeed = 50, gravity = 100 })
character:step(0.1, 0, true)
assert(player.y == -4 and not character.grounded and not character.ground)
x, y, carried = w:movePlatform(lift, 1, 6, { player })
assert(carried == 0 and player.x == 0)
character:step(0.1, 0, true)
assert(character.velocityY == -30)
w:close()

-- A descending lift can overtake a falling actor before gravity catches up.
w = world()
player = add(w, "player", 0, 0, 10, 10)
lift = add(w, "wall", 0, 10, 40, 1, false, true)
local tuning = { speed = 600, jumpSpeed = 430, gravity = 900 }
character = w:character(player, tuning)
for tick = 1, 60 do
  x, y, carried = w:movePlatform(lift, 0, 10 + tick, { player })
  assert(carried == (tick == 1 and 1 or 0))
  character:step(1 / 120, 0, false, tick == 1)
  assert(not character.grounded)
end
assert(player.y > lift.y + lift.height)
w:close()

-- Two one-way tops within a single step. The second still catches a drop.
w = world()
player = add(w, "player", 0, 0, 10, 10)
lift = add(w, "wall", 0, 10, 40, 1, false, true)
local shelf = add(w, "wall", 0, 15, 40, 1, false, true)
character = w:character(player, tuning)
character:step(0.1, 0, false, true)
assert(character.ground == shelf and player.y == 5)
character:step(0.1, 0, false, true)
assert(not character.grounded and player.y == 14)
w:close()

local dt = 1 / 60
-- The last tile determines when support ends, even when landing and
-- running off the far side happen within the same simulation step.
for _, top in ipairs({ 10, 10.2 }) do
  for _, side in ipairs({ -1, 1 }) do
    w = world()
    player = add(w, "player", 0, 0, 10, 10)
    for tile = 0, 2 do
      local left = side == 1 and 3 * tile or 7 - 3 * tile
      add(w, "wall", left, top, 3, 1)
    end
    character = w:character(player, {
      speed = 100,
      jumpSpeed = 50,
      gravity = 100,
      coyoteTime = 0.05,
    })
    character:step(0.1, side)
    assert(not character.grounded)
    character:step(0.1, 0, true)
    assert(character.velocityY == -40)
    w:close()
  end
end

-- Walk off halfway through a tick. At the next sample 8.33 ms have passed.
for _, window in ipairs({ 0.008, 0.009 }) do
  w = world()
  player = add(w, "player", 5, 0, 10, 10)
  add(w, "wall", 0, 10, 10, 1)
  tuning.coyoteTime = window
  character = w:character(player, tuning)
  character:step(dt, 1)
  character:step(dt, 0, true)
  assert((character.velocityY < 0) == (window > dt / 2))
  w:close()
end

for _, window in ipairs({ 0, 0.06, 0.08 }) do
  tuning.coyoteTime = window
  tuning.jumpBuffer = window
  -- The player reaches the edge at the very end of the first step.
  w = world()
  player = add(w, "player", 0, 0, 10, 10)
  add(w, "wall", 0, 10, 10, 1)
  character = w:character(player, tuning)
  character:step(dt, 1)
  assert(player.x == 10 and not character.grounded)
  for _ = 1, 4 do
    character:step(dt, 0)
  end
  character:step(dt, 0, true)
  assert((character.velocityY < 0) == (window > 4 * dt))
  w:close()

  -- Impact at 70 ms, next input sample at 83 ms.
  w = world()
  player = add(w, "player", 0, 0, 10, 10)
  add(w, "wall", 0, 12.75, 40, 1)
  character = w:character(player, tuning)
  for tick = 1, 5 do
    character:step(dt, 0, tick == 1)
  end
  assert(character.grounded)
  character:step(dt, 0)
  assert((character.velocityY < 0) == (window >= 0.07))
  w:close()
end
print("COLLISION_RUNTIME_OK")
