local session = require("session")
local phase = "camera"
local spawnFeet
local approachStart
local alarmFrame
local pickupFrame
local observed = false
local recoveryStart

local function capture(name, check)
  local path = assert(os.getenv("TUA_REPLAY_OUTPUT")) .. "/" .. name .. ".png"
  love.graphics.captureScreenshot(function(data)
    if check then
      check(data)
    end
    local file = assert(io.open(path, "wb"))
    file:write(data:encode("png"):getString())
    file:close()
  end)
end

local function checkVignette(data, active)
  -- This corner is inside the scene viewport and outside the shop geometry.
  local red, green =
    data:getPixel(math.floor(data:getWidth() * 0.02), math.floor(data:getHeight() * 0.131))
  if active then
    assert(red > 0.12 and red > green, "visible guard alert should warm the scene edge")
  else
    assert(red < 0.09 and red < green, "the scene edge should clear after breaking sight")
  end
end

local function drive(context, x, z, crouch)
  -- With the starting diagonal camera, two screen directions give a world axis.
  local right, up = x - z, x + z
  context.key("d", right > 0)
  context.key("a", right < 0)
  context.key("w", up > 0)
  context.key("s", up < 0)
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
  if pickupFrame == context.frame then
    capture("keycard-sparks")
  end
  if phase == "camera" then
    spawnFeet = spawnFeet or feet
    if context.frame <= 9 then
      assert(
        feet.x == spawnFeet.x and feet.z == spawnFeet.z,
        "rotation must leave the player in place"
      )
      if context.frame <= 8 then
        tap(context, "x")
        if context.frame == 1 then
          capture("camera-axis")
        elseif context.frame == 8 then
          capture("camera-isometric")
        end
      else
        tap(context, "z")
        context.key("w", true)
      end
    else
      assert(
        math.abs(feet.x - spawnFeet.x) < 0.000001 and feet.z > spawnFeet.z,
        "W should follow the rotated camera"
      )
      context.key("w", false)
      tap(context, "x")
      tap(context, "r")
      drive(context, 0, 1, false)
      approachStart = context.frame - 1
      phase = "approach"
      print("RELAY_NATIVE_CAMERA_OK eight snaps keep position; movement follows the rotated view")
    end
    return
  elseif phase == "walk-east" or phase == "walk-north" or phase == "expose" then
    if state.phase == "alarm" then
      drive(context, 0, 0, false)
      assert(state.detection == 1 and state.visible)
      print("RELAY_NATIVE_ALARM_OK exposed player triggers the alarm")
      phase = "alarm"
      alarmFrame = context.frame
      return
    end
    if state.visible and state.detection >= 0.58 and not observed then
      observed = true
      capture("observed", function(data)
        checkVignette(data, true)
      end)
    end
  elseif phase ~= "alarm" then
    assert(
      state.phase ~= "alarm",
      ("stealth route spotted during %s at %.2f, %.2f"):format(phase, feet.x, feet.z)
    )
  end
  if phase == "approach" then
    drive(context, 0, 1, false)
    if context.frame - approachStart == 48 then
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
      pickupFrame = context.frame + 7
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
    if context.frame == alarmFrame + 8 then
      capture("alarm", function(data)
        checkVignette(data, true)
      end)
    elseif context.frame == alarmFrame + 14 then
      tap(context, "r")
      -- Isolate the presentation transition with the fresh room held still.
      local fresh = session.get()
      fresh.step = function() end
      fresh.state.visible = true
      fresh.state.detection = 0.65
      recoveryStart = context.frame
      phase = "recovery"
    end
  elseif phase == "recovery" then
    if context.frame == recoveryStart + 24 then
      state.visible = false
      capture("breaking-sight", function(data)
        checkVignette(data, true)
      end)
    elseif context.frame == recoveryStart + 73 then
      capture("recovered", function(data)
        checkVignette(data, false)
      end)
    elseif context.frame == recoveryStart + 74 then
      tap(context, "r")
      phase = "verified"
    end
  end
end

local function verify()
  assert(phase == "verified" and observed, "replay ended during " .. phase)
  local state = session.get().state
  assert(state.phase == "running" and state.detection == 0 and not state.hasCard)
  print("RELAY_NATIVE_OK both outcomes, warning vignette, recovery, and restart")
end

return { beforeFrame = beforeFrame, verify = verify }
