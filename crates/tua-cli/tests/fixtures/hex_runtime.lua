local Hex = require("tuahex")

local function near(actual, expected)
  return math.abs(actual - expected) < 0.000001
end

-- Errors name the calling line, not the runtime.
local function fails(fragment, call)
  local ok, message = pcall(call)
  assert(not ok, "expected an error containing " .. fragment)
  assert(message:find(fragment, 1, true), message)
  assert(message:find("hex_runtime.lua", 1, true), "error points into the runtime: " .. message)
end

local function notNegativeZero(value)
  return value ~= 0 or 1 / value > 0
end

-- Distance and neighbors.
assert(Hex.distance(0, 0, 0, 0) == 0)
assert(Hex.distance(0, 0, 3, 0) == 3)
assert(Hex.distance(0, 0, 3, -3) == 3)
assert(Hex.distance(0, 0, 2, 1) == 3)
assert(Hex.distance(-2, 5, 4, -1) == Hex.distance(4, -1, -2, 5))
local seen = {}
for direction = 1, 6 do
  local q, r = Hex.neighbor(2, -3, direction)
  assert(Hex.distance(2, -3, q, r) == 1)
  local key = Hex.key(q, r)
  assert(not seen[key], "neighbors repeat")
  seen[key] = true
end
local east = { Hex.neighbor(0, 0, 1) }
local southeast = { Hex.neighbor(0, 0, 6) }
assert(east[1] == 1 and east[2] == 0)
assert(southeast[1] == 0 and southeast[2] == 1)
for _, direction in ipairs({ 0, 7, 1.5, -1 }) do
  fails("direction must be an integer from 1 to 6", function()
    Hex.neighbor(0, 0, direction)
  end)
end
fails("direction must be an integer from 1 to 6", function()
  Hex.neighbor(0, 0, nil)
end)

-- Rounding picks the nearest cell and never returns -0.
for q = -3, 3 do
  for r = -3, 3 do
    local rq, rr = Hex.round(q + 0.2, r - 0.1)
    assert(rq == q and rr == r)
  end
end
do
  local q, r = Hex.round(0.7, -0.2)
  assert(q == 1 and r == 0)
  q, r = Hex.round(-0.1, 0.05)
  assert(q == 0 and r == 0)
  assert(notNegativeZero(q) and notNegativeZero(r))
  q, r = Hex.round(-0.4, 0.45)
  assert(notNegativeZero(q) and notNegativeZero(r))
end

-- Keys are unique integers that convert back.
do
  local keys = {}
  for q = -20, 20 do
    for r = -20, 20 do
      local key = Hex.key(q, r)
      assert(key % 1 == 0 and not keys[key])
      keys[key] = true
      local uq, ur = Hex.unkey(key)
      assert(uq == q and ur == r)
    end
  end
  local limit = 33554431
  for _, cell in ipairs({
    { limit, limit },
    { -limit, -limit },
    { limit, -limit },
    { -limit, limit },
  }) do
    local q, r = Hex.unkey(Hex.key(cell[1], cell[2]))
    assert(q == cell[1] and r == cell[2])
  end
  assert(Hex.key(3.0, -2.0) == Hex.key(3, -2))
  for _, cell in ipairs({
    { 0.5, 0 },
    { 0, limit + 1 },
    { -limit - 1, 0 },
    { 0 / 0, 0 },
    { math.huge, 0 },
    { "3", 0 },
  }) do
    fails("hex key needs integer coordinates", function()
      Hex.key(cell[1], cell[2])
    end)
  end
  for _, key in ipairs({ -1, 0.5, 2 ^ 52, 0 / 0, "5" }) do
    fails("hex unkey needs a key from Hex.key", function()
      Hex.unkey(key)
    end)
  end
end

