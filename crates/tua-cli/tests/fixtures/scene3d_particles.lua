local scene = require("tuascene3d")
local world = scene.world({ lighting = "daylight", particleLimit = 3 })
local size = { x = 4, y = 2, z = 4 }
world:addBox({ center = { x = -4, y = 0, z = 0 }, size = size })
world:addRamp({ center = { x = 4, y = 0, z = 0 }, size = size })
local function contact(x)
  return assert(world:raycast({
    origin = { x = x, y = 5, z = 0 },
    direction = { x = 0, y = -1, z = 0 },
  }, 10))
end
local model = { parts = { { mesh = { buffer = {}, extent = { x = 1, y = 1, z = 1 } } } } }
local effect = { { asset = model, count = 2, lifetime = 1, size = 1, speed = 2 } }
local flat, ramp = contact(-4), contact(4)
assert(flat.normal.y == 1 and ramp.normal.y > 0 and ramp.normal.y < 1)
assert(world:emit(effect, flat.point, flat.normal) == 2)
world:updateParticles(0.5)
assert(world:emit(effect, ramp.point, ramp.normal) == 1)
assert(world:emit(effect, ramp.point, ramp.normal) == 0)
world:updateParticles(0.1)
local p = world.sun.models[3]
local n = ramp.normal
local q = p.rotation
-- Rotate local Y by the retained model's quaternion.
assert(math.abs(2 * (q[1]*q[2] - q[4]*q[3]) - n.x) < 1e-6)
assert(math.abs(1 - 2 * (q[1]^2 + q[3]^2) - n.y) < 1e-6)
assert(math.abs(2 * (q[2]*q[3] + q[4]*q[1]) - n.z) < 1e-6)
local o = ramp.point
assert(math.abs((p.origin[1]-o.x)*n.x + (p.origin[2]-o.y)*n.y + (p.origin[3]-o.z)*n.z) < 1e-6)
world:updateParticles(0.41)
assert(#world.sun.models == 1 and world.sun.models[1] == p)
assert(not pcall(world.emit, world, effect, o, { x = 0, y = 0, z = 0 }))
world:updateParticles(1)
assert(#world.sun.models == 0)
world:release()

local drift = scene.world({ lighting = "daylight", particleLimit = 4 })
local art = scene.billboardArt(function(p)
  p:circle("fill", 0, 0, 0.5)
end)
local dust = { { art = art, count = 1, lifetime = 1, size = 1, lift = 1 } }
local emitter = drift:startEmitter(dust, { rate = 4, position = { x = 0, y = 0, z = 0 } })
drift:updateParticles(0.125)
assert(#drift.liveParticles == 0)
drift:updateParticles(0.625)
assert(#drift.liveParticles == 3 and #drift.sun.models == 0)
assert(math.abs(drift.liveParticles[1].pose.position.y - 0.5) < 1e-6)
emitter:setPosition({ x = 7, y = 0, z = 0 })
drift:updateParticles(0.25)
assert(#drift.liveParticles == 4)
assert(drift.liveParticles[1].pose.position.x == 0 and drift.liveParticles[4].pose.position.x == 7)
local draws = 0
require("tuascene3d_particles").draw(drift, { billboardAt = function(_, _, _, shape)
  assert(shape == art)
  draws = draws + 1
end })
assert(draws == 4)
drift:updateParticles(1000.1)
assert(#drift.liveParticles == 4 and drift.liveParticles[1].age < 1)
emitter:stop()
emitter:stop()
drift:updateParticles(0.1)
assert(#drift.liveParticles > 0)
drift:updateParticles(1)
assert(#drift.liveParticles == 0)
drift:release()

-- Constant acceleration applies in world space with a frame-rate-independent arc.
local function arc(steps, drag)
  local w = scene.world({ lighting = "daylight" })
  local layer = {
    art = art, count = 1, lifetime = 2, size = 1, lift = 4,
    acceleration = { x = 0, y = -8, z = 0 }, drag = drag,
  }
  w:emit({ layer }, { x = 0, y = 0, z = 0 }, { x = 1, y = 0, z = 0 })
  for i = 1, steps do w:updateParticles(0.5 / steps) end
  local p = w.liveParticles[1].pose.position
  w:release()
  return p
end
local ballistic = arc(1, 0)
assert(math.abs(ballistic.x - 2) < 1e-8 and math.abs(ballistic.y + 1) < 1e-8)
for _, drag in ipairs({ 1e-9, 2.5 }) do
  local a, b = arc(1, drag), arc(60, drag)
  assert(math.abs(a.x - b.x) < 1e-8 and math.abs(a.y - b.y) < 1e-8)
end

local ranged = scene.world({ lighting = "daylight", particleLimit = 8 })
local origin = { x = 0, y = 0, z = 0 }
local up = { x = 0, y = 1, z = 0 }
local layer = {
  art = art,
  count = 8,
  lifetime = { min = 1, max = 2 },
  size = { min = 2, max = 3 },
  shape = "disk",
  radius = 2,
  speed = { min = 3, max = 4 },
  rotation = { min = 0.2, max = 1.2 },
  sizeOverLife = { { 0, 1 }, { 1, 0 } },
  opacityOverLife = { { 0, 1 }, { 1, 0 } },
}
assert(ranged:emit({ layer }, origin, up) == 8)
for _, particle in ipairs(ranged.liveParticles) do
  local speed = math.sqrt(particle.vx ^ 2 + particle.vz ^ 2)
  assert(speed >= 3 and speed <= 4)
  assert(particle.lifetime >= 1 and particle.lifetime <= 2)
  assert(particle.size >= 2 and particle.size <= 3)
  assert(particle.rotation >= 0.2 and particle.rotation <= 1.2)
  local pos = particle.pose.position
  assert(pos.x ^ 2 + pos.z ^ 2 <= 4)
end
ranged:updateParticles(0.5)
local index = 0
require("tuascene3d_particles").draw(ranged, {
  billboardAt = function(_, _, style)
    index = index + 1
    local particle = ranged.liveParticles[index]
    local fraction = 1 - 0.5 / particle.lifetime
    assert(math.abs(style.scale - particle.size * fraction) < 1e-9)
    assert(math.abs(style.opacity - fraction) < 1e-9)
    assert(style.rotation == particle.rotation)
  end,
})
assert(index == 8)
layer.lifetime = { min = 2, max = 1 }
assert(not pcall(ranged.emit, ranged, { layer }, origin, up))
ranged:release()

local coneWorld = scene.world({ lighting = "daylight", particleLimit = 12 })
local normal = { x = 1, y = 1, z = 0 }
local burst = {
  art = art, shape = "cone", count = 8, lifetime = 1, size = 0.02,
  angle = math.rad(50), radius = 0.1, length = 5, speed = { min = 5, max = 5 },
  velocityLimit = { speed = 1, decay = 6 },
}
assert(coneWorld:emit({ burst }, origin, normal) == 8)
assert(coneWorld:emit({ burst }, origin, normal) == 4)
assert(coneWorld:emit({ burst }, origin, normal) == 0)
for _, p in ipairs(coneWorld.liveParticles) do
  local pos = p.pose.position
  local height = (pos.x + pos.y) / math.sqrt(2)
  local radial = math.sqrt((pos.x - pos.y)^2 / 2 + pos.z^2)
  assert(height >= 0 and height <= 5)
  assert(radial <= 0.1 + height * math.tan(burst.angle) + 1e-9)
  assert((p.vx + p.vy) / math.sqrt(2) >= 5 * math.cos(burst.angle) - 1e-9)
end
coneWorld:updateParticles(0.25)
for _, p in ipairs(coneWorld.liveParticles) do
  local speed = math.sqrt(p.vx^2 + p.vy^2 + p.vz^2)
  assert(math.abs(speed - (1 + 4 * math.exp(-1.5))) < 1e-8)
end
coneWorld:updateParticles(0.75)
assert(#coneWorld.liveParticles == 0)
local plane = { point = { x = 2, y = 0, z = 0 }, normal = { x = 2, y = 0, z = 0 }, bounce = 0.5 }
local falling = { art = art, lifetime = 1, size = 0.1, count = 1, lift = -2, collisionPlane = plane }
coneWorld:emit({ falling }, { x = 2.1, y = 3, z = 0 }, plane.normal)
coneWorld:updateParticles(0.1)
local hit = coneWorld.liveParticles[1]
assert(hit.pose.position.x >= 2.05 and hit.pose.position.y == 3)
assert(math.abs(hit.vx - 1) < 1e-8)
coneWorld:release()
