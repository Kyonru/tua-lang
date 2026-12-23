local Shove = require("shove")
local function beforeFrame(context)
  if context.frame == 2 or context.frame == 6 then
    love.keypressed("space", "space", false)
  elseif context.frame == 4 then
    local width, height = love.graphics.getDimensions()
    context.pointer(width / 2, height / 2, false)
  end
end
local function verify()
  local width, height = love.graphics.getDimensions()
  local inside, x, y = Shove.screenToViewport(width / 2, height / 2)
  assert(inside and math.abs(x - 160) < 0.01 and math.abs(y - 120) < 0.01)
  local sx, sy = Shove.viewportToScreen(0, 0)
  assert(not Shove.screenToViewport(sx - 1, sy))
end
return { beforeFrame = beforeFrame, verify = verify }
