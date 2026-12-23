local maps = require("maze")
local layout = require("layout")
local exploration = require("exploration")
local room = require("room")
local session = require("session")
local vision = require("vision")
local Scene3D = require("tuascene3d")
local DT = 1 / 120

local function at(run)
  return layout.cell(run.player:shape().feet)
end

local function fixtureSignature(maze)
  local rows = {}
  for x = 1, maps.width do
    rows[x] = table.concat(maze.tiles[x])
  end
  for _, loc in ipairs({ maze.start, maze.key, maze.gate, maze.exit }) do
    rows[#rows + 1] = ("%d,%d"):format(loc.x, loc.y)
  end
  return table.concat(rows, "/")
end

local function canWalk(maze, locked)
  return function(x, y)
    return maps.open(maze.tiles, x, y) and (not locked or x ~= maze.gate.x or y ~= maze.gate.y)
  end
end

local function step(run, x, z, crouch, interact)
  run.step({ x = x, z = z, crouch = crouch or false, interact = interact or false }, DT)
end

local function walk(run, target, crouch)
  local point = layout.point(target, 0)
  for _ = 1, 128 do
    local feet = run.player:shape().feet
    local dx, dz = point.x - feet.x, point.z - feet.z
    local d = math.sqrt(dx * dx + dz * dz)
    if d < 0.008 then
      return
    end
    local speed = (crouch and 2.52 or 4.40) * DT
    step(run, dx / math.max(speed, d), dz / math.max(speed, d), crouch)
  end
  error(
    ("could not reach %d,%d in seed %d, phase %s"):format(
      target.x,
      target.y,
      run.seed,
      run.state.phase
    )
  )
end

local seen = {}
for seed = 0, 99 do
  local maze = maps.create(seed)
  local signature = fixtureSignature(maze)
  seen[signature] = true
  assert(signature == fixtureSignature(maps.create(seed)), "retry changed the generated maze")
  local keyId = maps.owner(maze.owners, maze.key.x, maze.key.y)
  assert(keyId > 0 and keyId ~= maze.startRoom and keyId ~= maze.exitRoom)
  assert(maze.startRoom ~= maze.exitRoom)
  assert(#maps.route(maze.start, maze.key, canWalk(maze, true)) > 1)
  assert(#maps.route(maze.key, maze.approach, canWalk(maze, true)) > 1)
  assert(
    #maps.route(maze.start, maze.exit, canWalk(maze, true)) == 0,
    "bypass around the locked gate"
  )
  assert(#maps.route(maze.approach, maze.exit, canWalk(maze, false)) > 1)

  local fog = exploration.create(maze)
  fog.update(maze.start, false)
  assert(fog.sees(maze.start.x, maze.start.y) and fog.remembers(maze.start))
  local unknown = 0
  for x = 1, maps.width do
    for y = 1, maps.height do
      if maps.open(maze.tiles, x, y) and not fog.remembers({ x = x, y = y }) then
        unknown = unknown + 1
      end
    end
  end
  assert(unknown > 12, "spawn exposed too much of the map")
  local insideX, insideY = 2 * maze.gate.x - maze.approach.x, 2 * maze.gate.y - maze.approach.y
  fog.update(maze.approach, false)
  assert(
    fog.sees(maze.gate.x, maze.gate.y) and not fog.sees(insideX, insideY),
    "locked gate leaked visibility"
  )
  fog.update(maze.gate, false)
  assert(
    not fog.sees(insideX, insideY),
    "standing against the near half of the gate leaked visibility"
  )
  fog.update(maze.approach, true)
  assert(fog.sees(insideX, insideY), "opening the gate did not reveal the interior")
  fog.update(maze.start, false)
  assert(
    not fog.sees(insideX, insideY) and fog.remembers({ x = insideX, y = insideY }),
    "explored tiles should stay remembered"
  )
end
local patterns = 0
for _ in pairs(seen) do
  patterns = patterns + 1
end
assert(patterns >= 88)
print(
  ("RELAY_LAYOUT_OK 100 seeds, %d layouts, reachable key and locked extraction"):format(patterns)
)
print("RELAY_FOG_OK walls and gate hide unknown tiles, explored tiles persist out of sight")

for _, seed in ipairs({ 0, 3, 71, 614, 81821 }) do
  local run = room.create(seed)
  local maze = run.layout.maze
  for _, guard in ipairs(run.guards) do
    local visits, checkpoints, corridors = {}, {}, 0
    for _ = 1, 60 * 160 do
      guard.update(1 / 60)
      local feet = guard.body:shape().feet
      local cell = layout.cell(feet)
      local id = maps.owner(maze.owners, cell.x, cell.y)
      assert(id ~= maze.startRoom and id ~= maze.exitRoom)
      assert(maps.open(maze.tiles, cell.x, cell.y))
      if id ~= 0 then
        visits[id] = true
        checkpoints[id] = checkpoints[id] or {}
        checkpoints[id][cell.x + cell.y * maps.width] = true
      else
        corridors = corridors + 1
      end
    end
    assert(corridors > 50)
    for _, site in ipairs(maze.patrol) do
      assert(visits[site.id], "guard stalled before a patrol room")
      local unique = 0
      for _ in pairs(checkpoints[site.id]) do
        unique = unique + 1
      end
      assert(unique >= 4, "guard left without sweeping the room")
    end
  end
  run.world:release()
end
print("RELAY_PATROL_OK both guards cross corridors and inspect every assigned room on five layouts")

do
  local world = Scene3D.world()
  local guard = world:addCharacter({ feet = { x = 0, y = 0, z = 0 }, radius = 0.30, height = 1.72 })
  local player = world:addCharacter({ feet = { x = 0, y = 0, z = 6 }, radius = 0.29, height = 1.7 })
  local heading = { x = 0, y = 0, z = 1 }
  assert(vision.canSee(world, guard, player, heading, false))
  assert(
    not vision.canSee(world, guard, player, heading, true),
    "crouch should shorten detection range"
  )
  world:addBox({
    center = { x = 0, y = 1, z = 3 },
    size = { x = 2, y = 2, z = 0.26 },
    layer = "cover",
  })
  assert(not vision.canSee(world, guard, player, heading, false), "vision ray crossed a wall")
  world:release()
end

local function controls(run)
  local maze = run.layout.maze
  -- Keep this objective test independent of patrol timing. Patrol and vision have their own checks.
  for _, guard in ipairs(run.guards) do
    run.world:remove(guard.body)
  end
  for i = #run.guards, 1, -1 do
    run.guards[i] = nil
  end
  for _, cell in ipairs(maps.route(maze.start, maze.approach, canWalk(maze, true))) do
    walk(run, cell, true)
  end
  assert(run.state.crouched and run.player:shape().height == room.crouched)
  step(run, 0, 0, false, true)
  assert(not run.state.requestedDoor and run.state.status:find("locked"))
  local dx, dz = maze.gate.x - maze.approach.x, maze.gate.y - maze.approach.y
  for _ = 1, 100 do
    step(run, dx, dz)
  end
  assert(not run.fog.sees(maze.exit.x, maze.exit.y))
  local feet = run.player:shape().feet
  local center = layout.point(maze.gate, 0)
  assert(
    (center.x - feet.x) * dx + (center.z - feet.z) * dz >= 0.38,
    "closed gate failed to stop player"
  )
  walk(run, maze.approach)
  for _, cell in ipairs(maps.route(at(run), maze.key, canWalk(maze, true))) do
    walk(run, cell)
  end
  assert(run.state.hasKey)
  for _, cell in ipairs(maps.route(at(run), maze.approach, canWalk(maze, true))) do
    walk(run, cell)
  end
  step(run, 0, 0, false, true)
  assert(run.state.requestedDoor)
  for _ = 1, 120 do
    step(run, 0, 0)
  end
  assert(run.state.doorProgress == 1)
  assert(run.fog.sees(2 * maze.gate.x - maze.approach.x, 2 * maze.gate.y - maze.approach.y))
  for _, cell in ipairs(maps.route(at(run), maze.exit, canWalk(maze, false))) do
    if run.state.phase == "escaped" then
      break
    end
    local point = layout.point(cell, 0)
    local current = run.player:shape().feet
    local x, z = point.x - current.x, point.z - current.z
    for _ = 1, math.ceil(layout.tile / (4.4 * DT)) do
      step(run, x, z)
    end
  end
  assert(run.state.phase == "escaped")
end

for _, seed in ipairs({ 5, 71, 614 }) do
  session.reset(seed)
  controls(session.get())
  local advanced = false
  for _ = 1, 120 do
    if session.update({ x = 0, z = 0, crouch = false, interact = false }, DT) then
      advanced = true
      break
    end
  end
  assert(advanced and session.get().seed == seed + 1)
  assert(not session.get().state.hasKey)
end
print(
  "RELAY_OBJECTIVES_OK crouch, wall vision, key, locked gate, extraction and automatic progression"
)
session.get().world:release()
