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

-- Rings start east and walk counterclockwise; ranges visit nearer rings first.
do
  local cells = collect(Hex.ring, 4, -1, 0)
  assert(#cells == 1 and cells[1][1] == 4 and cells[1][2] == -1)
  for radius = 1, 6 do
    local ring, completed = collect(Hex.ring, 1, 2, radius)
    assert(completed and #ring == 6 * radius)
    assert(ring[1][1] == 1 + radius and ring[1][2] == 2)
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
  assert(ring[2][1] == 1 and ring[2][2] == -1, "the second ring cell is northeast")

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
  assert(corners[1] == 16 and corners[2] == 0 and corners[3] == 8 and corners[4] == 14)
  corners = { Hex.layout({ size = 10 }):corners(0, 0) }
  assert(corners[3] == 0 and corners[4] == 10)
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
    else
      assert(Hex.distance(previousQ, previousR, pq, pr) == 1)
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

-- Per-frame calls allocate nothing once the callbacks exist.
do
  local layout = Hex.layout({ size = 32 })
  local total = 0
  local function count(q, r, weight)
    total = total + q + r + weight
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
