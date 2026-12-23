local rules = require("yard")
local spatial = require("spatial")
local view = require("view")
local point = spatial.point

local function box(yard, x, y, z, sx, sy, sz)
  return yard.world:addBox({ center = point(x, y, z), size = point(sx, sy, sz) })
end

local function floor(yard)
  yard.world:addPlane({ center = point(0, 0, 0), width = 30, depth = 30, collisionSide = "front" })
end

local function start(z)
  return rules.createBall(point(0, rules.startRadius + 0.002, z or 0))
end

local function clear(yard, ball)
  assert(#yard.world:overlapSphere(ball.center, ball.radius) == 0, "ball is embedded")
  assert(ball.exhausted == 0, "sphere movement exhausted its contact budget")
end

do
  local from = rules.createBall(point(0, 0.52, 0))
  local to = rules.createBall(point(2, 0.52, 4))
  to.rotation = { w = 0, x = 0, y = -1, z = 0 }
  local between = view.interpolate(from, to, 0.5)
  assert(between.center.x == 1 and between.center.y == 0.52 and between.center.z == 2)
  local direction = spatial.rotate(between.rotation, point(1, 0, 0))
  assert(math.abs(direction.x) < 0.000001 and math.abs(direction.z - 1) < 0.000001)
  assert(
    from.center.x == 0 and to.center.x == 2,
    "render interpolation must leave physics poses intact"
  )
  print("Render interpolation blends position and rotation without changing physics poses")
end

do
  local yard = rules.empty()
  floor(yard)
  box(yard, 3, 1.5, 0, 0.05, 3, 8)
  local ball = start()
  ball.velocity = point(30, 0, 0)
  yard.move(ball, 0.12)
  assert(ball.bounces == 1 and ball.velocity.x < 0 and ball.center.x < 2.3)
  clear(yard, ball)
  yard.world:release()
  print("Thin wall stops and reflects a boosted sweep")
end

do
  local yard = rules.empty()
  floor(yard)
  local crate = yard.placeScrap(point(3, 0, 0), 1, 2)
  local ball = start()
  ball.velocity = point(12, 0, 0)
  yard.move(ball, 0.3)
  assert(ball.bounces == 1 and #ball.cargo == 0, "oversized crate should deflect the ball")
  local ray = { origin = point(0, 0.5, 0), direction = point(1, 0, 0) }
  assert(yard.world:raycast(ray, 5).instance == crate)

  yard.placeScrap(point(1, 0, -2), 0.68, 1)
  yard.placeScrap(point(2, 0, -2), 0.68, 1)
  ball.center = point(0, ball.center.y, -2)
  ball.velocity = point(12, 0, 0)
  yard.move(ball, 0.22)
  assert(#ball.cargo == 2)
  ball.center = point(0, ball.center.y, 0)
  ball.velocity = point(12, 0, 0)
  yard.move(ball, 0.3)
  assert(#ball.cargo == 3 and yard.scrap[1] == nil)
  assert(not yard.world:raycast(ray, 5))
  clear(yard, ball)
  yard.world:release()
  print("Same crate blocks early, then is collected and removed from queries")
end

do
  local yard = rules.empty()
  floor(yard)
  box(yard, 0.685, 1.5, 0, 0.05, 3, 4)
  box(yard, 0, 1.5, -0.69, 3, 3, 0.2)
  local scrap = yard.placeScrap(point(0.39, 0, 0.76), 0.5, 1)
  local ball = start()
  ball.velocity = point(15, 0, 0)
  assert(
    not yard.world:sweepSphere(ball.center, ball.radius, point(0.125, 0, 0), { ignore = scrap })
  )
  yard.step(ball, point(1, 0, 0), true, 1 / 120)
  assert(#ball.cargo == 1 and ball.bounces == 1 and ball.velocity.x < 0)
  assert(ball.center.x + ball.radius < 0.66)
  clear(yard, ball)
  yard.world:release()
  print("Corner pickup and new-radius rebound both happen in one production boost tick")
end

local function corner(sideClearance)
  local yard = rules.empty()
  floor(yard)
  box(yard, 2.925, 1.5, 0, 0.05, 3, 4)
  box(yard, 1.5, 1.5, sideClearance + 0.1, 3, 3, 0.2)
  local scrap = yard.placeScrap(point(2.2, 0, 0), 0.55, 1)
  return yard, scrap
end

do
  local yard, scrap = corner(0.59)
  local ball = start()
  ball.velocity = point(24, 0, 0)
  local distance = 2.355
  assert(
    not yard.world:sweepSphere(ball.center, ball.radius, point(distance, 0, 0), { ignore = scrap })
  )
  yard.move(ball, distance / ball.velocity.x)
  assert(#ball.cargo == 1 and ball.radius > 0.56 and yard.scrap[1] == nil)
  assert(ball.bounces == 1 and ball.velocity.x < 0, "remaining travel must sweep at the new radius")
  assert(ball.center.x + ball.radius < 2.9)
  clear(yard, ball)
  yard.world:release()
  print("Tight corner collects at speed, then re-sweeps the same step at the grown radius")
end

do
  for _, overhead in ipairs({ false, true }) do
    local yard = corner(overhead and 0.59 or 0.54)
    if overhead then
      box(yard, 1.6, 1.17, 0, 3, 0.2, 3)
    end
    local ball = start()
    ball.velocity = point(24, 0, 0)
    yard.move(ball, 2.355 / ball.velocity.x)
    assert(#ball.cargo == 0 and ball.deferred == 1 and ball.radius == rules.startRadius)
    assert(yard.scrap[1] ~= nil, "failed growth should leave the scrap in the yard")
    clear(yard, ball)
    if not overhead then
      ball.center = point(0, ball.center.y, -0.22)
      ball.velocity = point(24, 0, 0)
      yard.move(ball, 2.355 / ball.velocity.x)
      assert(
        #ball.cargo == 1 and yard.scrap[1] == nil,
        "a clear approach should collect the same scrap"
      )
      clear(yard, ball)
    end
    yard.world:release()
  end
  print("Side wall and low beam defer growth without penetration or lost scrap")
end

do
  local yard = rules.empty()
  floor(yard)
  yard.placeScrap(point(1.2, 0, 0), 0.55, 1)
  local ball = start()
  ball.velocity = point(5, 0, 0)
  yard.move(ball, 0.2)
  local cargo = assert(ball.cargo[1])
  local first = view.attachmentPose(ball, cargo)
  ball.velocity = point(0, 0, 4)
  yard.move(ball, 0.17)
  local second = view.attachmentPose(ball, cargo)
  local offset = spatial.add(second.position, spatial.scale(ball.center, -1))
  local radius = math.sqrt(spatial.dot(offset, offset)) + math.sqrt(3) * second.scale.x / 2
  assert(math.abs(radius - ball.radius) < 0.000001)
  assert(first.pitch ~= second.pitch or first.yaw ~= second.yaw or first.roll ~= second.roll)
  local unblocked, clipped = view.follow(yard.world, ball, 0)
  assert(not clipped)
  box(yard, ball.center.x, 2.2, ball.center.z - 2.1, 4, 4.4, 0.16)
  local eye
  eye, clipped = view.follow(yard.world, ball, 0)
  assert(clipped and eye.z > unblocked.z and eye.z - view.cameraRadius > ball.center.z - 2.02)
  assert(#yard.world:overlapSphere(eye, view.cameraRadius) == 0)
  box(yard, ball.center.x, 1.1, ball.center.z - 0.81, 3, 2.2, 0.12)
  local overhead
  overhead, clipped = view.follow(yard.world, ball, 0)
  assert(clipped and overhead.y > ball.center.y + 2, "a close wall needs the steeper camera")
  assert(#yard.world:overlapSphere(overhead, view.cameraRadius) == 0)
  clear(yard, ball)
  yard.world:release()
  print("Cargo rolls with the ball inside its shell; the grown follow camera retracts at a wall")
end

do
  local yard = rules.create()
  local ball = rules.createBall(point(0, rules.startRadius + 0.002, 3.2))
  for _ = 1, 110 do
    yard.step(ball, point(0, 0, 1), false, 1 / 120)
  end
  assert(
    ball.center.z > 8 and ball.center.y - ball.radius > 1.49,
    "should cross the ramp/deck seam"
  )
  clear(yard, ball)
  yard.world:release()
  print("The authored ramp reaches the raised delivery dock")
end

do
  local yard = rules.create()
  local ray = { origin = point(0, 0.28, -6.7), direction = point(0, 0, 1) }
  local filter = { mask = { scrap = true } }
  local original = assert(yard.world:raycast(ray, 3, filter))
  local ball = rules.createBall(point(0, rules.startRadius + 0.002, -6.7))
  for _ = 1, 55 do
    yard.step(ball, point(0, 0, 1), true, 1 / 120)
  end
  assert(#ball.cargo == 1 and not yard.world:raycast(ray, 3, filter))
  for _ = 1, 2 do
    yard.resetScrap()
    local restored = assert(yard.world:raycast(ray, 3, filter))
    assert(restored.instance ~= original.instance and restored.distance == original.distance)
  end
  yard.world:release()
  print("Restart restores collected scrap without duplicating colliders")
end
