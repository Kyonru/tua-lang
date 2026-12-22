-- Replay at 60 FPS: preview and walk a route inside the movement range, then
-- plan toward a tower beyond it, end the turn and walk as far as moves allow.
local board = require("board")
local Hex = require("tuahex")

local checks = {}
local targetQ, targetR, targetCost
local towerQ, towerR
local expectQ, expectR, expectCost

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

-- The most expensive cell in this turn's range, and the first tower beyond it.
local function chooseTargets()
  targetCost = -1
  board.reach:each(function(q, r, cost)
    if cost > targetCost then
      targetQ, targetR, targetCost = q, r, cost
    end
  end)
  assert(targetCost > 0 and targetCost <= board.movesPerTurn)
  for column = 0, board.columns - 1 do
    for row = 0, board.rows - 1 do
      local q, r = board.layout:fromOffset(column, row)
      if towerQ == nil and board.towers[Hex.key(q, r)] and not board.reach:reached(q, r) then
        towerQ, towerR = q, r
      end
    end
  end
  assert(towerQ ~= nil, "a tower lies beyond the first turn's range")
end

-- Where a click on the tower should stop: the last route cell paid for.
local function expectWalk()
  local search = board.reach:reached(towerQ, towerR) and board.reach or board.plan
  expectCost = 0
  search:path(towerQ, towerR, function(q, r)
    local cost = search:costTo(q, r)
    if cost <= board.moves then
      expectQ, expectR, expectCost = q, r, cost
    end
  end)
  assert(expectCost > 0)
end

local function beforeFrame(context)
  local frame = context.frame
  if frame == 1 then
    chooseTargets()
    point(context, targetQ, targetR, false)
  elseif frame == 2 then
    assert(board.hovering and board.hoverQ == targetQ and board.hoverR == targetR)
    assert(not board.planned, "cells in range use the range's routes")
    assert(routeLength(board.reach, targetQ, targetR) >= 2)
    checks.preview = true
  elseif frame == 20 then
    screenshot("range.png")
  elseif frame == 24 or frame == 25 then
    point(context, targetQ, targetR, frame == 24)
  elseif frame == 130 then
    assert(not board.walking and board.unitQ == targetQ and board.unitR == targetR)
    assert(board.moves == board.movesPerTurn - targetCost)
    assert(board.reach:reached(targetQ, targetR) and board.reach:costTo(targetQ, targetR) == 0)
    checks.walk = true
    point(context, towerQ, towerR, false)
  elseif frame == 132 then
    assert(board.planned and not board.reach:reached(towerQ, towerR))
    assert(board.plan:costTo(towerQ, towerR) > board.moves)
    checks.plan = true
  elseif frame == 140 then
    screenshot("plan.png")
  elseif frame == 142 or frame == 143 then
    context.key("space", frame == 142)
  elseif frame == 144 then
    assert(board.turn == 2 and board.moves == board.movesPerTurn)
    expectWalk()
    point(context, towerQ, towerR, true)
  elseif frame == 145 then
    point(context, towerQ, towerR, false)
  elseif frame == 260 then
    assert(not board.walking and board.unitQ == expectQ and board.unitR == expectR)
    assert(board.moves == board.movesPerTurn - expectCost and board.moves >= 0)
    checks.partial = true
  end
end

local function verify()
  assert(checks.preview and checks.walk and checks.plan and checks.partial)
  print("HEX_SCOUT_REPLAY_OK range preview, walk, planned route, end turn and partial walk")
end

return { beforeFrame = beforeFrame, verify = verify }
