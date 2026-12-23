-- Drive the island for the shore figure. scripts/render-island-figures.py
-- keeps frames 300 to 600 of this timeline: one five-second wash from its
-- lowest point. Tab hides the HUD, two pixel-view taps reach full
-- resolution, T turns tilt-shift off, and a scroll pushes the camera in. The
-- hiker walks down to the beach beside the dock and waits there.
--
-- Input polls once per update, so each tap holds its key for one frame, and
-- repeated taps leave a frame between them.
local TAPS = {
  [2] = "tab",
  [4] = "p",
  [6] = "p",
  [8] = "t",
}

local function setup()
  love.wheelmoved(0, 4)
end

local function beforeFrame(context)
  local frame = context.frame
  if TAPS[frame - 1] then
    context.key(TAPS[frame - 1], false)
  end
  if TAPS[frame] then
    context.key(TAPS[frame], true)
  end
  if frame == 10 then
    context.key("down", true)
  elseif frame == 130 then
    context.key("down", false)
  end
end

return {
  setup = setup,
  beforeFrame = beforeFrame,
  verify = function() end,
}
