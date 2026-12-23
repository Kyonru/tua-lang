-- Run from the checkout root with Lua/LuaJIT. An optional pinned Bump.lua
-- reference may be supplied via TUA_BUMP_REFERENCE; no network is needed.
package.path = "vendor/runtime/?.lua;" .. package.path
local Collision = require("tuacollision")
local bumpPath = os.getenv("TUA_BUMP_REFERENCE")
local bump = bumpPath and dofile(bumpPath)
local count, rounds, samples = 1000, 25, 5
local filter = { layers = { "wall" } }
local movement = { layers = { "wall" }, response = "stop" }

local function prepareTua()
  local world = Collision.new({ layers = { "wall", "bullet" }, cellSize = 64 })
  local bullets = {}
  for i = 1, count do
    local y = i * 32
    world:add({ x = 96, y = y, width = 2, height = 16, layer = "wall", owner = i })
    bullets[i] = world:add({ x = 0, y = y + 4, width = 6, height = 6, layer = "bullet", owner = i })
  end
  local hits, rects, rays = {}, {}, {}
  return {
    move = function()
      local sum = 0
      for i, bullet in ipairs(bullets) do
        local x = world:move(bullet, 120, i * 32 + 4, movement, hits)
        sum = sum + x
        world:update(bullet, 0, i * 32 + 4)
      end
      return sum
    end,
    rect = function()
      local sum = 0
      for i = 1, count do
        sum = sum + #world:queryRect(90, i * 32, 10, 16, filter, rects)
      end
      return sum
    end,
    segment = function()
      local sum = 0
      for i = 1, count do
        local y = i * 32 + 5
        sum = sum + #world:querySegment(0, y, 120, y, filter, rays)
      end
      return sum
    end,
  }
end

local function prepareBump()
  local world = bump.newWorld(64)
  local bullets = {}
  for i = 1, count do
    local y = i * 32
    world:add({ kind = "wall" }, 96, y, 2, 16)
    local bullet = { kind = "bullet" }
    world:add(bullet, 0, y + 4, 6, 6)
    bullets[i] = bullet
  end
  local function moveFilter(_, other)
    return other.kind == "wall" and "touch" or nil
  end
  local function queryFilter(other)
    return other.kind == "wall"
  end
  return {
    move = function()
      local sum = 0
      for i, bullet in ipairs(bullets) do
        local x = world:move(bullet, 120, i * 32 + 4, moveFilter)
        sum = sum + x
        world:update(bullet, 0, i * 32 + 4)
      end
      return sum
    end,
    rect = function()
      local sum = 0
      for i = 1, count do
        local _, length = world:queryRect(90, i * 32, 10, 16, queryFilter)
        sum = sum + length
      end
      return sum
    end,
    segment = function()
      local sum = 0
      for i = 1, count do
        local y = i * 32 + 5
        local _, length = world:querySegmentWithCoords(0, y, 120, y, queryFilter)
        sum = sum + length
      end
      return sum
    end,
  }
end

-- Seeded, non-overlapping starting poses compare complete resolved
-- positions in irregular scenes, in addition to the fixed benchmark lanes.
local function compareSweeps(response)
  math.randomseed(9187)
  local a = Collision.new({ layers = { "player", "wall" }, cellSize = 32 })
  local b = bump.newWorld(32)
  for i = 1, 300 do
    local x, y = math.random(-600, 600), math.random(-600, 600)
    local w, h = math.random(5, 50), math.random(5, 50)
    a:add({ x = x, y = y, width = w, height = h, layer = "wall", owner = i })
    b:add({}, x, y, w, h)
  end
  local tested = 0
  local hits = {}
  local options = { response = response }
  local bumpResponse = response == "stop" and "touch" or "slide"
  local function bumpFilter()
    return bumpResponse
  end
  for _ = 1, 5000 do
    local x, y = math.random(-700, 700) + 0.134, math.random(-700, 700) + 0.347
    if #a:queryRect(x, y, 8, 12) == 0 then
      local gx, gy = x + math.random(-300, 300) + 0.19, y + math.random(-300, 300) + 0.38
      local ca = a:add({ x = x, y = y, width = 8, height = 12, layer = "player", owner = "mover" })
      local cb = {}
      b:add(cb, x, y, 8, 12)
      local ax, ay = a:move(ca, gx, gy, options, hits)
      local bx, by = b:move(cb, gx, gy, bumpFilter)
      assert(
        math.abs(ax - bx) < 1e-7 and math.abs(ay - by) < 1e-7,
        "resolved sweep positions differ"
      )
      a:remove(ca)
      b:remove(cb)
      tested = tested + 1
    end
  end
  a:close()
  print(response .. " sweeps matched Bump:", tested)
end

local function measure(label, operation, expected)
  for _ = 1, 10 do
    assert(operation() == expected, "comparison workload disagrees")
  end
  local timings = {}
  for i = 1, samples do
    collectgarbage("collect")
    local start = os.clock()
    for _ = 1, rounds do
      assert(operation() == expected)
    end
    timings[i] = (os.clock() - start) * 1000 / rounds
  end
  table.sort(timings)
  collectgarbage("collect")
  collectgarbage("stop")
  local before = collectgarbage("count")
  assert(operation() == expected)
  local allocated = collectgarbage("count") - before
  collectgarbage("restart")
  collectgarbage("collect")
  print(
    string.format(
      "%s: %.3f ms median / %d ops, %.1f KiB with GC stopped",
      label,
      timings[3],
      count,
      allocated
    )
  )
end

print(
  jit and jit.version or _VERSION,
  "JIT enabled:",
  jit and jit.status() or false,
  "1000 lanes, 2000 colliders, five CPU-time samples"
)
if bump then
  compareSweeps("stop")
  compareSweeps("slide")
end
for _, entry in ipairs({ { "Tua", prepareTua() }, { "Bump", bump and prepareBump() } }) do
  if entry[2] then
    measure(entry[1] .. " move+reset", entry[2].move, count * 90)
    measure(entry[1] .. " rectangle", entry[2].rect, count)
    measure(entry[1] .. " segment", entry[2].segment, count)
  end
end
