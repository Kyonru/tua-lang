local Motion = require("tuamotion")
local IK = require("tuaik")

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
  local spring = Motion.spring(-7, options)
  local vector = Motion.spring3(-7, 1, 12, options)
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
local simple = Motion.spring(0, { frequency = 1, damping = 0 })
simple.target = 1
near(simple:update(0.5), 2)
local critical = Motion.spring(0, { frequency = 1 / (2 * math.pi) })
critical.target = 1
near(critical:update(1), 1 - 2 / math.exp(1))
local follow = Motion.spring2(1, 2)
follow:setTarget(10, 20)
assert(not follow:isSleeping())
local x, y = follow:update(10)
assert(x == 10 and y == 20 and follow:isSleeping())
follow:impulse(-5, 0)
assert(follow:update(0.01) < 10)
assert(not pcall(Motion.spring, 0, { frequency = 0 }))
assert(not pcall(Motion.spring, 0, { damping = -1 }))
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

local net = Motion.constraints({ gravityY = 100, drag = 2, iterations = 12 })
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
local rope = Motion.constraints()
local root = rope:add(0, 0, true)
local tip = rope:add(0, 0)
rope:link(root, tip, 3)
rope:step(1 / 60)
near(distance(0, 0, rope:position(tip)), 3)

-- Standalone effects expose offsets. Targets opt into automatic ticking.
local bob = Motion.bob({ frequency = 1, amplitude = 2 })
near(bob:update(0.25), 2)
bob:pause()
near(bob:update(1.5), 2)
bob:resume()
near(bob:update(0.5), -2)
bob:reset()
near(bob.value, 0)
near(Motion.oscillate({ phase = math.pi / 2 }):update(0), 1)
near(Motion.sway():update(0.5), 0.1)
near(Motion.bounce():update(0.5), -12)
local orbit = Motion.orbit({ amplitude = 8, frequency = 1 })
near(orbit.x, 8)
x, y = orbit:update(0.25)
near(x, 0)
near(y, 8)

local damping = Motion.damp(10, 2)
damping.target = 0
near(damping:update(0.5), 10 / math.exp(1))
damping:reset()
near(damping.target, 10)
local inertia = Motion.decay(20, 2)
near(inertia:update(0.5), 10 * (1 - 1 / math.exp(1)))
near(inertia:update(1), Motion.decay(20, 2):update(1.5))

local icon = { scale = 2, scaleX = 1, scaleY = 1 }
local pop = Motion.punch(icon)
local squash = Motion.squash(icon, { duration = 0.2 })
Motion.update(0.1)
near(icon.scale, 2 + 0.2 * 0.6 ^ 2 * math.sin(1.2 * math.pi))
near(icon.scaleX, 1.2)
near(icon.scaleY, 0.8)
Motion.update(0.2)
assert(squash:isFinished() and pop:isFinished())
near(icon.scale, 2)
near(icon.scaleX, 1)
near(icon.scaleY, 1)
pop:reset()
assert(not pop:isFinished())
Motion.clear()
assert(pop:isFinished())

local group = Motion.group()
local camera = { x = 80, y = 16 }
local shake = Motion.shake(camera, { frequency = 5, group = group })
local kick = Motion.recoil(camera, { strength = 10, group = group })
near(camera.x, 70)
assert(not pcall(kick.update, kick, 1))
Motion.update(1)
group:pause()
group:update(1)
near(camera.x, 70)
group:resume()
group:update(0.05)
near(camera.x, 80 + shake.x + kick.value)
near(camera.y, 16 + shake.y)
kick:stop()
near(camera.x, 80 + shake.x)
local floating = Motion.bob({ group = group })
group:update(0.25)
assert(shake:isFinished())
near(camera.x, 80)
near(camera.y, 16)
near(floating.value, 6)
group:clear()
near(floating.value, 0)
assert(floating:isFinished())
local first = Motion.bob(camera)
local second = Motion.bob(camera)
Motion.update(0.25)
near(camera.y, 28)
first:stop()
near(camera.y, 22)
Motion.clear()
near(camera.y, 16)
assert(second:isFinished())
assert(not pcall(Motion.shake, { duration = 0 }))
for _, preset in ipairs({ Motion.shake, Motion.orbit }) do
  assert(not pcall(preset, { x = 10 }))
  assert(not pcall(preset, { y = 10 }))
end
assert(not pcall(Motion.squash, { scaleY = 1 }))
assert(not pcall(Motion.squash, { scaleX = 1 }))
assert(not pcall(Motion.sway, { amplitude = math.huge }))
assert(not pcall(Motion.update, -1))

