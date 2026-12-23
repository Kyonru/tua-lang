local game = require("__tua_replay_game")
local baseline
local function tap(context, key)
  context.key(key, true)
  context.key(key, false)
end
local function beforeFrame(context)
  if context.frame == 2 then
    baseline = game.snapshot()
  elseif context.frame == 4 or context.frame == 170 then
    tap(context, "s")
  elseif context.frame == 10 then
    local spring = game.snapshot()
    assert(spring.frequency == 3 and math.abs(spring.length - 80) < 0.01)
    assert(spring.bobY < baseline.bobY - 5)
  elseif context.frame == 12 or context.frame == 34 or context.frame == 56 then
    tap(context, "space")
  elseif context.frame == 40 then
    context.key("a", true)
  elseif context.frame == 85 then
    context.key("a", false)
    tap(context, "f1")
  end
end
local function verify()
  local snapshot = game.snapshot()
  assert(snapshot.bodies == baseline.bodies + 3)
  assert(snapshot.joints == 1)
  assert(snapshot.frequency == 0 and math.abs(snapshot.length - 110) < 0.01)
  assert(snapshot.triggerCount > 0)
end

return { beforeFrame = beforeFrame, verify = verify }
