local maps = require("maze")
local layout = require("layout")
local session = require("session")
local phase = "turn"
local currentSeed
local spawn
local path = {}
local stop = 1
local checkedCrouch = false
local sawGuard = false
local alerted = false
local done = false
local sawAlarm = false
local resumeAt = 0

local function capture(name, assertFrame)
  local path = assert(os.getenv("TUA_REPLAY_OUTPUT")) .. "/" .. name .. ".png"
  love.graphics.captureScreenshot(function(data)
    if assertFrame then
      assertFrame(data)
    end
    local file = assert(io.open(path, "wb"))
    file:write(data:encode("png"):getString())
    file:close()
  end)
end

-- The view looks north-east, so screen right is south-east and up is north-east.
local function drive(context, x, z, crouch)
  local right, up = x + z, x - z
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

local function route(run, destination, open)
  local maze = run.layout.maze
  path = maps.route(layout.cell(run.player:shape().feet), destination, function(x, y)
    return maps.open(maze.tiles, x, y) and (open or x ~= maze.gate.x or y ~= maze.gate.y)
  end)
  assert(#path > 0)
  stop = 1
end

local function follow(context, feet, crouch)
  while path[stop] do
    local target = layout.point(path[stop], 0)
    local dx, dz = target.x - feet.x, target.z - feet.z
    if math.abs(dx) > 0.049 or math.abs(dz) > 0.049 then
      if math.abs(dx) >= math.abs(dz) then
        drive(context, dx, 0, crouch)
      else
        drive(context, 0, dz, crouch)
      end
      return false
    end
    stop = stop + 1
  end
  drive(context, 0, 0, crouch)
  return true
end

local function beforeFrame(context)
  local run = session.get()
  local state, maze = run.state, run.layout.maze
  local feet = run.player:shape().feet
  if context.frame == 1 then
    currentSeed = run.seed
    spawn = feet
    assert(maps.same(layout.cell(spawn), maze.start))
    assert(not run.fog.remembers(maze.exit))
    capture("spawn-fog", function(data)
      local x = data:getWidth() - 18 - maps.width * 8 - 12 + (maze.exit.x - 1) * 8 + 3
      local y = 78 + 12 + 24 + (maze.exit.y - 1) * 8 + 3
      local r, g, b = data:getPixel(x, y)
      assert(r < 0.12 and g < 0.12 and b < 0.16, "minimap painted a tile the player had not seen")
    end)
    tap(context, "x")
    return
  end
  if phase == "turn" then
    assert(feet.x == spawn.x and feet.z == spawn.z, "orbit displaced the player")
    if context.frame == 8 then
      capture("orbit")
    elseif context.frame == 20 then
      tap(context, "z")
    elseif context.frame == 36 then
      route(run, maze.key, false)
      phase = "key"
      print("RELAY_NATIVE_ORBIT_OK camera eases without changing the player position")
    end
    return
  end
  if done then
    return
  end
  if phase == "retry" then
    tap(context, "r")
    phase = "reset"
    return
  elseif phase == "reset" then
    assert(run.seed == currentSeed and state.phase == "running" and not state.hasKey)
    assert(maps.same(layout.cell(feet), maze.start) and not run.fog.remembers(maze.exit))
    tap(context, "n")
    tap(context, "n")
    currentSeed = currentSeed + 2
    phase = "regenerated"
    resumeAt = context.frame + 35
    return
  elseif phase == "regenerated" then
    assert(run.seed == currentSeed)
    assert(maps.same(layout.cell(feet), maze.start) and not run.fog.remembers(maze.exit))
    if context.frame < resumeAt then
      return
    end
    sawGuard = false
    checkedCrouch = false
    route(run, maze.key, false)
    phase = "key"
  end
  if run.seed ~= currentSeed then
    assert(phase == "next" and run.seed == currentSeed + 1)
    assert(not state.hasKey and maps.same(layout.cell(feet), maze.start))
    assert(not run.fog.remembers(maze.exit))
    done = true
    capture("next-dungeon")
    print("RELAY_NATIVE_NEXT_OK extraction advances to a new dungeon with fresh fog")
    return
  end

  if state.phase == "alarm" then
    assert(
      not sawAlarm and currentSeed == 71 and state.detection == 1,
      ("unexpected alarm during %s, frame %d"):format(phase, context.frame)
    )
    drive(context, 0, 0, false)
    capture("alarm")
    sawAlarm = true
    phase = "retry"
    print("RELAY_NATIVE_ALARM_OK live guards can raise the alarm and R retries")
    return
  end
  if state.crouched and not checkedCrouch then
    checkedCrouch = true
    assert(run.player:shape().height < 1.0)
  end
  for _, guard in ipairs(run.guards) do
    local cell = layout.cell(guard.body:shape().feet)
    if not sawGuard and run.fog.sees(cell.x, cell.y) then
      sawGuard = true
      capture("guard-in-view")
    end
  end
  if state.detection > 0.3 and not alerted then
    alerted = true
    capture("observed")
  end

  if phase == "key" and state.hasKey then
    assert(run.fog.remembers(maze.key), "collected a key on an unknown tile")
    capture("key-found")
    route(run, maze.approach, false)
    phase = "gate"
  elseif phase == "gate" and follow(context, feet, false) then
    assert(not run.fog.sees(maze.exit.x, maze.exit.y), "closed gate reveals extraction")
    capture("locked-gate")
    tap(context, "e")
    phase = "opening"
    return
  elseif phase == "opening" and state.doorProgress == 1 then
    assert(
      run.fog.sees(2 * maze.gate.x - maze.approach.x, 2 * maze.gate.y - maze.approach.y),
      "open gate failed to refresh FOV"
    )
    capture("open-gate")
    route(run, maze.exit, true)
    phase = "extract"
  end

  if phase == "key" then
    follow(context, feet, true)
  elseif phase == "gate" or phase == "extract" then
    follow(context, feet, false)
    if state.phase == "escaped" then
      assert(checkedCrouch and sawGuard)
      drive(context, 0, 0, false)
      phase = "next"
      capture("extracted")
      print(
        "RELAY_NATIVE_STEALTH_OK crouched, passed live guards, acquired key, opened gate, and extracted"
      )
    end
  end
end

local function verify()
  assert(done and sawAlarm, "replay timed out in phase " .. phase)
end

return { beforeFrame = beforeFrame, verify = verify }
