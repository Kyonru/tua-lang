-- Exercise visible screens with the repository's deterministic LÖVE replay.
local flow = require("flow")

local function tap(context, key)
  context.key(key, true)
  context.key(key, false)
end

local startX
local function beforeFrame(context)
  if context.frame == 3 then
    tap(context, "return")
  elseif context.frame >= 9 and context.frame <= 16 and flow.snapshot().screen == "briefing" then
    tap(context, "return")
  elseif context.frame == 25 then
    local run = assert(flow.snapshot().run)
    startX = run.state.player.x
    context.key("d", true)
  elseif context.frame == 50 then
    context.key("d", false)
    tap(context, "space")
  elseif context.frame == 58 then
    tap(context, "escape")
  end
end

local function verify()
  local state = flow.snapshot()
  assert(state.screen == "paused")
  assert(assert(state.run).state.player.x > startX)
  flow.close()
end

return { beforeFrame = beforeFrame, verify = verify }
