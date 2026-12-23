---Weighted cell search shared by the Hex and Grid runtimes. Not a public
---module: create searches with `Hex.search` or `Grid.search`.
local Cells = {}

local abs = math.abs
local floor = math.floor

-- Keys pack each coordinate into 26 bits, so every key is an exact integer
-- below 2^52 in a Lua 5.1 double.
local KEY_OFFSET = 33554432
local KEY_STRIDE = 67108864
local KEY_LIMIT = KEY_OFFSET - 1
local KEY_MAX = KEY_STRIDE * KEY_STRIDE - 1
Cells.KEY_OFFSET = KEY_OFFSET
Cells.KEY_STRIDE = KEY_STRIDE
Cells.KEY_LIMIT = KEY_LIMIT
Cells.KEY_MAX = KEY_MAX

local function describe(value)
  return type(value) == "number" and string.format("%.17g", value) or tostring(value)
end
Cells.describe = describe

local function finite(value)
  return type(value) == "number" and value == value and value > -math.huge and value < math.huge
end
Cells.finite = finite

local function validCell(x, y)
  return type(x) == "number"
    and type(y) == "number"
    and x % 1 == 0
    and y % 1 == 0
    and x >= -KEY_LIMIT
    and x <= KEY_LIMIT
    and y >= -KEY_LIMIT
    and y <= KEY_LIMIT
end
Cells.validCell = validCell

-- Level 3 reports the error at the caller of the public function.
local function cellKey(x, y, label, level)
  if not validCell(x, y) then
    error(
      label
        .. " needs integer coordinates between -"
        .. KEY_LIMIT
        .. " and "
        .. KEY_LIMIT
        .. ", got "
        .. describe(x)
        .. ", "
        .. describe(y),
      level
    )
  end
  return (x + KEY_OFFSET) * KEY_STRIDE + y + KEY_OFFSET
end
Cells.cellKey = cellKey

-- source names the key function, such as "Hex.key", for the error message.
function Cells.unkey(key, label, source)
  if not finite(key) or key % 1 ~= 0 or key < 0 or key > KEY_MAX then
    error(label .. " needs a key from " .. source .. ", got " .. describe(key), 3)
  end
  return floor(key / KEY_STRIDE) - KEY_OFFSET, key % KEY_STRIDE - KEY_OFFSET
end

-- An edge between two cells belongs to one of them, which owns up to three
-- of its sides, numbered 1 to 3 here. Each side maps cell keys,
-- from 0 to 2^52 - 1, into its own range of exact integers between -2^53 and
-- 2^53, so edge keys never equal cell keys.
local EDGE_SPAN = KEY_STRIDE * KEY_STRIDE

function Cells.edgeKey(ownerKey, side)
  if side == 1 then
    return -ownerKey - 1
  elseif side == 2 then
    return -ownerKey - 1 - EDGE_SPAN
  end
  return ownerKey + EDGE_SPAN
end

-- Returns the owning cell and its side, 1 to 3.
function Cells.unkeyEdge(key, label, source)
  if not finite(key) or key % 1 ~= 0 or key < -2 * EDGE_SPAN or key >= 2 * EDGE_SPAN then
    error(label .. " needs a key from " .. source .. ", got " .. describe(key), 3)
  end
  local cell
  local side
  if key >= EDGE_SPAN then
    cell = key - EDGE_SPAN
    side = 3
  elseif key < -EDGE_SPAN then
    cell = -(key + EDGE_SPAN) - 1
    side = 2
  elseif key < 0 then
    cell = -key - 1
    side = 1
  else
    error(label .. " needs a key from " .. source .. ", got a cell key " .. describe(key), 3)
  end
  return floor(cell / KEY_STRIDE) - KEY_OFFSET, cell % KEY_STRIDE - KEY_OFFSET, side
end

local function visitorOf(visit, label)
  if type(visit) ~= "function" then
    error(label .. " needs a visit function, got " .. type(visit), 3)
  end
end
Cells.visitorOf = visitorOf

-- How a search estimates the remaining cost toward a goal.
local HEX_DISTANCE = 1
local MANHATTAN = 2
local OCTILE = 3

