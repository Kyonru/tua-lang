local game = require("__tua_replay_game")
local function beforeFrame(context)
  local frame = context.frame
  if frame == 2 then
    context.pointer(491, 205, false)
  elseif frame == 48 then
    context.pointer(491, 205, true)
    context.pointer(491, 205, false)
  elseif frame == 74 then
    context.pointer(350, 280, false)
  elseif frame == 115 then
    context.pointer(778, 100, false)
  elseif frame == 146 then
    context.pointer(0, 0, false)
  elseif frame == 174 then
    context.pointer(0, 478, false)
  elseif frame == 206 then
    context.pointer(468, 201, false)
  end
end

local function afterFrame(context)
  local s = game.snapshot()
  assert((s.x - s.hx) ^ 2 + (s.y - s.hy) ^ 2 < 8 ^ 2, "hose detached")
  assert(s.x == s.sx and s.y == s.sy, "cord detached")
  assert((s.x - 149) ^ 2 + (s.y - 322) ^ 2 <= 403.01 ^ 2)
  assert((s.x - s.lx) ^ 2 + (s.y - s.ly) ^ 2 <= 110 ^ 2, "cord overstretched")
  if context.frame == 46 then
    assert(math.abs(s.x - 491) < 1 and math.abs(s.y - 205) < 1)
    assert((s.x - s.hx) ^ 2 + (s.y - s.hy) ^ 2 <= 1)
  elseif context.frame == 51 then
    assert(s.y < 172, "missed short tug")
  elseif context.frame == 140 then
    assert(s.x < 553 and s.x > 510, "expected clamped reach")
  end
end

local function verify()
  local s = game.snapshot()
  assert(math.abs(s.x - 468) < 1 and math.abs(s.y - 201) < 1)
end

return { beforeFrame = beforeFrame, afterFrame = afterFrame, verify = verify }
