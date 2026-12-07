local scene = require("tuascene3d")
local room = require("room")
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
  assert(not vision.canSee(world, guard, player, p(1, 0, 0)))
  assert(not vision.canSee(world, guard, player, p(0, 0, -1)))
  local occluder = box(world, p(0, 1.2, 3), p(2, 2.4, 0.4))
  assert(not vision.canSee(world, guard, player, forward))
  world:remove(occluder)
  box(world, p(0, 0.625, 3.5), p(2, 1.25, 0.4))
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
