-- Mesh particles borrow scene assets. A layer's local Y follows the contact normal.
local Particles = {}
local atan2 = math.atan2 or math.atan

local function finite(n)
  return type(n) == "number" and math.abs(n) < math.huge
end

local function point(p)
  return p and finite(p.x) and finite(p.y) and finite(p.z)
end

local function bounds(value)
  if type(value) == "table" then
    assert(finite(value.min) and finite(value.max) and value.min <= value.max, "invalid particle range")
    return value.min, value.max
  end
  assert(finite(value), "expected a finite particle value")
  return value, value
end

local function sample(value)
  if type(value) == "table" then
    return value.min + (value.max - value.min) * math.random()
  end
  return value
end

local function validateCurve(keys, upper)
  if not keys then return end
  assert(type(keys) == "table" and #keys >= 2, "particle curve needs two or more keys")
  local last = -1
  for _, key in ipairs(keys) do
    assert(type(key) == "table" and finite(key[1]) and key[1] > last and key[1] <= 1
      and finite(key[2]) and key[2] >= 0 and key[2] <= upper, "invalid particle curve key")
    last = key[1]
  end
  assert(keys[1][1] == 0 and last == 1, "particle curve must span normalized age 0 to 1")
end

local function evaluate(keys, t)
  for i = 2, #keys do
    local a, b = keys[i - 1], keys[i]
    if t <= b[1] then
      return a[2] + (b[2] - a[2]) * (t - a[1]) / (b[1] - a[1])
    end
  end
  return keys[#keys][2]
end

local function validate(layer)
  assert((layer.art ~= nil) ~= (layer.asset ~= nil), "supply one mesh asset or billboard art")
  if layer.asset then
    assert(layer.asset.parts or layer.asset.meshes, "particle layer needs a mesh asset")
  end
  assert(finite(layer.count) and layer.count >= 1 and layer.count == math.floor(layer.count),
    "particle count must be a positive integer")
  assert(bounds(layer.lifetime) > 0, "particle lifetime must be positive")
  assert(bounds(layer.size) > 0, "particle size must be positive")
  assert(layer.acceleration == nil or point(layer.acceleration), "expected finite particle acceleration")
  assert(finite(layer.drag or 0) and (layer.drag or 0) >= 0, "invalid particle drag")
  assert(bounds(layer.radius or 0) >= 0, "invalid spawn radius")
  assert(finite(layer.peakSize or 1) and (layer.peakSize or 1) > 0, "invalid peak size")
  assert(finite(layer.endSize or 0) and (layer.endSize or 0) >= 0, "invalid final particle size")
  bounds(layer.speed or 0)
  bounds(layer.rotation or 0)
  bounds(layer.lift or 0)
  bounds(layer.offset or 0)
  assert(not layer.shape or layer.shape == "ring" or layer.shape == "disk" or layer.shape == "cone", "invalid particle shape")
  if layer.shape == "cone" then
    assert(finite(layer.angle) and layer.angle >= 0 and layer.angle < math.pi / 2,
      "cone half-angle must be in [0, pi/2)")
    assert(finite(layer.length) and layer.length >= 0, "expected nonnegative cone length")
  end
  local limit = layer.velocityLimit
  if limit then
    assert(finite(limit.speed) and limit.speed >= 0 and finite(limit.decay) and limit.decay >= 0,
      "expected nonnegative speed limit and decay rate")
    assert(finite(limit.sizeDrag or 0) and (limit.sizeDrag or 0) >= 0, "invalid size-dependent drag")
  end
  local plane = layer.collisionPlane
  if plane then
    assert(point(plane.normal) and (not plane.point or point(plane.point)), "invalid collision plane")
    local n = plane.normal
    local magnitude = math.sqrt(n.x*n.x + n.y*n.y + n.z*n.z)
    assert(finite(magnitude) and magnitude > 0, "invalid collision plane normal")
    assert(finite(plane.bounce or 0) and (plane.bounce or 0) >= 0 and (plane.bounce or 0) <= 1,
      "expected restitution in [0,1]")
  end
  assert(layer.art or not (layer.opacityOverLife or layer.rotation), "opacity and rotation require billboard art")
  assert(not (layer.sizeOverLife and (layer.peakSize or layer.endSize)), "conflicting size curves")
  validateCurve(layer.sizeOverLife, math.huge)
  if layer.asset and layer.sizeOverLife then
    for _, key in ipairs(layer.sizeOverLife) do
      assert(key[2] > 0 or key[1] == 1, "live mesh scale must be positive")
    end
  end
  validateCurve(layer.opacityOverLife, 1)
end

local function emit(world, effect, origin, normal, age)
  assert(point(origin) and point(normal), "emit needs a finite contact point and normal")
  local length = math.sqrt(normal.x^2 + normal.y^2 + normal.z^2)
  assert(length > 0 and finite(length), "emit needs a nonzero normal")
  local nx, ny, nz = normal.x / length, normal.y / length, normal.z / length
  -- These pitch and roll angles rotate local +Y onto the contact normal.
  local pitch = atan2(nz, ny)
  local roll = -math.asin(math.max(-1, math.min(1, nx)))
  local cr, sr = math.cos(roll), math.sin(roll)
  local cp, sp = math.cos(pitch), math.sin(pitch)
  local active = world.liveParticles or {}
  world.liveParticles = active
  local first = #active
  assert(type(effect) == "table" and #effect > 0, "expected an array of particle layers")

  for _, layer in ipairs(effect) do
    local count = age < select(2, bounds(layer.lifetime)) and math.min(layer.count, world.particleLimit - (world.fieldCount or 0) - #active) or 0
    local phase = math.random() * 2 * math.pi
    local plane = layer.collisionPlane
    if plane then
      local n, at = plane.normal, plane.point or origin
      local length = math.sqrt(n.x*n.x + n.y*n.y + n.z*n.z)
      plane = {
        x = n.x / length, y = n.y / length, z = n.z / length,
        distance = (at.x*n.x + at.y*n.y + at.z*n.z) / length,
        bounce = plane.bounce or 0,
      }
    end
    local slope = layer.shape == "cone" and math.tan(layer.angle)
    for i = 1, count do
      local lifetime = sample(layer.lifetime)
      if age < lifetime then
        local angle = phase + (i + math.random() * 0.6) * 2 * math.pi / count
        local speed = sample(layer.speed or 0)
        if type(layer.speed) ~= "table" then speed = speed * (0.75 + 0.5 * math.random()) end
        local lift, offset = sample(layer.lift or 0), sample(layer.offset or 0)
        local radius = sample(layer.radius or 0)
        if layer.shape == "disk" then radius = radius * math.sqrt(math.random()) end
        if slope then
          local disk = math.sqrt(math.random())
          local lateral = disk * slope
          local axial = 1 / math.sqrt(1 + lateral * lateral)
          local travel = layer.length * math.random()
          radius = disk * radius + travel * lateral * axial
          offset = offset + travel * axial
          lift = lift + speed * axial
          speed = speed * lateral * axial
        end
        local u, v = math.cos(angle) * speed, math.sin(angle) * speed
        local size = sample(layer.size)
        local initial = size * (layer.sizeOverLife and layer.sizeOverLife[1][2] or 1)
        local ru, rv = math.cos(angle) * radius, math.sin(angle) * radius
        local position = {
          x = origin.x + nx * offset + cr * ru,
          y = origin.y + ny * offset + cp * sr * ru - sp * rv,
          z = origin.z + nz * offset + sp * sr * ru + cp * rv,
        }
        local pose = { position = position, pitch = pitch, roll = roll,
          scale = { x = initial, y = initial, z = initial } }
        local model
        if layer.asset then
          local ok
          ok, model = pcall(world.addModel, world, layer.asset, pose)
          if not ok then
            for j = #active, first + 1, -1 do
              if active[j].model then world:remove(active[j].model) end
              active[j] = nil
            end
            error(model, 0)
          end
        end
        active[#active + 1] = {
          model = model, art = layer.art, pose = pose, age = 0, lifetime = lifetime, drag = layer.drag or 0,
          rotation = sample(layer.rotation or 0), sizeOverLife = layer.sizeOverLife,
          opacityOverLife = layer.opacityOverLife, size = size, peakSize = layer.peakSize, endSize = layer.endSize or 0,
          ax = layer.acceleration and layer.acceleration.x or 0,
          ay = layer.acceleration and layer.acceleration.y or 0,
          az = layer.acceleration and layer.acceleration.z or 0,
          plane = plane, limit = layer.velocityLimit,
          vx = cr * u + nx * lift,
          vy = cp * sr * u - sp * v + ny * lift,
          vz = sp * sr * u + cp * v + nz * lift,
        }
      end
    end
  end
  return #active - first
end

local function advanceFree(p, dt)
  local pos = p.pose.position
  local step, attenuation, accelerationStep = dt, 1, 0.5 * dt * dt
  if p.drag > 0 then
    local x = p.drag * dt
    attenuation = math.exp(-x)
    if x < 0.0001 then
      -- Avoid cancellation near zero; these are the first terms of the exact integrals.
      step = dt * (1 - x / 2 + x * x / 6)
      accelerationStep = dt * dt * (0.5 - x / 6 + x * x / 24)
    else
      step = (1 - attenuation) / p.drag
      accelerationStep = (dt - step) / p.drag
    end
  end
  pos.x = pos.x + p.vx * step + p.ax * accelerationStep
  pos.y = pos.y + p.vy * step + p.ay * accelerationStep
  pos.z = pos.z + p.vz * step + p.az * accelerationStep
  p.vx = p.vx * attenuation + p.ax * step
  p.vy = p.vy * attenuation + p.ay * step
  p.vz = p.vz * attenuation + p.az * step
end

local function advanceConstrained(p, dt)
  local pos = p.pose.position
  -- Bound collision/limiter integration work, including emitter warm-up after a stall.
  local steps = math.max(1, math.min(120, math.ceil(dt * 60)))
  local step = dt / steps
  for _ = 1, steps do
    local vx = p.vx + p.ax * step
    local vy = p.vy + p.ay * step
    local vz = p.vz + p.az * step
    local drag = p.drag
    local factor = 1
    local limit = p.limit
    if limit then
      local speed = math.sqrt(vx*vx + vy*vy + vz*vz)
      if speed > limit.speed then
        factor = (limit.speed + (speed - limit.speed) * math.exp(-limit.decay * step)) / speed
      end
      drag = drag + (limit.sizeDrag or 0) * p.size * speed
    end
    factor = factor * math.exp(-drag * step)
    p.vx, p.vy, p.vz = vx * factor, vy * factor, vz * factor
    pos.x = pos.x + p.vx * step
    pos.y = pos.y + p.vy * step
    pos.z = pos.z + p.vz * step
    local n = p.plane
    if n then
      local penetration = n.distance + p.size * 0.5 - (n.x*pos.x + n.y*pos.y + n.z*pos.z)
      if penetration > 0 then
        pos.x = pos.x + n.x * penetration
        pos.y = pos.y + n.y * penetration
        pos.z = pos.z + n.z * penetration
        local impulse = (1 + n.bounce) * math.min(0, n.x*p.vx + n.y*p.vy + n.z*p.vz)
        p.vx = p.vx - n.x * impulse
        p.vy = p.vy - n.y * impulse
        p.vz = p.vz - n.z * impulse
      end
    end
  end
end

local function advance(p, dt)
  p.age = p.age + dt
  if p.limit or p.plane then
    advanceConstrained(p, dt)
  else
    advanceFree(p, dt)
  end
  local scale = p.pose.scale
  local t = p.age / p.lifetime
  local start, finish = p.size, p.endSize
  if p.peakSize then
    if t < 0.25 then
      finish, t = p.peakSize, t * 4
    else
      start, t = p.peakSize, (t - 0.25) / 0.75
    end
  end
  local size = start + (finish - start) * t
  if p.sizeOverLife then size = p.size * evaluate(p.sizeOverLife, p.age / p.lifetime) end
  scale.x, scale.y, scale.z = size, size, size
  if p.model then p.model:setTransform(p.pose) end
end

local function validateEffect(effect)
  assert(type(effect) == "table" and #effect > 0, "expected an array of particle layers")
  local lifetime = 0
  for _, layer in ipairs(effect) do
    validate(layer)
    lifetime = math.max(lifetime, select(2, bounds(layer.lifetime)))
  end
  return lifetime
end

function Particles.emit(world, effect, origin, normal)
  validateEffect(effect)
  return emit(world, effect, origin, normal, 0)
end

local function copyPoint(p)
  assert(point(p), "expected a finite position")
  return { x = p.x, y = p.y, z = p.z }
end

local Emitter = {}
Emitter.__index = Emitter

function Emitter:setPosition(position)
  self.position = copyPoint(position)
end

-- Removing registration is immediate. Particles already emitted belong to the world.
function Emitter:stop()
  local emitters = self.world.emitters
  if emitters then
    for i, emitter in ipairs(emitters) do
      if emitter == self then
        table.remove(emitters, i)
        break
      end
    end
  end
end

function Particles.start(world, effect, options)
  local lifetime = validateEffect(effect)
  assert(options and finite(options.rate) and options.rate > 0, "expected positive emission rate")
  local normal = copyPoint(options.normal or { x = 0, y = 1, z = 0 })
  local length = math.sqrt(normal.x^2 + normal.y^2 + normal.z^2)
  assert(length > 0 and finite(length), "expected a nonzero emission normal")
  local extent = copyPoint(options.extent or { x = 0, y = 0, z = 0 })
  assert(math.min(extent.x, extent.y, extent.z) >= 0, "emitter extents must be nonnegative")
  local emitter = setmetatable({
    world = world, effect = effect, position = copyPoint(options.position), normal = normal,
    extent = extent, rate = options.rate, fraction = 0, lifetime = lifetime,
  }, Emitter)
  world.emitters = world.emitters or {}
  world.liveParticles = world.liveParticles or {}
  table.insert(world.emitters, emitter)
  return emitter
end

local function replenish(world, emitter, dt)
  local cycles = emitter.fraction + dt * emitter.rate
  assert(finite(cycles), "emission interval overflow")
  local due = math.floor(cycles)
  emitter.fraction = cycles - due
  local available = world.particleLimit - (world.fieldCount or 0) - #world.liveParticles
  -- Skip old emissions after a stall. Count only opportunities that could still be alive.
  local count = math.min(due, available, math.ceil(emitter.lifetime * emitter.rate))
  for i = count - 1, 0, -1 do
    if #world.liveParticles >= world.particleLimit then break end
    local age = (i + emitter.fraction) / emitter.rate
    local center, extent = emitter.position, emitter.extent
    local position = {
      x = center.x + extent.x * (2 * math.random() - 1),
      y = center.y + extent.y * (2 * math.random() - 1),
      z = center.z + extent.z * (2 * math.random() - 1),
    }
    local first = #world.liveParticles + 1
    emit(world, emitter.effect, position, emitter.normal, age)
    for j = first, #world.liveParticles do advance(world.liveParticles[j], age) end
  end
end

function Particles.update(world, dt)
  local active = world.liveParticles
  for i = #active, 1, -1 do
    local p = active[i]
    if p.age + dt >= p.lifetime then
      if p.model then world:remove(p.model) end
      active[i] = active[#active]
      active[#active] = nil
    else
      advance(p, dt)
    end
  end
  for _, emitter in ipairs(world.emitters or {}) do replenish(world, emitter, dt) end
end

function Particles.draw(world, frame)
  for _, p in ipairs(world.liveParticles) do
    if p.art and p.pose.scale.x > 0 then
      local opacity = p.opacityOverLife and evaluate(p.opacityOverLife, p.age / p.lifetime) or 1
      if opacity > 0 then
        frame:billboardAt(p.pose.position, { scale = p.pose.scale.x, rotation = p.rotation, opacity = opacity }, p.art)
      end
    end
  end
end

return Particles
