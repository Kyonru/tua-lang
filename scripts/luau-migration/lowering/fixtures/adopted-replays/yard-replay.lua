local function verify()
  local yard = require("yard").create()
  local initial = assert(yard.aim())
  assert(initial.instance == yard.gate)
  local blocked = yard.dispatch(false)
  assert(not blocked)
  local reached, legs = yard.dispatch(true)
  assert(reached and legs > 1)
  yard.toggleGate()
  assert(assert(yard.aim()).instance == yard.target)
  assert(yard.dispatch(false))
  local before = yard.rider:shape().feet.y
  yard.toggleLift()
  assert(math.abs(yard.rider:shape().feet.y - before - 2) < 0.00001)
  assert(yard.collect({ x = 0, y = 0.5, z = -2 }))
  assert(not yard.collect({ x = 0, y = 0.5, z = -2 }))
  yard.world:release()
end
local function beforeFrame(context)
  if context.frame == 2 then
    love.keypressed("r")
  elseif context.frame == 4 then
    love.keypressed("g")
  elseif context.frame == 6 then
    love.keypressed("l")
  elseif context.frame == 8 then
    love.keypressed("tab")
  end
end
return { verify = verify, beforeFrame = beforeFrame }
