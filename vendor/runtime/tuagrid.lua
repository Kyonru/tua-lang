---Square grid cells and weighted searches. Cells are integer `x, y` numbers.
local Cells = require("tuagridsearch")
local Grid = {}

local abs = math.abs
local describe = Cells.describe
local finite = Cells.finite

-- Directions counterclockwise from east, with y growing downward: east,
-- northeast, north, northwest, west, southwest, south, southeast. Odd numbers
-- are orthogonal and even numbers diagonal.
local DIRECTION_X = { 1, 1, 0, -1, -1, -1, 0, 1 }
local DIRECTION_Y = { 0, -1, -1, -1, 0, 1, 1, 1 }

function Grid.key(x, y)
  -- Not a tail call, which would drop this frame and shift the error level.
  local key = Cells.cellKey(x, y, "grid key", 3)
  return key
end

function Grid.unkey(key)
  local x, y = Cells.unkey(key, "grid unkey", "Grid.key")
  return x, y
end

function Grid.distance(fromX, fromY, toX, toY, diagonals)
  local dx = abs(toX - fromX)
  local dy = abs(toY - fromY)
  if diagonals then
    return dx >= dy and dx or dy
  end
  return dx + dy
end

function Grid.neighbor(x, y, direction)
  local dx = DIRECTION_X[direction]
  if dx == nil then
    error("grid direction must be an integer from 1 to 8, got " .. describe(direction), 2)
  end
  return x + dx, y + DIRECTION_Y[direction]
end

function Grid.direction(fromX, fromY, toX, toY)
  local dx = toX - fromX
  local dy = toY - fromY
  for direction = 1, 8 do
    if DIRECTION_X[direction] == dx and DIRECTION_Y[direction] == dy then
      return direction
    end
  end
  return nil
end

-- Edges exist between orthogonal neighbors. Like Red Blob Games' grid parts
-- page, a cell owns its north and west edges; east and south edges belong to
-- the neighbor, as its west and north edges.
function Grid.edgeKey(x, y, direction)
  local side
  local ownerX = 0
  local ownerY = 0
  if direction == 3 then
    side = 1
  elseif direction == 5 then
    side = 2
  elseif direction == 7 then
    side = 1
    ownerY = 1
  elseif direction == 1 then
    side = 2
    ownerX = 1
  else
    error(
      "grid edgeKey needs direction 1, 3, 5 or 7 (east, north, west or south), got "
        .. describe(direction),
      2
    )
  end
  local key = Cells.cellKey(x, y, "grid edgeKey", 3)
  if ownerX ~= 0 or ownerY ~= 0 then
    key = Cells.cellKey(x + ownerX, y + ownerY, "grid edgeKey", 3)
  end
  key = Cells.edgeKey(key, side)
  return key
end

function Grid.unkeyEdge(key)
  local x, y, side = Cells.unkeyEdge(key, "grid unkeyEdge", "Grid.edgeKey")
  return x, y, side == 1 and 3 or 5
end

local SEARCH_OPTIONS = {
  diagonals = true,
  diagonalCost = true,
  cutCorners = true,
  minStepCost = true,
}

local function flag(options, name)
  local value = options[name]
  if value ~= nil and type(value) ~= "boolean" then
    error("grid search " .. name .. " must be a boolean, got " .. describe(value), 3)
  end
  return value == true
end

-- Searches run on the shared cell search engine with four or eight neighbors.
function Grid.search(options)
  local diagonals = false
  local diagonalCost = math.sqrt(2)
  local cutCorners = false
  local minStepCost = 1
  if options ~= nil then
    if type(options) ~= "table" then
      error("grid search options must be a table, got " .. type(options), 2)
    end
    for name in pairs(options) do
      if not SEARCH_OPTIONS[name] then
        error(
          "unknown grid search option "
            .. describe(name)
            .. "; expected diagonals, diagonalCost, cutCorners or minStepCost",
          2
        )
      end
    end
    diagonals = flag(options, "diagonals")
    cutCorners = flag(options, "cutCorners")
    if not diagonals and (options.diagonalCost ~= nil or options.cutCorners ~= nil) then
      error("grid search diagonalCost and cutCorners need diagonals = true", 2)
    end
    if options.diagonalCost ~= nil then
      diagonalCost = options.diagonalCost
      -- Outside 1 to 2, the distance estimate could exceed the real cost.
      if not finite(diagonalCost) or diagonalCost < 1 or diagonalCost > 2 then
        error(
          "grid search diagonalCost must be a number from 1 to 2, got " .. describe(diagonalCost),
          2
        )
      end
    end
    if options.minStepCost ~= nil then
      minStepCost = options.minStepCost
      if not finite(minStepCost) or minStepCost < 0 then
        error(
          "grid search minStepCost must be a non-negative number, got " .. describe(minStepCost),
          2
        )
      end
    end
  end
  local search
  if diagonals then
    search = Cells.newSearch(
      "grid search",
      Cells.SQUARE_DIAGONAL,
      minStepCost,
      diagonalCost,
      not cutCorners
    )
  else
    search = Cells.newSearch("grid search", Cells.SQUARE, minStepCost)
  end
  return search
end

return Grid
