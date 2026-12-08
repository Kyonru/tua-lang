local scene = require("tuascene3d")
local rot = require("tuarot")
local layouts = require("layout")
local mazes = require("maze")
local room = require("room")
local view = require("view")
local vision = require("vision")

local function p(x, y, z)
  return { x = x, y = y, z = z }
end

local function step(run, count, x, z, crouch, interact)
  for frame = 1, count do
    run.step({
      x = x or 0,
      z = z or 0,
      crouch = crouch or false,
      interact = frame == 1 and interact or false,
    }, 1 / 120)
  end
end

local function box(world, center, size)
  return world:addBox({ center = center, size = size, layer = "cover" })
end

do
  local epsilon = 0.000001
  local cosine45 = math.sqrt(0.5)
  local tilt = math.sin(math.rad(28))
  local orbit = view.create(1080, 760)
  for index = 0, 7 do
    local camera = orbit.camera()
    local center = camera:project(p(0, 0, 0))
    local rightX, rightZ = orbit.movement(1, 0)
    local upX, upZ = orbit.movement(0, 1)
    local right = camera:project(p(rightX, 0, rightZ))
    local up = camera:project(p(upX, 0, upZ))
    assert(right.x > center.x and math.abs(right.y - center.y) < epsilon)
    assert(up.y < center.y and math.abs(up.x - center.x) < epsilon)
    local groundRise = (center.y - up.y) / (right.x - center.x)
    assert(math.abs(groundRise - tilt) < epsilon, "orbit must keep the lower camera tilt")
    assert(math.abs(upX * upX + upZ * upZ - 1) < epsilon, "up must preserve movement speed")
    assert(
      math.abs(rightX * rightX + rightZ * rightZ - 1) < epsilon,
      "right must preserve movement speed"
    )
    orbit.resize(900, 1200)
    local resized = orbit.camera()
    for _, x in ipairs({ -10, 10 }) do
      for _, z in ipairs({ -7, 7 }) do
        local corner = p(x, 2.78, z)
        assert(camera:project(corner).visible, "the camera must frame the room")
        assert(resized:project(corner).visible, "the resized view must frame the room")
      end
    end
    orbit.resize(1080, 760)
    orbit.turn(1)
    orbit.update(1)
    local nextX, nextZ = orbit.movement(0, 1)
    assert(
      math.abs(upX * nextX + upZ * nextZ - cosine45) < epsilon,
      "angle must step by 45 degrees"
    )
    assert(upZ * nextX - upX * nextZ > 0, "camera should rotate in one direction")
  end
  print("Eight fixed 45-degree views frame the room and preserve screen-relative movement")
end

do
  local orbit = view.create(1080, 760)
  local initialX, initialZ = orbit.movement(0, 1)
  local epsilon = 0.000001
  orbit.turn(1)
  orbit.update(0.12)
  local midX, midZ = orbit.movement(0, 1)
  assert(math.abs(midX - math.sin(3 * math.pi / 8)) < epsilon)
  assert(math.abs(midZ - math.cos(3 * math.pi / 8)) < epsilon)
  orbit.resize(900, 1200)
  local camera = orbit.camera()
  local center = camera:project(p(0, 0, 0))
  local up = camera:project(p(midX, 0, midZ))
  assert(up.y < center.y and math.abs(up.x - center.x) < epsilon)
  orbit.turn(-1)
  local reverseX, reverseZ = orbit.movement(0, 1)
  assert(reverseX == midX and reverseZ == midZ, "reversing a turn must keep the current heading")
  orbit.update(0.24)
  local settledX, settledZ = orbit.movement(0, 1)
  assert(settledX == initialX and settledZ == initialZ)
  orbit.turn(1)
  orbit.turn(1)
  orbit.update(0.24)
  local queuedX, queuedZ = orbit.movement(0, 1)
  assert(math.abs(queuedX - 1) < epsilon and math.abs(queuedZ) < epsilon)
  orbit.update(0.24)
  local finalX, finalZ = orbit.movement(0, 1)
  assert(math.abs(initialX * finalX + initialZ * finalZ) < epsilon)
  print("Camera eases through intermediate headings and retains its angle on resize and reversal")
end

do
  local run = room.create(p(-7.4, 0, -2.1), p(4, 0, 4), false)
  step(run, 80, 0, 1)
  local feet = run.player:shape().feet
  assert(feet.z < -1.075 and feet.z > -1.6, "standing body must stop at the rack")
  step(run, 82, 0, 1, true)
  local under = run.player:shape()
  assert(under.feet.z > -0.1 and under.feet.z < 1)
  assert(under.height == room.crouched and run.state.crouched)
  step(run, 1)
  assert(run.state.blockedStanding and run.player:shape().height == room.crouched)
  local after = run.player:shape().feet
  assert(after.y == under.feet.y and after.z == under.feet.z)
  step(run, 150, 0, 1)
  assert(run.player:shape().feet.z > 2 and run.player:shape().height == room.standing)
  assert(not run.state.blockedStanding and run.state.hasCard)
  run.world:release()
  print("Standing is blocked at the rack; crouch passes; stand resumes only past the roof")
