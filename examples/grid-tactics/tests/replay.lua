-- Replay at 60 FPS: move the first unit along a diagonal route inside its
-- range, plan the second unit's route to a gem beyond its range, let it wait,
-- then move the third unit as far toward that gem as its moves allow. Turn
-- order follows the queue: equal times in queue order, then lowest time first.
local board = require("board")
local Grid = require("tuagrid")

local checks = {}
local targetX, targetY, targetCost
local gemX, gemY
local expectX, expectY

local function screenshot(name)
  local path = assert(os.getenv("TUA_REPLAY_OUTPUT")) .. "/" .. name
  love.graphics.captureScreenshot(function(data)
    local file = assert(io.open(path, "wb"))
    file:write(data:encode("png"):getString())
    file:close()
  end)
end

local function point(context, x, y, down)
  local screenX, screenY = board.center(x, y)
  context.pointer(screenX, screenY, down)
end

local function hasDiagonal(search, x, y)
  local diagonal = false
  local lastX, lastY
  search:path(x, y, function(px, py)
    if lastX and px ~= lastX and py ~= lastY then
      diagonal = true
    end
    lastX, lastY = px, py
  end)
  return diagonal
end

-- The most expensive cell in range whose route takes a diagonal step.
local function chooseTarget()
  targetCost = -1
  board.reach:each(function(x, y, cost)
    if cost > targetCost and hasDiagonal(board.reach, x, y) then
      targetX, targetY, targetCost = x, y, cost
    end
  end)
  assert(targetCost > 0 and targetCost <= board.active.moves)
end

-- A gem the active unit cannot reach with this action's moves.
local function chooseGem()
  for y = 0, board.rows - 1 do
    for x = 0, board.columns - 1 do
      if gemX == nil and board.gems[Grid.key(x, y)] and not board.reach:reached(x, y) then
        gemX, gemY = x, y
      end
    end
  end
  assert(gemX ~= nil, "a gem lies beyond the second unit's range")
end

-- Where a click on the gem should stop: the last route cell paid for.
local function expectWalk()
  local search = board.reach:reached(gemX, gemY) and board.reach or board.plan
  local moves = board.active.moves
  local expectCost = 0
  search:path(gemX, gemY, function(x, y)
    local cost = search:costTo(x, y)
    if cost <= moves then
      expectX, expectY, expectCost = x, y, cost
    end
  end)
  assert(expectCost > 0)
end

local function upcoming()
  local unit, time = board.queue:peek()
  return unit and unit.name, time
end

local function beforeFrame(context)
  local frame = context.frame
  if frame == 1 then
    assert(board.active.name == "Ada" and board.clock == 0)
    assert(upcoming() == "Bram", "units with equal times act in queue order")
    chooseTarget()
    point(context, targetX, targetY, false)
  elseif frame == 2 then
    assert(board.hovering and board.hoverX == targetX and board.hoverY == targetY)
    assert(not board.planned, "cells in range use the range's routes")
    checks.preview = true
  elseif frame == 20 then
    screenshot("range.png")
  elseif frame == 24 or frame == 25 then
    point(context, targetX, targetY, frame == 24)
  elseif frame == 100 then
    local ada = board.units[1]
    assert(not board.walking and ada.x == targetX and ada.y == targetY)
    assert(board.active.name == "Bram" and board.clock == 0)
    local name, time = upcoming()
    assert(name == "Cyd" and time == 0)
    checks.walk = true
    chooseGem()
    point(context, gemX, gemY, false)
  elseif frame == 102 then
    assert(board.planned and not board.reach:reached(gemX, gemY))
    assert(board.plan:costTo(gemX, gemY) > board.active.moves)
    checks.plan = true
  elseif frame == 110 then
    screenshot("plan.png")
  elseif frame == 112 or frame == 113 then
    context.key("space", frame == 112)
  elseif frame == 114 then
    -- Bram waited and acts again at time 4, after Ada at time 3.
    assert(board.active.name == "Cyd" and board.clock == 0)
    local name, time = upcoming()
    assert(name == "Ada" and time == 3)
    expectWalk()
    point(context, gemX, gemY, true)
  elseif frame == 115 then
    point(context, gemX, gemY, false)
  elseif frame == 220 then
    local cyd = board.units[3]
    assert(not board.walking and cyd.x == expectX and cyd.y == expectY)
    assert(board.active.name == "Ada" and board.clock == 3)
    local name, time = upcoming()
    assert(name == "Bram" and time == 4)
    local left = 0
    for _, waiting in pairs(board.gems) do
      if waiting then
        left = left + 1
      end
    end
    assert(left == board.gemsLeft)
    checks.order = true
  end
end

local function verify()
  assert(checks.preview and checks.walk and checks.plan and checks.order)
  print("GRID_TACTICS_REPLAY_OK diagonal move, planned route, wait, partial move and turn order")
end

return { beforeFrame = beforeFrame, verify = verify }
