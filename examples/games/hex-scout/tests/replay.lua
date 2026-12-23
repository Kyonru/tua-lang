-- Replay at 60 FPS: watch the board appear, preview and walk a route inside
-- the movement range and watch what the scout saw appear where it landed, then
-- plan toward an explored cell beyond it, show the flow toward it, end the turn
-- and walk as far as moves allow.
local board = require("board")
local reveal = require("reveal")
local Hex = require("tuahex")

-- Frames left for the board to appear before play starts.
local INTRO_FRAMES = 80

local checks = {}
local targetQ, targetR, targetCost
local farQ, farR
local expectQ, expectR, expectCost
local exploredBefore

local function screenshot(name)
  local path = assert(os.getenv("TUA_REPLAY_OUTPUT")) .. "/" .. name
  love.graphics.captureScreenshot(function(data)
    local file = assert(io.open(path, "wb"))
    file:write(data:encode("png"):getString())
    file:close()
  end)
end

local function point(context, q, r, down)
  local x, y = board.layout:toPixel(q, r)
  context.pointer(x, y, down)
end

local function routeLength(search, q, r)
  local length = 0
  local lastQ, lastR
  assert(search:path(q, r, function(pq, pr)
    length = length + 1
    lastQ, lastR = pq, pr
  end))
  assert(lastQ == q and lastR == r)
  return length
end

local function countExplored()
  local count = 0
  for _ in pairs(board.explored) do
    count = count + 1
  end
  return count
end

-- The scout sees its own cell, remembers everything in sight, and the first
-- turn's range holds only explored cells.
local function checkSight()
  local unitKey = Hex.key(board.unitQ, board.unitR)
  assert(board.inSight[unitKey] and board.explored[unitKey])
  for key in pairs(board.inSight) do
    assert(board.explored[key])
  end
  board.reach:each(function(q, r)
    assert(board.explored[Hex.key(q, r)], "routes stay on explored cells")
  end)
  exploredBefore = countExplored()
  assert(exploredBefore > 1 and exploredBefore < board.columns * board.rows)
end

-- Crossing a river edge costs extra in both directions.
local function checkRiver()
  local everywhere = setmetatable({}, {
    __index = function()
      return true
    end,
  })
  local crossings = 0
  for key in pairs(board.rivers) do
    local q, r, direction = Hex.unkeyEdge(key)
    local otherQ, otherR = Hex.neighbor(q, r, direction)
    local dry = board.enter(otherQ, otherR, q, r, board.terrain, {}, everywhere)
    local wet = board.enter(otherQ, otherR, q, r, board.terrain, board.rivers, everywhere)
    assert(dry and wet == dry + board.riverCrossingCost)
    dry = board.enter(q, r, otherQ, otherR, board.terrain, {}, everywhere)
    wet = board.enter(q, r, otherQ, otherR, board.terrain, board.rivers, everywhere)
    assert(dry and wet == dry + board.riverCrossingCost)
    crossings = crossings + 1
  end
  assert(crossings > 0, "the map has a river")
  for key in pairs(board.bridges) do
    assert(not board.rivers[key], "bridges replace the river where roads cross")
  end
end

-- The most expensive cell in this turn's range.
local function chooseTarget()
  targetCost = -1
  board.reach:each(function(q, r, cost)
    if cost > targetCost then
      targetQ, targetR, targetCost = q, r, cost
    end
  end)
  assert(targetCost > 0 and targetCost <= board.movesPerTurn)
end

-- The most expensive explored cell the scout can reach, beyond this turn.
local function chooseFar()
  local everything = Hex.search()
  everything:range(
    board.unitQ,
    board.unitR,
    math.huge,
    board.enter,
    board.terrain,
    board.rivers,
    board.explored
  )
  local farCost = -1
  everything:each(function(q, r, cost)
    if cost > farCost and not board.reach:reached(q, r) then
      farQ, farR, farCost = q, r, cost
    end
  end)
  assert(farQ ~= nil, "an explored cell lies beyond this turn's range")
end

-- Following each cell's previous step leads to the hovered cell, and costs
-- match the route planned from the scout.
local function checkFlow()
  assert(board.showFlow and board.flowReady)
  local flow = board.flow
  local followed = 0
  flow:each(function(q, r)
    local cellQ, cellR = q, r
    while true do
      local nextQ, nextR = flow:previous(cellQ, cellR)
      if nextQ == nil then
        break
      end
      assert(Hex.distance(cellQ, cellR, nextQ, nextR) == 1)
      assert(flow:costTo(nextQ, nextR) < flow:costTo(cellQ, cellR))
      cellQ, cellR = nextQ, nextR
    end
    assert(cellQ == farQ and cellR == farR)
    followed = followed + 1
  end)
  assert(followed > 1)
  assert(flow:costTo(board.unitQ, board.unitR) == board.plan:costTo(farQ, farR))
end

-- Where a click on the far cell should stop: the last route cell paid for.
local function expectWalk()
  local search = board.reach:reached(farQ, farR) and board.reach or board.plan
  expectCost = 0
  search:path(farQ, farR, function(q, r)
    local cost = search:costTo(q, r)
    if cost <= board.moves then
      expectQ, expectR, expectCost = q, r, cost
    end
  end)
  assert(expectCost > 0)
end