end

do
  local world = scene.world()
  local guard =
    world:addCharacter({ feet = p(0, 0, 0), radius = 0.32, height = 1.72, layer = "actors" })
  local player =
    world:addCharacter({ feet = p(0, 0, 5), radius = 0.29, height = 1.70, layer = "actors" })
  local forward = p(0, 0, 1)
  assert(vision.canSee(world, guard, player, forward))
  assert(vision.coverDistance(world, vision.eye(guard), forward) == vision.range)
  assert(not vision.canSee(world, guard, player, p(1, 0, 0)))
  assert(not vision.canSee(world, guard, player, p(0, 0, -1)))
  local occluder = box(world, p(0, 1.2, 3), p(2, 2.4, 0.4))
  assert(not vision.canSee(world, guard, player, forward))
  assert(math.abs(vision.coverDistance(world, vision.eye(guard), forward) - 2.8) < 0.000001)
  world:remove(occluder)
  box(world, p(0, 0.625, 3.5), p(2, 1.25, 0.4))
  assert(vision.coverDistance(world, vision.eye(guard), forward) == vision.range)
  assert(vision.canSee(world, guard, player, forward), "standing head should clear the cover")
  assert(player:tryHeight(room.crouched))
  assert(
    not vision.canSee(world, guard, player, forward),
    "cover should block both crouched samples"
  )
  player:move(p(0, 0, 4), false)
  assert(not vision.canSee(world, guard, player, forward))
  world:release()
  print("Guard sees a clear target in the cone; range, wall, and crouched cover block sight")
end

