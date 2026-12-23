-- Portable, game-controlled axis-aligned collision.
local Collision = {}
local World = {}
World.__index = World

local min, max, floor = math.min, math.max, math.floor
local abs, huge = math.abs, math.huge
local MAX_GRID_CELLS = 256
local MAX_INDEX = 4503599627370496
local MAX_SLIDES = 8
local responses = { slide = true, stop = true, cross = true, ignore = true }

local function finite(value)
  return type(value) == "number" and value == value and abs(value) < huge
end

local function point(x, y)
  assert(finite(x) and finite(y), "collision coordinates must be finite")
end

local function rect(x, y, width, height)
  point(x, y)
  assert(
    finite(width)
      and finite(height)
      and width > 0
      and height > 0
      and finite(x + width)
      and finite(y + height)
      and x + width > x
      and y + height > y,
    "collision bounds must have positive, representable dimensions"
  )
end

local function requireOpen(world)
  assert(not world.closed, "collision world is closed")
end

local function requireCollider(world, collider)
  assert(world.items[collider], "collider does not belong to this world")
end

local function gridRange(world, x, y, right, bottom, limit)
  local size = world.cellSize
  local x1, y1 = floor(x / size), floor(y / size)
  local x2, y2 = floor(right / size), floor(bottom / size)
  -- Large or extremely distant bounds use the fallback list, avoiding
  -- unbounded cell creation and non-progressing floating-point loop indices.
  if
    abs(x1) >= MAX_INDEX
    or abs(y1) >= MAX_INDEX
    or abs(x2) >= MAX_INDEX
    or abs(y2) >= MAX_INDEX
  then
    return nil
  end
  -- Multiplying the spans can wrap on Lua hosts with integer arithmetic.
  local columns, rows = x2 - x1 + 1, y2 - y1 + 1
  if columns > limit / rows then
    return nil
  end
  return x1, y1, x2, y2
end

local function removeIndex(world, collider)
  if collider._large then
    world.large[collider] = nil
    world.largeCount = world.largeCount - 1
  else
    for ix = collider._x1, collider._x2 do
      local row = world.grid[ix]
      for iy = collider._y1, collider._y2 do
        local bucket = row[iy]
        bucket[collider] = nil
        if next(bucket) == nil then
          row[iy] = nil
          world.cellCount = world.cellCount - 1
        end
      end
      if next(row) == nil then
        world.grid[ix] = nil
      end
    end
  end
end

local function insertIndex(world, collider, x1, y1, x2, y2)
  local large = not x1
  collider._large = large
  collider._x1, collider._y1, collider._x2, collider._y2 = x1, y1, x2, y2
  if large then
    world.large[collider] = true
    world.largeCount = world.largeCount + 1
    return
  end
  for ix = x1, x2 do
    local row = world.grid[ix]
    if not row then
      row = {}
      world.grid[ix] = row
    end
    for iy = y1, y2 do
      local bucket = row[iy]
      if not bucket then
        bucket = {}
        row[iy] = bucket
        world.cellCount = world.cellCount + 1
      end
      bucket[collider] = true
    end
  end
end

local function relocate(world, collider, x, y, width, height)
  local x1, y1, x2, y2 = gridRange(world, x, y, x + width, y + height, MAX_GRID_CELLS)
  local large = not x1
  if
    collider._large ~= large
    or (
      not large
      and (collider._x1 ~= x1 or collider._x2 ~= x2 or collider._y1 ~= y1 or collider._y2 ~= y2)
    )
  then
    removeIndex(world, collider)
    insertIndex(world, collider, x1, y1, x2, y2)
  end
  collider.x, collider.y, collider.width, collider.height = x, y, width, height
end

local function compareId(a, b)
  return a.id < b.id
end

local function compareHits(a, b)
  if a.time == b.time then
    return a.collider.id < b.collider.id
  end
  return a.time < b.time
end

local function clearArray(array, first)
  for i = #array, first or 1, -1 do
    array[i] = nil
  end
end

-- Reuse records across empty frames, but only with the original output
-- array. Weak keys let the caller discard a buffer without unregistering it.
local weakKeys = { __mode = "k" }
local outputRecord = {}
local function takeRecord(world, out, index)
  local spare = world.spareOutputs[out]
  if spare and spare[index] then
    local record = spare[index]
    spare[index] = nil
    return record
  end
  return setmetatable({}, outputRecord)
end

local function trimRecords(world, out, count)
  if #out <= count then
    return
  end
  local spare = world.spareOutputs[out]
  for i = #out, count + 1, -1 do
    if i <= 8 and getmetatable(out[i]) == outputRecord then
      if not spare then
        spare = {}
        world.spareOutputs[out] = spare
      end
      local record = out[i]
      -- Do not keep removed colliders or their owners alive.
      for field in pairs(record) do
        record[field] = nil
      end
      spare[i] = record
    end
    out[i] = nil
  end
end