-- Lines include both ends and step one cell at a time.
-- Lines take two cells; rings and ranges take a center and a radius.
local function collect(walk, a, b, c, d)
  local cells = {}
  local function visit(q, r)
    cells[#cells + 1] = { q, r }
  end
  local completed
  if d == nil then
    completed = walk(a, b, c, visit)
  else
    completed = walk(a, b, c, d, visit)
  end
  return cells, completed
end
for _, ends in ipairs({
  { 0, 0, 5, -2 },
  { -3, 4, 2, -1 },
  { 1, 1, -4, 1 },
  { 0, 0, 2, -1 },
  { 0, 0, 0, 6 },
}) do
  local cells, completed = collect(Hex.line, ends[1], ends[2], ends[3], ends[4])
  assert(completed == true)
  assert(#cells == Hex.distance(ends[1], ends[2], ends[3], ends[4]) + 1)
  assert(cells[1][1] == ends[1] and cells[1][2] == ends[2])
  assert(cells[#cells][1] == ends[3] and cells[#cells][2] == ends[4])
  for index = 2, #cells do
    assert(
      Hex.distance(cells[index - 1][1], cells[index - 1][2], cells[index][1], cells[index][2]) == 1
    )
  end
end
do
  local cells = collect(Hex.line, 0, 0, 3, 0)
  for index = 1, 4 do
    assert(cells[index][1] == index - 1 and cells[index][2] == 0)
  end
  cells = collect(Hex.line, 2, 2, 2, 2)
  assert(#cells == 1 and cells[1][1] == 2 and cells[1][2] == 2)
end

-- A visit that returns false stops the walk, and extra arguments are passed on.
do
  local walls = { [Hex.key(2, 0)] = true }
  local visited = 0
  local clear = Hex.line(0, 0, 4, 0, function(q, r, blocked)
    visited = visited + 1
    return not blocked[Hex.key(q, r)]
  end, walls)
  assert(clear == false and visited == 3)
  assert(Hex.line(0, 0, 0, 0, function()
    return false
  end) == false)
  local forwarded = {}
  Hex.ring(0, 0, 1, function(_, _, a, b)
    forwarded[#forwarded + 1] = a + b
  end, 2, 3)
  assert(#forwarded == 6 and forwarded[6] == 5)
end

-- Rings start radius steps in direction 5 and walk counterclockwise; ranges
-- visit nearer rings first.
do
  local cells = collect(Hex.ring, 4, -1, 0)
  assert(#cells == 1 and cells[1][1] == 4 and cells[1][2] == -1)
  for radius = 1, 6 do
    local ring, completed = collect(Hex.ring, 1, 2, radius)
    assert(completed and #ring == 6 * radius)
    assert(ring[1][1] == 1 - radius and ring[1][2] == 2 + radius)
    local unique = {}
    for index, cell in ipairs(ring) do
      assert(Hex.distance(1, 2, cell[1], cell[2]) == radius)
      local key = Hex.key(cell[1], cell[2])
      assert(not unique[key])
      unique[key] = true
      local next = ring[index % #ring + 1]
      assert(Hex.distance(cell[1], cell[2], next[1], next[2]) == 1)
    end
  end
  local ring = collect(Hex.ring, 0, 0, 1)
  assert(ring[1][1] == -1 and ring[1][2] == 1, "the first ring cell is southwest")
  assert(ring[2][1] == 0 and ring[2][2] == 1, "the second ring cell is southeast")

  for radius = 0, 6 do
    local cells, completed = collect(Hex.range, -2, 3, radius)
    assert(completed and #cells == 1 + 3 * radius * (radius + 1))
    local unique = {}
    local previous = 0
    for _, cell in ipairs(cells) do
      local distance = Hex.distance(-2, 3, cell[1], cell[2])
      assert(distance <= radius and distance >= previous)
      previous = distance
      local key = Hex.key(cell[1], cell[2])
      assert(not unique[key])
      unique[key] = true
    end
  end
  local visited = 0
  assert(Hex.range(0, 0, 3, function()
    visited = visited + 1
    return visited < 5
  end) == false)
  assert(visited == 5)
end
for _, radius in ipairs({ -1, 1.5, 0 / 0, math.huge }) do
  fails("hex ring radius must be a non-negative integer", function()
    Hex.ring(0, 0, radius, print)
  end)
  fails("hex range radius must be a non-negative integer", function()
    Hex.range(0, 0, radius, print)
  end)
end
fails("hex line needs a visit function", function()
  Hex.line(0, 0, 1, 0)
end)
fails("hex ring needs a visit function", function()
  Hex.ring(0, 0, 1, {})
end)
fails("hex range needs a visit function", function()
  Hex.range(0, 0, 1, "visit")
end)

-- Layouts convert cells to pixels and back.
local layouts = {
  { size = 32 },
  { size = 20, orientation = "flat" },
  { width = 32, height = 28, originX = 400, originY = 300 },
  { width = 30, height = 24, orientation = "flat", originX = -12.5 },
}
for _, options in ipairs(layouts) do
  local layout = Hex.layout(options)
  for q = -6, 6 do
    for r = -6, 6 do
      local x, y = layout:toPixel(q, r)
      local pq, pr = layout:fromPixel(x, y)
      assert(pq == q and pr == r)
      -- Points just inside each corner belong to the same cell.
      local corners = { layout:corners(q, r) }
      assert(#corners == 12)
      for corner = 1, 6 do
        local cx = corners[corner * 2 - 1]
        local cy = corners[corner * 2]
        local iq, ir = layout:fromPixel(x + (cx - x) * 0.98, y + (cy - y) * 0.98)
        assert(iq == q and ir == r)
      end
    end
  end
end

-- Red Blob Games' reference code for its hexagon guide
-- (https://www.redblobgames.com/grids/hexagons/, codegen/output/lib.py),
-- ported directly, as an independent check of each convention Hex follows.
-- The guide counts directions, diagonals and corners from 0; Hex counts from 1.
do
  local GUIDE_DIRECTIONS = {
    { 1, 0, -1 },
    { 1, -1, 0 },
    { 0, -1, 1 },
    { -1, 0, 1 },
    { -1, 1, 0 },
    { 0, 1, -1 },
  }
  local GUIDE_DIAGONALS = {
    { 2, -1, -1 },
    { 1, -2, 1 },
    { -1, -1, 2 },
    { -2, 1, 1 },
    { -1, 2, -1 },
    { 1, 1, -2 },
  }
  -- The guide's hex_round. Its nudged lines never land exactly on a half, so
  -- rounding halves up matches the guide's round().
  local function hexRound(q, r, s)
    local qi = math.floor(q + 0.5)
    local ri = math.floor(r + 0.5)
    local si = math.floor(s + 0.5)
    local qDiff = math.abs(qi - q)
    local rDiff = math.abs(ri - r)
    local sDiff = math.abs(si - s)
    if qDiff > rDiff and qDiff > sDiff then
      qi = -ri - si
    elseif rDiff > sDiff then
      ri = -qi - si
    end
    return qi, ri
  end
  local function hexLinedraw(aq, ar, bq, br)
    local n = Hex.distance(aq, ar, bq, br)
    local aNudgeQ, aNudgeR, aNudgeS = aq + 1e-06, ar + 1e-06, -aq - ar - 2e-06
    local bNudgeQ, bNudgeR, bNudgeS = bq + 1e-06, br + 1e-06, -bq - br - 2e-06
    local step = 1.0 / math.max(n, 1)
    local results = {}
    for i = 0, n do
      local t = step * i
      local q, r = hexRound(
        aNudgeQ * (1.0 - t) + bNudgeQ * t,
        aNudgeR * (1.0 - t) + bNudgeR * t,
        aNudgeS * (1.0 - t) + bNudgeS * t
      )
      results[#results + 1] = { q, r }
    end
    return results
  end
  -- The guide's cube_ring and cube_spiral.
  local function cubeRing(centerQ, centerR, radius)
    local results = {}
    local q = centerQ + GUIDE_DIRECTIONS[5][1] * radius
    local r = centerR + GUIDE_DIRECTIONS[5][2] * radius
    for i = 1, 6 do
      for _ = 1, radius do
        results[#results + 1] = { q, r }
        q = q + GUIDE_DIRECTIONS[i][1]
        r = r + GUIDE_DIRECTIONS[i][2]
      end
    end
    return results
  end
  local function cubeSpiral(centerQ, centerR, radius)
    local results = { { centerQ, centerR } }
    for k = 1, radius do
      for _, cell in ipairs(cubeRing(centerQ, centerR, k)) do
        results[#results + 1] = cell
      end
    end
    return results
  end
  local function sameCells(actual, expected)
    assert(#actual == #expected)
    for index, cell in ipairs(expected) do
      assert(actual[index][1] == cell[1] and actual[index][2] == cell[2])
    end
  end

  for direction = 1, 6 do
    local q, r = Hex.neighbor(0, 0, direction)
    assert(q == GUIDE_DIRECTIONS[direction][1] and r == GUIDE_DIRECTIONS[direction][2])
    q, r = Hex.diagonal(0, 0, direction)
    assert(q == GUIDE_DIAGONALS[direction][1] and r == GUIDE_DIAGONALS[direction][2])
  end

  local seed = 17
  local function random(low, high)
    seed = (seed * 1103515245 + 12345) % 2147483648
    return low + seed % (high - low + 1)
  end
  for _ = 1, 3000 do
    local aq, ar = random(-30, 30), random(-30, 30)
    local bq, br = random(-30, 30), random(-30, 30)
    sameCells(collect(Hex.line, aq, ar, bq, br), hexLinedraw(aq, ar, bq, br))
  end
  for radius = 1, 7 do
    sameCells(collect(Hex.ring, 2, -3, radius), cubeRing(2, -3, radius))
    sameCells(collect(Hex.range, 2, -3, radius), cubeSpiral(2, -3, radius))
  end

  -- hex_rotate_left turns counterclockwise on screen, and hex_rotate_right
  -- clockwise; reflectQ, reflectR and reflectS keep one cube coordinate.
  for _ = 1, 200 do
    local q, r = random(-9, 9), random(-9, 9)
    local s = -q - r
    local lq, lr = Hex.rotate(q, r, 1)
    assert(lq == -s and lr == -q)
    local rq, rr = Hex.rotate(q, r, -1)
    assert(rq == -r and rr == -s)
    local mq, mr = Hex.reflect(q, r, "q")
    assert(mq == q and mr == s)
    mq, mr = Hex.reflect(q, r, "r")
    assert(mq == s and mr == r)
    mq, mr = Hex.reflect(q, r, "s")
    assert(mq == r and mr == q)
  end

  -- layout_pointy, layout_flat, hex_to_pixel, pixel_to_hex_rounded and
  -- polygon_corners, with size as separate x and y.
  local SQRT3 = math.sqrt(3)
  local function guideLayout(options)
    local pointy = options.orientation ~= "flat"
    local sizeX, sizeY = options.size, options.size
    if options.width then
      sizeX = pointy and options.width / SQRT3 or options.width / 2
      sizeY = pointy and options.height / 2 or options.height / SQRT3
    end
    local m
    if pointy then
      m = { SQRT3, SQRT3 / 2, 0, 3 / 2, SQRT3 / 3, -1 / 3, 0, 2 / 3, 0.5 }
    else
      m = { 3 / 2, 0, SQRT3 / 2, SQRT3, 2 / 3, 0, -1 / 3, SQRT3 / 3, 0 }
    end
    return {
      m = m,
      sizeX = sizeX,
      sizeY = sizeY,
      originX = options.originX or 0,
      originY = options.originY or 0,
    }
  end
  local function hexToPixel(layout, q, r)
    local m = layout.m
    return (m[1] * q + m[2] * r) * layout.sizeX + layout.originX,
      (m[3] * q + m[4] * r) * layout.sizeY + layout.originY
  end
  local function pixelToHex(layout, x, y)
    local m = layout.m
    local px = (x - layout.originX) / layout.sizeX
    local py = (y - layout.originY) / layout.sizeY
    local q = m[5] * px + m[6] * py
    local r = m[7] * px + m[8] * py
    return hexRound(q, r, -q - r)
  end
  local function polygonCorners(layout, q, r)
    local x, y = hexToPixel(layout, q, r)
    local corners = {}
    for i = 0, 5 do
      local angle = 2.0 * math.pi * (layout.m[9] - i) / 6.0
      corners[#corners + 1] = x + layout.sizeX * math.cos(angle)
      corners[#corners + 1] = y + layout.sizeY * math.sin(angle)
    end
    return corners
  end
  for _, options in ipairs(layouts) do
    local layout = Hex.layout(options)
    local guide = guideLayout(options)
    for _ = 1, 100 do
      local q, r = random(-20, 20), random(-20, 20)
      local x, y = layout:toPixel(q, r)
      local gx, gy = hexToPixel(guide, q, r)
      assert(near(x, gx) and near(y, gy))
      local corners = { layout:corners(q, r) }
      for index, value in ipairs(polygonCorners(guide, q, r)) do
        assert(near(corners[index], value), "corners follow the guide's order")
      end
      local px, py = x + random(-60, 60) / 7, y + random(-60, 60) / 7
      local hq, hr = layout:fromPixel(px, py)
      local gq, gr = pixelToHex(guide, px, py)
      assert(hq == gq and hr == gr)
    end
  end

  -- roffset_from_cube and qoffset_from_cube, with EVEN = 1 and ODD = -1, for
  -- the odd-r, even-r, odd-q and even-q layouts.
  local function guideOffset(pointy, offset, q, r)
    if pointy then
      return q + math.floor((r + offset * (r % 2)) / 2), r
    end
    return q, r + math.floor((q + offset * (q % 2)) / 2)
  end
  for _, case in ipairs({
    { "pointy", "odd", -1 },
    { "pointy", "even", 1 },
    { "flat", "odd", -1 },
    { "flat", "even", 1 },
  }) do
    local layout = Hex.layout({
      size = 10,
      orientation = case[1],
      stagger = case[2],
    })
    for _ = 1, 200 do
      local q, r = random(-15, 15), random(-15, 15)
      local column, row = layout:toOffset(q, r)
      local gc, gr = guideOffset(case[1] == "pointy", case[3], q, r)
      assert(column == gc and row == gr)
    end
  end
end

-- On a regular layout, the cell under a point has the nearest center.
do
  local seed = 7
  local function random()
    seed = (seed * 1103515245 + 12345) % 2147483648
    return seed / 2147483648
  end
  for _, orientation in ipairs({ "pointy", "flat" }) do
    local layout = Hex.layout({ size = 10, orientation = orientation })
    for _ = 1, 2000 do
      local x = random() * 200 - 100
      local y = random() * 200 - 100
      local q, r = layout:fromPixel(x, y)
      local cx, cy = layout:toPixel(q, r)
      local best = (x - cx) ^ 2 + (y - cy) ^ 2
      for direction = 1, 6 do
        local nx, ny = layout:toPixel(Hex.neighbor(q, r, direction))
        assert(best <= (x - nx) ^ 2 + (y - ny) ^ 2 + 0.000001)
      end
    end
  end
end

-- Width and height give the cell's bounding box and the grid's spacing.
do
  local pointy = Hex.layout({ width = 32, height = 28 })
  local x0, y0 = pointy:toPixel(0, 0)
  local x1 = pointy:toPixel(1, 0)
  local _, y2 = pointy:toPixel(0, 1)
  assert(near(x1 - x0, 32) and near(y2 - y0, 21))
  local flat = Hex.layout({ width = 32, height = 28, orientation = "flat" })
  x0, y0 = flat:toPixel(0, 0)
  x1 = flat:toPixel(1, 0)
  _, y2 = flat:toPixel(0, 1)
  assert(near(x1 - x0, 24) and near(y2 - y0, 28))
  for _, layout in ipairs({ pointy, flat }) do
    local corners = { layout:corners(0, 0) }
    local minX, maxX, minY, maxY = math.huge, -math.huge, math.huge, -math.huge
    for index = 1, 12, 2 do
      minX = math.min(minX, corners[index])
      maxX = math.max(maxX, corners[index])
      minY = math.min(minY, corners[index + 1])
      maxY = math.max(maxY, corners[index + 1])
    end
    assert(near(maxX - minX, 32) and near(maxY - minY, 28))
  end
  local corners = { Hex.layout({ width = 32, height = 28, orientation = "flat" }):corners(0, 0) }
  assert(corners[1] == 16 and corners[2] == 0 and corners[3] == 8 and corners[4] == -14)
  corners = { Hex.layout({ size = 10 }):corners(0, 0) }
  assert(corners[5] == 0 and corners[6] == -10, "the third pointy corner is the top")
end

-- Offset coordinates stagger rows (pointy) or columns (flat), counted from 0.
for _, orientation in ipairs({ "pointy", "flat" }) do
  for _, stagger in ipairs({ "odd", "even" }) do
    local layout = Hex.layout({
      width = 32,
      height = 28,
      orientation = orientation,
      stagger = stagger,
    })
    local shift = stagger == "odd" and 0.5 or -0.5
    for column = -5, 5 do
      for row = -5, 5 do
        local q, r = layout:fromOffset(column, row)
        local oc, orow = layout:toOffset(q, r)
        assert(oc == column and orow == row)
        local x, y = layout:toPixel(q, r)
        if orientation == "pointy" then
          assert(near(x, 32 * (column + shift * (row % 2))) and near(y, 21 * row))
        else
          assert(near(x, 24 * column) and near(y, 28 * (row + shift * (column % 2))))
        end
      end
    end
    local q, r = layout:fromOffset(0, 0)
    assert(q == 0 and r == 0)
  end
end

-- Layout options are checked when the layout is created.
for _, case in ipairs({
  { "hex layout needs an options table", nil },
  { "hex layout needs size, or width and height", {} },
  { "unknown hex layout option sizes", { sizes = 32 } },
  { "not both", { size = 32, width = 30, height = 30 } },
  { "hex layout size must be a positive number", { size = 0 } },
  { "hex layout size must be a positive number", { size = 0 / 0 } },
  { "hex layout size must be a positive number", { size = math.huge } },
  { "hex layout height must be a positive number", { width = 30 } },
  { "hex layout width must be a positive number", { height = 30 } },
  { 'orientation must be "pointy" or "flat"', { size = 32, orientation = "diagonal" } },
  { 'stagger must be "odd" or "even"', { size = 32, stagger = 1 } },
  { "hex layout originX must be a finite number", { size = 32, originX = math.huge } },
  { "hex layout originY must be a finite number", { size = 32, originY = "top" } },
}) do
  fails(case[1], function()
    Hex.layout(case[2])
  end)
end

-- Lua 5.3 and later keep whole-number results as integers.
if math.type then
  assert(math.type(Hex.distance(0, 0, 4, -1)) == "integer")
  assert(math.type(Hex.key(4, -1)) == "integer")
  assert(math.type((Hex.unkey(Hex.key(4, -1)))) == "integer")
  assert(math.type((Hex.round(1.2, 0.1))) == "integer")
  assert(math.type((Hex.layout({ size = 32 }):fromPixel(100, 40))) == "integer")
  assert(math.type((Hex.layout({ size = 32 }):toOffset(3, 5))) == "integer")
  assert(math.type((Hex.diagonal(1, 2, 3))) == "integer")
  assert(math.type((Hex.reflect(1, 2, "s", 1, 1))) == "integer")
  assert(math.type(Hex.edgeKey(1, 2, 5)) == "integer")
  local q, r, direction = Hex.unkeyEdge(Hex.edgeKey(1, 2, 5))
  assert(math.type(q) == "integer" and math.type(r) == "integer")
  assert(math.type(direction) == "integer")
  assert(math.type((Hex.layout({ size = 32 }):offsetBounds(0, 0, 100, 80))) == "integer")
end

-- Directions between neighbors, and rotation in 60 degree turns.
for direction = 1, 6 do
  local q, r = Hex.neighbor(3, -2, direction)
  assert(Hex.direction(3, -2, q, r) == direction)
  local rq, rr = Hex.rotate(q - 3, r + 2, 1)
  assert(Hex.direction(0, 0, rq, rr) == direction % 6 + 1)
  rq, rr = Hex.rotate(q, r, -1, 3, -2)
  assert(Hex.direction(3, -2, rq, rr) == (direction + 4) % 6 + 1)
end
assert(Hex.direction(0, 0, 0, 0) == nil)
assert(Hex.direction(0, 0, 2, 0) == nil)
for q = -3, 3 do
  for r = -3, 3 do
    local rq, rr = Hex.rotate(q, r, 6)
    assert(rq == q and rr == r)
    rq, rr = Hex.rotate(q, r, 2, 1, -1)
    assert(Hex.distance(rq, rr, 1, -1) == Hex.distance(q, r, 1, -1))
    rq, rr = Hex.rotate(q, r, 1)
    assert(notNegativeZero(rq) and notNegativeZero(rr))
    local bq, br = Hex.rotate(rq, rr, -1)
    assert(bq == q and br == r)
  end
end
for _, turns in ipairs({ 0.5, 0 / 0, math.huge }) do
  fails("hex rotate turns must be an integer", function()
    Hex.rotate(1, 0, turns)
  end)
end

-- Searches find the same costs as a brute-force relaxation over the map.
local function makeMap(seed, radius, costs)
  local map = {}
  Hex.range(0, 0, radius, function(q, r)
    seed = (seed * 1103515245 + 12345) % 2147483648
    map[Hex.key(q, r)] = costs[seed % #costs + 1]
  end)
  return map
end

-- Entering a cell costs its terrain; climbing onto a ridge from lower ground
-- costs one more, so costs also depend on the cell moved from.
local function enter(q, r, fromQ, fromR, map)
  local cost = map[Hex.key(q, r)]
  if cost == nil or cost == 0 then
    return nil
  end
  if cost == 3 and map[Hex.key(fromQ, fromR)] ~= 3 then
    return cost + 1
  end
  return cost
end

local function bruteForce(map, startQ, startR)
  local best = { [Hex.key(startQ, startR)] = 0 }
  local changed = true
  while changed do
    changed = false
    for key, known in pairs(best) do
      local q, r = Hex.unkey(key)
      for direction = 1, 6 do
        local nq, nr = Hex.neighbor(q, r, direction)
        local step = enter(nq, nr, q, r, map)
        if step then
          local nextKey = Hex.key(nq, nr)
          if best[nextKey] == nil or known + step < best[nextKey] then
            best[nextKey] = known + step
            changed = true
          end
        end
      end
    end
  end
  return best
end

local function checkRoute(search, map, startQ, startR, q, r)
  local previousQ, previousR
  local spent = 0
  local steps = 0
  assert(search:path(q, r, function(pq, pr)
    steps = steps + 1
    if previousQ == nil then
      assert(pq == startQ and pr == startR, "routes begin at the start")
      assert(search:previous(pq, pr) == nil)
    else
      assert(Hex.distance(previousQ, previousR, pq, pr) == 1)
      local backQ, backR = search:previous(pq, pr)
      assert(backQ == previousQ and backR == previousR)
      spent = spent + enter(pq, pr, previousQ, previousR, map)
    end
    previousQ, previousR = pq, pr
  end) == true)
  assert(previousQ == q and previousR == r, "routes end at the target")
  assert(spent == search:costTo(q, r), "the route costs what the search reports")
  return steps
end

do
  local search = Hex.search()
  for seed = 1, 12 do
    local map = makeMap(seed, 7, { 1, 1, 1, 2, 2, 3, 0 })
    local startQ, startR = 0, 0
    map[Hex.key(startQ, startR)] = 1
    local best = bruteForce(map, startQ, startR)
    for _, budget in ipairs({ 0, 3, 6.5, math.huge }) do
      local count = search:range(startQ, startR, budget, enter, map)
      local expected = 0
      for key, cost in pairs(best) do
        local q, r = Hex.unkey(key)
        if cost <= budget then
          expected = expected + 1
          assert(search:reached(q, r) and search:costTo(q, r) == cost)
          checkRoute(search, map, startQ, startR, q, r)
        else
          assert(not search:reached(q, r) and search:costTo(q, r) == nil)
        end
      end
      assert(count == expected and search:count() == expected)
      local previous = 0
      local visited = 0
      assert(search:each(function(q, r, cost, extra)
        assert(extra == "extra" and cost >= previous and cost == best[Hex.key(q, r)])
        previous = cost
        visited = visited + 1
      end, "extra") == true)
      assert(visited == expected)
    end
    -- A* toward each reachable goal finds the cheapest cost.
    for key, cost in pairs(best) do
      local q, r = Hex.unkey(key)
      assert(search:find(startQ, startR, q, r, math.huge, enter, map) == true)
      assert(search:costTo(q, r) == cost)
      checkRoute(search, map, startQ, startR, q, r)
      if cost > 0 then
        assert(search:find(startQ, startR, q, r, cost - 0.5, enter, map) == false)
        assert(not search:reached(q, r))
      end
    end
  end

  -- A goal walled off from the start is not found once the map is exhausted.
  local map = makeMap(3, 4, { 1 })
  Hex.ring(0, 0, 2, function(q, r)
    map[Hex.key(q, r)] = 0
  end)
  assert(search:find(0, 0, 4, 0, math.huge, enter, map) == false)
  assert(not search:reached(4, 0) and search:count() == 7)
  assert(search:path(4, 0, print) == false)
  assert(search:find(0, 0, 0, 0, 0, enter, map) == true and search:costTo(0, 0) == 0)

  -- A later, smaller search keeps nothing from an earlier one.
  map = makeMap(5, 6, { 1 })
  assert(search:range(0, 0, math.huge, enter, map) == 127)
  assert(search:range(2, 0, 1, enter, map) == 7)
  assert(not search:reached(-3, 0) and search:costTo(0, 0) == nil)

  -- Visits stop early and receive extra arguments.
  local seen = 0
  assert(search:each(function()
    seen = seen + 1
    return seen < 3
  end) == false)
  assert(seen == 3)
  local cells = {}
  assert(search:path(3, 0, function(q, r, list)
    list[#list + 1] = Hex.key(q, r)
  end, cells) == true)
  assert(#cells == 2 and cells[1] == Hex.key(2, 0))
  assert(search:path(3, 0, function()
    return false
  end) == false)
  assert(search:reached(0.5, 0) == false and search:costTo("x", 0) == nil)
end

-- Step costs below minStepCost would make A* routes too expensive.
do
  local map = makeMap(9, 5, { 0.5, 1, 2 })
  map[Hex.key(0, 0)] = 1
  local best = bruteForce(map, 0, 0)
  local search = Hex.search()
  fails("is below minStepCost 1", function()
    search:find(0, 0, 4, -2, math.huge, enter, map)
  end)
  assert(search:count() == 0 and not search:reached(0, 0))
  for _, minimum in ipairs({ 0.5, 0 }) do
    local cheap = Hex.search({ minStepCost = minimum })
    for key, cost in pairs(best) do
      local q, r = Hex.unkey(key)
      assert(cheap:find(0, 0, q, r, math.huge, enter, map) and cheap:costTo(q, r) == cost)
    end
  end
  -- Ranges ignore minStepCost.
  search:range(0, 0, math.huge, enter, map)
  assert(search:costTo(4, -2) == best[Hex.key(4, -2)])
end

-- A cost function that fails leaves no partial results behind.
do
  local search = Hex.search()
  search:range(0, 0, 2, function()
    return 1
  end)
  local ok = pcall(function()
    search:range(0, 0, 5, function(q)
      if q == 3 then
        error("terrain lookup failed")
      end
      return 1
    end)
  end)
  assert(not ok)
  assert(search:count() == 0 and not search:reached(0, 0) and search:costTo(0, 0) == nil)
  assert(search:each(print) == false and search:path(0, 0, print) == false)
  assert(search:previous(1, 0) == nil)
  assert(search:range(0, 0, 1, function()
    return 1
  end) == 7)
  assert(search:reached(1, 0) and not search:reached(3, 0))
end

-- Invalid searches raise errors at the calling line.
do
  local search = Hex.search()
  local function always()
    return 1
  end
  for _, step in ipairs({ 0, -1, 0 / 0, math.huge, "2", true }) do
    fails("hex search cost must return a positive finite number", function()
      search:range(0, 0, 2, function()
        return step
      end)
    end)
  end
  assert(search:range(0, 0, 2, function()
    return false
  end) == 1)
  for _, budget in ipairs({ -1, 0 / 0, "3" }) do
    fails("hex search range budget must be a non-negative number", function()
      search:range(0, 0, budget, always)
    end)
    fails("hex search find budget must be a non-negative number", function()
      search:find(0, 0, 1, 0, budget, always)
    end)
  end
  fails("hex search range needs a cost function", function()
    search:range(0, 0, 2)
  end)
  fails("hex search find needs a cost function", function()
    search:find(0, 0, 1, 0, 2, {})
  end)
  fails("hex search range needs integer coordinates", function()
    search:range(0.5, 0, 2, always)
  end)
  fails("hex search find needs integer coordinates", function()
    search:find(0, 0, 1, 0.5, 2, always)
  end)
  fails("hex search each needs a visit function", function()
    search:each()
  end)
  fails("hex search path needs a visit function", function()
    search:path(0, 0)
  end)
  fails("unknown hex search option", function()
    Hex.search({ minCost = 1 })
  end)
  fails("hex search minStepCost must be a non-negative number", function()
    Hex.search({ minStepCost = -1 })
  end)
  fails("hex search options must be a table", function()
    Hex.search(1)
  end)
end

-- Repeating a search reuses its tables, so it allocates nothing.
do
  local map = makeMap(11, 8, { 1, 1, 2, 3 })
  map[Hex.key(0, 0)] = 1
  local search = Hex.search()
  local function noop() end
  local function repeatSearches()
    search:range(0, 0, 6, enter, map)
    search:each(noop)
    search:find(0, 0, 6, -3, math.huge, enter, map)
    search:path(6, -3, noop)
    search:previous(6, -3)
  end
  repeatSearches()
  collectgarbage()
  collectgarbage("stop")
  repeatSearches()
  local before = collectgarbage("count")
  for _ = 1, 200 do
    repeatSearches()
  end
  local allocated = collectgarbage("count") - before
  collectgarbage("restart")
  assert(allocated == 0, "repeated hex searches allocated " .. allocated .. " KiB")
end

-- Diagonal neighbors lie two steps away, between two directions.
for index = 1, 6 do
  local q, r = Hex.diagonal(3, -1, index)
  local aq, ar = Hex.neighbor(3, -1, index)
  local bq, br = Hex.neighbor(aq, ar, index % 6 + 1)
  assert(q == bq and r == br and Hex.distance(3, -1, q, r) == 2)
end
for _, index in ipairs({ 0, 7, 1.5 }) do
  fails("hex diagonal must be an integer from 1 to 6", function()
    Hex.diagonal(0, 0, index)
  end)
end

-- Reflection keeps one cube coordinate and swaps the other two.
do
  local pointy = Hex.layout({ size = 10 })
  local flat = Hex.layout({
    size = 10,
    orientation = "flat",
  })
  for q = -3, 3 do
    for r = -3, 3 do
      for _, axis in ipairs({ "q", "r", "s" }) do
        local mq, mr = Hex.reflect(q, r, axis, 1, -2)
        assert(Hex.distance(mq, mr, 1, -2) == Hex.distance(q, r, 1, -2))
        assert(notNegativeZero(mq) and notNegativeZero(mr))
        local bq, br = Hex.reflect(mq, mr, axis, 1, -2)
        assert(bq == q and br == r, "reflecting twice returns the cell")
      end
      -- "r" mirrors a pointy layout left and right; "q" mirrors a flat
      -- layout top and bottom.
      local x, y = pointy:toPixel(q, r)
      local mx, my = pointy:toPixel(Hex.reflect(q, r, "r"))
      assert(near(mx, -x) and near(my, y))
      x, y = flat:toPixel(q, r)
      mx, my = flat:toPixel(Hex.reflect(q, r, "q"))
      assert(near(mx, x) and near(my, -y))
      -- Turning a reflection half a circle mirrors the other way.
      local aq, ar = Hex.reflect(q, r, "r")
      x, y = pointy:toPixel(q, r)
      mx, my = pointy:toPixel(Hex.rotate(aq, ar, 3))
      assert(near(mx, x) and near(my, -y))
    end
  end
  local q, r = Hex.reflect(2, -1, "q")
  assert(q == 2 and r == -1, "cells on the mirror line stay put")
  fails('hex reflect axis must be "q", "r" or "s"', function()
    Hex.reflect(0, 0, "x")
  end)
end

-- Both cells beside an edge give it the same key, and each key belongs to
-- one pair of cells.
do
  local pairsByKey = {}
  for q = -3, 3 do
    for r = -3, 3 do
      for direction = 1, 6 do
        local key = Hex.edgeKey(q, r, direction)
        local nq, nr = Hex.neighbor(q, r, direction)
        assert(Hex.edgeKey(nq, nr, (direction + 2) % 6 + 1) == key)
        assert(key % 1 == 0 and (key < 0 or key >= 2 ^ 52), "edge keys never equal cell keys")
        local oq, orr, side = Hex.unkeyEdge(key)
        assert(side >= 2 and side <= 4 and Hex.edgeKey(oq, orr, side) == key)
        assert((oq == q and orr == r) or (oq == nq and orr == nr))
        local low = math.min(Hex.key(q, r), Hex.key(nq, nr))
        local high = math.max(Hex.key(q, r), Hex.key(nq, nr))
        local known = pairsByKey[key]
        if known then
          assert(known[1] == low and known[2] == high, "two pairs of cells share an edge key")
        else
          pairsByKey[key] = { low, high }
        end
      end
    end
  end
  local limit = 33554431
  for _, case in ipairs({
    { limit, limit, 2 },
    { -limit, -limit, 3 },
    { limit, -limit, 4 },
  }) do
    local q, r, side = Hex.unkeyEdge(Hex.edgeKey(case[1], case[2], case[3]))
    assert(q == case[1] and r == case[2] and side == case[3])
  end
  -- As on Red Blob Games' grid parts page, a cell owns its northeast,
  -- northwest and west edges, directions 2 to 4.
  for direction = 2, 4 do
    local q, r, side = Hex.unkeyEdge(Hex.edgeKey(5, -2, direction))
    assert(q == 5 and r == -2 and side == direction)
  end
  fails("hex edgeKey needs integer coordinates", function()
    Hex.edgeKey(limit, 0, 1)
  end)
  fails("hex edgeKey needs integer coordinates", function()
    Hex.edgeKey(0.5, 0, 1)
  end)
  fails("hex edgeKey needs integer coordinates", function()
    Hex.edgeKey("1", 0, 4)
  end)
  fails("hex direction must be an integer from 1 to 6", function()
    Hex.edgeKey(0, 0, 7)
  end)
  for _, key in ipairs({ 5, 0.5, 0 / 0, 2 ^ 53, -2 ^ 53 - 2, "1" }) do
    fails("hex unkeyEdge needs a key from Hex.edgeKey", function()
      Hex.unkeyEdge(key)
    end)
  end
end

-- An edge's ends are the two corners of the cell nearest the neighbor's
-- center, and the neighbor's edge back is the same segment.
for _, options in ipairs(layouts) do
  local layout = Hex.layout(options)
  for q = -2, 2 do
    for r = -2, 2 do
      local corners = { layout:corners(q, r) }
      for direction = 1, 6 do
        local nq, nr = Hex.neighbor(q, r, direction)
        local nx, ny = layout:toPixel(nq, nr)
        local best, second
        local bestDistance = math.huge
        local secondDistance = math.huge
        for corner = 1, 6 do
          local dx = corners[corner * 2 - 1] - nx
          local dy = corners[corner * 2] - ny
          local distance = dx * dx + dy * dy
          if distance < bestDistance then
            second, secondDistance = best, bestDistance
            best, bestDistance = corner, distance
          elseif distance < secondDistance then
            second, secondDistance = corner, distance
          end
        end
        local ax, ay = corners[best * 2 - 1], corners[best * 2]
        local bx, by = corners[second * 2 - 1], corners[second * 2]
        local x1, y1, x2, y2 = layout:edge(q, r, direction)
        assert(
          (x1 == ax and y1 == ay and x2 == bx and y2 == by)
            or (x1 == bx and y1 == by and x2 == ax and y2 == ay)
        )
        local u1, v1, u2, v2 = layout:edge(nq, nr, (direction + 2) % 6 + 1)
        assert(
          (near(u1, x1) and near(v1, y1) and near(u2, x2) and near(v2, y2))
            or (near(u1, x2) and near(v1, y2) and near(u2, x1) and near(v2, y1))
        )
      end
    end
  end
  fails("hex direction must be an integer from 1 to 6", function()
    layout:edge(0, 0, 0)
  end)
end

-- Offset bounds cover every cell under a rectangle.
do
  local seed = 11
  local function random()
    seed = (seed * 1103515245 + 12345) % 2147483648
    return seed / 2147483648
  end
  for _, options in ipairs(layouts) do
    for _, stagger in ipairs({ "odd", "even" }) do
      local withStagger = {}
      for name, value in pairs(options) do
        withStagger[name] = value
      end
      withStagger.stagger = stagger
      local layout = Hex.layout(withStagger)
      for _ = 1, 30 do
        local x = (random() - 0.5) * 600
        local y = (random() - 0.5) * 600
        local width = random() * 300
        local height = random() * 200
        local firstColumn, firstRow, lastColumn, lastRow = layout:offsetBounds(x, y, width, height)
        for i = 0, 60 do
          for j = 0, 60 do
            local column, row =
              layout:toOffset(layout:fromPixel(x + width * i / 60, y + height * j / 60))
            assert(column >= firstColumn and column <= lastColumn)
            assert(row >= firstRow and row <= lastRow)
          end
        end
      end
    end
  end
  local layout = Hex.layout({ size = 10 })
  for _, rectangle in ipairs({
    { 0, 0, -1, 5 },
    { 0, 0 / 0, 5, 5 },
    { 0, 0, math.huge, 5 },
  }) do
    fails("hex layout offsetBounds needs finite numbers", function()
      layout:offsetBounds(rectangle[1], rectangle[2], rectangle[3], rectangle[4])
    end)
  end
end

-- Sight: a cell is visible when a line to it, nudged to either side, passes no
-- blocking cell. The brute force follows Hex.line for one side, and for the
-- other the same line turned half a circle around the viewer.
do
  local seed = 5
  local function random()
    seed = (seed * 1103515245 + 12345) % 2147483648
    return seed / 2147483648
  end
  local function blocking(q, r, walls)
    return walls[Hex.key(q, r)] == true
  end
  -- A straight line moved by (1e-6, 2e-6), or by its negation when sign is -1.
  local function lineClear(fromQ, fromR, toQ, toR, sign, walls)
    local steps = Hex.distance(fromQ, fromR, toQ, toR)
    for index = 1, steps - 1 do
      local t = index / steps
      local q, r = Hex.round(
        fromQ + sign * 0.000001 + (toQ - fromQ) * t,
        fromR + sign * 0.000002 + (toR - fromR) * t
      )
      if walls[Hex.key(q, r)] then
        return false
      end
    end
    return true
  end
  for _ = 1, 8 do
    local walls = {}
    Hex.range(0, 0, 6, function(q, r)
      if random() < 0.25 then
        walls[Hex.key(q, r)] = true
      end
    end)
    walls[Hex.key(0, 0)] = nil
    local seen = {}
    local previousDistance = 0
    assert(Hex.visible(0, 0, 5, blocking, function(q, r, map)
      assert(map == walls)
      local distance = Hex.distance(0, 0, q, r)
      assert(distance >= previousDistance, "nearer rings come first")
      previousDistance = distance
      seen[Hex.key(q, r)] = true
    end, walls) == true)
    Hex.range(0, 0, 5, function(q, r)
      local expected = (q == 0 and r == 0)
        or lineClear(0, 0, q, r, 1, walls)
        or lineClear(0, 0, q, r, -1, walls)
      assert((seen[Hex.key(q, r)] == true) == expected)
    end)
    -- Sight is symmetric between open cells.
    Hex.range(0, 0, 5, function(q, r)
      if not walls[Hex.key(q, r)] then
        local back = false
        Hex.visible(q, r, 5, blocking, function(vq, vr)
          if vq == 0 and vr == 0 then
            back = true
            return false
          end
        end, walls)
        assert(back == (seen[Hex.key(q, r)] == true))
      end
    end)
  end
  local count = 0
  assert(Hex.visible(2, 1, 3, blocking, function()
    count = count + 1
  end, {}) == true)
  assert(count == 37, "an open area shows every cell in range")
  local visits = 0
  assert(Hex.visible(0, 0, 3, blocking, function()
    visits = visits + 1
    return visits < 4
  end, {}) == false)
  assert(visits == 4)
  fails("hex visible needs a blocks function", function()
    Hex.visible(0, 0, 2, nil, print)
  end)
  fails("hex visible needs a visit function", function()
    Hex.visible(0, 0, 2, blocking)
  end)
  fails("hex visible radius must be a non-negative integer", function()
    Hex.visible(0, 0, -1, blocking, print)
  end)
end

-- previous gives each reached cell's step back toward the start, so one search
-- from a target guides every cell toward it.
do
  local map = makeMap(13, 6, { 1, 1, 2, 3, 0 })
  map[Hex.key(0, 0)] = 1
  local search = Hex.search()
  search:range(0, 0, math.huge, enter, map)
  assert(search:previous(0, 0) == nil, "the start has no previous cell")
  assert(search:previous(9, 0) == nil, "cells not reached have no previous cell")
  assert(search:previous(0.5, 0) == nil and search:previous("x", 0) == nil)
  local followed = 0
  search:each(function(q, r)
    local cellQ, cellR = q, r
    while true do
      local backQ, backR = search:previous(cellQ, cellR)
      if backQ == nil then
        break
      end
      assert(Hex.distance(cellQ, cellR, backQ, backR) == 1)
      assert(search:costTo(backQ, backR) < search:costTo(cellQ, cellR))
      cellQ, cellR = backQ, backR
    end
    assert(cellQ == 0 and cellR == 0, "every route leads back to the start")
    followed = followed + 1
  end)
  assert(followed == search:count() and followed > 50)
end

-- Cost functions get every extra argument, including more than three.
do
  local search = Hex.search()
  local calls = 0
  search:range(0, 0, 2, function(_q, _r, _fromQ, _fromR, a, b, c, d, e)
    assert(a == 1 and b == 2 and c == 3 and d == 4 and e == 5)
    calls = calls + 1
    return 1
  end, 1, 2, 3, 4, 5)
  assert(calls > 0)
  search:find(0, 0, 2, 0, math.huge, function(_q, _r, _fromQ, _fromR, a, b, c)
    assert(a == "x" and b == nil and c == nil)
    return 1
  end, "x")
end

-- Per-frame calls allocate nothing once the callbacks exist.
do
  local layout = Hex.layout({ size = 32 })
  local total = 0
  local function count(q, r, weight)
    total = total + q + r + weight
  end
  local function never()
    return false
  end
  local function frame()
    for q = -4, 4 do
      local x, y = layout:toPixel(q, 2)
      local fq, fr = layout:fromPixel(x + 3, y - 2)
      local key = Hex.key(fq, fr)
      local uq, ur = Hex.unkey(key)
      local nq, nr = Hex.neighbor(uq, ur, 3)
      total = total + Hex.distance(nq, nr, 0, 0) + select("#", layout:corners(q, 2))
      local oc, orow = layout:toOffset(q, 2)
      total = total + oc + orow + Hex.round(x / 50, y / 50)
    end
    for index = 1, 6 do
      local dq, dr = Hex.diagonal(1, 1, index)
      local mq, mr = Hex.reflect(dq, dr, "r", 1, 0)
      local oq, orr, side = Hex.unkeyEdge(Hex.edgeKey(mq, mr, index))
      local x1, y1, x2, y2 = layout:edge(oq, orr, side)
      total = total + x1 + y1 + x2 + y2
    end
    local firstColumn, firstRow, lastColumn, lastRow = layout:offsetBounds(-50, -40, 300, 200)
    total = total + firstColumn + firstRow + lastColumn + lastRow
    Hex.visible(0, 0, 3, never, count, 1)
    Hex.line(-3, 1, 4, -2, count, 1)
    Hex.ring(0, 0, 3, count, 1)
    Hex.range(1, 1, 2, count, 1)
  end
  frame()
  collectgarbage()
  collectgarbage("stop")
  frame()
  local before = collectgarbage("count")
  for _ = 1, 1000 do
    frame()
  end
  local allocated = collectgarbage("count") - before
  collectgarbage("restart")
  assert(allocated == 0, "hex helpers allocated " .. allocated .. " KiB")
  assert(total ~= 0)
end

print("hex runtime passed")
