-- Replay at 144 FPS to exercise frames that do not advance physics.
local frame, lane = 0, 0
local rawX, interpolatedX, pausedRaw, pausedInterpolated
local verifiedPress = false
local verifiedReset = false

local function near(actual, expected)
  assert(math.abs(actual - expected) < 0.000001, tostring(actual) .. " != " .. tostring(expected))
end

local function setup()
  local circle = love.graphics.circle
  love.graphics.circle = function(mode, x, y, radius, ...)
    lane = lane + 1
    if lane == 1 then
      rawX = x
      if frame == 1 then
        near(y, 158)
      elseif frame == 2 then
        assert(y < 158, "a press from the zero-tick frame reaches the next tick")
        verifiedPress = true
      end
    elseif lane == 2 then
      interpolatedX = x
      if frame <= 72 then
        local ticks = math.floor(frame * 120 / 144 + 1e-9)
        near(rawX, 100 + ticks * 200 / 120)
        near(interpolatedX, 100 + math.max(0, frame / 144 - 1 / 120) * 200)
        if frame == 72 then
          pausedRaw, pausedInterpolated = rawX, interpolatedX
        end
      elseif frame < 90 then
        near(rawX, pausedRaw)
        near(interpolatedX, pausedInterpolated)
      elseif frame == 110 then
        near(rawX, 100)
        near(interpolatedX, 100)
        verifiedReset = true
      end
    end
    return circle(mode, x, y, radius, ...)
  end
end

local function beforeFrame(context)
  frame = context.frame
  lane = 0
  context.key("d", true)
  -- Both events precede the first poll, and frame 1 has no physics tick.
  if frame == 1 then
    context.key("space", true)
    context.key("space", false)
  end
  context.key("space", frame == 74)
  context.key("p", frame == 73 or frame == 90)
  context.key("r", frame == 110)
  if frame == 48 then
    local path = assert(os.getenv("TUA_REPLAY_OUTPUT")) .. "/interpolated.png"
    love.graphics.captureScreenshot(function(data)
      local file = assert(io.open(path, "wb"))
      file:write(data:encode("png"):getString())
      file:close()
    end)
  end
end

local function verify()
  assert(verifiedPress and verifiedReset)
  print("FIXED_STEP_NATIVE_REPLAY_OK buffered jump, interpolated drawing, pause and reset")
end

return { setup = setup, beforeFrame = beforeFrame, verify = verify }
