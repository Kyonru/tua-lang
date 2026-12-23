---Hexagonal grid coordinates and layouts. Cells are axial `q, r` numbers.
---Conventions follow Red Blob Games' hexagon guide,
---https://www.redblobgames.com/grids/hexagons/, with directions, corners and
---diagonals numbered from 1 instead of 0.
local Hex = {}
local Layout = {}
Layout.__index = Layout

local Cells = require("tuagridsearch")

local abs = math.abs
local floor = math.floor
local SQRT3 = math.sqrt(3)
local describe = Cells.describe
local finite = Cells.finite
local visitorOf = Cells.visitorOf
local cellKey = Cells.cellKey

-- Axial offsets, counterclockwise from east on a pointy layout: east,
-- northeast, northwest, west, southwest, southeast. The guide's hex_directions.
local DIRECTION_Q = { 1, 1, 0, -1, -1, 0 }
local DIRECTION_R = { 0, -1, -1, 0, 1, 1 }

-- Diagonal offsets: the cell two steps away between direction i and i + 1.
-- The guide's hex_diagonals.
local DIAGONAL_Q = { 2, 1, -1, -2, -1, 1 }
local DIAGONAL_R = { -1, -2, -1, 1, 2, 1 }

-- Hex.line moves both ends by the guide's nudge, so a line that runs exactly
-- along cell edges does not alternate between the cells it touches. The cube
-- s coordinate moves by -2e-6.
local LINE_NUDGE = 0.000001
-- Hex.visible tests sight on both sides of such a tie. Its nudge moves q, r
-- and s by different amounts (1e-6, 2e-6, -3e-6), so the nudge and its
-- negation resolve every kind of tie in opposite ways.
local SIGHT_NUDGE_Q = 0.000001
local SIGHT_NUDGE_R = 0.000002

-- Unit corner offsets, counterclockwise on screen like the directions, from
-- the guide's hex_corner_offset: pointy cells start at 30 degrees below east,
-- flat cells at east. On a pointy layout the edge toward direction d joins
-- corners d and d + 1.
local HALF_SQRT3 = SQRT3 / 2
local POINTY_CORNER_X = { HALF_SQRT3, HALF_SQRT3, 0, -HALF_SQRT3, -HALF_SQRT3, 0 }
local POINTY_CORNER_Y = { 0.5, -0.5, -1, -0.5, 0.5, 1 }
local FLAT_CORNER_X = { 1, 0.5, -0.5, -1, -0.5, 0.5 }
local FLAT_CORNER_Y = { 0, -HALF_SQRT3, -HALF_SQRT3, 0, HALF_SQRT3, HALF_SQRT3 }

local function radiusOf(radius, name)
  if not finite(radius) or radius < 0 or radius % 1 ~= 0 then
    error("hex " .. name .. " radius must be a non-negative integer, got " .. describe(radius), 3)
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

function Hex.key(q, r)
  -- Not a tail call, which would drop this frame and shift the error level.
  local key = cellKey(q, r, "hex key", 3)
  return key
end

function Hex.unkey(key)
  local q, r = Cells.unkey(key, "hex unkey", "Hex.key")
  return q, r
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

function Hex.diagonal(q, r, index)
  local dq = DIAGONAL_Q[index]
  if dq == nil then
    error("hex diagonal must be an integer from 1 to 6, got " .. describe(index), 2)
  end
  return q + dq, r + DIAGONAL_R[index]
end

function Hex.reflect(q, r, axis, centerQ, centerR)
  centerQ = centerQ or 0
  centerR = centerR or 0
  local x = q - centerQ
  local y = r - centerR
  local z = 0 - x - y
  -- Keep the named cube coordinate and swap the other two.
  if axis == "q" then
    return x + centerQ, z + centerR
  elseif axis == "r" then
    return z + centerQ, y + centerR
  elseif axis == "s" then
    return y + centerQ, x + centerR
  end
  error('hex reflect axis must be "q", "r" or "s", got ' .. describe(axis), 2)
end

function Hex.edgeKey(q, r, direction)
  local dq = DIRECTION_Q[direction]
  if dq == nil then
    error("hex direction must be an integer from 1 to 6, got " .. describe(direction), 2)
  end
  local key = cellKey(q, r, "hex edgeKey", 3)
  -- Like the guide's grid parts page, a cell owns its edges in directions 2
  -- to 4 (northeast, northwest and west on a pointy layout). The other three
  -- belong to the neighbor, in the opposite direction.
  if direction == 1 or direction > 4 then
    key = cellKey(q + dq, r + DIRECTION_R[direction], "hex edgeKey", 3)
    direction = (direction + 2) % 6 + 1
  end
  key = Cells.edgeKey(key, direction - 1)
  return key
end

function Hex.unkeyEdge(key)
  local q, r, side = Cells.unkeyEdge(key, "hex unkeyEdge", "Hex.edgeKey")
  return q, r, side + 1
end

Hex.round = round

function Hex.line(fromQ, fromR, toQ, toR, visit, ...)
  visitorOf(visit, "hex line")
  local steps = Hex.distance(fromQ, fromR, toQ, toR)
  if steps == 0 then
    return visit(fromQ, fromR, ...) ~= false
  end
  -- As the guide's hex_linedraw: nudge both ends, then round evenly spaced
  -- points between them.
  local startQ = fromQ + LINE_NUDGE
  local startR = fromR + LINE_NUDGE
  local endQ = toQ + LINE_NUDGE
  local endR = toR + LINE_NUDGE
  local size = 1 / steps
  for step = 0, steps do
    local t = size * step
    local q, r = round(startQ * (1 - t) + endQ * t, startR * (1 - t) + endR * t)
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
  -- As the guide's cube_ring: start radius steps in direction 5 (southwest on
  -- a pointy layout) and walk each direction from 1 to 6 in turn, which goes
  -- counterclockwise.
  local q = centerQ - radius
  local r = centerR + radius
  for direction = 1, 6 do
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
  visitorOf(visit, "hex ring")
  return walkRing(q, r, radius, visit, ...)