-- Exact frame boundaries should detach a one-shot without an extra tick.
for _, rate in ipairs({ 60, 120 }) do
  local pop = Motion.punch()
  local squash = Motion.squash(icon)
  for frame = 1, rate / 4 do
    pop:update(1 / rate)
    Motion.update(1 / rate)
    assert(pop:isFinished() == (frame == rate / 4))
    assert(squash:isFinished() == (frame >= rate / 5))
  end
  assert(pop.value == 0 and squash.x == 0 and squash.y == 0)
end

-- A reactive target can cancel other effects while the group is visiting it.
local reactive = Motion.group()
local other = Motion.bob({ group = reactive })
local fields = { x = 0, y = 0 }
local onChange
local proxy = setmetatable({}, {
  __index = fields,
  __newindex = function(_, key, value)
    fields[key] = value
    if onChange then
      onChange()
    end
  end,
})
local bound = Motion.bob(proxy, { group = reactive })
local added
onChange = function()
  other:stop()
  added = Motion.bob({ group = reactive })
end
reactive:update(0.25)
near(bound.value, 6)
near(added.value, 0)
onChange = nil
reactive:update(0.25)
near(added.value, 6)
bound:stop()
local paired = Motion.orbit(proxy, { group = reactive })
onChange = function()
  reactive:clear()
end
reactive:update(0.25)
assert(paired:isFinished() and added:isFinished())
near(fields.x, 0)
near(fields.y, 0)
near(paired.y, 0)
onChange = nil
bound:reset()
reactive:update(0.25)
near(fields.y, 6)
reactive:clear()

-- First pin translates the strand without a kick. Later pins drive the root.
local hanging = Motion.rope({ length = 80, segments = 4 })
hanging:pin(320, 40)
near(distance(320, 120, hanging:tip()), 0)
hanging:pause()
hanging:update(1)
near(distance(320, 120, hanging:tip()), 0)
hanging:resume()
hanging:pin(325, 40)
hanging:update(1 / 60)
near(distance(325, 40, hanging:position(1)), 0)
hanging:reset(20, 50)
near(distance(20, 130, hanging:tip()), 0)
hanging:release()
hanging:update(1 / 60)
local _, rootY = hanging:position(1)
assert(rootY > 50)
local tail = Motion.tail({ segments = 4, length = 64, stiffness = 1 })
tail:pin(80, 10)
near(distance(16, 10, tail:tip()), 0)
local hair = Motion.hair()
hair:pin(80, 10)
near(distance(80, 46, hair:tip()), 0)
local fine = Motion.rope()
local coarse = Motion.rope()
for _, strand in ipairs({ fine, coarse }) do
  strand:pin(10, 20)
  strand:pin(15, 20)
  strand:update(0) -- Finish the instantaneous move before comparing stationary pins.
end
for _ = 1, 30 do
  coarse:update(1 / 30)
end
for _ = 1, 144 do
  fine:update(1 / 144)
end
x, y = fine:tip()
near(distance(x, y, coarse:tip()), 0)

-- Sample the same moving anchor with multiple, fractional and zero ticks per frame.
local function movingTip(make, rate)
  local strand = make()
  strand:pin(0, 0)
  for i = 1, rate * 2 do
    strand:pin(300 * i / rate, 0)
    strand:update(1 / rate)
    near(distance(300 * i / rate, 0, strand:position(1)), 0)
  end
  return strand:tip()
end
for _, make in ipairs({ Motion.rope, Motion.hair, Motion.tail }) do
  local tx, ty = movingTip(make, 120)
  for _, rate in ipairs({ 30, 60, 144, 240 }) do
    near(distance(tx, ty, movingTip(make, rate)), 0)
  end
end

local function movingCloth(rate)
  local sheet = Motion.cloth({ x = 100, y = 40, columns = 4, rows = 3 })
  for i = 1, rate do
    local offset = 40 * i / rate
    sheet:pin(1, 1, 100 + offset, 40 - offset)
    sheet:pin(4, 1, 180 + offset, 40 - offset)
    sheet:update(1 / rate)
  end
  return sheet:position(1, 3)
end
x, y = movingCloth(120)
near(distance(x, y, movingCloth(30)), 0)
near(distance(x, y, movingCloth(144)), 0)

local cloth = Motion.cloth({ columns = 4, rows = 3, width = 60, height = 40 })
near(distance(60, 40, cloth:position(4, 3)), 0)
cloth:pin(1, 1, 10, 0)
cloth:release(4, 1)
for _ = 1, 60 do
  cloth:update(1 / 60)
end
near(distance(10, 0, cloth:position(1, 1)), 0)
assert(distance(60, 0, cloth:position(4, 1)) > 1)
assert(not pcall(Motion.cloth, { columns = 1 }))
assert(not pcall(cloth.position, cloth, 0, 1))
assert(not pcall(Motion.rope, { segments = 0 }))
assert(not pcall(Motion.tail, { stiffness = 1.1 }))
