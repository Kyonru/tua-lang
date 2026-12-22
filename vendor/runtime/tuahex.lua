---Hexagonal grid coordinates and layouts. Cells are axial `q, r` numbers.
local Hex = {}
local Layout = {}
Layout.__index = Layout

local abs = math.abs
local floor = math.floor
local SQRT3 = math.sqrt(3)

-- Keys pack each coordinate into 26 bits, so every key is an exact integer
-- below 2^52 in a Lua 5.1 double.
local KEY_OFFSET = 33554432
local KEY_STRIDE = 67108864
local KEY_LIMIT = KEY_OFFSET - 1
local KEY_MAX = KEY_STRIDE * KEY_STRIDE - 1

-- Axial offsets, counterclockwise from east on a pointy layout:
-- east, northeast, northwest, west, southwest, southeast.
local DIRECTION_Q = { 1, 1, 0, -1, -1, 0 }
local DIRECTION_R = { 0, -1, -1, 0, 1, 1 }

-- Unit corner offsets: pointy cells start at 30 degrees, flat cells at 0.
local HALF_SQRT3 = SQRT3 / 2
local POINTY_CORNER_X = { HALF_SQRT3, 0, -HALF_SQRT3, -HALF_SQRT3, 0, HALF_SQRT3 }
local POINTY_CORNER_Y = { 0.5, 1, 0.5, -0.5, -1, -0.5 }
local FLAT_CORNER_X = { 1, 0.5, -0.5, -1, -0.5, 0.5 }
local FLAT_CORNER_Y = { 0, HALF_SQRT3, HALF_SQRT3, 0, -HALF_SQRT3, -HALF_SQRT3 }

local function describe(value)
  return type(value) == "number" and string.format("%.17g", value) or tostring(value)
end

local function finite(value)
  return type(value) == "number" and value == value and value > -math.huge and value < math.huge
end

local function radiusOf(radius, name)
  if not finite(radius) or radius < 0 or radius % 1 ~= 0 then
    error("hex " .. name .. " radius must be a non-negative integer, got " .. describe(radius), 3)
  end
end

local function visitorOf(visit, name)
  if type(visit) ~= "function" then
    error("hex " .. name .. " needs a visit function, got " .. type(visit), 3)
  end
end

local function round(q, r)
  local s = -q - r
  local roundedQ = floor(q + 0.5)
  local roundedR = floor(r + 0.5)
  local roundedS = floor(s + 0.5)
  local errorQ = abs(roundedQ - q)
  local errorR = abs(roundedR - r)
  local errorS = abs(roundedS - s)
  -- Recompute the coordinate that moved most, so q + r + s stays 0. Subtract
  -- from 0 rather than negate, so a result is never -0.
  if errorQ > errorR and errorQ > errorS then
    roundedQ = 0 - roundedR - roundedS
  elseif errorR > errorS then
    roundedR = 0 - roundedQ - roundedS
  end
  return roundedQ, roundedR
end

local function validCell(q, r)
  return type(q) == "number"
    and type(r) == "number"
    and q % 1 == 0
    and r % 1 == 0
    and q >= -KEY_LIMIT
    and q <= KEY_LIMIT
    and r >= -KEY_LIMIT
    and r <= KEY_LIMIT
end

-- Level 3 reports the error at the caller of the public function.
local function cellKey(q, r, name, level)
  if not validCell(q, r) then
    error(
      "hex "
        .. name
        .. " needs integer coordinates between -"
        .. KEY_LIMIT
        .. " and "
        .. KEY_LIMIT
        .. ", got "
        .. describe(q)
        .. ", "
        .. describe(r),
      level
    )
  end
  return (q + KEY_OFFSET) * KEY_STRIDE + r + KEY_OFFSET
end

function Hex.key(q, r)
  -- Not a tail call, which would drop this frame and shift the error level.
  local key = cellKey(q, r, "key", 3)
  return key
end

function Hex.unkey(key)
  if not finite(key) or key % 1 ~= 0 or key < 0 or key > KEY_MAX then
    error("hex unkey needs a key from Hex.key, got " .. describe(key), 2)
  end
  local r = key % KEY_STRIDE
  return floor(key / KEY_STRIDE) - KEY_OFFSET, r - KEY_OFFSET
end

function Hex.distance(fromQ, fromR, toQ, toR)
  local q = abs(toQ - fromQ)
  local r = abs(toR - fromR)
  local s = abs(toQ - fromQ + toR - fromR)
  if q >= r and q >= s then
    return q
  end
  return r >= s and r or s