local function appendCandidates(world, bucket, stamp)
  local candidates = world.candidates
  for collider in pairs(bucket) do
    if collider._stamp ~= stamp then
      collider._stamp = stamp
      candidates[#candidates + 1] = collider
    end
  end
end

local function candidates(world, x, y, right, bottom)
  local result = world.candidates
  clearArray(result)
  world.stamp = world.stamp + 1
  local stamp = world.stamp
  local x1, y1, x2, y2 = gridRange(world, x, y, right, bottom, max(32, world.count * 2))
  -- A wide query can be cheaper as a walk over existing colliders.
  if not x1 then
    world.fallbackQueries = world.fallbackQueries + 1
    appendCandidates(world, world.items, stamp)
  else
    for ix = x1, x2 do
      local row = world.grid[ix]
      if row then
        for iy = y1, y2 do
          if row[iy] then
            appendCandidates(world, row[iy], stamp)
          end
        end
      end
    end
    appendCandidates(world, world.large, stamp)
  end
  -- Most cells hold only a few objects. In crowds, reject distant
  -- neighbours before testing masks, support or swept contacts. Leave
  -- room for touching faces rounded in opposite directions.
  if #result > 8 then
    local margin = world.gridMargin
    x, y, right, bottom = x - margin, y - margin, right + margin, bottom + margin
    local n = 0
    for i = 1, #result do
      local body = result[i]
      if
        body.x <= right
        and body.x + body.width >= x
        and body.y <= bottom
        and body.y + body.height >= y
      then
        n = n + 1
        result[n] = body
      end
    end
    clearArray(result, n + 1)
  end
  world.candidateCount = world.candidateCount + #result
  if #result > world.maxCandidates then
    world.maxCandidates = #result
  end
  return result
end

local function validateFilter(world, filter)
  if filter and filter.layers then
    for _, layer in ipairs(filter.layers) do
      assert(world.layerSet[layer], "unknown collision layer: " .. tostring(layer))
    end
  end
end

local function compatible(a, b)
  return (not a.group or a.group ~= b.group)
    and (not a._mask or a._mask[b.layer])
    and (not b._mask or b._mask[a.layer])
end

local function matches(collider, filter)
  if not filter then
    return true
  end
  if collider == filter.ignore or (collider.sensor and filter.includeSensors == false) then
    return false
  end
  if filter.excludeGroup and collider.group == filter.excludeGroup then
    return false
  end
  local layers = filter.layers
  if layers then
    for i = 1, #layers do
      if collider.layer == layers[i] then
        return true
      end
    end
    return false
  end
  return true
end

local function overlaps(x, y, width, height, other)
  return x < other.x + other.width
    and x + width > other.x
    and y < other.y + other.height
    and y + height > other.y
end

-- A slab test against the target expanded by the moving bounds.
-- Open intervals for stationary axes allow sliding along exact contact.
local function axis(origin, delta, low, high, inclusive)
  if delta == 0 then
    if
      (inclusive and (origin < low or origin > high))
      or (not inclusive and (origin <= low or origin >= high))
    then
      return nil
    end
    return -huge, huge, 0
  elseif delta > 0 then
    return (low - origin) / delta, (high - origin) / delta, -1
  else
    return (high - origin) / delta, (low - origin) / delta, 1
  end
end

local function slab(x, y, dx, dy, left, top, right, bottom, inclusive)
  local tx, exitX, nx = axis(x, dx, left, right, inclusive)
  if not tx then
    return nil
  end
  local ty, exitY, ny = axis(y, dy, top, bottom, inclusive)
  if not ty then
    return nil
  end
  local enter, exit = max(tx, ty), min(exitX, exitY)
  if
    enter > 1
    or exit < 0
    or (inclusive and enter > exit)
    or (not inclusive and (enter >= exit or exit <= 0))
  then
    return nil
  end
  if enter < 0 then
    if inclusive then
      return 0, 0, 0
    end
    return nil
  end
  if tx >= ty then
    -- At a corner either face can support a slide. Keep the alternative
    -- until we know whether a neighbouring tile supplies a flat face.
    return enter, nx, 0, tx == ty and ny or nil
  end
  return enter, 0, ny
end

-- Adding a size and subtracting it back need not round identically.
-- Honour contact expressed by either box, whichever one is moving.
local function expandedSpan(origin, size, other, otherSize)
  local low = origin + size == other and origin or other - size
  local high = origin - otherSize == other and origin or other + otherSize
  return low, high
end

local function sweep(x, y, width, height, dx, dy, other)
  local left, right = expandedSpan(x, width, other.x, other.width)
  local top, bottom = expandedSpan(y, height, other.y, other.height)
  if x > left and x < right and y > top and y < bottom then
    -- Resolve initial penetration by the shortest translation. Horizontal
    -- wins exact ties, which keeps this choice stable across runs.
    local dl, dr, dt, db = left - x, right - x, top - y, bottom - y
    local px = abs(dl) <= abs(dr) and dl or dr
    local py = abs(dt) <= abs(db) and dt or db
    if abs(px) <= abs(py) then
      return 0, px < 0 and -1 or 1, 0, true
    end
    return 0, 0, py < 0 and -1 or 1, true
  end
  local time, nx, ny, cornerY = slab(x, y, dx, dy, left, top, right, bottom, false)
  if time then
    return time, nx, ny, false, cornerY
  end
end

-- Only the top face participates. Test horizontal coverage at impact so
-- diagonal motion cannot snag a side or land after entering from below.
local function sweepTop(x, y, width, height, dx, dy, platform)
  if dy <= 0 then
    return nil
  end
  local distance = platform.y - height - y
  if y + height == platform.y then
    distance = 0
  end
  if distance < 0 or distance > dy then
    return nil
  end
  local time = distance / dy
  local left, right = expandedSpan(x, width, platform.x, platform.width)
  local enter, exit = axis(x, dx, left, right, false)
  if enter and enter <= time and time < exit then
    return time, 0, -1, false
  end
end

function Collision.new(options)
  assert(
    type(options) == "table" and type(options.layers) == "table",
    "collision needs a layers array"
  )
  local size = options.cellSize or 64
  assert(finite(size) and size > 0, "collision cellSize must be finite and positive")
  local layerSet = {}
  for _, layer in ipairs(options.layers) do
    assert(
      type(layer) == "string" and layer ~= "" and not layerSet[layer],
      "collision layers must be unique names"
    )
    layerSet[layer] = true
  end
  assert(next(layerSet), "collision needs at least one layer")
  local world = setmetatable({
    layerSet = layerSet,
    cellSize = size,
    -- Cover roundoff across a grid-indexed body's span (up to 256 cells).
    gridMargin = size * 1e-12,
    items = {},
    grid = {},
    large = {},
    sensorHistory = {},
    candidates = {},
    sweepHits = {},
    spareHits = {},
    spareOutputs = setmetatable({}, weakKeys),
    candidateCount = 0,
    maxCandidates = 0,
    fallbackQueries = 0,
    firstStamp = 0,
    count = 0,
    cellCount = 0,
    largeCount = 0,
    nextId = 0,
    stamp = 0,
    moveStamp = 0,
    closed = false,
  }, World)
  if options.initial then
    for _, spec in ipairs(options.initial) do
      world:add(spec)
    end
  end
  return world
end

function World:add(spec)
  requireOpen(self)
  rect(spec.x, spec.y, spec.width, spec.height)
  assert(self.layerSet[spec.layer], "unknown collision layer: " .. tostring(spec.layer))
  assert(spec.owner ~= nil, "collision owner is required")
  assert(spec.sensor == nil or type(spec.sensor) == "boolean", "sensor must be a boolean")
  assert(spec.rider == nil or type(spec.rider) == "boolean", "rider must be a boolean")
  assert(not (spec.sensor and spec.rider), "a sensor cannot ride a platform")
  assert(spec.oneWay == nil or type(spec.oneWay) == "boolean", "oneWay must be a boolean")
  assert(not (spec.sensor and spec.oneWay), "a sensor cannot be a one-way platform")
  assert(
    spec.group == nil or (type(spec.group) == "string" and spec.group ~= ""),
    "group must be a nonempty name"
  )
  local mask
  if spec.collidesWith ~= nil then
    assert(type(spec.collidesWith) == "table", "collidesWith must be a layer array")
    mask = {}
    for _, layer in ipairs(spec.collidesWith) do
      assert(self.layerSet[layer], "unknown collision layer: " .. tostring(layer))
      mask[layer] = true
    end
  end
  self.nextId = self.nextId + 1
  local collider = {
    id = self.nextId,
    x = spec.x,
    y = spec.y,
    width = spec.width,
    height = spec.height,
    layer = spec.layer,
    owner = spec.owner,
    sensor = spec.sensor == true,
    rider = spec.rider == true,
    oneWay = spec.oneWay == true,
    group = spec.group,
    _mask = mask,
  }
  insertIndex(
    self,
    collider,
    gridRange(self, spec.x, spec.y, spec.x + spec.width, spec.y + spec.height, MAX_GRID_CELLS)
  )
  self.items[collider] = true
  self.count = self.count + 1
  return collider
end

function World:contains(collider)
  return self.items[collider] == true
end

function World:remove(collider)
  if not self.items[collider] then
    return false
  end
  removeIndex(self, collider)
  self.items[collider] = nil
  self.sensorHistory[collider] = nil
  if collider.sensor then
    -- Destruction ends the relationship immediately without retaining the
    -- removed owner for a future poll.
    for _, history in pairs(self.sensorHistory) do
      history[collider] = nil
    end
  end
  self.count = self.count - 1
  return true
end

-- Teleport or resize explicitly; move() is the swept operation.
function World:update(collider, x, y, width, height)
  requireCollider(self, collider)
  width, height = width or collider.width, height or collider.height
  rect(x, y, width, height)
  relocate(self, collider, x, y, width, height)
  collider._dropId, collider._rising = nil, nil
end

function World:queryRect(x, y, width, height, filter, out)
  requireOpen(self)
  rect(x, y, width, height)
  validateFilter(self, filter)
  out = out or {}
  local found = candidates(self, x, y, x + width, y + height)
  local count = 0
  for _, other in ipairs(found) do
    if matches(other, filter) and overlaps(x, y, width, height, other) then
      count = count + 1
      out[count] = other
    end
  end
  clearArray(found)
  clearArray(out, count + 1)
  if count > 1 then
    table.sort(out, compareId)
  end
  return out
end

function World:queryPoint(x, y, filter, out)
  requireOpen(self)
  point(x, y)
  validateFilter(self, filter)
  out = out or {}
  local found = candidates(self, x, y, x, y)
  local count = 0
  for _, other in ipairs(found) do
    if
      matches(other, filter)
      and x >= other.x
      and x <= other.x + other.width
      and y >= other.y
      and y <= other.y + other.height
    then
      count = count + 1
      out[count] = other
    end
  end
  clearArray(found)
  clearArray(out, count + 1)
  if count > 1 then
    table.sort(out, compareId)
  end
  return out
end

function World:querySegment(x1, y1, x2, y2, filter, out)
  requireOpen(self)
  point(x1, y1)
  point(x2, y2)
  local dx, dy = x2 - x1, y2 - y1
  point(dx, dy)
  validateFilter(self, filter)
  out = out or {}
  local found = candidates(self, min(x1, x2), min(y1, y2), max(x1, x2), max(y1, y2))
  local count = 0
  for _, other in ipairs(found) do
    if matches(other, filter) then
      local time, nx, ny =
        slab(x1, y1, dx, dy, other.x, other.y, other.x + other.width, other.y + other.height, true)
      if time then
        count = count + 1
        local hit = out[count] or {}
        hit.collider, hit.time, hit.normalX, hit.normalY = other, time, nx, ny
        hit.x, hit.y = x1 + dx * time, y1 + dy * time
        out[count] = hit
      end
    end
  end
  clearArray(found)
  clearArray(out, count + 1)
  if count > 1 then
    table.sort(out, compareHits)
  end
  return out
end

local function responseFor(collider, other, options)
  local response = options and options.responses and options.responses[other.layer]
    or options and options.response
    or "slide"
  if (collider.sensor or other.sensor) and response ~= "ignore" then
    return "cross"
  end
  return response
end

-- A new corner pickup rises with the lift while it slides under the rider.
local edgeRide = {}

local function findSweeps(world, collider, x, y, dx, dy, options, carried, shared)
  local width, height = collider.width, collider.height
  local found = shared
    or candidates(
      world,
      min(x, x + dx),
      min(y, y + dy),
      max(x + width, x + dx + width),
      max(y + height, y + dy + height)
    )
  local hits = world.sweepHits
  local count = 0
  for _, other in ipairs(found) do
    if
      other ~= collider
      and not (carried and (carried[other] == true or carried[other] == edgeRide or carried[other] == collider))
      and compatible(collider, other)
      and matches(other, options)
    then
      local response = responseFor(collider, other, options)
      if response ~= "ignore" then
        local time, nx, ny, overlapping, cornerY
        if other.oneWay and response ~= "cross" then
          if not (options and options.dropThrough) then
            time, nx, ny, overlapping = sweepTop(x, y, width, height, dx, dy, other)
          end
        else
          time, nx, ny, overlapping, cornerY = sweep(x, y, width, height, dx, dy, other)
        end
        if time then
          count = count + 1
          local hit = hits[count]
          if not hit then
            hit = world.spareHits[count] or {}
            world.spareHits[count] = nil
          end
          hit.collider, hit.time, hit.normalX, hit.normalY = other, time, nx, ny
          hit.cornerY, hit.overlap, hit.response = cornerY, overlapping, response
          hits[count] = hit
        end
      end
    end
  end
  if not shared then
    clearArray(found)
  end
  -- Quiet sweeps between a ride and a landing should not discard the
  -- previous step's records. Retain only a bounded set of empty slots.
  for i = #hits, count + 1, -1 do
    if i <= 32 then
      world.spareHits[i] = hits[i]
    end
    hits[i] = nil
  end
  if count > 1 then
    table.sort(hits, compareHits)
  end
  return hits
end

-- Resolve all solids at the first reachable time together. A tile corner
-- meeting a flat floor or wall shares that face instead of blocking travel
-- along the seam. Two independent faces constrain both axes.
local function blockingFaces(hits)
  local time, faceX, faceY, corner
  local stop = false
  for _, hit in ipairs(hits) do
    if time and hit.time > time then
      break
    end
    if hit.response ~= "cross" then
      time = hit.time
      stop = stop or hit.response == "stop"
      if hit.cornerY then
        corner = hit
      elseif hit.normalX ~= 0 then
        faceX = faceX or hit
      else
        faceY = faceY or hit
      end
    end
  end
  if not faceX and not faceY then
    faceX = corner
  end
  return time, faceX, faceY, stop
end

function World:move(collider, goalX, goalY, options, out)
  requireCollider(self, collider)
  rect(goalX, goalY, collider.width, collider.height)
  validateFilter(self, options)
  if options then
    assert(
      options.dropThrough == nil or type(options.dropThrough) == "boolean",
      "dropThrough must be a boolean"
    )
    assert(not options.response or responses[options.response], "unknown collision response")
    if options.responses then
      for layer, response in pairs(options.responses) do
        assert(self.layerSet[layer], "unknown collision layer: " .. tostring(layer))
        assert(responses[response], "unknown collision response")
      end
    end
  end
  out = out or {}
  local x, y = collider.x, collider.y
  local dx, dy = goalX - x, goalY - y
  point(dx, dy)
  local elapsed, remaining = 0, 1
  local count = 0
  self.moveStamp = self.moveStamp + 1
  local stamp = self.moveStamp
  for _ = 1, MAX_SLIDES do
    local hits = findSweeps(self, collider, x, y, dx, dy, options)
    local stopTime, faceX, faceY, stop = blockingFaces(hits)
    for _, hit in ipairs(hits) do
      if stopTime and hit.time > stopTime then
        break
      end
      -- Multiple slide legs can meet the same sensor or solid. Report each
      -- collider once, ordered by its first reachable contact.
      if hit.collider._reported ~= stamp then
        hit.collider._reported = stamp
        count = count + 1
        local contact = out[count] or takeRecord(self, out, count)
        contact.collider, contact.time = hit.collider, elapsed + remaining * hit.time
        if hit.cornerY and not faceX and faceY and hit.response ~= "cross" then
          contact.normalX, contact.normalY = 0, hit.cornerY
        else
          contact.normalX, contact.normalY = hit.normalX, hit.normalY
        end
        contact.response, contact.overlap = hit.response, hit.overlap
        out[count] = contact
      end
    end
    if not stopTime then
      x, y = x + dx, y + dy
    else
      -- Snap constrained coordinates to the actual faces. Multiplication
      -- by the hit fraction can round past a wall on the following tick.
      if faceX then
        local other = faceX.collider
        x = faceX.normalX < 0 and other.x - collider.width or other.x + other.width
        if dx * faceX.normalX < 0 then
          dx = 0
        end
      else
        x = x + dx * stopTime
      end
      if faceY then
        local other = faceY.collider
        y = faceY.normalY < 0 and other.y - collider.height or other.y + other.height
        if dy * faceY.normalY < 0 then
          dy = 0
        end
      else
        y = y + dy * stopTime
      end
      local rest = 1 - stopTime
      dx, dy = dx * rest, dy * rest
      elapsed = elapsed + remaining * stopTime
      remaining = remaining * rest
    end
    -- Retain scratch records but never retain removed owners in scratch.
    for _, hit in ipairs(hits) do
      hit.collider = nil
    end
    local overlap = (faceX and faceX.overlap) or (faceY and faceY.overlap)
    if not stopTime or stop or (dx == 0 and dy == 0 and not overlap) then
      break
    end
  end
  trimRecords(self, out, count)
  if count > 1 then
    table.sort(out, compareHits)
  end
  rect(x, y, collider.width, collider.height)
  relocate(self, collider, x, y, collider.width, collider.height)
  return x, y, out
end

local function feetAligned(actor, surface)
  return actor.y == surface.y - actor.height or actor.y + actor.height == surface.y
end

local function enteringCorner(rider, platform, dx, dy)
  if dy >= 0 or not feetAligned(rider, platform) then
    return false
  end
  local left, right = expandedSpan(platform.x, platform.width, rider.x, rider.width)
  return (dx > 0 and platform.x == left) or (dx < 0 and platform.x == right)
end

local function canSupport(actor, surface)
  return actor ~= surface
    and not surface.sensor
    and not (surface.oneWay and (actor._rising or actor._dropId == surface.id))
    and compatible(actor, surface)
    and feetAligned(actor, surface)
end

local function topCoverage(actor, surface)
  local left, right = expandedSpan(actor.x, actor.width, surface.x, surface.width)
  return actor.x > left and actor.x < right, left, right
end

local platformFilter = { includeSensors = false }

-- Sweep the lift's top against the rider's feet in world coordinates.
-- At an exact corner preserve both faces for the next pickup step.
local function pickupLimit(platform, rider, dx, dy, travel)
  if dy >= 0 then
    return
  end
  local feet = rider.y + rider.height
  local time = (feet - platform.y) / dy
  if time < 0 or time > travel.time then
    return
  end
  local left, right = expandedSpan(platform.x, platform.width, rider.x, rider.width)
  local enter, exit = axis(platform.x, dx, left, right, false)
  if enter and enter <= time and time < exit then
    if time < travel.time then
      travel.x = nil
    end
    if enter == time then
      travel.x = dx > 0 and left or right
    end
    travel.time, travel.y = time, feet
  end
end

-- A corner rider moves vertically while the deck slides underneath.
-- Stop at full overlap or when another rider runs out of horizontal room.
local function cornerLimit(platform, rider, dx, members, travel)
  local difference = rider.width - platform.width
  local alignedX = rider.x + (dx > 0 and min(0, difference) or max(0, difference))
  local time = (alignedX - platform.x) / dx
  if time < travel.time then
    travel.time, travel.x, travel.y = time, alignedX, nil
  end
  for other, carried in pairs(members) do
    if carried == true and other ~= platform and compatible(other, rider) then
      local edge = dx > 0 and rider.x - other.width or rider.x + rider.width
      time = max(0, (edge - other.x) / dx)
      if time <= travel.time then
        if time < travel.time then
          travel.y = nil
          other._stopY = nil
        end
        travel.time = time
        travel.x = time == 0 and platform.x or edge + (platform.x - other.x)
        other._stopTime, other._stopX = time, time == 0 and other.x or edge
      end
    end
  end
end

local function compareCrossings(a, b)
  if a.time ~= b.time then
    return a.time < b.time
  end
  if a.body ~= b.body then
    return a.body.id < b.body.id
  end
  return a.sensor.id < b.sensor.id
end

-- Store the final platform coordinates, not offsets from its old position.
-- Reconstructing the top from a long displacement can lose the contact.
local function travelLimit(world, platform, body, dx, dy, members, travel, crossings, shared)
  local filter = not crossings and platformFilter or nil
  local hits = findSweeps(world, body, body.x, body.y, dx, dy, filter, members, shared)
  for _, hit in ipairs(hits) do
    local other = hit.collider
    if other.sensor then
      travel.count = travel.count + 1
      local event = crossings[travel.count] or takeRecord(world, crossings, travel.count)
      event.body, event.sensor, event.time = body, other, hit.time
      crossings[travel.count] = event
    elseif hit.time <= travel.time then
      if hit.time < travel.time then
        travel.time, travel.x, travel.y = hit.time, nil, nil
      end
      if hit.overlap then
        travel.x, travel.y = platform.x, platform.y
      else
        if body._stopTime ~= hit.time then
          body._stopTime, body._stopX, body._stopY = hit.time, nil, nil
        end
        if hit.normalX ~= 0 then
          local edge = hit.normalX < 0 and other.x - body.width or other.x + other.width
          body._stopX = edge
          travel.x = edge + (platform.x - body.x)
        end
        if hit.normalY ~= 0 or hit.cornerY then
          local normal = hit.cornerY or hit.normalY
          local edge = normal < 0 and other.y - body.height or other.y + other.height
          body._stopY = edge
          travel.y = body == platform and edge or edge + body.height
        end
      end
    end
    hit.collider = nil
  end
end

-- Use the inclusive grid lookup: an actor standing exactly on the top
-- has no positive-area overlap with a horizontal or descending lift.
local function nearbyRiders(world, platform, goalX, goalY)
  local margin = world.gridMargin
  local found = candidates(
    world,
    min(platform.x, goalX) - margin,
    min(platform.y, goalY) - margin,
    max(platform.x, goalX) + platform.width + margin,
    max(platform.y, goalY) + platform.height
  )
  local count = 0
  for _, body in ipairs(found) do
    if body.rider and body ~= platform then
      count = count + 1
      found[count] = body
    end
  end
  clearArray(found, count + 1)
  return found
end

-- Co-moving riders cannot block one another. Query the swept envelope
-- once and keep only external obstacles. A rider at a corner has relative
-- motion, which cornerLimit checks separately.
local function groupObstacles(world, platform, members, dx, dy)
  local left, top = platform.x, platform.y
  local right, bottom = left + platform.width, top + platform.height
  for body, carried in pairs(members) do
    if carried ~= platform then
      left, top = min(left, body.x), min(top, body.y)
      right, bottom = max(right, body.x + body.width), max(bottom, body.y + body.height)
    end
  end
  local found =
    candidates(world, left + min(0, dx), top + min(0, dy), right + max(0, dx), bottom + max(0, dy))
  local n = 0
  for _, other in ipairs(found) do
    if not members[other] or members[other] == platform then
      n = n + 1
      found[n] = other
    end
  end
  -- Very wide decks may span unrelated areas. Keep individual grid
  -- queries when a shared list would test many distant obstacles.
  if n > 16 then
    clearArray(found)
    return nil
  end
  clearArray(found, n + 1)
  return found
end

-- Sweep the entire group before changing any bounds. A ceiling over a
-- rider shortens the same displacement for everyone, preventing crushing.
function World:movePlatform(platform, goalX, goalY, riders, crossings)
  requireCollider(self, platform)
  assert(not platform.sensor, "a sensor cannot carry riders")
  rect(goalX, goalY, platform.width, platform.height)
  local dx, dy = goalX - platform.x, goalY - platform.y
  point(dx, dy)
  local automatic = riders == nil
  if automatic then
    riders = nearbyRiders(self, platform, goalX, goalY)
  end
  for _, rider in ipairs(riders) do
    requireCollider(self, rider)
    assert(rider ~= platform and not rider.sensor, "expected a solid rider")
    rect(rider.x + dx, rider.y + dy, rider.width, rider.height)
  end
  local members = self.platformMembers or {}
  self.platformMembers = members
  local travel = self.platformTravel or {}
  self.platformTravel = travel
  travel.time, travel.x, travel.y, travel.count = 1, nil, nil, 0
  members[platform] = true
  local count = 0
  for _, rider in ipairs(riders) do
    if not members[rider] and compatible(rider, platform) then
      if platform.oneWay and (rider._rising or rider._dropId == platform.id) then
        members[rider] = platform
      elseif feetAligned(rider, platform) and topCoverage(rider, platform) then
        members[rider] = true
        count = count + 1
      elseif enteringCorner(rider, platform, dx, dy) then
        members[rider] = edgeRide
        count = count + 1
      elseif platform.oneWay then
        -- Ignore this pair only during the platform sweep. A rising
        -- platform stops at a new rider's feet and carries them next tick.
        members[rider] = platform
        pickupLimit(platform, rider, dx, dy, travel)
      end
    end
  end
  if automatic then
    clearArray(riders)
  end
  local shared = count >= 4 and groupObstacles(self, platform, members, dx, dy) or nil
  for body, carried in pairs(members) do
    if carried == true or carried == edgeRide then
      if carried == edgeRide then
        cornerLimit(platform, body, dx, members, travel)
      end
      travelLimit(
        self,
        platform,
        body,
        carried == edgeRide and 0 or dx,
        dy,
        members,
        travel,
        crossings,
        shared
      )
    end
  end
  if shared then
    clearArray(shared)
  end
  if crossings then
    trimRecords(self, crossings, travel.count)
    if travel.count > 1 then
      table.sort(crossings, compareCrossings)
    end
    while travel.count > 0 and crossings[travel.count].time > travel.time do
      travel.count = travel.count - 1
    end
    trimRecords(self, crossings, travel.count)
  end
  local x = travel.x or (travel.time == 1 and goalX or platform.x + dx * travel.time)
  local y = travel.y or (travel.time == 1 and goalY or platform.y + dy * travel.time)
  local shiftX = x - platform.x
  local movedY = y ~= platform.y
  relocate(self, platform, x, y, platform.width, platform.height)
  for rider, carried in pairs(members) do
    if rider ~= platform and carried ~= platform then
      local riderX = carried == edgeRide and rider.x or rider.x + shiftX
      local riderY = movedY and y - rider.height or rider.y
      -- An earlier obstruction on a different body invalidates this stop.
      if rider._stopTime == travel.time then
        riderX, riderY = rider._stopX or riderX, rider._stopY or riderY
      end
      relocate(self, rider, riderX, riderY, rider.width, rider.height)
    end
    if rider._stopTime then
      rider._stopTime, rider._stopX, rider._stopY = nil, nil, nil
    end
    members[rider] = nil
  end
  return x, y, count
end

local Character = {}
Character.__index = Character

local function support(world, actor, fromX)
  local bottom = actor.y + actor.height
  fromX = fromX or actor.x
  local left, right = min(fromX, actor.x), max(fromX, actor.x) + actor.width
  -- Reconstructing feet from (surface.y - height) + height can round
  -- into the previous cell. Only expand the lookup. canSupport still
  -- requires exact face alignment.
  local found = candidates(world, left, bottom, right, bottom + world.gridMargin)
  local ground, lastEdge
  for _, other in ipairs(found) do
    if canSupport(actor, other) then
      local supported, start, finish = topCoverage(actor, other)
      if supported then
        if not ground or other.id < ground.id then
          ground = other
        end
      elseif fromX < finish and finish <= actor.x then
        lastEdge = max(lastEdge or -huge, finish)
      elseif fromX > start and start >= actor.x then
        lastEdge = min(lastEdge or huge, start)
      end
    end
  end
  clearArray(found)
  return ground, lastEdge
end

function World:character(actor, options)
  requireCollider(self, actor)
  assert(not actor.sensor and not actor.oneWay, "a character needs a solid collider")
  assert(finite(options.speed) and options.speed >= 0, "speed must be nonnegative")
  assert(finite(options.gravity) and options.gravity > 0, "gravity must be positive")
  assert(finite(options.jumpSpeed) and options.jumpSpeed > 0, "jumpSpeed must be positive")
  local grace, buffer = options.coyoteTime or 0, options.jumpBuffer or 0
  assert(
    finite(grace) and grace >= 0 and finite(buffer) and buffer >= 0,
    "jump windows must be nonnegative"
  )
  assert(
    options.maxFallSpeed == nil or (finite(options.maxFallSpeed) and options.maxFallSpeed > 0),
    "maxFallSpeed must be positive"
  )
  actor.rider = true
  actor._dropId, actor._rising = nil, nil
  local ground = support(self, actor)
  return setmetatable({
    world = self,
    collider = actor,
    speed = options.speed,
    gravity = options.gravity,
    jumpSpeed = options.jumpSpeed,
    maxFallSpeed = options.maxFallSpeed or huge,
    coyoteTime = grace,
    jumpBuffer = buffer,
    grace = 0,
    queued = 0,
    jumpOnLanding = false,
    velocityY = 0,
    grounded = ground ~= nil,
    ground = ground,
    hitCeiling = false,
    wallNormalX = 0,
    movement = {},
    hits = {},
  }, Character)
end

-- A drop belongs to the selected ledge, even when it descends faster
-- than the actor. Other one-way surfaces can still catch the fall.
local function refreshDrop(character, landed)
  local actor, ledge = character.collider, character.movement.ignore
  if
    ledge
    and (
      landed
      or actor._dropId ~= ledge.id
      or not character.world:contains(ledge)
      or actor.y >= ledge.y + ledge.height
      or actor.x >= ledge.x + ledge.width
      or actor.x + actor.width <= ledge.x
    )
  then
    character.movement.ignore = nil
    actor._dropId = nil
  end
end

function Character:step(dt, axisX, jump, drop)
  local world, actor = self.world, self.collider
  requireCollider(world, actor)
  assert(finite(dt) and dt > 0, "character step needs a positive delta")
  assert(finite(axisX) and abs(axisX) <= 1, "horizontal input must be between -1 and 1")
  assert(jump == nil or type(jump) == "boolean", "jump must be a boolean")
  assert(drop == nil or type(drop) == "boolean", "drop must be a boolean")
  refreshDrop(self)
  local ground = support(world, actor)
  local dropping = drop == true and ground ~= nil and ground.oneWay
  if jump then
    self.queued = self.jumpBuffer
  end
  local jumping = self.jumpOnLanding
    or ((jump or self.queued > 0) and (ground ~= nil or self.grace > 0))
  self.jumpOnLanding = false
  if dropping then
    self.movement.ignore = ground
    actor._dropId = ground.id
    self.grace, self.queued = 0, 0
  elseif jumping then
    self.velocityY = -self.jumpSpeed
    self.grace, self.queued = 0, 0
  end
  local startX = actor.x
  local dx = axisX * self.speed * dt
  self.velocityY = min(self.maxFallSpeed, self.velocityY + self.gravity * dt)
  world:move(actor, actor.x + dx, actor.y + self.velocityY * dt, self.movement, self.hits)
  self.hitCeiling, self.wallNormalX = false, 0
  local landingTime
  for _, hit in ipairs(self.hits) do
    if hit.response ~= "cross" then
      if hit.normalY ~= 0 then
        -- Accept a buffered press at the actual impact time, even when
        -- the window expires before the next fixed tick starts.
        if hit.normalY < 0 then
          landingTime = hit.time
          if self.queued > 0 and hit.time * dt <= self.queued then
            self.jumpOnLanding = true
            self.queued = 0
          end
        end
        self.velocityY = 0
        self.hitCeiling = self.hitCeiling or hit.normalY > 0
      else
        self.wallNormalX = hit.normalX
      end
    end
  end
  actor._rising = self.velocityY < 0
  -- A single slide may touch several adjacent tiles or leave a narrow
  -- landing in the same step. Measure grace from the last supported edge.
  local fromX = landingTime and self.coyoteTime > 0 and startX + dx * landingTime or nil
  local edge
  self.ground, edge = support(world, actor, fromX)
  self.grounded = self.ground ~= nil
  refreshDrop(self, self.grounded)
  if self.grounded then
    self.grace = self.coyoteTime
  elseif edge and dx ~= 0 then
    -- Only charge time spent past the edge, including partial ticks.
    local fraction = min(1, max(0, (edge - startX) / dx))
    self.grace = max(0, self.coyoteTime - dt * (1 - fraction))
  else
    self.grace = max(0, self.grace - dt)
  end
  self.queued = max(0, self.queued - dt)
  return self.hits
end

local function compareSensorEvents(a, b)
  return a.sensor.id < b.sensor.id
end

-- Poll overlap transitions after moving the objects for a simulation tick.
-- A sensor passed through in one sweep is also reported by move().
function World:sensorEvents(collider, filter, out)
  requireCollider(self, collider)
  validateFilter(self, filter)
  out = out or {}
  local previous = self.sensorHistory[collider] or {}
  self.sensorHistory[collider] = previous
  local found = candidates(
    self,
    collider.x,
    collider.y,
    collider.x + collider.width,
    collider.y + collider.height
  )
  local currentStamp = self.stamp
  local count = 0
  for _, other in ipairs(found) do
    if
      other ~= collider
      and other.sensor
      and compatible(collider, other)
      and matches(other, filter)
      and overlaps(collider.x, collider.y, collider.width, collider.height, other)
    then
      if not previous[other] then
        count = count + 1
        local event = out[count] or takeRecord(self, out, count)
        event.sensor, event.kind = other, "enter"
        out[count] = event
      end
      previous[other] = currentStamp
    end
  end
  clearArray(found)
  for sensor, stamp in pairs(previous) do
    if stamp ~= currentStamp then
      previous[sensor] = nil
      count = count + 1
      local event = out[count] or takeRecord(self, out, count)
      event.sensor, event.kind = sensor, "exit"
      out[count] = event
    end
  end
  trimRecords(self, out, count)
  if count > 1 then
    table.sort(out, compareSensorEvents)
  end
  return out
end

function World:inspect()
  return { colliders = self.count, cells = self.cellCount, large = self.largeCount }
end

local function resetSpatialStats(world)
  world.firstStamp = world.stamp
  world.candidateCount, world.maxCandidates, world.fallbackQueries = 0, 0, 0
end

-- Occupancy is sampled on demand. Keep the normal inspect() constant-time.
function World:inspectSpatial(reset)
  local entries, peak, cellX, cellY = 0, 0
  for x, column in pairs(self.grid) do
    for y, bucket in pairs(column) do
      local size = 0
      for _ in pairs(bucket) do
        size = size + 1
      end
      entries = entries + size
      if size > peak or (size == peak and (x < cellX or (x == cellX and y < cellY))) then
        peak, cellX, cellY = size, x, y
      end
    end
  end
  local result = {
    cellEntries = entries,
    maxCellOccupancy = peak,
    busiestCellX = cellX,
    busiestCellY = cellY,
    queries = self.stamp - self.firstStamp,
    candidates = self.candidateCount,
    maxCandidates = self.maxCandidates,
    fallbackQueries = self.fallbackQueries,
  }
  if reset then
    resetSpatialStats(self)
  end
  return result
end

function World:drawDebug()
  requireOpen(self)
  -- Keep translucent outlines in the same order across replay runs.
  local ordered = self.candidates
  clearArray(ordered)
  for collider in pairs(self.items) do
    ordered[#ordered + 1] = collider
  end
  table.sort(ordered, compareId)
  love.graphics.push("all")
  for _, collider in ipairs(ordered) do
    if collider.sensor then
      love.graphics.setColor(1, 0.78, 0.25, 0.85)
    else
      love.graphics.setColor(0.25, 0.9, 0.85, 0.85)
    end
    love.graphics.rectangle("line", collider.x, collider.y, collider.width, collider.height)
  end
  love.graphics.pop()
  clearArray(ordered)
end

function World:clear()
  self.items, self.grid, self.large, self.sensorHistory = {}, {}, {}, {}
  clearArray(self.candidates)
  clearArray(self.sweepHits)
  self.spareHits = {}
  self.spareOutputs = setmetatable({}, weakKeys)
  resetSpatialStats(self)
  self.count, self.cellCount, self.largeCount = 0, 0, 0
end

function World:close()
  if not self.closed then
    self.closed = true
    self:clear()
  end
end

return Collision