-- Neighbor offsets. Square grids list the four orthogonal steps first, so a
-- diagonal can check the two cells beside it.
Cells.HEX = {
  stepX = { 1, 1, 0, -1, -1, 0 },
  stepY = { 0, -1, -1, 0, 1, 1 },
  estimate = HEX_DISTANCE,
}
Cells.SQUARE = {
  stepX = { 1, 0, -1, 0 },
  stepY = { 0, -1, 0, 1 },
  estimate = MANHATTAN,
}
Cells.SQUARE_DIAGONAL = {
  stepX = { 1, 0, -1, 0, 1, -1, -1, 1 },
  stepY = { 0, -1, 0, 1, -1, -1, 1, 1 },
  estimate = OCTILE,
}
-- The orthogonal steps beside each diagonal step: northeast passes east and
-- north, northwest passes west and north, and so on.
local BESIDE_A = { 1, 3, 3, 1 }
local BESIDE_B = { 2, 2, 4, 4 }

local Search = {}
Search.__index = Search

local function budgetOf(budget, label)
  if type(budget) ~= "number" or not (budget >= 0) then
    error(label .. " budget must be a non-negative number, got " .. describe(budget), 3)
  end
end

local function costFunctionOf(cost, label)
  if type(cost) ~= "function" then
    error(label .. " needs a cost function, got " .. type(cost), 3)
  end
end

