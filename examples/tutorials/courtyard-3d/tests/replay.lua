local function verify()
  local yard = require("yard").create()
  local enemy = require("enemy").create(yard.world)
  enemy.plan()
  assert(enemy.state.status == "Direct route")
  assert(not yard.toggleGate())
  enemy.plan()
  assert(enemy.state.status == "Detour")
  local barricade = yard.world:addBox({
    center = { x = -3, y = 1.1, z = 0 },
    size = { x = 1.5, y = 2.2, z = 0.4 },
    layer = "cover",
  })
  enemy.plan()
  assert(enemy.state.status == "No route")
  yard.world:remove(barricade)
  assert(yard.toggleGate())
  enemy.plan()
  for _ = 1, 300 do
    enemy.move(1 / 60)
  end
  assert(enemy.state.status == "Direct route complete")
  yard.world:release()
end
local function beforeFrame(context)
  if context.frame == 2 then
    love.keypressed("g")
  elseif context.frame == 4 then
    love.keypressed("b")
  elseif context.frame == 6 then
    love.keypressed("r")
  elseif context.frame == 8 then
    love.keypressed("tab")
  end
end
return { verify = verify, beforeFrame = beforeFrame }