-- While the board appears, cells near the center show first, and clicks and
-- keys other than N wait for it to finish.
local function beforeIntroFrame(context, frame)
  if frame == 2 then
    assert(reveal.introRunning())
    local alpha, offset = reveal.cell(reveal.centerQ, reveal.centerR)
    assert(alpha > 0 and alpha < 1 and math.abs(offset + reveal.lift) < 1e-6)
    local cornerQ, cornerR = board.layout:fromOffset(0, 0)
    assert(reveal.cell(cornerQ, cornerR) == 0, "the wave starts at the center")
    chooseTarget()
  elseif frame == 10 or frame == 11 then
    point(context, targetQ, targetR, frame == 10)
  elseif frame == 12 or frame == 13 then
    context.key("space", frame == 12)
  elseif frame == 14 then
    assert(not board.walking and board.turn == 1, "input waits for the board")
  elseif frame == 30 then
    screenshot("intro.png")
  elseif frame == INTRO_FRAMES then
    assert(not reveal.introRunning())
    for row = 0, board.rows - 1 do
      for column = 0, board.columns - 1 do
        local alpha, offset = reveal.cell(board.layout:fromOffset(column, row))
        assert(alpha == 1 and offset == 0, "every cell lands in its place")
      end
    end
    checks.intro = true
  end
end

-- Cells the scout sees while walking stay under the fog until it lands. Then
-- they appear in a wave from the landing cell, nearest first.
local heldFrom = 1
local wasWalking = false
local landFrame, landQ, landR, landFirst, landLast

local function checkWave()
  local distances = {}
  local alphas = {}
  for index = landFirst, landLast do
    local q, r = Hex.unkey(board.discovered[index])
    distances[#distances + 1] = Hex.distance(landQ, landR, q, r)
    alphas[#alphas + 1] = (reveal.cell(q, r))
  end
  for i = 1, #alphas do
    assert(alphas[i] < 1, "the wave is still spreading")
    for j = 1, #alphas do
      if distances[i] < distances[j] then
        assert(alphas[i] >= alphas[j], "nearer cells appear first")
      end
    end
  end
end

local function watchReveal(frame)
  if board.walking then
    for index = heldFrom, board.discoveredCount do
      local alpha = reveal.cell(Hex.unkey(board.discovered[index]))
      assert(alpha == 0, "cells seen on the way wait under the fog")
      checks.held = true
    end
  elseif wasWalking then
    landFrame, landQ, landR = frame, board.unitQ, board.unitR
    landFirst, landLast = heldFrom, board.discoveredCount
  else
    heldFrom = board.discoveredCount + 1
  end
  wasWalking = board.walking
  if landFrame and frame == landFrame + 15 and landLast >= landFirst then
    checkWave()
    checks.wave = true
  end
end

local function beforeFrame(context)
  local frame = context.frame
  if frame <= INTRO_FRAMES then
    beforeIntroFrame(context, frame)
    return
  end
  frame = frame - INTRO_FRAMES
  watchReveal(frame)
  if frame == 1 then
    chooseTarget()
    point(context, targetQ, targetR, false)
  elseif frame == 2 then
    assert(board.hovering and board.hoverQ == targetQ and board.hoverR == targetR)
    assert(not board.planned, "cells in range use the range's routes")
    assert(routeLength(board.reach, targetQ, targetR) >= 2)
    checkSight()
    checkRiver()
    checks.preview = true
  elseif frame == 20 then
    screenshot("range.png")
  elseif frame == 24 or frame == 25 then
    point(context, targetQ, targetR, frame == 24)
  elseif frame == 130 then
    assert(not board.walking and board.unitQ == targetQ and board.unitR == targetR)
    assert(board.moves == board.movesPerTurn - targetCost)
    assert(board.reach:reached(targetQ, targetR) and board.reach:costTo(targetQ, targetR) == 0)
    assert(countExplored() > exploredBefore, "walking reveals more of the map")
    checks.walk = true
    chooseFar()
    point(context, farQ, farR, false)
  elseif frame == 132 then
    assert(board.planned and not board.reach:reached(farQ, farR))
    assert(board.plan:costTo(farQ, farR) > board.moves)
    checks.plan = true
  elseif frame == 134 or frame == 135 then
    context.key("f", frame == 134)
  elseif frame == 136 then
    checkFlow()
    checks.flow = true
  elseif frame == 140 then
    screenshot("plan.png")
  elseif frame == 142 or frame == 143 then
    context.key("f", frame == 142)
  elseif frame == 144 then
    assert(not board.showFlow and not board.flowReady)
  elseif frame == 146 or frame == 147 then
    context.key("space", frame == 146)
  elseif frame == 148 then
    assert(board.turn == 2 and board.moves == board.movesPerTurn)
    expectWalk()
    point(context, farQ, farR, true)
  elseif frame == 149 then
    point(context, farQ, farR, false)
  elseif frame == 264 then
    assert(not board.walking and board.unitQ == expectQ and board.unitR == expectR)
    assert(board.moves == board.movesPerTurn - expectCost and board.moves >= 0)
    checks.partial = true
  end
end

local function verify()
  assert(checks.intro and checks.preview and checks.walk and checks.plan)
  assert(checks.held and checks.wave and checks.flow and checks.partial)
  print(
    "HEX_SCOUT_REPLAY_OK intro, range preview, walk, reveal wave, planned route, flow, end turn and partial walk"
  )
end

return { beforeFrame = beforeFrame, verify = verify }