local function stepError(label, step, x, y)
  error(
    label
      .. " cost must return a positive finite number, or nil for a cell that cannot be entered; got "
      .. describe(step)
      .. " for "
      .. describe(x)
      .. ", "
      .. describe(y),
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

-- A lower bound on the cost from x, y to the goal, in steps of weight.
local function estimateTo(mode, diagonalCost, x, y, goalX, goalY)
  local dx = abs(goalX - x)
  local dy = abs(goalY - y)
  if mode == HEX_DISTANCE then
    local ds = abs(goalX - x + goalY - y)
    return dx >= dy and dx >= ds and dx or (dy >= ds and dy or ds)
  elseif mode == MANHATTAN then
    return dx + dy
  end
  if dx < dy then
    dx, dy = dy, dx
  end
  return dx + (diagonalCost - 1) * dy
end

-- Without a goal, weight is 0 and every cell within the budget is settled.
local function explore(self, startKey, goalKey, goalX, goalY, weight, budget, costOf, ...)
  clear(self)
  self.running = true
  local label = self.label
  local costs = self.costs
  local parents = self.parents
  local closed = self.closed
  local touched = self.touched
  local settled = self.settled
  local heapKeys = self.heapKeys
  local heapEstimates = self.heapEstimates
  local heapCosts = self.heapCosts
  local stepX = self.stepX
  local stepY = self.stepY
  local directions = #stepX
  -- Square grids with diagonals list them after the four orthogonal steps.
  local firstDiagonal = directions == 8 and 5 or directions + 1
  local diagonalCost = self.diagonalCost
  local guardCorners = self.guardCorners
  local open = self.open
  local mode = self.estimate
  -- Calls that forward ... stop LuaJIT from compiling this loop well, so up to
  -- three extra arguments are passed as plain values. A cost function then
  -- sees missing ones as nil.
  local extraCount = select("#", ...)
  local extra1, extra2, extra3 = ...
  costs[startKey] = 0
  parents[startKey] = false
  touched[1] = startKey
  local touchedCount = 1
  local settledCount = 0
  local startX = floor(startKey / KEY_STRIDE) - KEY_OFFSET
  local startY = startKey % KEY_STRIDE - KEY_OFFSET
  local startEstimate = 0
  if goalKey then
    startEstimate = weight * estimateTo(mode, diagonalCost, startX, startY, goalX, goalY)
  end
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
      local x = floor(key / KEY_STRIDE) - KEY_OFFSET
      local y = key % KEY_STRIDE - KEY_OFFSET
      for direction = 1, directions do
        local nextX = x + stepX[direction]
        local nextY = y + stepY[direction]
        local nextKey = (nextX + KEY_OFFSET) * KEY_STRIDE + nextY + KEY_OFFSET
        local diagonal = direction >= firstDiagonal
        local step = nil
        if
          nextX >= -KEY_LIMIT
          and nextX <= KEY_LIMIT
          and nextY >= -KEY_LIMIT
          and nextY <= KEY_LIMIT
        then
          local ask = false
          if guardCorners and not diagonal then
            -- Ask even for settled cells: the diagonals beside them need to
            -- know whether they can be entered.
            ask = true
          elseif not closed[nextKey] then
            local beside = direction - 4
            ask = not guardCorners
              or not diagonal
              or (open[BESIDE_A[beside]] and open[BESIDE_B[beside]])
          end
          if ask then
            if extraCount <= 3 then
              step = costOf(nextX, nextY, x, y, extra1, extra2, extra3)
            else
              step = costOf(nextX, nextY, x, y, ...)
            end
          end
        end
        if step then
          if type(step) ~= "number" or not (step > 0) or step == math.huge then
            stepError(label, step, nextX, nextY)
          end
          if step < weight then
            error(
              label
                .. " step cost "
                .. describe(step)
                .. " is below minStepCost "
                .. describe(weight)
                .. "; create the search with a lower minStepCost",
              3
            )
          end
        end
        if guardCorners and not diagonal then
          open[direction] = step and true or false
        end
        if step and not closed[nextKey] then
          if diagonal then
            step = step * diagonalCost
          end
          local total = cost + step
          local estimate = total
          if goalKey then
            estimate = total + weight * estimateTo(mode, diagonalCost, nextX, nextY, goalX, goalY)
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
  self.touchedCount = touchedCount
  self.settledCount = settledCount
  self.running = false
  return found
end

-- label names the search in errors, such as "hex search".
function Cells.newSearch(label, topology, minStepCost, diagonalCost, guardCorners)
  return setmetatable({
    label = label,
    stepX = topology.stepX,
    stepY = topology.stepY,
    estimate = topology.estimate,
    minStepCost = minStepCost,
    diagonalCost = diagonalCost or 1,
    guardCorners = guardCorners or false,
    open = { false, false, false, false },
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

function Search:range(x, y, budget, cost, ...)
  local label = self.label
  local startKey = cellKey(x, y, label .. " range", 3)
  budgetOf(budget, label .. " range")
  costFunctionOf(cost, label .. " range")
  explore(self, startKey, nil, 0, 0, 0, budget, cost, ...)
  return self.settledCount
end

function Search:find(x, y, goalX, goalY, budget, cost, ...)
  local label = self.label
  local startKey = cellKey(x, y, label .. " find", 3)
  local goalKey = cellKey(goalX, goalY, label .. " find", 3)
  budgetOf(budget, label .. " find")
  costFunctionOf(cost, label .. " find")
  -- Not a tail call: errors inside count frames up to the caller.
  local found = explore(self, startKey, goalKey, goalX, goalY, self.minStepCost, budget, cost, ...)
  return found
end

function Search:reached(x, y)
  return not self.running
    and validCell(x, y)
    and self.closed[(x + KEY_OFFSET) * KEY_STRIDE + y + KEY_OFFSET] == true
end

-- The cell before x, y on its cheapest route from the start, or nil for the
-- start and for cells the last search did not reach.
function Search:previous(x, y)
  if self.running or not validCell(x, y) then
    return nil
  end
  local key = (x + KEY_OFFSET) * KEY_STRIDE + y + KEY_OFFSET
  if not self.closed[key] then
    return nil
  end
  local parent = self.parents[key]
  if not parent then
    return nil
  end
  return floor(parent / KEY_STRIDE) - KEY_OFFSET, parent % KEY_STRIDE - KEY_OFFSET
end

function Search:costTo(x, y)
  if self.running or not validCell(x, y) then
    return nil
  end
  local key = (x + KEY_OFFSET) * KEY_STRIDE + y + KEY_OFFSET
  if self.closed[key] then
    return self.costs[key]
  end
  return nil
end

function Search:count()
  return self.running and 0 or self.settledCount
end

function Search:each(visit, ...)
  visitorOf(visit, self.label .. " each")
  if self.running then
    return false
  end
  local settled = self.settled
  local costs = self.costs
  for index = 1, self.settledCount do
    local key = settled[index]
    local x = floor(key / KEY_STRIDE) - KEY_OFFSET
    local y = key % KEY_STRIDE - KEY_OFFSET
    if visit(x, y, costs[key], ...) == false then
      return false
    end
  end
  return true
end

function Search:path(x, y, visit, ...)
  visitorOf(visit, self.label .. " path")
  if not self:reached(x, y) then
    return false
  end
  local route = self.route
  local parents = self.parents
  local key = (x + KEY_OFFSET) * KEY_STRIDE + y + KEY_OFFSET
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

return Cells
