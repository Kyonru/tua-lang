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
    local a, b, c = 0, 0, -radius * radius
    for _, axis in ipairs(axes) do
      local p = at(origin, delta, mid, axis)
      if p < lo[axis] or p > hi[axis] then
        local bound = p < lo[axis] and lo[axis] or hi[axis]
        local q, d = at(origin, delta, start, axis) - bound, delta[axis]
        a, b, c = a + d * d, b + q * d, c + q * q
      end
    end
    local discriminant = b * b - a * c
    if finish > start and b < 0 and discriminant > 0 then
      local t = start + math.max(0, c / (-b + math.sqrt(discriminant)))
      if t <= finish then
        local normal = contact(origin, delta, lo, hi, radius, t)
        return t, normal, 0
      end
    end
  end
end

return sweep
