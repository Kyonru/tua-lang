-- Exact damped oscillator for a constant target. No global clock or registry.
local Spring = {}
local Scalar = {}
Scalar.__index = Scalar
local Vector = {}
Vector.__index = Vector

local function finite(value)
  return type(value) == "number" and math.abs(value) < math.huge
end

local function axis(position)
  assert(finite(position), "expected a finite spring position")
  return setmetatable({ position = position, target = position, velocity = 0 }, Scalar)
end

local function configure(self, options)
  options = options or {}
  local frequency = options.frequency or 5
  local damping = options.damping or 1
  local threshold = options.threshold or 0.0001
  assert(finite(frequency) and frequency > 0, "spring frequency must be positive")
  assert(finite(damping) and damping >= 0, "spring damping must be nonnegative")
  assert(finite(threshold) and threshold >= 0, "spring threshold must be nonnegative")
  self.omega = 2 * math.pi * frequency
  self.damping = damping
  self.threshold = threshold
  return self
end

function Spring.new(position, options)
  return configure(axis(position), options)
end

-- Cache the transition matrix for fixed ticks. In the overdamped case
-- evaluate the two negative exponents separately to avoid cosh overflow.
local function coefficients(self, dt)
  if dt ~= nil and dt == self.dt then
    return
  end
  assert(finite(dt) and dt >= 0, "spring delta must be finite and nonnegative")
  local w, z = self.omega, self.damping
  local a = w * z
  local c, s
  if z < 1 then
    local b = w * math.sqrt(1 - z * z)
    local decay = math.exp(-a * dt)
    c = decay * math.cos(b * dt)
    s = decay * math.sin(b * dt) / b
  elseif z == 1 then
    c = math.exp(-w * dt)
    s = c * dt
  else
    local b = w * math.sqrt(z * z - 1)
    local slow = math.exp(-w * w / (a + b) * dt)
    local fast = math.exp(-(a + b) * dt)
    c = (slow + fast) * 0.5
    s = (slow - fast) / (2 * b)
  end
  self.dt = dt
  self.xx, self.xv = c + a * s, s
  self.vx, self.vv = -w * w * s, c - a * s
end

local function advance(state, matrix)
  local target = state.target
  assert(finite(target), "expected a finite spring target")
  local offset, velocity = state.position - target, state.velocity
  if matrix.dt == 0 or (offset == 0 and velocity == 0) then
    return state.position
  end
  local x = matrix.xx * offset + matrix.xv * velocity
  local v = matrix.vx * offset + matrix.vv * velocity
  if math.abs(x) <= matrix.threshold and math.abs(v) <= matrix.threshold then
    x, v = 0, 0
  end
  state.position, state.velocity = target + x, v
  return state.position
end

function Scalar:update(dt)
  coefficients(self, dt)
  return advance(self, self)
end

function Scalar:impulse(speed)
  assert(finite(speed), "expected a finite spring impulse")
  self.velocity = self.velocity + speed
end

function Scalar:reset(value)
  assert(finite(value), "expected a finite spring position")
  self.position, self.target, self.velocity = value, value, 0
end

function Scalar:isSleeping()
  return self.position == self.target and self.velocity == 0
end

-- Vector springs share one matrix and return components without packing.
function Spring.vec2(x, y, options)
  return configure(setmetatable({ x = axis(x), y = axis(y) }, Vector), options)
end

function Spring.vec3(x, y, z, options)
  local vector = Spring.vec2(x, y, options)
  vector.z = axis(z)
  return vector
end

local function checkComponents(self, x, y, z)
  assert(finite(x) and finite(y), "expected finite x and y")
  if self.z then
    assert(finite(z), "expected a finite z")
  else
    assert(z == nil, "expected two components")
  end
end

function Vector:setTarget(x, y, z)
  checkComponents(self, x, y, z)
  self.x.target, self.y.target = x, y
  if self.z then
    self.z.target = z
  end
end

function Vector:impulse(x, y, z)
  checkComponents(self, x, y, z)
  self.x:impulse(x)
  self.y:impulse(y)
  if self.z then
    self.z:impulse(z)
  end
end

function Vector:reset(x, y, z)
  checkComponents(self, x, y, z)
  self.x:reset(x)
  self.y:reset(y)
  if self.z then
    self.z:reset(z)
  end
end

function Vector:isSleeping()
  return self.x:isSleeping() and self.y:isSleeping() and (not self.z or self.z:isSleeping())
end

function Vector:update(dt)
  coefficients(self, dt)
  local x, y = advance(self.x, self), advance(self.y, self)
  if self.z then
    return x, y, advance(self.z, self)
  end
  return x, y
end

return Spring
