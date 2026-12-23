-- Planar IK. Both solvers return the remaining distance to the requested tip.
local IK = {}
local Arm = {}
Arm.__index = Arm
local Chain = {}
Chain.__index = Chain

local function finite(x)
  return type(x) == "number" and math.abs(x) < math.huge
end

local function direction(x, y, fallbackX, fallbackY)
  local distance = math.sqrt(x * x + y * y)
  if distance == 0 then
    return fallbackX, fallbackY, 0
  end
  return x / distance, y / distance, distance
end

local function target(self, x, y, tx, ty)
  assert(finite(x) and finite(y) and finite(tx) and finite(ty), "expected finite IK points")
  local dx, dy, distance = direction(tx - x, ty - y, self.dx, self.dy)
  self.dx, self.dy = dx, dy
  return dx, dy, distance
end

function IK.twoBone(options)
  local a, b = options.upper, options.lower
  assert(finite(a) and a > 0 and finite(b) and b > 0, "expected positive bone lengths")
  local bend = options.bend or 1
  assert(bend == 1 or bend == -1, "bend must be 1 or -1")
  -- Flexion in radians from straight (0) to fully folded (pi).
  local low, high = options.minAngle or 0, options.maxAngle or math.pi
  assert(
    finite(low) and finite(high) and 0 <= low and low <= high and high <= math.pi,
    "invalid flexion limits"
  )
  local function reach(angle)
    if angle == math.pi then
      return math.abs(a - b)
    end
    return math.sqrt((a - b) ^ 2 + 4 * a * b * math.cos(angle / 2) ^ 2)
  end
  return setmetatable({
    a = a,
    b = b,
    bend = bend,
    min = reach(high),
    max = reach(low),
    dx = 1,
    dy = 0,
    x = a,
    y = 0,
    tx = a + b,
    ty = 0,
  }, Arm)
end

function Arm:solve(x, y, tx, ty)
  local dx, dy, distance = target(self, x, y, tx, ty)
  local r = math.max(self.min, math.min(distance, self.max))
  local a, b = self.a, self.b
  local along = r == 0 and 0 or (r + (a - b) * (a + b) / r) * 0.5
  local side = self.bend * math.sqrt(math.max(0, a * a - along * along))
  self.x, self.y = x + dx * along - dy * side, y + dy * along + dx * side
  self.tx, self.ty = x + dx * r, y + dy * r
  return math.abs(distance - r)
end

function Arm:joint()
  return self.x, self.y
end

function Arm:tip()
  return self.tx, self.ty
end

function IK.chain(options)
  local lengths = options.lengths
  local iterations, tolerance = options.iterations or 8, options.tolerance or 0.5
  assert(
    finite(iterations) and iterations >= 1 and iterations % 1 == 0,
    "expected positive iteration count"
  )
  assert(finite(tolerance) and tolerance >= 0, "expected nonnegative tolerance")
  assert(type(lengths) == "table" and #lengths > 0, "expected at least one bone")
  local bones, xs, ys = {}, { 0 }, { 0 }
  local total, longest = 0, 1
  for i = 1, #lengths do
    local length = lengths[i]
    assert(finite(length) and length > 0, "expected positive bone lengths")
    bones[i] = length
    if length > bones[longest] then
      longest = i
    end
    total = total + length
    xs[i + 1], ys[i + 1] = total, 0
  end
  return setmetatable({
    lengths = bones,
    xs = xs,
    ys = ys,
    longest = longest,
    min = math.max(0, 2 * bones[longest] - total),
    max = total,
    iterations = iterations,
    tolerance = tolerance,
    dx = 1,
    dy = 0,
  }, Chain)
end

-- Place one free end at a fixed distance from its anchored neighbor.
local function place(xs, ys, i, anchor, length, dx, dy)
  local x, y = xs[anchor], ys[anchor]
  local ux, uy = direction(xs[i] - x, ys[i] - y, dx, dy)
  xs[i], ys[i] = x + ux * length, y + uy * length
end

function Chain:solve(x, y, tx, ty)
  local dx, dy, distance = target(self, x, y, tx, ty)
  local xs, ys, lengths = self.xs, self.ys, self.lengths
  local n = #lengths
  if distance >= self.max or (self.min > 0 and distance <= self.min) then
    xs[1], ys[1] = x, y
    for i = 1, n do
      local length = lengths[i]
      if distance < self.max and i ~= self.longest then
        length = -length
      end
      xs[i + 1], ys[i + 1] = xs[i] + dx * length, ys[i] + dy * length
    end
    return math.max(distance - self.max, self.min - distance)
  end

  -- Translate the last pose with the root. Seed a bend when a straight
  -- chain would otherwise stay collinear through every FABRIK pass.
  local ox, oy = x - xs[1], y - ys[1]
  local straight = true
  for i = 1, n + 1 do
    xs[i], ys[i] = xs[i] + ox, ys[i] + oy
    if math.abs((xs[i] - x) * dy - (ys[i] - y) * dx) > self.max * 1e-8 then
      straight = false
    end
  end
  if straight then
    for i = 2, n do
      local lift = math.sin(math.pi * (i - 1) / n) * self.max * 0.25
      xs[i], ys[i] = xs[i] - dy * lift, ys[i] + dx * lift
    end
  end
  local errorDistance
  for _ = 1, self.iterations do
    xs[n + 1], ys[n + 1] = tx, ty
    for i = n, 1, -1 do
      place(xs, ys, i, i + 1, lengths[i], -dx, -dy)
    end
    xs[1], ys[1] = x, y
    for i = 1, n do
      place(xs, ys, i + 1, i, lengths[i], dx, dy)
    end
    errorDistance = math.sqrt((xs[n + 1] - tx) ^ 2 + (ys[n + 1] - ty) ^ 2)
    if errorDistance <= self.tolerance then
      break
    end
  end
  return errorDistance
end

function Chain:joint(index)
  assert(self.xs[index], "invalid IK joint index")
  return self.xs[index], self.ys[index]
end

function Chain:tip()
  local n = #self.xs
  return self.xs[n], self.ys[n]
end

return IK
