-- Drive the island for the README tour. scripts/render-island-figures.py
-- records it at 50 frames a second and turns seconds 1 to 9 into a GIF. Tab
-- hides the HUD. The hiker walks down to the beach, turns along the shore and
-- jumps while a slow drag swings the camera around the island.
--
-- Events are in seconds, so the tour keeps its timing at any replay rate.
-- Input polls once per update, so each tap holds its key for one frame.
local TAPS = {
  { key = "tab", at = 0.04 },
  { key = "space", at = 5 },
}

local HOLDS = {
  { key = "down", from = 0.35, to = 2.5 },
  { key = "right", from = 2.2, to = 7 },
}

-- A drag turns the camera 0.006 radians per pixel. Moving the pointer right
-- the same fraction of a pixel every frame swings it smoothly at 0.18 radians
-- a second, about 80 degrees over the tour, and keeps the hiker's walk along
-- the shore. The first move passes the game's 4-pixel click threshold before
-- recording starts.
local DRAG_FROM, DRAG_TO = 0.5, 9.5
local DRAG_SPEED = 30
local CENTER_X, CENTER_Y = 640, 360

local pointerX = CENTER_X

local function frameAt(context, seconds)
  return math.floor(seconds / context.dt + 0.5)
end

local function beforeFrame(context)
  local frame = context.frame
  for _, tap in ipairs(TAPS) do
    local at = frameAt(context, tap.at)
    if frame == at then
      context.key(tap.key, true)
    elseif frame == at + 1 then
      context.key(tap.key, false)
    end
  end
  for _, hold in ipairs(HOLDS) do
    if frame == frameAt(context, hold.from) then
      context.key(hold.key, true)
    elseif frame == frameAt(context, hold.to) then
      context.key(hold.key, false)
    end
  end
  local start, stop = frameAt(context, DRAG_FROM), frameAt(context, DRAG_TO)
  if frame == start then
    context.pointer(pointerX, CENTER_Y, true)
  elseif frame == start + 1 then
    pointerX = pointerX + 5
    context.pointer(pointerX, CENTER_Y, true)
  elseif frame > start + 1 and frame < stop then
    pointerX = pointerX + DRAG_SPEED * context.dt
    context.pointer(pointerX, CENTER_Y, true)
  elseif frame == stop then
    context.pointer(pointerX, CENTER_Y, false)
  end
end

return {
  beforeFrame = beforeFrame,
  verify = function() end,
}