end

function Hex.neighbor(q, r, direction)
  local dq = DIRECTION_Q[direction]
  if dq == nil then
    error("hex direction must be an integer from 1 to 6, got " .. describe(direction), 2)
  end
  return q + dq, r + DIRECTION_R[direction]
end

function Hex.direction(fromQ, fromR, toQ, toR)
  local dq = toQ - fromQ
  local dr = toR - fromR
  for direction = 1, 6 do
    if DIRECTION_Q[direction] == dq and DIRECTION_R[direction] == dr then
      return direction
    end
  end
  return nil
end

function Hex.rotate(q, r, turns, centerQ, centerR)
  if not finite(turns) or turns % 1 ~= 0 then
    error("hex rotate turns must be an integer, got " .. describe(turns), 2)
  end
  centerQ = centerQ or 0
  centerR = centerR or 0
  local x = q - centerQ
  local y = r - centerR
  local z = -x - y
  -- One counterclockwise turn maps cube (q, r, s) to (-s, -q, -r).
  for _ = 1, turns % 6 do
    x, y, z = -z, -x, -y
  end
  -- Adding the center also turns any -0 into 0.
  return x + centerQ, y + centerR
end

Hex.round = round

function Hex.line(fromQ, fromR, toQ, toR, visit, ...)
  visitorOf(visit, "line")
  local steps = Hex.distance(fromQ, fromR, toQ, toR)
  if steps == 0 then
    return visit(fromQ, fromR, ...) ~= false
  end
  -- Nudge both ends off cell edges, so a line along an edge does not alternate
  -- between the two cells it touches.
  local startQ = fromQ + 0.000001
  local startR = fromR + 0.000002
  local deltaQ = toQ - fromQ
  local deltaR = toR - fromR
  for step = 0, steps do
    local t = step / steps
    local q, r = round(startQ + deltaQ * t, startR + deltaR * t)
    if visit(q, r, ...) == false then
      return false
    end
  end
  return true
end

local function walkRing(centerQ, centerR, radius, visit, ...)
  if radius == 0 then
    return visit(centerQ, centerR, ...) ~= false
  end
  -- Start east of the center and walk counterclockwise. Walking direction 3
  -- from the east corner follows the ring's first side.
  local q = centerQ + radius
  local r = centerR
  for side = 0, 5 do
    local direction = (side + 2) % 6 + 1
    local dq = DIRECTION_Q[direction]
    local dr = DIRECTION_R[direction]
    for _ = 1, radius do
      if visit(q, r, ...) == false then
        return false
      end
      q = q + dq
      r = r + dr
    end
  end
  return true
end

function Hex.ring(q, r, radius, visit, ...)
  radiusOf(radius, "ring")
  visitorOf(visit, "ring")
  return walkRing(q, r, radius, visit, ...)
end

function Hex.range(q, r, radius, visit, ...)
  radiusOf(radius, "range")
  visitorOf(visit, "range")
  for ring = 0, radius do
    if not walkRing(q, r, ring, visit, ...) then
      return false
    end
  end
  return true
end

-- Weighted search: Dijkstra for movement ranges, A* toward a goal. Results stay
-- in the search object, keyed by cell, and its tables are reused by the next
-- run instead of being rebuilt.
local Search = {}
Search.__index = Search

local function budgetOf(budget, name)
  if type(budget) ~= "number" or not (budget >= 0) then
    error(
      "hex search " .. name .. " budget must be a non-negative number, got " .. describe(budget),
      3
    )
  end
end

local function costFunctionOf(cost, name)
  if type(cost) ~= "function" then
    error("hex search " .. name .. " needs a cost function, got " .. type(cost), 3)
  end
end

local function stepError(step, q, r)
  error(
    "hex search cost must return a positive finite number, or nil for a cell that cannot be entered; got "
      .. describe(step)
      .. " for "
      .. describe(q)
      .. ", "
      .. describe(r),
    4
  )
end

local function clear(self)
  if self.running then
    -- The last search stopped with an error before recording which cells it
    -- touched, so start from empty tables.
    self.costs = {}
    self.parents = {}
    self.closed = {}
  else
    local costs = self.costs
    local parents = self.parents
    local closed = self.closed
    local touched = self.touched
    for index = 1, self.touchedCount do
      local key = touched[index]
      costs[key] = nil
      parents[key] = nil
      closed[key] = nil
    end
  end
  self.touchedCount = 0
  self.settledCount = 0
end