end

function Hex.range(q, r, radius, visit, ...)
  radiusOf(radius, "range")
  visitorOf(visit, "hex range")
  for ring = 0, radius do
    if not walkRing(q, r, ring, visit, ...) then
      return false
    end
  end
  return true
end

-- Whether nothing blocks the cells strictly between two cells, along a line
-- whose ends are both moved by nudgeQ, nudgeR.
local function clearLine(fromQ, fromR, toQ, toR, steps, nudgeQ, nudgeR, blocks, ...)
  local startQ = fromQ + nudgeQ
  local startR = fromR + nudgeR
  local endQ = toQ + nudgeQ
  local endR = toR + nudgeR
  local size = 1 / steps
  for step = 1, steps - 1 do
    local t = size * step
    local q, r = round(startQ * (1 - t) + endQ * t, startR * (1 - t) + endR * t)
    if blocks(q, r, ...) then
      return false
    end
  end
  return true
end

-- A cell is visible when a line to it, nudged to either side, passes no
-- blocking cell. Testing both sides keeps sight symmetric: if one cell sees
-- another, the other sees it. Blocking cells are visible themselves.
function Hex.visible(q, r, radius, blocks, visit, ...)
  radiusOf(radius, "visible")
  if type(blocks) ~= "function" then
    error("hex visible needs a blocks function, got " .. type(blocks), 2)
  end
  visitorOf(visit, "hex visible")
  if visit(q, r, ...) == false then
    return false
  end
  for ring = 1, radius do
    -- Walk each ring in the same order as walkRing.
    local cellQ = q - ring
    local cellR = r + ring
    for direction = 1, 6 do
      local dq = DIRECTION_Q[direction]
      local dr = DIRECTION_R[direction]
      for _ = 1, ring do
        if
          clearLine(q, r, cellQ, cellR, ring, SIGHT_NUDGE_Q, SIGHT_NUDGE_R, blocks, ...)
          or clearLine(q, r, cellQ, cellR, ring, -SIGHT_NUDGE_Q, -SIGHT_NUDGE_R, blocks, ...)
        then
          if visit(cellQ, cellR, ...) == false then
            return false
          end
        end
        cellQ = cellQ + dq
        cellR = cellR + dr
      end
    end
  end
  return true
end

local SEARCH_OPTIONS = { minStepCost = true }

-- Searches run on the shared cell search engine with the six hex neighbors.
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
  local search = Cells.newSearch("hex search", Cells.HEX, minStepCost)
  return search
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
  -- The edge toward a neighbor joins two corners next to each other: corners d
  -- and d + 1 for direction d on a pointy layout, and d - 1 and d on a flat one.
  local edgeX1 = {}
  local edgeY1 = {}
  local edgeX2 = {}
  local edgeY2 = {}
  for direction = 1, 6 do
    local first = pointy and direction or (direction + 4) % 6 + 1
    local second = first % 6 + 1
    edgeX1[direction] = sizeX * unitX[first]
    edgeY1[direction] = sizeY * unitY[first]
    edgeX2[direction] = sizeX * unitX[second]
    edgeY2[direction] = sizeY * unitY[second]
  end
  layout.edgeX1 = edgeX1
  layout.edgeY1 = edgeY1
  layout.edgeX2 = edgeX2
  layout.edgeY2 = edgeY2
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

-- The two ends of the edge between a cell and its neighbor in a direction.
function Layout:edge(q, r, direction)
  local x1 = self.edgeX1[direction]
  if x1 == nil then
    error("hex direction must be an integer from 1 to 6, got " .. describe(direction), 2)
  end
  local x, y = self:toPixel(q, r)
  return x + x1, y + self.edgeY1[direction], x + self.edgeX2[direction], y + self.edgeY2[direction]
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

local min = math.min
local max = math.max

local function widen(layout, x, y, firstColumn, firstRow, lastColumn, lastRow)
  local column, row = layout:toOffset(layout:fromPixel(x, y))
  return min(firstColumn, column), min(firstRow, row), max(lastColumn, column), max(lastRow, row)
end

-- Columns and rows that cover a rectangle of pixels, such as the screen.
function Layout:offsetBounds(x, y, width, height)
  if
    not (finite(x) and finite(y) and finite(width) and finite(height))
    or width < 0
    or height < 0
  then
    error(
      "hex layout offsetBounds needs finite numbers and a non-negative width and height, got "
        .. describe(x)
        .. ", "
        .. describe(y)
        .. ", "
        .. describe(width)
        .. ", "
        .. describe(height),
      2
    )
  end
  local column, row = self:toOffset(self:fromPixel(x, y))
  local firstColumn, firstRow, lastColumn, lastRow = column, row, column, row
  firstColumn, firstRow, lastColumn, lastRow =
    widen(self, x + width, y, firstColumn, firstRow, lastColumn, lastRow)
  firstColumn, firstRow, lastColumn, lastRow =
    widen(self, x, y + height, firstColumn, firstRow, lastColumn, lastRow)
  firstColumn, firstRow, lastColumn, lastRow =
    widen(self, x + width, y + height, firstColumn, firstRow, lastColumn, lastRow)
  -- Rows zigzag and staggered rows shift by half a cell, so a cell that
  -- overlaps the rectangle can sit one column or row beyond its corners.
  return firstColumn - 1, firstRow - 1, lastColumn + 1, lastRow + 1
end

return Hex
