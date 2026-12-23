local Grid = require("tuagrid")

local function near(actual, expected)
  return actual ~= nil and math.abs(actual - expected) < 0.000001
end

-- Errors name the calling line, not the runtime.
local function fails(fragment, call)
  local ok, message = pcall(call)
  assert(not ok, "expected an error containing " .. fragment)
  assert(message:find(fragment, 1, true), message)
  assert(message:find("grid_runtime.lua", 1, true), "error points into the runtime: " .. message)
end

-- Directions run counterclockwise from east, with y growing downward.
local expectedSteps = {
  { 1, 0 },
  { 1, -1 },
  { 0, -1 },
  { -1, -1 },
  { -1, 0 },
  { -1, 1 },
  { 0, 1 },
  { 1, 1 },
}
for direction, step in ipairs(expectedSteps) do
  local x, y = Grid.neighbor(3, -2, direction)
  assert(x == 3 + step[1] and y == -2 + step[2])
  assert(Grid.direction(3, -2, x, y) == direction)
end
assert(Grid.direction(0, 0, 0, 0) == nil)
assert(Grid.direction(0, 0, 2, 0) == nil)
assert(Grid.direction(0, 0, 0.5, 0) == nil)
for _, direction in ipairs({ 0, 9, 1.5, -1 }) do
  fails("grid direction must be an integer from 1 to 8", function()
    Grid.neighbor(0, 0, direction)
  end)
end

-- Four-way distance counts steps along each axis; eight-way counts the longer.
assert(Grid.distance(0, 0, 0, 0) == 0)
assert(Grid.distance(1, 2, 4, -2) == 7)
assert(Grid.distance(1, 2, 4, -2, true) == 4)
assert(Grid.distance(-3, 0, 3, 0, true) == 6)
assert(Grid.distance(0, 0, 5, 5, false) == 10)

-- Keys are unique integers that convert back.
do
  local seen = {}
  for x = -4, 4 do
    for y = -4, 4 do
      local key = Grid.key(x, y)
      assert(key % 1 == 0 and not seen[key])
      seen[key] = true
      local kx, ky = Grid.unkey(key)
      assert(kx == x and ky == y)
    end
  end
  local limit = 33554431
  for _, cell in ipairs({ { limit, limit }, { -limit, -limit }, { limit, -limit } }) do
    local x, y = Grid.unkey(Grid.key(cell[1], cell[2]))
    assert(x == cell[1] and y == cell[2])
  end
  for _, cell in ipairs({
    { limit + 1, 0 },
    { 0, -limit - 1 },
    { 0.5, 0 },
    { 0 / 0, 0 },
    { "1", 0 },
  }) do
    fails("grid key needs integer coordinates", function()
      Grid.key(cell[1], cell[2])
    end)
  end
  for _, key in ipairs({ -1, 0.5, 0 / 0, math.huge, "1" }) do
    fails("grid unkey needs a key from Grid.key", function()
      Grid.unkey(key)
    end)
  end
end

-- Lua 5.3 and later keep whole-number results as integers.
if math.type then
  local x, y = Grid.unkey(Grid.key(3, -4))
  assert(math.type(x) == "integer" and math.type(y) == "integer")
  assert(math.type(Grid.distance(0, 0, 3, 4)) == "integer")
  assert(math.type(Grid.distance(0, 0, 3, 4, true)) == "integer")
  local nx, ny = Grid.neighbor(0, 0, 2)
  assert(math.type(nx) == "integer" and math.type(ny) == "integer")
end

-- Searches find the same costs as a brute-force relaxation over the map.
local WIDTH = 12
local HEIGHT = 9

