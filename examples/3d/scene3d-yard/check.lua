-- Run from a build or an extracted .love archive with a Lua 5.1-compatible interpreter.
local scene = require("tuascene3d")
local yard = require("yard").create()
local function ray(x, y, z, dy)
  return { origin = { x = x, y = y, z = z }, direction = { x = 0, y = dy, z = 0 } }
end

assert(yard.aim().instance == yard.gate and yard.aim().distance < 4)
yard.toggleGate()
assert(yard.aim().instance == yard.target and yard.aim().distance == 6.5)
yard.toggleGate()
assert(yard.aim().instance == yard.gate)
print("Gate blocks, clears and blocks the same firing lane.")

assert(not yard.dispatch(false))
local arrived, legs = yard.dispatch(true)
assert(arrived and legs == 3)
local barricade = yard.world:addBox({
  center = { x = -1, y = 1, z = 0 },
  size = { x = 1, y = 2, z = 0.4 },
  layer = "cover",
})
assert(not yard.dispatch(true))
yard.world:remove(barricade)
yard.toggleGate()
assert(yard.dispatch(false))
arrived, legs = yard.dispatch(true)
assert(arrived and legs == 1)
yard.toggleGate()
print(
  "Direct pursuit stalls at closed cover; route search succeeds, and reopening restores direct travel."
)

local liftOnly = { mask = { lift = true } }
for _, height in ipairs({ 1, 3, 1 }) do
  assert(yard.rider:shape().feet.y == height)
  local top = assert(yard.world:raycast(ray(3, 5, 1, -1), 7, liftOnly))
  assert(top.instance == yard.lift and top.point.y == height and top.normal.y == 1)
  assert(not yard.world:raycast(ray(3, 0.2, 1, 1), 6, liftOnly))
  local body = { feet = { x = 3, y = height + 1, z = 1 }, radius = 0.2, height = 0.6 }
  local landing = assert(yard.world:sweepCapsule(body, { x = 0, y = -2, z = 0 }, liftOnly))
  assert(landing.instance == yard.lift and math.abs(landing.fraction - 0.5) < 0.000001)
  body.feet.y = height - 1
  assert(not yard.world:sweepCapsule(body, { x = 0, y = 2, z = 0 }, liftOnly))
  yard.toggleLift()
end
print("Raised and lowered one-way lift can be landed on from above and passed from below.")

local point = { x = 0, y = 0.5, z = -2 }
local hits = { sensors = "only" }
for _, projection in ipairs({ "perspective", "orthographic" }) do
  local cam = scene.camera({ projection = projection, span = 14, fovY = math.rad(55) })
  cam:setViewport(32, 16, 800, 450)
  local eye = projection == "perspective" and { x = 8, y = 7, z = -12 } or { x = 0, y = 14, z = 0 }
  cam:lookAt(eye, { x = 0, y = 0, z = 0 })
  local pixel = cam:project(point)
  assert(yard.world:raycast(cam:screenRay(pixel.x, pixel.y), 50, hits).instance == yard.pickup)
end
assert(#yard.world:overlapSphere(point, 0.2) == 0)
assert(not yard.collect({ x = 4, y = 1, z = 4 }))
local monitor = yard.world:monitorSphere(0.6, hits)
local entered, exited = monitor:update(point)
assert(entered[1] == yard.pickup and #exited == 0)
entered, exited = monitor:update(point)
assert(#entered == 0 and #exited == 0)
assert(yard.collect(point) and not yard.collect(point))
entered, exited = monitor:update(point)
assert(#entered == 0 and exited[1] == yard.pickup)
entered, exited = monitor:update(point)
assert(#entered == 0 and #exited == 0)

local test = scene.world()
local platform = test:addPlane({ center = { x = 0, y = 1, z = 0 }, width = 4, depth = 4 })
local function passenger(x, y)
  return test:addCharacter({ feet = { x = x, y = y, z = 0 }, radius = 0.2, height = 1 })
end
local left, right, airborne = passenger(-1, 1), passenger(1, 1), passenger(5, 2)
test:addBox({ center = { x = 1, y = 3, z = 0 }, size = { x = 1, y = 0.5, z = 1 } })
local group = { left, right, airborne, left }
assert(math.abs(platform:translateWithRiders({ x = 0, y = 2, z = 0 }, group) - 0.375) < 0.000001)
assert(
  left:shape().feet.y == 1.75 and right:shape().feet.y == 1.75 and airborne:shape().feet.y == 2
)
assert(platform:translateWithRiders({ x = 0, y = -0.75, z = 0 }, group) == 1)
assert(left:shape().feet.y == 1 and right:shape().feet.y == 1)
local jumping = passenger(0, 1)
jumping:move({ x = 0, y = 0.5, z = 0 })
platform:translateWithRiders({ x = 0, y = -0.5, z = 0 }, { jumping })
assert(jumping:shape().feet.y == 1.5)
local nodes = { { x = 0, y = 0, z = 0 }, { x = 0, y = 2, z = 0 } }
assert(not test:routeCapsule(left:shape(), nodes, { {}, {} }, 1, 2))
assert(test:routeCapsule(left:shape(), nodes, { {}, {} }, 1, 1)[1] == 1)
local gates = require("switched_gate")
local aPlate, bPlate = { x = 7, y = 0.1, z = 1 }, { x = 12, y = 0.1, z = 1 }
local a = gates.place(test, { x = 7, y = 0, z = 3 }, aPlate)
local b = gates.place(test, { x = 12, y = 0, z = 3 }, bPlate)
local function blocked(x)
  return test:raycast({
    origin = { x = x, y = 1, z = 1 },
    direction = { x = 0, y = 0, z = 1 },
  }, 4, { mask = { cover = true } })
end
a.observe(aPlate)
b.observe(aPlate)
assert(not blocked(7) and blocked(12).instance == b.gate)
a.observe(bPlate)
b.observe(bPlate)
assert(blocked(7).instance == a.gate and not blocked(12))
a.release()
assert(not blocked(7))
b.toggle()
assert(blocked(12).instance == b.gate)
b.release()
print("Two pressure plates operate and release their own gates independently.")
test:release()
yard.world:release()
print("Both projections pick the same nonblocking pickup; collection occurs exactly once.")
