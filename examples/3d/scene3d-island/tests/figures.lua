-- Drive the island for the documentation figures. scripts/render-island-figures.py
-- picks the stills and GIF frames from this timeline. Tab hides the HUD, a
-- scroll pulls the camera back, and the hiker walks up to the trail so the
-- island fills the view. The camera settles before the first still. The
-- pixel view uses 180 lines, so each scene pixel is a 4x4 block of the
-- 720-pixel window.
--
-- Input polls once per update, so each tap holds its key for one frame, and
-- repeated taps leave a frame between them.
local TAPS = {
  [1] = "tab",
  -- 240 lines -> 360 -> full -> 90 -> 120 -> 180, then the tilt-shift still
  -- at 82.
  [72] = "p",
  [74] = "p",
  [76] = "p",
  [78] = "p",
  [80] = "p",
  -- Tilt-shift off for the pixel-view still at 85.
  [83] = "t",
  -- 180 lines -> 240 -> 360 -> full for the still at 92.
  [86] = "p",
  [88] = "p",
  [90] = "p",
  -- Depth of field on for the still at 96.
  [93] = "f",
  -- Full -> 90 -> 120 -> 180 lines for the focus pull, which starts at 102.
  [97] = "p",
  [99] = "p",
  [101] = "p",
}

-- Pull focus from the dock to the peak and then to the cabin.
local CLICKS = {
  [104] = { 1130, 600 },
  [164] = { 840, 60 },
  [224] = { 430, 330 },
}

local function setup()
  love.wheelmoved(0, -2)
end

local function beforeFrame(context)
  local frame = context.frame
  if frame == 1 then
    context.key("up", true)
  elseif frame == 45 then
    context.key("up", false)
  end
  if TAPS[frame - 1] then
    context.key(TAPS[frame - 1], false)
  end
  if TAPS[frame] then
    context.key(TAPS[frame], true)
  end
  local click = CLICKS[frame]
  if click then
    context.pointer(click[1], click[2], true)
  end
  click = CLICKS[frame - 1]
  if click then
    context.pointer(click[1], click[2], false)
  end
end

return {
  setup = setup,
  beforeFrame = beforeFrame,
  verify = function() end,
}
