-- Rotate all three lifetimes through the same workload. Running as a LÖVE
-- replay also draws both views with the workshop's actual shared font.
local Fixtures = require("fixtures")
local Scope = require("tuascope")
local clock = os.clock
local stencil = {}
local paint
if love then
  local game = require("__tua_replay_game")
  stencil = game.current().level.crates[1].stencil
  paint = require("paint")
end

local function manual(_, space, at, font)
  local body = space:add({
    layer = "solid",
    owner = at.id,
    x = at.x - 16,
    y = at.y - 16,
    width = 32,
    height = 32,
  })
  return { id = at.id, body = body, stencil = font }
end

-- One visibility pass per camera. Neither variant schedules crate callbacks.
local labels = {}
local function view(items, left, draw)
  local visible = 0
  for _, item in ipairs(items) do
    local body = item.body
    if (not item.life or not item.life:isClosed())
      and body.x >= left and body.x < left + 640 and body.y < 384
    then
      visible = visible + 1
      if draw then
        paint.crate(body.x - left, body.y)
        labels[visible] = item
      end
    end
  end
  if draw then
    for i = 1, visible do
      local item = labels[i]
      paint.stencil(item.body.x - left, item.body.y, item.stencil)
      labels[i] = nil
    end
  end
  return visible
end

local methods = { manual, Fixtures.crate, Fixtures.crates }
local names = { [manual] = "manual", [Fixtures.crate] = "individual", [Fixtures.crates] = "batch" }
local function sample(places, make, draw)
  local space = Fixtures.world()
  local parent = Scope.new()
  local items = {}
  collectgarbage("collect")
  local before = collectgarbage("count")
  local start = clock()
  if make == Fixtures.crates then
    items = make(parent, space, places, stencil).items
  else
    for i, place in ipairs(places) do
      items[i] = make(parent, space, place, stencil)
    end
  end
  local spawn = clock() - start
  assert(#items == #places and space:inspect().colliders == #places)
  collectgarbage("collect")
  local live = collectgarbage("count") - before
  local visible = 0
  start = clock()
  for frame = 1, 240 do
    local left = (frame % 40) * 8
    visible = visible + view(items, left, false) + view(items, left + 32, false)
  end
  local steady = (clock() - start) / 240
  assert(visible > 0)
  local calls, textureDelta
  if draw then
    local g = love.graphics
    g.flushBatch()
    local a = g.getStats()
    view(items, 0, true)
    view(items, 32, true)
    g.flushBatch()
    local b = g.getStats()
    calls = b.drawcalls - a.drawcalls
    textureDelta = b.texturememory - a.texturememory
  end
  start = clock()
  if make == manual then
    for i = #items, 1, -1 do
      space:remove(items[i].body)
    end
  end
  parent:close()
  local teardown = clock() - start
  assert(space:inspect().colliders == 0)
  space:close()
  return { spawn * 1e6, teardown * 1e6, steady * 1e6, live, visible }, calls, textureDelta
end

local counts = { 1, 100, 1000 }
local function placements(count)
  local places = {}
  for i = 1, count do
    places[i] = {
      id = tostring(i),
      x = 16 + ((i - 1) % 32) * 32,
      y = 16 + math.floor((i - 1) / 32) * 32,
    }
  end
  return places
end

local function run()
  print(_VERSION, jit and jit.version or "", "N / method / spawn us / close us / two views us / live KiB")
  for _, count in ipairs(counts) do
    local places = placements(count)
    local samples = { [manual] = {}, [Fixtures.crate] = {}, [Fixtures.crates] = {} }
    for i = 0, 15 do
      local visible
      for offset = 0, #methods - 1 do
        local make = methods[(i + offset) % #methods + 1]
        local result = sample(places, make, false)
        assert(not visible or visible == result[5])
        visible = result[5]
        if i > 0 then
          samples[make][i] = result
        end
      end
    end
    for _, make in ipairs(methods) do
      local medians = {}
      for field = 1, 4 do
        local values = {}
        for i, result in ipairs(samples[make]) do
          values[i] = result[field]
        end
        table.sort(values)
        medians[field] = string.format("%.3f", values[8])
      end
      print(count, names[make], table.concat(medians, " "))
    end
  end
end

if love then
  -- Warm the font and the largest draw workload before comparing fresh frames.
  local rounds = 5
  local samples = {}
  local function afterFrame(context)
    if context.frame == 2 then
      sample(placements(counts[#counts]), manual, true)
      return
    end
    local index = context.frame - 3
    if index >= 0 and index < #counts * #methods * rounds then
      local round = math.floor(index / (#counts * #methods))
      local count = counts[1 + math.floor(index / #methods) % #counts]
      local make = methods[1 + (index + round) % #methods]
      local _, calls, delta = sample(placements(count), make, true)
      local key = count .. " " .. names[make]
      local bucket = samples[key] or { peak = 0 }
      samples[key] = bucket
      table.insert(bucket, calls)
      bucket.peak = math.max(bucket.peak, delta)
      if #bucket == rounds then
        table.sort(bucket)
        print("VIEWS", key, bucket[3], bucket.peak, "range", bucket[1], bucket[rounds])
      end
    end
  end
  local function verify(context)
    assert(context.frame >= 2 + #counts * #methods * rounds, "run at least 47 frames")
    run()
  end
  return { afterFrame = afterFrame, verify = verify }
end
run()
