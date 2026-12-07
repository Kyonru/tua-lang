local session = require("session")
local phase = "approach"
local alarmFrame

local function capture(name)
  local path = assert(os.getenv("TUA_REPLAY_OUTPUT")) .. "/" .. name .. ".png"
  love.graphics.captureScreenshot(function(data)
    local file = assert(io.open(path, "wb"))
    file:write(data:encode("png"):getString())
    file:close()
  end)
end

local function drive(context, x, z, crouch)
  context.key("d", x > 0)
  context.key("a", x < 0)
  context.key("w", z > 0)
  context.key("s", z < 0)
  context.key("lshift", crouch)
end

local function tap(context, key)
  context.key(key, true)
  context.key(key, false)
end

local function beforeFrame(context)
  local run = session.get()
  local state = run.state
  local feet = run.player:shape().feet
  if phase == "walk-east" or phase == "walk-north" or phase == "expose" then
    if state.phase == "alarm" then
      drive(context, 0, 0, false)
      assert(state.detection == 1 and state.visible)
      capture("alarm")
      print("RELAY_NATIVE_ALARM_OK exposed player triggers the alarm")
      phase = "alarm"
      alarmFrame = context.frame
      return
    end
  elseif phase ~= "alarm" then
    assert(
      state.phase ~= "alarm",
      ("stealth route spotted during %s at %.2f, %.2f"):format(phase, feet.x, feet.z)
    )
  end
  if phase == "approach" then
    drive(context, 0, 1, false)
    if context.frame == 48 then
      assert(feet.z < -1.075 and feet.z > -1.6 and not state.crouched)
      phase = "under"
    end
  elseif phase == "under" then
    drive(context, 0, 1, true)
    if feet.z > 0 then
      phase = "stand-attempt"
    end
  elseif phase == "stand-attempt" then
    drive(context, 0, 0, false)
    phase = "check-stand"
  elseif phase == "check-stand" then
    assert(state.crouched and state.blockedStanding)
    capture("low-clearance")
    phase = "out"
  elseif phase == "out" then
    drive(context, 0, 1, false)
    if state.hasCard then
      assert(not state.crouched and not state.blockedStanding)
      phase = "return"
    end
  elseif phase == "return" then
    drive(context, 0, -1, feet.z > -1.6)
    if feet.z < -5.18 then
      phase = "service-lane"
    end
  elseif phase == "service-lane" then
    drive(context, 1, 0, false)
    if feet.x > 5.52 then
      phase = "reader"
    end
  elseif phase == "reader" then
    drive(context, 0, 1, false)
    if feet.z > -2.74 then
      tap(context, "e")
      phase = "door"
    end
  elseif phase == "door" then
    assert(state.requestedDoor, state.status)
    drive(context, 1, 0, false)
    if state.phase == "escaped" then
      drive(context, 0, 0, false)
      capture("extracted")
      print(
        "RELAY_NATIVE_ESCAPE_OK standing lockout, crouch traversal, keycard, reader, extraction"
      )
      phase = "restart"
    end
  elseif phase == "restart" then
    tap(context, "r")
    local reset = session.get().state
    assert(reset.phase == "running" and not reset.hasCard and reset.doorLift == 0)
    phase = "leave-shelter"
  elseif phase == "leave-shelter" then
    drive(context, 0, -1, false)
    if feet.z < -5.18 then
      phase = "walk-east"
    end
  elseif phase == "walk-east" then
    drive(context, 1, 0, false)
    if feet.x > 1.7 then
      phase = "walk-north"
    end
  elseif phase == "walk-north" then
    drive(context, 0, 1, false)
    if feet.z > -1.15 then
      phase = "expose"
    end
  elseif phase == "expose" then
    drive(context, 0, 0, false)
  elseif phase == "alarm" then
    if context.frame == alarmFrame + 3 then
      tap(context, "r")
      phase = "verified"
    end
  end
end

local function verify()
  assert(phase == "verified", "replay ended during " .. phase)
  local state = session.get().state
  assert(state.phase == "running" and state.detection == 0 and not state.hasCard)
  print("RELAY_NATIVE_OK both outcomes and restart")
end

return { beforeFrame = beforeFrame, verify = verify }
