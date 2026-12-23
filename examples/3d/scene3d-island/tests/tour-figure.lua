-- Drive the island for the README tour. scripts/render-island-figures.py
-- turns frames 60 to 540 of this timeline into a GIF. Tab hides the HUD.
-- The hiker walks down to the beach, turns along the shore and jumps while
-- the camera swings slowly around them.
--
-- Input polls once per update, so each tap holds its key for one frame, and
-- repeated taps leave a frame between them.
local TAPS = {
  [2] = "tab",
  [300] = "space",
}

-- Keys held from the first frame to the last.
local HOLDS = {
  { key = "down", from = 20, to = 150 },
  { key = "left", from = 130, to = 420 },
}

-- The camera turns 1.8 radians a second while E is held. A one-frame turn
-- every tenth frame swings it about 80 degrees over the tour.
local TURN_EVERY = 10

local function beforeFrame(context)
  local frame = context.frame
  if TAPS[frame - 1] then
    context.key(TAPS[frame - 1], false)
  end
  if TAPS[frame] then
    context.key(TAPS[frame], true)
  end
  for _, hold in ipairs(HOLDS) do
    if frame == hold.from then
      context.key(hold.key, true)
    elseif frame == hold.to then
      context.key(hold.key, false)
    end
  end
  if frame >= 60 and frame < 540 then
    context.key("e", frame % TURN_EVERY == 0)
  end
end

return {
  beforeFrame = beforeFrame,
  verify = function() end,
}