-- Binary heap in three parallel arrays, ordered by estimate, then by larger
-- cost so ties favor cells nearer the goal. The caller keeps the size.
local function push(keys, estimates, costs, size, key, estimate, cost)
  local index = size + 1
  while index > 1 do
    local parent = floor(index / 2)
    local parentEstimate = estimates[parent]
    if parentEstimate < estimate or (parentEstimate == estimate and costs[parent] >= cost) then
      break
    end
    keys[index] = keys[parent]
    estimates[index] = parentEstimate
    costs[index] = costs[parent]
    index = parent
  end
  keys[index] = key
  estimates[index] = estimate
  costs[index] = cost
end

-- Removes the first entry and returns it; the heap then holds size - 1.
local function pop(keys, estimates, costs, size)
  local topKey = keys[1]
  local topCost = costs[1]
  local lastKey = keys[size]
  local lastEstimate = estimates[size]
  local lastCost = costs[size]
  size = size - 1
  local index = 1
  while true do
    local child = index * 2
    if child > size then
      break
    end
    local childEstimate = estimates[child]
    if child < size then
      local rightEstimate = estimates[child + 1]
      if
        rightEstimate < childEstimate
        or (rightEstimate == childEstimate and costs[child + 1] > costs[child])
      then
        child = child + 1
        childEstimate = rightEstimate
      end
    end
    if
      lastEstimate < childEstimate or (lastEstimate == childEstimate and lastCost >= costs[child])
    then
      break
    end
    keys[index] = keys[child]
    estimates[index] = childEstimate
    costs[index] = costs[child]
    index = child
  end
  if size > 0 then
    keys[index] = lastKey
    estimates[index] = lastEstimate
    costs[index] = lastCost
  end
  return topKey, topCost
end

-- Without a goal, weight is 0 and every cell within the budget is settled.
local function explore(self, startKey, goalKey, goalQ, goalR, weight, budget, costOf, ...)
  clear(self)
  self.running = true
  local costs = self.costs
  local parents = self.parents
  local closed = self.closed
  local touched = self.touched
  local settled = self.settled
  local heapKeys = self.heapKeys
  local heapEstimates = self.heapEstimates
  local heapCosts = self.heapCosts
  costs[startKey] = 0
  parents[startKey] = false
  touched[1] = startKey
  local touchedCount = 1
  local settledCount = 0
  local startQ = floor(startKey / KEY_STRIDE) - KEY_OFFSET
  local startR = startKey % KEY_STRIDE - KEY_OFFSET
  local startEstimate = weight * Hex.distance(startQ, startR, goalQ, goalR)
  push(heapKeys, heapEstimates, heapCosts, 0, startKey, startEstimate, 0)
  local heapSize = 1
  local found = false
  while heapSize > 0 do
    local key, cost = pop(heapKeys, heapEstimates, heapCosts, heapSize)
    heapSize = heapSize - 1
    -- A cell is pushed again when a cheaper route is found; skip old entries.
    if not closed[key] and cost == costs[key] then
      closed[key] = true
      settledCount = settledCount + 1
      settled[settledCount] = key
      if key == goalKey then
        found = true
        break
      end
      local q = floor(key / KEY_STRIDE) - KEY_OFFSET
      local r = key % KEY_STRIDE - KEY_OFFSET
      for direction = 1, 6 do
        local nextQ = q + DIRECTION_Q[direction]
        local nextR = r + DIRECTION_R[direction]
        local nextKey = (nextQ + KEY_OFFSET) * KEY_STRIDE + nextR + KEY_OFFSET
        if
          not closed[nextKey]
          and nextQ >= -KEY_LIMIT
          and nextQ <= KEY_LIMIT
          and nextR >= -KEY_LIMIT
          and nextR <= KEY_LIMIT
        then
          local step = costOf(nextQ, nextR, q, r, ...)
          if step then
            if type(step) ~= "number" or not (step > 0) or step == math.huge then
              stepError(step, nextQ, nextR)
            end
            if step < weight then
              error(
                "hex search step cost "
                  .. describe(step)
                  .. " is below minStepCost "
                  .. describe(weight)
                  .. "; create the search with a lower minStepCost",
                3
              )
            end
            local total = cost + step
            local estimate = total
            if goalKey then
              local dq = abs(goalQ - nextQ)
              local dr = abs(goalR - nextR)
              local ds = abs(goalQ - nextQ + goalR - nextR)
              local distance = dq >= dr and dq >= ds and dq or (dr >= ds and dr or ds)
              estimate = total + weight * distance
            end
            if estimate <= budget then
              local known = costs[nextKey]
              if known == nil or total < known then
                if known == nil then
                  touchedCount = touchedCount + 1
                  touched[touchedCount] = nextKey
                end
                costs[nextKey] = total
                parents[nextKey] = key
                push(heapKeys, heapEstimates, heapCosts, heapSize, nextKey, estimate, total)
                heapSize = heapSize + 1
              end
            end
          end
        end
      end
    end
  end
  self.touchedCount = touchedCount
  self.settledCount = settledCount
  self.running = false
  return found