do
  local run = room.create(p(5.8, 0, -2.7), p(-1, 0, 3), false)
  step(run, 1, 0, 0, false, true)
  assert(not run.state.requestedDoor and run.state.status:find("locked"))
  step(run, 50, 1)
  assert(run.player:shape().feet.x < 6.35 and run.state.phase == "running")
  run.world:release()

  run = room.create(p(-7.4, 0, 3.94), p(9, 0, 6), false)
  step(run, 1)
  assert(run.state.hasCard)
  local sensor =
    run.world:overlapSphere(run.cardPosition, 0.2, { sensors = "only", mask = { keycard = true } })
  assert(#sensor == 0, "keycard sensor should disappear on pickup")
  step(run, 1, 0, 0, false, true)
  assert(not run.state.requestedDoor, "card does not bypass reader range")
  -- Move to the reader through the south service lane.
  step(run, 482, 0, -1, true)
  step(run, 360, 1)
  step(run, 66, 0, 1)
  step(run, 28, 1)
  step(run, 1, 0, 0, false, true)
  assert(run.state.requestedDoor and run.state.doorLift > 0 and run.state.doorLift < room.standing)
  step(run, 23, 1)
  assert(run.player:shape().feet.x < 6.4, "partially lifted door still blocks standing")
  step(run, 120, 1)
  assert(run.state.phase == "escaped" and run.state.doorLift == room.openHeight)
  run.world:release()
  print(
    "Door stays locked without the card; pickup and reader open the same collider for extraction"
  )
end

do
  local run = room.create(p(0, 0, 0), p(0, 0, 2), false)
  step(run, 42)
  assert(run.state.visible and run.state.phase == "running" and run.state.detection > 0.35)
  local wall = box(run.world, p(0, 1, 1), p(1.8, 2, 0.2))
  step(run, 48)
  assert(not run.state.visible and run.state.detection == 0 and run.state.phase == "running")
  run.world:remove(wall)
  step(run, 100)
  assert(run.state.phase == "alarm" and run.state.detection == 1)
  local before = run.player:shape().feet
  step(run, 60, 1, 0, true, true)
  local after = run.player:shape().feet
  assert(after.x == before.x and after.z == before.z and run.state.phase == "alarm")
  run.world:release()
  print("Suspicion builds and decays; sustained exposure latches the alarm and freezes the run")
end

do
  local run = room.create()
  local reachedWest = false
  local completedLap = false
  for _ = 1, 1760 do
    step(run, 1)
    local feet = run.guard:shape().feet
    reachedWest = reachedWest or feet.x < -1.9
    completedLap = completedLap or (reachedWest and feet.x > 3.9 and feet.z > 3.5)
  end
  assert(run.state.phase == "running" and completedLap, "guard should complete its patrol")
  run.world:release()
  print("The guard completes its patrol while the player waits in the service bay")
end

do
  local function describe(layout)
    local parts = {}
    for _, prop in ipairs(layout.props) do
      local center, size = prop.center, prop.size
      parts[#parts + 1] =
        table.concat({ prop.kind, center.x, center.y, center.z, size.x, size.y, size.z }, ",")
    end
    for _, point in ipairs(layout.patrol) do
      parts[#parts + 1] = table.concat({ point.x, point.y, point.z }, ",")
    end
    return table.concat(parts, "/")
  end

  local function walkTo(run, x, z, crouch)
    local dt = 1 / 120
    local speed = crouch and 2.25 or 4.35
    for _ = 1, 1200 do
      local feet = run.player:shape().feet
      local dx, dz = x - feet.x, z - feet.z
      local distance = math.sqrt(dx * dx + dz * dz)
      if distance < 0.03 or run.state.phase == "escaped" then
        return
      end
      assert(
        run.state.phase == "running",
        ("spotted on generated seed %d at %.2f, %.2f"):format(run.seed, feet.x, feet.z)
      )
      local scale = math.min(1 / distance, 1 / (speed * dt))
      step(run, 1, dx * scale, dz * scale, crouch)
    end
    error(("generated seed %d has a blocked route to %.2f, %.2f"):format(run.seed, x, z))
  end

  local seen = {}
  local cover = { mask = { cover = true } }
  local seeds = { 1, 2, 2147483646 }
  for index = 1, 48 do
    seeds[#seeds + 1] = index * 104729
  end
  for _, seed in ipairs(seeds) do
    local layout = layouts.create(seed)
    local signature = describe(layout)
    assert(
      signature == describe(layouts.create(seed)),
      "the layout should repeat for the same seed"
    )
    assert(not seen[signature], "the next seed should have a distinct layout")
    seen[signature] = true

    local uncut =
      rot.Map.generate(mazes.width, mazes.height, "sidewinder", rot.Rng.stream(seed, "relay-maze"))
    local cleared = mazes.create(seed, 2, mazes.height - 3)
    local removed, remaining = 0, 0
    for row = 1, mazes.height do
      for column = 1, mazes.width do
        if mazes.inPlaza(column, row) then
          assert(cleared.grid:get(column, row), "the plaza must be open")
          if not uncut:get(column, row) then
            removed = removed + 1
          end
        elseif not cleared.grid:get(column, row) then
          remaining = remaining + 1
        end
      end
    end
    assert(removed > 0 and remaining > 0, "the plaza should remove maze walls only in the middle")
    assert(rot.Path.astar(cleared.grid, 1, 2, mazes.plaza.left, mazes.plaza.front))

    local run = room.create(nil, nil, true, seed)
    local guard = run.guard:shape()
    for _, stop in ipairs(layout.patrol) do
      local delta = p(stop.x - guard.feet.x, 0, stop.z - guard.feet.z)
      assert(not run.world:sweepCapsule(guard, delta, cover), "the patrol link needs clearance")
      guard.feet = stop
    end
    local rack = layout.rack
    local toRack = p(0, 0, rack.z - layout.spawn.z)
    assert(run.world:sweepCapsule(run.player:shape(), toRack, cover))
    walkTo(run, rack.x, rack.z, true)
    step(run, 1)
    assert(run.state.blockedStanding)
    walkTo(run, layout.cardApproach.x, layout.cardApproach.z, true)
    assert(run.state.hasCard, "the courier must be able to reach the card")
    walkTo(run, layout.serviceEntry.x, layout.cardApproach.z, true)
    walkTo(run, layout.serviceEntry.x, layout.serviceEntry.z, true)
    for _, waypoint in ipairs(layout.mazeRoute) do
      walkTo(run, waypoint.x, waypoint.z, false)
    end
    local readerX = layout.door.x - 0.68
    walkTo(run, readerX, layout.door.z, false)
    step(run, 1, 0, 0, false, true)
    assert(run.state.requestedDoor, "the reader must be reachable from the service lane")
    step(run, 72)
    walkTo(run, layout.exit.x, layout.exit.z, false)
    assert(run.state.phase == "escaped", "the generated layout must allow extraction")
    run.world:release()
  end
  local summary = "%d seeded mazes open a plaza and allow extraction with the guard active"
  print(summary:format(#seeds))
end

do
  local session = require("session")
  local still = { x = 0, z = 0, crouch = false, interact = false }
  session.reset(2)
  local finished = session.get()
  finished.state.phase = "escaped"
  assert(not session.update(still, 0.79) and session.get() == finished)
  assert(session.update(still, 0.02))
  local nextRoom = session.get()
  assert(nextRoom.seed == 3 and nextRoom.state.phase == "running")
  assert(not session.update(still, 1) and session.get() == nextRoom)
  nextRoom.state.phase = "alarm"
  assert(not session.update(still, 1) and session.get() == nextRoom)
  nextRoom.world:release()
  print("Extraction advances once after the delay; the alarm leaves the room in place")
end
