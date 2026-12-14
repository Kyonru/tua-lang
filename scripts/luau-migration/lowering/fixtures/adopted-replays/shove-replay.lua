local Shove = require("shove")
local function beforeFrame(context)
  if context.frame == 2 then
    love.mousemoved(3, 3)
  elseif context.frame == 4 then
    local width, height = love.graphics.getDimensions()
    love.mousemoved(width / 2, height / 2)
  end
end
local function verify()
  local width, height = love.graphics.getDimensions()
  local hit, x, y = Shove.screenToViewport(width / 2, height / 2)
  assert(hit and math.abs(x - 160) < 0.01 and math.abs(y - 90) < 0.01)
  assert(not Shove.screenToViewport(3, 3))
end
return { beforeFrame = beforeFrame, verify = verify }
