local Spring = require("tuaspring")
local IK = require("tuaik")
local Verlet = require("tuaverlet")

local function near(actual, expected, epsilon)
  assert(
    math.abs(actual - expected) <= (epsilon or 1e-7),
    tostring(actual) .. " expected " .. tostring(expected)
  )
end

local function distance(x, y, tx, ty)
  return math.sqrt((tx - x) ^ 2 + (ty - y) ^ 2)
end

-- The transition composes exactly for constant targets, including near critical damping.
for _, z in ipairs({ 0, 0.5, 0.999999, 1, 1.000001, 2, 100 }) do
  local options = { frequency = 4, damping = z, threshold = 0 }
  local spring = Spring.new(-7, options)
  local vector = Spring.vec3(-7, 1, 12, options)
  spring.target = 9
  spring:impulse(11)
  vector:setTarget(9, 1, 12)
  vector:impulse(11, 0, 0)
  assert(spring:update(0) == -7)
  spring:update(0.25)
  for _ = 1, 30 do
    local _, y, zValue = vector:update(1 / 120)
    assert(y == 1 and zValue == 12)
  end
  near(vector.x.position, spring.position)
  near(vector.x.velocity, spring.velocity)
  vector:reset(1, 2, 3)
  assert(vector:isSleeping())
  assert(not pcall(vector.setTarget, vector, 1, 2))
end
local simple = Spring.new(0, { frequency = 1, damping = 0 })
simple.target = 1
near(simple:update(0.5), 2)
local critical = Spring.new(0, { frequency = 1 / (2 * math.pi) })
critical.target = 1
near(critical:update(1), 1 - 2 / math.exp(1))
local follow = Spring.vec2(1, 2)
follow:setTarget(10, 20)
assert(not follow:isSleeping())
local x, y = follow:update(10)
assert(x == 10 and y == 20 and follow:isSleeping())
follow:impulse(-5, 0)
assert(follow:update(0.01) < 10)
assert(not pcall(Spring.new, 0, { frequency = 0 }))
assert(not pcall(Spring.new, 0, { damping = -1 }))
assert(not pcall(simple.update, simple, -1))
assert(not pcall(simple.update, simple, 0 / 0))

for _, bend in ipairs({ 1, -1 }) do
  local arm = IK.twoBone({ upper = 5, lower = 5, bend = bend })
  near(arm:solve(0, 0, 6, 0), 0)
  x, y = arm:joint()
  near(x, 3)
  near(y, bend * 4)
  near(arm:solve(0, 0, 0, 0), 0)
  near(distance(0, 0, arm:joint()), 5)
  near(arm:solve(0, 0, 14, 0), 4)
  near(distance(0, 0, arm:tip()), 10)
end
local limited = IK.twoBone({ upper = 3, lower = 4, minAngle = math.pi / 2, maxAngle = math.pi / 2 })
near(limited:solve(0, 0, 7, 0), 2)
near(limited:solve(0, 0, 0, 0), 5)
local folded = IK.twoBone({ upper = 2, lower = 7 })
near(folded:solve(1, 3, 1, 3), 5)
near(distance(1, 3, folded:joint()), 2)
near(distance(1, 3, folded:tip()), 5)
assert(not pcall(IK.twoBone, { upper = 0, lower = 1 }))
assert(not pcall(IK.twoBone, { upper = 1, lower = 1, minAngle = 2, maxAngle = 1 }))
assert(not pcall(IK.chain, { lengths = {} }))
assert(not pcall(IK.chain, { lengths = { 1 }, iterations = 0 }))

local lengths = { 5, 4, 3, 2 }
local chain = IK.chain({ lengths = lengths, tolerance = 0.001, iterations = 24 })
near(chain:solve(0, 0, 20, 0), 6)
assert(chain:solve(0, 0, 7, 0) < 0.001)
for i = 1, 600 do
  local tx, ty = math.sin(i / 30) * 16, math.cos(i / 60) * 12
  local errorDistance = chain:solve(1, 2, tx, ty)
  near(distance(tx, ty, chain:tip()), errorDistance)
  near(distance(1, 2, chain:joint(1)), 0)
  for j, length in ipairs(lengths) do
    local px, py = chain:joint(j)
    near(distance(px, py, chain:joint(j + 1)), length)
  end
end
local long = IK.chain({ lengths = { 2, 12, 1 } })
near(long:solve(0, 0, 1, 0), 8)
near(distance(0, 0, long:tip()), 9)
assert(not pcall(chain.joint, chain, 0))

local net = Verlet.new({ gravityY = 100, drag = 2, iterations = 12 })
local a = net:add(0, 0, true)
local b = net:add(10, 0, true)
local c = net:add(0, 10)
local d = net:add(10, 10)
net:link(a, b)
net:link(a, c)
net:link(b, d)
net:link(c, d)
for i = 1, 500 do
  net:pin(a, math.sin(i / 60), 0)
  net:step(1 / 120)
end
near(distance(10, 0, net:position(b)), 0)
x, y = net:position(c)
near(distance(x, y, net:position(d)), 10)
net:release(a)
net:step(1 / 120)
assert(not pcall(net.step, net, 0))
assert(not pcall(net.link, net, a, a))
assert(not pcall(net.link, net, a, 0))
local rope = Verlet.new()
local root = rope:add(0, 0, true)
local tip = rope:add(0, 0)
rope:link(root, tip, 3)
rope:step(1 / 60)
near(distance(0, 0, rope:position(tip)), 3)
