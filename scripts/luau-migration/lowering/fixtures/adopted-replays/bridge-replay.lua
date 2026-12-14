local scene = require("scene")
local function beforeFrame(context)
  if context.frame == 2 then
    love.keypressed("2")
  elseif context.frame == 4 then
    love.keypressed("3")
  end
end
local function verify()
  local underpass = scene.world:raycast({
    origin = { x = 0, y = 1.25, z = -7 },
    direction = { x = 0, y = 0, z = 1 },
  }, 14)
  assert(underpass == nil, "bridge passage is clear")
  local top = scene.world:raycast({
    origin = { x = 0, y = 6, z = 0 },
    direction = { x = 0, y = -1, z = 0 },
  }, 10)
  assert(top and top.normal.y == 1 and top.point.y == 4, "crate top")
  local side = scene.world:raycast({
    origin = { x = 0, y = 3.5, z = -6 },
    direction = { x = 0, y = 0, z = 1 },
  }, 10)
  assert(side and side.normal.z == -1 and side.point.z == -1, "crate side")
end
return { beforeFrame = beforeFrame, verify = verify }
