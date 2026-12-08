local session = require("session")
local phase = "approach"
local riderOffset
local boardZ
local jetpackPhase = "start"
local ignitionTime
local touchdownTime
local releasedFuel

local function steer(run, capture)
  local feet, state = run.feet(), run.state
  local x, z, jump = 0, 0, false
  if phase == "approach" then
    z = 1
    if feet.z >= 2.25 then
      jump = true
      phase = "first-jump"
    end
  elseif phase == "first-jump" then
    assert(not state.grounded and feet.y > 0.05, "jump must lift off the start deck")
    assert(state.rising)
    capture("first-jump")
    z = 1
    phase = "step"
  elseif phase == "step" then
    z = 1
    if feet.z >= 7.1 then
      assert(
        state.groundLayer == "step" and feet.y >= 0.59,
        "first jump must land on the raised deck"
      )
      jump = true
      phase = "checkpoint"
    end
  elseif phase == "checkpoint" then
    z = 1
    if state.checkpoint then
      assert(state.groundLayer == "checkpoint" and feet.y >= 1.29)
      capture("checkpoint")
      phase = "fall"
    end
  elseif phase == "fall" then
    if state.retries == 0 then
      x = -1
    else
      assert(
        state.checkpoint and state.groundLayer == "checkpoint",
        "fall must respawn at checkpoint"
      )
      assert(math.abs(feet.x + 0.7) < 0.12 and math.abs(feet.z - 10.3) < 0.02)
      print("WINDWARD_JUMPS_OK both raised decks and checkpoint respawn")
      phase = "align"
    end
  elseif phase == "align" then
    if feet.x < -0.51 then
      x = 1
    elseif feet.z < 12.15 then
      z = 1
    elseif state.dock ~= "near" then
      phase = "await-ferry"
    end
  elseif phase == "await-ferry" then
    if state.dock == "near" then
      z, jump = 1, true
      phase = "board"
    end
  elseif phase == "board" then
    z = feet.z < 14.65 and 1 or 0
    if state.onFerry then
      assert(state.groundLayer == "ferry" and state.dock == "near")
      riderOffset, boardZ = feet.z - state.ferryZ, feet.z
      z = 0
      phase = "ride"
    end
  elseif phase == "ride" then
    assert(state.onFerry, "the ferry must carry a stationary rider")
    assert(
      math.abs(feet.z - state.ferryZ - riderOffset) < 0.015,
      "feet must retain their ferry offset"
    )
    if state.dock == "far" then
      assert(feet.z - boardZ > 6.9)
      print("WINDWARD_FERRY_OK carried a stationary rider to the far dock")
      capture("far-dock")
      z, jump = 1, true
      phase = "leave-ferry"
    end
  elseif phase == "leave-ferry" then
    assert(not state.onFerry and not state.grounded, "jump must detach from the ferry")
    z = 1
    phase = "far-landing"
  elseif phase == "far-landing" then
    z = 1
    if feet.z >= 27.05 then
      assert(state.crossed and state.groundLayer == "landing")
      jump = true
      phase = "summit"
    end
  elseif phase == "summit" then
    z = feet.z < 30.95 and 1 or 0
    if state.finished then
      assert(state.retries == 1 and state.groundLayer == "finish")
      z = 0
      capture("summit")
      print("WINDWARD_FINISH_OK reached the summit with one retry")
      phase = "finished"
    end
  end
  return x, z, jump
end

local function verify()
  assert(phase == "finished", "replay ended during " .. phase)
  assert(jetpackPhase == "verified", "jetpack replay ended during " .. jetpackPhase)
end

