-- A fixed-size loop for the guide. Start and end on the same card and slot.
local game = require("__tua_replay_game")
local function tap(ctx, key)
  ctx.key(key, true)
  ctx.key(key, false)
end
local function beforeFrame(ctx)
  local frame = ctx.frame
  if frame == 10 then
    tap(ctx, "left")
  elseif frame == 28 then
    tap(ctx, "right")
  elseif frame >= 46 and frame <= 76 then
    local t = (frame - 46) / 30
    local x, y = game.hand:pose(4, true)
    local left = game.hand:pose(2, true)
    local progress = (1 - math.cos(t * math.pi)) / 2
    ctx.pointer(x + (left - x) * progress, y - 44 - 52 * math.sin(t * math.pi), frame < 76)
  elseif frame == 96 then
    local id, index, _, held = game.snapshot()
    assert(id == 4 and index == 2 and not held)
    tap(ctx, "d")
  elseif frame == 113 then
    tap(ctx, "d")
  end
end
local function verify()
  local id, index = game.snapshot()
  assert(id == 4 and index == 4)
  for i = 1, game.hand.count do
    local x, y, angle = game.view.pose(i)
    local tx, ty, target = game.hand:pose(i)
    assert(x == tx and y == ty and angle == target)
  end
  print("NIGHT_PASSAGE_HAND_OK drag and return")
end
return { beforeFrame = beforeFrame, verify = verify }
