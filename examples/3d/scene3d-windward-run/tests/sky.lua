-- Seed 71 leaves both sample positions clear of the islands and HUD.
local checked = 0

local function turn(context, key, steps)
  for _ = 1, steps do
    context.key(key, true)
    context.key(key, false)
  end
end

local function checkSky(view, atStart, afterTurn)
  love.graphics.captureScreenshot(function(data)
    local width, height = data:getDimensions()
    local function sunAt(x, y)
      local r, g, b = data:getPixel(math.floor(x * width), math.floor(y * height))
      return r > 0.95 and g > 0.82 and b > 0.58 and b < 0.73
    end
    assert(sunAt(0.77, 0.34) == atStart, view .. ": unexpected sun at opening position")
    assert(sunAt(0.49, 0.32) == afterTurn, view .. ": unexpected sun at rotated position")
    checked = checked + 1
  end)
end

local function beforeFrame(context)
  local frame = context.frame
  if frame == 1 then
    checkSky("opening", true, false)
  elseif frame == 2 then
    turn(context, "e", 1)
  elseif frame == 62 then
    checkSky("right", false, true)
  elseif frame == 63 then
    turn(context, "e", 7)
  elseif frame == 123 then
    checkSky("behind", false, false)
  elseif frame == 124 then
    turn(context, "q", 8)
  elseif frame == 190 then
    checkSky("return", true, false)
  end
end

local function verify()
  assert(checked == 4, "missing sky captures")
  print("WINDWARD_SKY_OK sun follows the camera projection through a half turn and back")
end

return { beforeFrame = beforeFrame, verify = verify }