local function fly(run, capture)
  local state = run.state
  if jetpackPhase == "start" then
    assert(state.grounded and state.fuel == 1)
    jetpackPhase = "hold"
    return true
  elseif jetpackPhase == "hold" then
    if state.boosting then
      assert(state.seconds >= 0.18 and state.seconds <= 0.22, "boost follows a short hold")
      ignitionTime = state.seconds
      jetpackPhase = "trail"
    else
      assert(state.fuel == 1, "charging the boost must not consume fuel")
    end
    return true
  elseif jetpackPhase == "trail" then
    assert(state.boosting and state.fuel < 1 and not state.grounded)
    if state.seconds - ignitionTime >= 0.24 then
      capture("jetpack-exhaust")
      jetpackPhase = "burn"
    end
    return true
  elseif jetpackPhase == "burn" then
    if not state.boosting then
      assert(state.fuel < 0.001 and run.feet().y > 2, "boost lifts higher and shuts off when empty")
      jetpackPhase = "empty"
    end
    return true
  elseif jetpackPhase == "empty" then
    assert(not state.boosting)
    if state.grounded then
      assert(
        state.groundLayer == "start" and state.fuel < 0.03,
        "land back at the launch point with an empty tank"
      )
      touchdownTime = state.seconds
      jetpackPhase = "refill"
    else
      assert(state.fuel < 0.001, "an empty pack must stay empty in the air")
    end
  elseif jetpackPhase == "refill" then
    assert(state.grounded and not state.boosting, "standing on a platform refills the pack")
    local elapsed = state.seconds - touchdownTime
    if elapsed < 1.90 then
      assert(state.fuel < 0.98, "fuel should refill gradually")
    elseif elapsed >= 2 then
      assert(state.fuel == 1)
      jetpackPhase = "release-early"
      print("WINDWARD_JETPACK_REFILL_OK air boost, fuel exhaustion, and two-second grounded refill")
      return true
    end
  elseif jetpackPhase == "release-early" then
    if state.boosting then
      releasedFuel = state.fuel
      jetpackPhase = "released"
    else
      return true
    end
  elseif jetpackPhase == "released" then
    assert(not state.grounded and not state.boosting and state.fuel == releasedFuel)
    assert(state.fuel > 0, "releasing Space must preserve unused fuel")
    jetpackPhase = "verified"
    print("WINDWARD_JETPACK_RELEASE_OK releasing Space cuts thrust and preserves fuel")
  end
  return false
end

if not love then
  for _ = 1, 1200 do
    local run = session.get()
    local x, z, jump = steer(run, function() end)
    run.step({ x = x, z = z, jump = jump, holdJump = false }, 1 / 120)
    run.step({ x = x, z = z, jump = false, holdJump = false }, 1 / 120)
  end
  session.restart()
  local held = false
  for _ = 1, 300 do
    local run = session.get()
    local nextHeld = fly(run, function() end)
    run.step({ x = 0, z = 0, jump = nextHeld and not held, holdJump = nextHeld }, 1 / 120)
    run.step({ x = 0, z = 0, jump = false, holdJump = nextHeld }, 1 / 120)
    held = nextHeld
  end
  verify()
  return
end

local function capture(name)
  local path = assert(os.getenv("TUA_REPLAY_OUTPUT")) .. "/" .. name .. ".png"
  love.graphics.captureScreenshot(function(data)
    local file = assert(io.open(path, "wb"))
    file:write(data:encode("png"):getString())
    file:close()
  end)
end

local restarted = false

local function beforeFrame(context)
  if context.frame == 1 then
    capture("start")
  elseif phase == "finished" then
    if not restarted then
      context.key("r", true)
      context.key("r", false)
      local state = session.get().state
      assert(
        not state.finished and not state.checkpoint and state.retries == 0 and state.seconds == 0
      )
      restarted = true
      print("WINDWARD_RESTART_OK R starts a fresh run after reaching the summit")
    else
      context.key("space", fly(session.get(), capture))
    end
    return
  end
  local x, z, jump = steer(session.get(), capture)
  context.key("d", x > 0)
  context.key("a", x < 0)
  context.key("w", z > 0)
  if jump then
    context.key("space", true)
    context.key("space", false)
  end
end

local function verifyDesktop()
  verify()
  assert(restarted, "desktop replay must restart the completed run")
end

return { beforeFrame = beforeFrame, verify = verifyDesktop }
