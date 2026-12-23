local game = require("__tua_replay_game")
local baseline
local function tap(context, key)
  context.key(key, true)
  context.key(key, false)
end
local function beforeFrame(context)
  if context.frame == 2 then
    baseline = game.snapshot()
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
  assert(snapshot.triggerCount > 0)
end

return { beforeFrame = beforeFrame, verify = verify }
