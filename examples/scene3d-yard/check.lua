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
assert(yard.dispatch(true))
yard.toggleGate()
assert(yard.dispatch(false))
yard.toggleGate()
print(
  "Direct pursuit stalls at closed cover; an authored detour succeeds, and reopening restores direct travel."
)

local liftOnly = { mask = { lift = true } }
for _, height in ipairs({ 1, 3, 1 }) do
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
assert(yard.collect(point) and not yard.collect(point))
yard.world:release()
print("Both projections pick the same nonblocking pickup; collection occurs exactly once.")