end

local SEARCH_OPTIONS = { minStepCost = true }

function Hex.search(options)
  local minStepCost = 1
  if options ~= nil then
    if type(options) ~= "table" then
      error("hex search options must be a table, got " .. type(options), 2)
    end
    for name in pairs(options) do
      if not SEARCH_OPTIONS[name] then
        error("unknown hex search option " .. describe(name) .. "; expected minStepCost", 2)
      end
    end
    if options.minStepCost ~= nil then
      minStepCost = options.minStepCost
      if not finite(minStepCost) or minStepCost < 0 then
        error(
          "hex search minStepCost must be a non-negative number, got " .. describe(minStepCost),
          2
        )
      end
    end
  end
  return setmetatable({
    minStepCost = minStepCost,
    costs = {},
    parents = {},
    closed = {},
    touched = {},
    touchedCount = 0,
    settled = {},
    settledCount = 0,
    heapKeys = {},
    heapEstimates = {},
    heapCosts = {},
    route = {},
    running = false,
  }, Search)
end

function Search:range(q, r, budget, cost, ...)
  local startKey = cellKey(q, r, "search range", 3)
  budgetOf(budget, "range")
  costFunctionOf(cost, "range")
  explore(self, startKey, nil, 0, 0, 0, budget, cost, ...)
  return self.settledCount
end

function Search:find(q, r, goalQ, goalR, budget, cost, ...)
  local startKey = cellKey(q, r, "search find", 3)
  local goalKey = cellKey(goalQ, goalR, "search find", 3)
  budgetOf(budget, "find")
  costFunctionOf(cost, "find")
  -- Not a tail call: errors inside count frames up to the caller.
  local found = explore(self, startKey, goalKey, goalQ, goalR, self.minStepCost, budget, cost, ...)
  return found
end

function Search:reached(q, r)
  return not self.running
    and validCell(q, r)
    and self.closed[(q + KEY_OFFSET) * KEY_STRIDE + r + KEY_OFFSET] == true
end

function Search:costTo(q, r)
  if self.running or not validCell(q, r) then
    return nil
  end
  local key = (q + KEY_OFFSET) * KEY_STRIDE + r + KEY_OFFSET
  if self.closed[key] then
    return self.costs[key]
  end
  return nil
end

function Search:count()
  return self.running and 0 or self.settledCount
end

function Search:each(visit, ...)
  visitorOf(visit, "search each")
  if self.running then
    return false
  end
  local settled = self.settled
  local costs = self.costs
  for index = 1, self.settledCount do
    local key = settled[index]
    local q = floor(key / KEY_STRIDE) - KEY_OFFSET
    local r = key % KEY_STRIDE - KEY_OFFSET
    if visit(q, r, costs[key], ...) == false then
      return false
    end
  end
  return true
end

function Search:path(q, r, visit, ...)
  visitorOf(visit, "search path")
  if not self:reached(q, r) then
    return false
  end
  local route = self.route
  local parents = self.parents
  local key = (q + KEY_OFFSET) * KEY_STRIDE + r + KEY_OFFSET
  local count = 0
  while key do
    count = count + 1
    route[count] = key
    key = parents[key]
  end
  for index = count, 1, -1 do
    key = route[index]
    if visit(floor(key / KEY_STRIDE) - KEY_OFFSET, key % KEY_STRIDE - KEY_OFFSET, ...) == false then
      return false
    end
  end
  return true
end

local OPTIONS = {
  orientation = true,
  size = true,
  width = true,
  height = true,
  originX = true,
  originY = true,
  stagger = true,
}

local function positive(options, name)
  local value = options[name]
  if not finite(value) or value <= 0 then
    error("hex layout " .. name .. " must be a positive number, got " .. describe(value), 3)
  end
  return value
end

local function origin(options, name)
  local value = options[name]
  if value == nil then
    return 0
  end
  if not finite(value) then
    error("hex layout " .. name .. " must be a finite number, got " .. describe(value), 3)
  end
  return value
end