local function makeMap(seed, costs)
  local map = {}
  for x = 0, WIDTH - 1 do
    for y = 0, HEIGHT - 1 do
      seed = (seed * 1103515245 + 12345) % 2147483648
      map[Grid.key(x, y)] = costs[seed % #costs + 1]
    end
  end
  return map
end

-- Entering a cell costs its terrain; climbing onto a ridge from lower ground
-- costs one more, so costs also depend on the cell moved from.
local function enter(x, y, fromX, fromY, map)
  local cost = map[Grid.key(x, y)]
  if cost == nil or cost == 0 then
    return nil
  end
  if cost == 3 and map[Grid.key(fromX, fromY)] ~= 3 then
    return cost + 1
  end
  return cost
end

-- The step cost from one cell to a neighbor, following the search rules
-- independently of the runtime.
local function stepCost(rules, map, x, y, direction)
  local nx, ny = Grid.neighbor(x, y, direction)
  local diagonal = direction % 2 == 0
  if diagonal and not rules.diagonals then
    return nil
  end
  local step = enter(nx, ny, x, y, map)
  if step == nil then
    return nil
  end
  if diagonal then
    if not rules.cutCorners then
      local besideX = enter(nx, y, x, y, map)
      local besideY = enter(x, ny, x, y, map)
      if besideX == nil or besideY == nil then
        return nil
      end
    end
    return step * (rules.diagonalCost or math.sqrt(2))
  end
  return step
end

local function bruteForce(rules, map, startX, startY)
  local best = { [Grid.key(startX, startY)] = 0 }
  local changed = true
  while changed do
    changed = false
    for key, known in pairs(best) do
      local x, y = Grid.unkey(key)
      for direction = 1, 8 do
        local step = stepCost(rules, map, x, y, direction)
        if step then
          local nextKey = Grid.key(Grid.neighbor(x, y, direction))
          if best[nextKey] == nil or known + step < best[nextKey] - 0.0000001 then
            best[nextKey] = known + step
            changed = true
          end
        end
      end
    end
  end
  return best
end

local function checkRoute(search, rules, map, startX, startY, x, y)
  local previousX, previousY
  local spent = 0
  assert(search:path(x, y, function(px, py)
    if previousX == nil then
      assert(px == startX and py == startY, "routes begin at the start")
      assert(search:previous(px, py) == nil)
    else
      local backX, backY = search:previous(px, py)
      assert(backX == previousX and backY == previousY)
      local direction = Grid.direction(previousX, previousY, px, py)
      assert(direction, "routes move one cell at a time")
      local step = stepCost(rules, map, previousX, previousY, direction)
      assert(step, "routes take only allowed steps")
      spent = spent + step
    end
    previousX, previousY = px, py
  end) == true)
  assert(previousX == x and previousY == y, "routes end at the target")
  assert(near(spent, search:costTo(x, y)), "the route costs what the search reports")
end

local ruleSets = {
  {},
  {
    diagonals = true,
    diagonalCost = 1.5,
  },
  {
    diagonals = true,
    diagonalCost = 1,
  },
  {
    diagonals = true,
    diagonalCost = 2,
    cutCorners = true,
  },
  {
    diagonals = true,
  },
}

for _, rules in ipairs(ruleSets) do
  local search = Grid.search(rules)
  -- The default diagonal cost is irrational, so its sums are compared with a
  -- tolerance; the others are exact in binary floating point.
  local exact = not rules.diagonals or rules.diagonalCost ~= nil
  local function same(actual, expected)
    if exact then
      return actual == expected
    end
    return near(actual, expected)
  end
  for seed = 1, 10 do
    local map = makeMap(seed, { 1, 1, 1, 2, 2, 3, 0 })
    local startX, startY = 5, 4
    map[Grid.key(startX, startY)] = 1
    local best = bruteForce(rules, map, startX, startY)
    for _, budget in ipairs({ 0, 3, 6.5, math.huge }) do
      local count = search:range(startX, startY, budget, enter, map)
      local expected = 0
      for key, cost in pairs(best) do
        local x, y = Grid.unkey(key)
        -- Skip cells whose cost sits on the budget within rounding.
        if math.abs(cost - budget) > 0.000001 then
          if cost <= budget then
            expected = expected + 1
            assert(search:reached(x, y) and same(search:costTo(x, y), cost))
            checkRoute(search, rules, map, startX, startY, x, y)
          else
            assert(not search:reached(x, y) and search:costTo(x, y) == nil)
          end
        elseif search:reached(x, y) then
          expected = expected + 1
        end
      end
      assert(count == expected and search:count() == expected)
      local previous = 0
      local visited = 0
      assert(search:each(function(x, y, cost, extra)
        assert(extra == "extra" and cost >= previous and same(cost, best[Grid.key(x, y)]))
        previous = cost
        visited = visited + 1
      end, "extra") == true)
      assert(visited == expected)
    end
    -- A* toward each reachable goal finds the cheapest cost.
    for key, cost in pairs(best) do
      local x, y = Grid.unkey(key)
      assert(search:find(startX, startY, x, y, math.huge, enter, map) == true)
      assert(same(search:costTo(x, y), cost))
      checkRoute(search, rules, map, startX, startY, x, y)
      if cost > 0 then
        assert(search:find(startX, startY, x, y, cost - 0.5, enter, map) == false)
        assert(not search:reached(x, y))
      end
    end
  end
end

-- Diagonal moves pass between two cells. By default both must be enterable.
do
  local walls = {
    [Grid.key(1, 0)] = true,
  }
  local function open(x, y, _fromX, _fromY, blocked)
    if x < -3 or x > 3 or y < -3 or y > 3 or blocked[Grid.key(x, y)] then
      return nil
    end
    return 1
  end
  local guarded = Grid.search({ diagonals = true })
  local cutting = Grid.search({
    diagonals = true,
    cutCorners = true,
  })
  local fourWay = Grid.search()
  -- With one wall beside the step, (1, 1) takes two orthogonal steps.
  assert(guarded:find(0, 0, 1, 1, math.huge, open, walls) and guarded:costTo(1, 1) == 2)
  assert(near(cutting:range(0, 0, 2, open, walls) and cutting:costTo(1, 1), math.sqrt(2)))
  -- With both cells walled, only corner cutting crosses the gap. Without it,
  -- the route goes around a wall: north, east twice, then south three times.
  walls[Grid.key(0, 1)] = true
  guarded:range(0, 0, math.huge, open, walls)
  assert(guarded:costTo(1, 1) == 6)
  assert(near(cutting:range(0, 0, 2, open, walls) and cutting:costTo(1, 1), math.sqrt(2)))
  -- Eight-way moves along a straight line cost the same as four-way moves.
  assert(guarded:find(0, -2, 3, -2, math.huge, open, walls) and guarded:costTo(3, -2) == 3)
  assert(fourWay:range(0, 0, 1, open, walls) == 3)
  assert(fourWay:reached(0, -1) and fourWay:reached(-1, 0) and not fourWay:reached(-1, -1))
  assert(guarded:range(0, 0, 1.5, open, walls) == 4)
  assert(guarded:reached(-1, -1) and not guarded:reached(1, -1))
end

-- Step costs below minStepCost would make A* routes too expensive.
do
  local map = makeMap(9, { 0.5, 1, 2 })
  local rules = {
    diagonals = true,
    diagonalCost = 1.5,
  }
  map[Grid.key(0, 0)] = 1
  local best = bruteForce(rules, map, 0, 0)
  local search = Grid.search(rules)
  fails("grid search step cost 0.5 is below minStepCost 1", function()
    search:find(0, 0, WIDTH - 1, HEIGHT - 1, math.huge, enter, map)
  end)
  assert(search:count() == 0 and not search:reached(0, 0))
  for _, minimum in ipairs({ 0.5, 0 }) do
    local cheap = Grid.search({
      diagonals = true,
      diagonalCost = 1.5,
      minStepCost = minimum,
    })
    for key, cost in pairs(best) do
      local x, y = Grid.unkey(key)
      assert(cheap:find(0, 0, x, y, math.huge, enter, map) and cheap:costTo(x, y) == cost)
    end
  end
  -- Ranges ignore minStepCost.
  search:range(0, 0, math.huge, enter, map)
  assert(search:costTo(WIDTH - 1, HEIGHT - 1) == best[Grid.key(WIDTH - 1, HEIGHT - 1)])
end

-- A cost function that fails leaves no partial results behind.
do
  local search = Grid.search({ diagonals = true })
  search:range(0, 0, 2, function()
    return 1
  end)
  local ok = pcall(function()
    search:range(0, 0, 5, function(x)
      if x == 3 then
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
  end) == 5)
  assert(search:reached(1, 0) and not search:reached(1, 1))
end

-- Invalid searches raise errors at the calling line.
do
  local search = Grid.search({ diagonals = true })
  local function always()
    return 1
  end
  for _, step in ipairs({ 0, -1, 0 / 0, math.huge, "2", true }) do
    fails("grid search cost must return a positive finite number", function()
      search:range(0, 0, 2, function()
        return step
      end)
    end)
  end
  assert(search:range(0, 0, 2, function()
    return false
  end) == 1)
  for _, budget in ipairs({ -1, 0 / 0, "3" }) do
    fails("grid search range budget must be a non-negative number", function()
      search:range(0, 0, budget, always)
    end)
    fails("grid search find budget must be a non-negative number", function()
      search:find(0, 0, 1, 0, budget, always)
    end)
  end
  fails("grid search range needs a cost function", function()
    search:range(0, 0, 2)
  end)
  fails("grid search find needs a cost function", function()
    search:find(0, 0, 1, 0, 2, {})
  end)
  fails("grid search range needs integer coordinates", function()
    search:range(0.5, 0, 2, always)
  end)
  fails("grid search find needs integer coordinates", function()
    search:find(0, 0, 1, 0.5, 2, always)
  end)
  fails("grid search each needs a visit function", function()
    search:each()
  end)
  fails("grid search path needs a visit function", function()
    search:path(0, 0)
  end)
  fails("unknown grid search option", function()
    Grid.search({ diagonal = true })
  end)
  fails("grid search diagonals must be a boolean", function()
    Grid.search({ diagonals = 1 })
  end)
  fails("grid search cutCorners must be a boolean", function()
    Grid.search({
      diagonals = true,
      cutCorners = "yes",
    })
  end)
  fails("grid search diagonalCost and cutCorners need diagonals = true", function()
    Grid.search({ diagonalCost = 1.5 })
  end)
  fails("grid search diagonalCost and cutCorners need diagonals = true", function()
    Grid.search({ cutCorners = true })
  end)
  for _, cost in ipairs({ 0.5, 2.5, 0 / 0, "1.5" }) do
    fails("grid search diagonalCost must be a number from 1 to 2", function()
      Grid.search({
        diagonals = true,
        diagonalCost = cost,
      })
    end)
  end
  fails("grid search minStepCost must be a non-negative number", function()
    Grid.search({ minStepCost = -1 })
  end)
  fails("grid search options must be a table", function()
    Grid.search(1)
  end)
end

-- Repeating a search reuses its tables, so it allocates nothing.
do
  local map = makeMap(11, { 1, 1, 2, 3 })
  map[Grid.key(0, 0)] = 1
  local fourWay = Grid.search()
  local eightWay = Grid.search({ diagonals = true })
  local function noop() end
  local function repeatSearch(search)
    search:range(0, 0, 6, enter, map)
    search:each(noop)
    search:find(0, 0, WIDTH - 1, HEIGHT - 1, math.huge, enter, map)
    search:path(WIDTH - 1, HEIGHT - 1, noop)
    search:previous(WIDTH - 1, HEIGHT - 1)
  end
  local function repeatSearches()
    repeatSearch(fourWay)
    repeatSearch(eightWay)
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
  assert(allocated == 0, "repeated grid searches allocated " .. allocated .. " KiB")
end

-- Edges between orthogonal neighbors have one key from either side, and each
-- key belongs to one pair of cells.
do
  local pairsByKey = {}
  for x = -2, 2 do
    for y = -2, 2 do
      for direction = 1, 7, 2 do
        local key = Grid.edgeKey(x, y, direction)
        local nx, ny = Grid.neighbor(x, y, direction)
        assert(Grid.edgeKey(nx, ny, (direction + 3) % 8 + 1) == key)
        assert(key % 1 == 0 and (key < 0 or key >= 2 ^ 52), "edge keys never equal cell keys")
        local ox, oy, side = Grid.unkeyEdge(key)
        assert((side == 3 or side == 5) and Grid.edgeKey(ox, oy, side) == key)
        assert((ox == x and oy == y) or (ox == nx and oy == ny))
        local low = math.min(Grid.key(x, y), Grid.key(nx, ny))
        local high = math.max(Grid.key(x, y), Grid.key(nx, ny))
        local known = pairsByKey[key]
        if known then
          assert(known[1] == low and known[2] == high, "two pairs of cells share an edge key")
        else
          pairsByKey[key] = { low, high }
        end
      end
    end
  end
  -- As on Red Blob Games' grid parts page, a cell owns its north and west
  -- edges.
  for _, direction in ipairs({ 3, 5 }) do
    local x, y, side = Grid.unkeyEdge(Grid.edgeKey(4, -1, direction))
    assert(x == 4 and y == -1 and side == direction)
  end
  local eastX, eastY, eastSide = Grid.unkeyEdge(Grid.edgeKey(4, -1, 1))
  assert(eastX == 5 and eastY == -1 and eastSide == 5)
  local southX, southY, southSide = Grid.unkeyEdge(Grid.edgeKey(4, -1, 7))
  assert(southX == 4 and southY == 0 and southSide == 3)
  if math.type then
    local x, y, direction = Grid.unkeyEdge(Grid.edgeKey(2, 3, 7))
    assert(math.type(x) == "integer" and math.type(y) == "integer")
    assert(math.type(direction) == "integer")
  end
  for _, direction in ipairs({ 2, 4, 6, 8, 0, 9, 1.5 }) do
    fails("grid edgeKey needs direction 1, 3, 5 or 7", function()
      Grid.edgeKey(0, 0, direction)
    end)
  end
  fails("grid edgeKey needs integer coordinates", function()
    Grid.edgeKey(0.5, 0, 1)
  end)
  fails("grid edgeKey needs integer coordinates", function()
    Grid.edgeKey(0, "1", 7)
  end)
  for _, key in ipairs({ 5, 0.5, 0 / 0, 2 ^ 53, "1" }) do
    fails("grid unkeyEdge needs a key from Grid.edgeKey", function()
      Grid.unkeyEdge(key)
    end)
  end
end

-- Per-frame calls allocate nothing.
do
  local total = 0
  local function frame()
    for x = -4, 4 do
      local key = Grid.key(x, 2)
      local kx, ky = Grid.unkey(key)
      local nx, ny = Grid.neighbor(kx, ky, 2)
      total = total + Grid.distance(nx, ny, 0, 0) + Grid.distance(nx, ny, 0, 0, true)
      total = total + (Grid.direction(kx, ky, nx, ny) or 0)
      local ex, ey = Grid.unkeyEdge(Grid.edgeKey(kx, ky, 5))
      total = total + ex + ey
    end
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
  assert(allocated == 0, "grid helpers allocated " .. allocated .. " KiB")
  assert(total ~= 0)
end

print("grid runtime passed")
