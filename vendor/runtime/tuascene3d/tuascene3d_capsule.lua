-- An upright capsule against an upright box is a swept point against a
-- vertically extended box, rounded by the capsule radius.
local axes = { "x", "y", "z" }
local function at(origin, delta, t, axis)
  return origin[axis] + delta[axis] * t
end

local function separation(p, lo, hi)
  return p - math.max(lo, math.min(hi, p))
end

local function contact(origin, delta, lo, hi, radius, t)
  local n = {}
  local length2 = 0
  for _, axis in ipairs(axes) do
    n[axis] = separation(at(origin, delta, t, axis), lo[axis], hi[axis])
    length2 = length2 + n[axis] * n[axis]
  end
  local length = math.sqrt(length2)
  if length > 0 then
    for _, axis in ipairs(axes) do
      n[axis] = n[axis] / length
    end
    return n, math.max(0, radius - length)
  end
  local nearest = math.huge
  local face, sign
  for _, axis in ipairs(axes) do
    local p = at(origin, delta, t, axis)
    local low, high = p - lo[axis], hi[axis] - p
    if low < nearest then
      nearest, face, sign = low, axis, -1
    end
    if high < nearest then
      nearest, face, sign = high, axis, 1
    end
  end
  n[face] = sign
  return n, radius + nearest
end

local function activeAxis(origin, delta, lo, hi, mid, start)
  local p = origin + delta * mid
  if p < lo then
    return origin + delta * start - lo, delta
  end
  if p > hi then
    return origin + delta * start - hi, delta
  end
  return 0, 0
end

local function sweep(box, origin, delta, radius, height)
  local lo = { x = box.lo.x, y = box.lo.y - height + radius, z = box.lo.z }
  local hi = { x = box.hi.x, y = box.hi.y - radius, z = box.hi.z }
  local breaks = { 0, 1 }
  local gap2 = 0
  for _, axis in ipairs(axes) do
    local p, d = origin[axis], delta[axis]
    if math.max(p, p + d) < lo[axis] - radius or math.min(p, p + d) > hi[axis] + radius then
      return
    end
    local gap = separation(p, lo[axis], hi[axis])
    gap2 = gap2 + gap * gap
    if d ~= 0 then
      local a, b = (lo[axis] - p) / d, (hi[axis] - p) / d
      if a > 0 and a < 1 then
        breaks[#breaks + 1] = a
      end
      if b > 0 and b < 1 then
        breaks[#breaks + 1] = b
      end
    end
  end
  if gap2 < radius * radius then
    local n, depth = contact(origin, delta, lo, hi, radius, 0)
    if depth > radius * 1e-10 then
      return 0, n, depth
    end
  end
  table.sort(breaks)
  -- Between slab crossings, squared distance to the core is a quadratic.
  for i = 2, #breaks do
    local start, finish = breaks[i - 1], breaks[i]
    local mid = (start + finish) * 0.5
    local x, dx = activeAxis(origin.x, delta.x, lo.x, hi.x, mid, start)
    local y, dy = activeAxis(origin.y, delta.y, lo.y, hi.y, mid, start)
    local z, dz = activeAxis(origin.z, delta.z, lo.z, hi.z, mid, start)
    local b = x * dx + y * dy + z * dz
    local c = x * x + y * y + z * z - radius * radius
    -- Perpendicular clearance stays accurate on a long path past a thin edge.
    local cx, cy, cz = y * dz - z * dy, z * dx - x * dz, x * dy - y * dx
    local scaledRadius2 = (dx * dx + dy * dy + dz * dz) * radius * radius
    local discriminant = scaledRadius2 - (cx * cx + cy * cy + cz * cz)
    if finish > start and b < 0 and discriminant > 1e-12 * scaledRadius2 then
      local t = start + math.max(0, c / (-b + math.sqrt(discriminant)))
      if t <= finish then
        local normal = contact(origin, delta, lo, hi, radius, t)
        return t, normal, 0
      end
    end
  end
end

-- The target spine is a zero-width box. Expanding the moving capsule radius
-- by the target radius gives the exact swept distance between the two spines.
local function againstCharacter(target, feet, delta, radius, height)
  local r = target.shape.radius
  local origin = { x = feet.x, y = feet.y - r, z = feet.z }
  return sweep(target, origin, delta, radius + r, height + 2 * r)
end

-- Entry into a sphere (or a circle when y and dy are zero). Computing the
-- perpendicular distance by cross product preserves tangent hits on long rays.
local function roundEntry(x, y, z, dx, dy, dz, radius)
  local speed2 = dx * dx + dy * dy + dz * dz
  if speed2 == 0 then
    return
  end
  local cx, cy, cz = y * dz - z * dy, z * dx - x * dz, x * dy - y * dx
  local discriminant = speed2 * radius * radius - (cx * cx + cy * cy + cz * cz)
  if discriminant >= 0 then
    return (-(x * dx + y * dy + z * dz) - math.sqrt(discriminant)) / speed2
  end
end

local function entry(x, originY, z, low, high, radius, dx, dy, dz, limit)
  local y = separation(originY, low, high)
  local d2 = x * x + y * y + z * z
  if d2 <= radius * radius then
    return 0, d2 < radius * radius
  end
  local best = roundEntry(x, 0, z, dx, 0, dz, radius)
  if best then
    local atY = originY + dy * best
    if best < 0 or best > limit or atY < low or atY > high then
      best = nil
    end
  end
  for endpoint = 1, 2 do
    local centerY = endpoint == 1 and low or high
    local t = roundEntry(x, originY - centerY, z, dx, dy, dz, radius)
    if t and t >= 0 and t <= limit and (not best or t < best) then
      best = t
    end
  end
  return best, false
end

local function rayCharacter(target, origin, direction, limit)
  local x, z = origin.x - target.lo.x, origin.z - target.lo.z
  local low, high, radius = target.lo.y, target.hi.y, target.shape.radius
  local dx, dy, dz = direction.x, direction.y, direction.z
  local best, inside = entry(x, origin.y, z, low, high, radius, dx, dy, dz, limit)
  if inside then
    return 0, { x = 0, y = 0, z = 0 }, true
  end
  if best then
    return best,
      {
        x = (x + dx * best) / radius,
        y = separation(origin.y + dy * best, low, high) / radius,
        z = (z + dz * best) / radius,
      },
      false
  end
end

return { box = sweep, character = againstCharacter, rayCharacter = rayCharacter, entry = entry }
