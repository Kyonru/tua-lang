local game = require("__tua_replay_game")
local stage = "wall"
local entered, exited, struck, jumped = false, false, false, false
local rideOffset, rideStart
local previousY

local function tap(context, key)
  context.key(key, true)
  context.key(key, false)
end

local function drive(context, dx, dy)
  context.key("d", dx > 3)
  context.key("a", dx < -3)
  context.key("s", dy > 3)
  context.key("w", dy < -3)
end

local function beforeFrame(context)
  local snapshot = game.snapshot()
  local player = assert(snapshot.player)
  if stage == "wall" then
    drive(context, 100, 0)
    if player.x >= 215.9 then
      assert(player.x <= 216.000001, "wall must stop the courier")
      print("COLLISION_CAPTURE wall", context.frame)
      stage = "below"
    end
  elseif stage == "below" then
    drive(context, 0, 310 - player.y)
    if math.abs(player.y - 310) < 4 then
      stage = "across"
    end
  elseif stage == "across" then
    drive(context, 320 - player.x, 0)
    if math.abs(player.x - 320) < 4 then
      stage = "above"
    end
  elseif stage == "above" then
    drive(context, 0, 182 - player.y)
    if math.abs(player.y - 182) < 4 then
      stage = "sensor"
    end
  elseif stage == "sensor" then
    drive(context, 520 - player.x, 0)
    if snapshot.sensorActive then
      entered = true
      print("COLLISION_CAPTURE sensor", context.frame)
      stage = "leave"
    end
  elseif stage == "leave" then
    drive(context, 0, 330 - player.y)
    if not snapshot.sensorActive then
      exited = true
    end
    if math.abs(player.y - 330) < 4 then
      stage = "aim"
    end
  elseif stage == "aim" then
    drive(context, 560 - player.x, 0)
    if math.abs(player.x - 560) < 4 then
      drive(context, 0, 0)
      tap(context, "f")
      stage = "hit"
    end
  elseif stage == "hit" and snapshot.targetsHit == 1 then
    struck = true
    tap(context, "2")
    stage = "platform"
  elseif stage == "platform" then
    if snapshot.grounded then
      tap(context, "space")
      drive(context, 100, 0)
      stage = "jump"
    end
  elseif stage == "jump" then
    if player.y < 365 then
      jumped = true
      print("COLLISION_CAPTURE platformer", context.frame)
      tap(context, "f1")
      stage = "land"
    end
  elseif stage == "land" then
    drive(context, 206 - player.x, 0)
    if snapshot.riding then
      drive(context, 0, 0)
      rideOffset = player.x - snapshot.lift.x
      rideStart = snapshot.lift.x
      stage = "ride"
    end
  elseif stage == "ride" then
    assert(snapshot.riding and math.abs(player.x - snapshot.lift.x - rideOffset) < 0.0001)
    if snapshot.lift.x > rideStart + 32 then
      print("COLLISION_CAPTURE riding", context.frame)
      tap(context, "s")
      stage = "drop"
    end
  elseif stage == "drop" and snapshot.grounded and player.y == 410 then
    -- Show the lift path and scanner without the debug bounds.
    tap(context, "f1")
    tap(context, "3")
    stage = "pickup"
  elseif stage == "pickup" then
    assert(snapshot.mode == "lifts" and player.x == 350)
    assert(player.y + player.height <= snapshot.lift.y, "rising lift passed through the courier")
    if snapshot.riding then
      assert(snapshot.lift.y > 275, "missed the first pickup")
      rideOffset = player.x - snapshot.lift.x
      previousY = snapshot.lift.y
      stage = "vertical"
    end
  elseif stage == "vertical" or stage == "diagonal" or stage == "descent" then
    local lift = snapshot.lift
    assert(snapshot.riding and player.y + player.height == lift.y, "lost lift contact")
    assert(math.abs(player.x - lift.x - rideOffset) < 0.0001, "rider drifted sideways")
    if stage == "vertical" then
      assert(lift.x == 300 and lift.y < previousY, "expected vertical ascent")
      if lift.y <= 228 then
        print("COLLISION_CAPTURE vertical", context.frame)
        stage = "diagonal"
      end
    elseif stage == "diagonal" then
      assert(lift.x > 300 and lift.y < previousY, "expected diagonal ascent")
      if lift.x >= 396 then
        assert(snapshot.sensorActive, "diagonal ride missed the scanner")
        print("COLLISION_CAPTURE diagonal", context.frame)
        stage = "descent"
      end
    else
      assert(lift.y > previousY, "expected a descending lift")
      if lift.x == 300 and lift.y >= 234 then
        tap(context, "down")
        stage = "descending drop"
      end
    end
    previousY = lift.y
  elseif stage == "descending drop" then
    assert(not snapshot.riding, "descending lift recaptured the courier")
    if snapshot.grounded then
      assert(snapshot.ground.owner == "shelf" and player.y == 334, "missed the lower ledge")
      print("COLLISION_CAPTURE shelf", context.frame)
      stage = "shelf"
    end
  elseif stage == "shelf" then
    assert(snapshot.ground.owner == "shelf", "one drop skipped two platforms")
    tap(context, "s")
    stage = "floor"
  elseif stage == "floor" and snapshot.grounded then
    assert(snapshot.ground.owner == "floor" and player.y == 410)
    print("COLLISION_CAPTURE floor", context.frame)
    stage = "done"
  end
end

local function verify()
  assert(
    entered and exited and struck and jumped and stage == "done",
    "Collision workshop replay stopped at " .. stage
  )
end

return { beforeFrame = beforeFrame, verify = verify }
