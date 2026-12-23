-- Drive the island for the documentation figures. The HUD is hidden, so
-- each captured frame shows only the scene. scripts/render-lens-figures.py
-- picks the stills and GIF frames from this timeline. The pixel view uses
-- 180 lines, so each scene pixel is a 4x4 block of the 720-pixel window.
local function press(context, key, times)
  for _ = 1, times or 1 do
    context.key(key, true)
    context.key(key, false)
  end
end

local function setup()
  love.graphics.print = function() end
  love.graphics.rectangle = function() end
end

local function beforeFrame(context)
  local frame = context.frame
  if frame == 1 then
    -- Stop the slow turn so the stills share one view.
    press(context, "space")
  elseif frame == 2 then
    -- 240 lines -> 360 -> full -> 180.
    press(context, "p", 3)
  elseif frame == 5 then
    press(context, "t")
  elseif frame == 8 then
    press(context, "p", 3)
  elseif frame == 11 then
    press(context, "f")
  elseif frame == 14 then
    press(context, "p")
  elseif frame == 20 then
    -- Pull focus from the dock to the peak and then to the cabin.
    context.pointer(300, 640, true)
  elseif frame == 21 then
    context.pointer(300, 640, false)
  elseif frame == 80 then
    context.pointer(560, 210, true)
  elseif frame == 81 then
    context.pointer(560, 210, false)
  elseif frame == 140 then
    context.pointer(950, 380, true)
  elseif frame == 141 then
    context.pointer(950, 380, false)
  end
end

return {
  setup = setup,
  beforeFrame = beforeFrame,
  verify = function() end,
}