function Hex.layout(options)
  if type(options) ~= "table" then
    error("hex layout needs an options table with size, or width and height", 2)
  end
  for name in pairs(options) do
    if not OPTIONS[name] then
      error(
        "unknown hex layout option "
          .. describe(name)
          .. "; expected orientation, size, width, height, originX, originY or stagger",
        2
      )
    end
  end
  local orientation = options.orientation or "pointy"
  if orientation ~= "pointy" and orientation ~= "flat" then
    error('hex layout orientation must be "pointy" or "flat", got ' .. describe(orientation), 2)
  end
  local stagger = options.stagger or "odd"
  if stagger ~= "odd" and stagger ~= "even" then
    error('hex layout stagger must be "odd" or "even", got ' .. describe(stagger), 2)
  end
  local pointy = orientation == "pointy"
  local sizeX, sizeY
  if options.size ~= nil then
    if options.width ~= nil or options.height ~= nil then
      error("hex layout takes size, or width and height, not both", 2)
    end
    sizeX = positive(options, "size")
    sizeY = sizeX
  elseif options.width ~= nil or options.height ~= nil then
    local width = positive(options, "width")
    local height = positive(options, "height")
    if pointy then
      sizeX = width / SQRT3
      sizeY = height / 2
    else
      sizeX = width / 2
      sizeY = height / SQRT3
    end
  else
    error("hex layout needs size, or width and height", 2)
  end

  local layout = setmetatable({
    pointy = pointy,
    odd = stagger == "odd",
    sizeX = sizeX,
    sizeY = sizeY,
    originX = origin(options, "originX"),
    originY = origin(options, "originY"),
  }, Layout)
  -- Pixel from cell: x = xq * q + xr * r, y = yq * q + yr * r, in units of
  -- size. Cell from pixel uses the inverse matrix.
  if pointy then
    layout.xq, layout.xr, layout.yq, layout.yr = SQRT3, SQRT3 / 2, 0, 1.5
    layout.qx, layout.qy, layout.rx, layout.ry = SQRT3 / 3, -1 / 3, 0, 2 / 3
  else
    layout.xq, layout.xr, layout.yq, layout.yr = 1.5, 0, SQRT3 / 2, SQRT3
    layout.qx, layout.qy, layout.rx, layout.ry = 2 / 3, 0, -1 / 3, SQRT3 / 3
  end
  -- Corner offsets from the center, in order around the cell, scaled from
  -- exact unit values so corners on whole pixels stay whole.
  local unitX = pointy and POINTY_CORNER_X or FLAT_CORNER_X
  local unitY = pointy and POINTY_CORNER_Y or FLAT_CORNER_Y
  for corner = 1, 6 do
    layout["cornerX" .. corner] = sizeX * unitX[corner]
    layout["cornerY" .. corner] = sizeY * unitY[corner]
  end
  return layout
end

function Layout:toPixel(q, r)
  return (self.xq * q + self.xr * r) * self.sizeX + self.originX,
    (self.yq * q + self.yr * r) * self.sizeY + self.originY
end

function Layout:fromPixel(x, y)
  local px = (x - self.originX) / self.sizeX
  local py = (y - self.originY) / self.sizeY
  return round(self.qx * px + self.qy * py, self.rx * px + self.ry * py)
end

function Layout:corners(q, r)
  local x, y = self:toPixel(q, r)
  return x + self.cornerX1,
    y + self.cornerY1,
    x + self.cornerX2,
    y + self.cornerY2,
    x + self.cornerX3,
    y + self.cornerY3,
    x + self.cornerX4,
    y + self.cornerY4,
    x + self.cornerX5,
    y + self.cornerY5,
    x + self.cornerX6,
    y + self.cornerY6
end

-- Offset coordinates stagger rows on a pointy layout and columns on a flat
-- one, counted from 0. With "odd", odd rows sit half a cell right of even
-- rows, or odd columns half a cell below even columns; "even" is the reverse.
function Layout:toOffset(q, r)
  if self.pointy then
    local shift = self.odd and floor(r / 2) or floor((r + 1) / 2)
    return q + shift, r
  end
  local shift = self.odd and floor(q / 2) or floor((q + 1) / 2)
  return q, r + shift
end

function Layout:fromOffset(column, row)
  if self.pointy then
    local shift = self.odd and floor(row / 2) or floor((row + 1) / 2)
    return column - shift, row
  end
  local shift = self.odd and floor(column / 2) or floor((column + 1) / 2)
  return column, row - shift
end

return Hex
