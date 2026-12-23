-- Exercise visible screens with the repository's deterministic LÖVE replay.
local flow = require("flow")

local function tap(context, key)
  context.key(key, true)
  context.key(key, false)
end

local startX
local pulsed = false
local function beforeFrame(context)
  if context.frame == 3 then
    tap(context, "return")
  elseif context.frame >= 9 and context.frame <= 16 and flow.snapshot().screen == "briefing" then
    tap(context, "return")
  elseif context.frame == 25 then
    local run = assert(flow.snapshot().run)
    startX = run.state.player.x
    context.key("d", true)
    context.key("w", true)
  elseif context.frame == 44 then
    context.key("w", false)
    context.key("s", true)
  elseif context.frame == 81 then
    context.key("s", false)
  elseif context.frame == 96 then
    context.key("d", false)
    tap(context, "escape")
  elseif context.frame >= 86 and context.frame < 96 and not pulsed then
    -- Wait until the drone is within the pulse radius. Loading work may
    -- change by a frame when new assets are added to the station.
    local state = assert(flow.snapshot().run).state
    for _, drone in ipairs(state.drones) do
      local dx = drone.x - state.player.x
      local dy = drone.y - state.player.y
      if dx * dx + dy * dy <= 130 * 130 then
        context.key("d", false)
        tap(context, "space")
        pulsed = true
        break
      end
    end
  end
end

local function verify()
  local state = flow.snapshot()
  assert(state.screen == "paused")
  local run = assert(state.run)
  assert(run.state.player.x > startX and run.state.collected == 2)
  assert(not run.state.pulseReady)
  local stunned = false
  for _, drone in ipairs(run.state.drones) do
    stunned = stunned or drone.stun > 0
  end
  assert(stunned, "The capture must show a drone affected by the pulse")
  flow.close()
end

return { beforeFrame = beforeFrame, verify = verify }
