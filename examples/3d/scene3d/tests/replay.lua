local function verify()
  local Scene3D = require("tuascene3d")
  local falling = require("falling")
  local world = Scene3D.world()
  world:addBox({
    center = { x = 0, y = -0.5, z = 0 },
    size = { x = 6, y = 1, z = 6 },
  })
  local body = falling.create(0, 3, 0)
  for _ = 1, 120 do
    falling.update(body, world, 1 / 60)
  end
  assert(body.grounded and math.abs(body.feet.y) < 0.00001 and body.velocityY == 0)
  body.feet.x = 5
  falling.update(body, world, 1 / 60)
  assert(not body.grounded and body.velocityY < 0)
  world:release()
end
local function beforeFrame(context)
  if context.frame == 2 then
    context.key("tab", true)
  elseif context.frame == 4 then
    context.key("tab", false)
    love.wheelmoved(0, 1)
  elseif context.frame == 6 then
    context.key("v", true)
  elseif context.frame == 8 then
    context.key("v", false)
  end
end
return { verify = verify, beforeFrame = beforeFrame }
