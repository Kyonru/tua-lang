local layouts = require("layout")
local session = require("session")
local phase = "camera"
local spawnFeet
local turnFeet
local approachStart
local alarmFrame
local pickupFrame
local observed = false
local recoveryStart
local generatedCardZ
local generatedLayout
local generatedRoute
local generatedLeg = 1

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
  if context.frame == 1 then
    session.reset(0)
    tap(context, "r")
  end
  local run = session.get()
  local state = run.state
  local feet = run.player:shape().feet
  if pickupFrame == context.frame then
    capture("keycard-sparks")
  end
  if phase == "camera" then
    spawnFeet = spawnFeet or feet
    if context.frame <= 8 then
      assert(
        feet.x == spawnFeet.x and feet.z == spawnFeet.z,
        "rotation must leave the player in place"
      )
      if context.frame == 1 then
        capture("camera-diagonal")
      elseif context.frame == 2 then
        tap(context, "x")
      elseif context.frame == 8 then
        capture("camera-mid-turn")
        context.key("w", true)
      end
    elseif context.frame == 9 then
      local dx, dz = feet.x - spawnFeet.x, feet.z - spawnFeet.z
      assert(dx > dz and dz > 0, "W should follow the interpolated heading during the turn")
      context.key("w", false)
      turnFeet = feet
    elseif context.frame == 18 then
      capture("camera-axis")
      context.key("w", true)
    elseif context.frame == 19 then
      assert(
        math.abs(feet.z - turnFeet.z) < 0.000001 and feet.x > turnFeet.x,
        "W should follow the final heading after the turn"
      )
      context.key("w", false)
      tap(context, "z")
    elseif context.frame == 36 then
      tap(context, "r")
      drive(context, 0, 1, false)
      approachStart = context.frame - 1
      phase = "approach"
      print("RELAY_NATIVE_CAMERA_OK turns keep position; movement follows the easing view")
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
      phase = "generate"
    end
  elseif phase == "generate" then
    tap(context, "n")
    local first = session.get()
    assert(first.seed == 1 and not first.state.hasCard)
    generatedCardZ = first.cardPosition.z
    tap(context, "r")
    local retry = session.get()
    assert(retry.seed == first.seed and retry.cardPosition.z == generatedCardZ)
    capture("generated-room-1")
    phase = "generate-again"
  elseif phase == "generate-again" then
    tap(context, "n")
    local second = session.get()
    assert(second.seed == 2 and second.cardPosition.z ~= generatedCardZ)
    capture("generated-room-2")
    print("RELAY_NATIVE_LAYOUT_OK new room changes the layout; retry keeps the seed")
    generatedLayout = layouts.create(second.seed)
    generatedRoute = {
      { axis = "z", target = generatedLayout.cardApproach.z, crouch = true },
      { axis = "x", target = generatedLayout.serviceEntry.x, crouch = true },
      { axis = "z", target = generatedLayout.serviceEntry.z, crouch = true },
    }
    local previous = generatedLayout.serviceEntry
    for _, waypoint in ipairs(generatedLayout.mazeRoute) do
      if waypoint.x ~= previous.x then
        table.insert(generatedRoute, { axis = "x", target = waypoint.x })
      elseif waypoint.z ~= previous.z then
        table.insert(generatedRoute, { axis = "z", target = waypoint.z })
      end
      previous = waypoint
    end
    table.insert(generatedRoute, { axis = "x", target = generatedLayout.door.x - 0.68 })
    phase = "generated-route"
  elseif phase == "generated-route" then
    local leg = generatedRoute[generatedLeg]
    local delta = leg.target - feet[leg.axis]
    local tolerance = leg.crouch and 0.028 or 0.055
    if math.abs(delta) <= tolerance then
      drive(context, 0, 0, leg.crouch == true)
      if generatedLeg == #generatedRoute then
        assert(state.hasCard, "the generated room's card should be accessible")
        tap(context, "e")
        phase = "generated-door"
      else
        generatedLeg = generatedLeg + 1
      end
    else
      local direction = delta > 0 and 1 or -1
      drive(
        context,
        leg.axis == "x" and direction or 0,
        leg.axis == "z" and direction or 0,
        leg.crouch == true
      )
    end
  elseif phase == "generated-door" then
    assert(state.requestedDoor, state.status)
    if state.doorLift >= 2.2 then
      drive(context, generatedLayout.exit.x > feet.x and 1 or -1, 0, false)
    end
    if state.phase == "escaped" then
      drive(context, 0, 0, false)
      capture("generated-extraction")
      print("RELAY_NATIVE_GENERATED_ESCAPE_OK collected the card and escaped a generated room")
      phase = "generated-advance"
    end
  elseif phase == "generated-advance" and run.seed ~= 2 then
    assert(run.seed == 3 and state.phase == "running" and not state.hasCard and state.doorLift == 0)
    capture("next-room")
    print("RELAY_NATIVE_ADVANCE_OK extraction loaded the next room without a keypress")
    phase = "verified"
  end
end

local function verify()
  assert(phase == "verified" and observed, "replay ended during " .. phase)
  local state = session.get().state
  assert(state.phase == "running" and state.detection == 0 and not state.hasCard)
  print("RELAY_NATIVE_OK both outcomes, warning vignette, recovery, and restart")
end

return { beforeFrame = beforeFrame, verify = verify }
