-- Continuous sphere against the exterior of a solid heightfield. For an upright
-- capsule, translating the downward-filled terrain by its vertical spine leaves
-- the same solid: only the lower sphere center is needed.
local function point(x, y, z)
  return { x = x, y = y, z = z }
end
local function add(a, d, t)
  return point(a.x + d.x * t, a.y + d.y * t, a.z + d.z * t)
end

local function initial(query, x, y, z, nx, ny, nz)
  local squared = x * x + y * y + z * z
  if squared >= query.nearest then
    return
  end
  query.nearest = squared
  if squared == 0 then
    query.nx, query.ny, query.nz = nx, ny, nz
  else
    local scale = (query.inside and -1 or 1) / math.sqrt(squared)
    query.nx, query.ny, query.nz = x * scale, y * scale, z * scale
  end
end

-- First entering root of |q + t*v| = radius, for an edge line or vertex.
local function root(query, x, y, z, dx, dy, dz)
  local b = x * dx + y * dy + z * dz
  if b >= 0 then
    return
  end
  local cx, cy, cz = y * dz - z * dy, z * dx - x * dz, x * dy - y * dx
  local ar2 = (dx * dx + dy * dy + dz * dz) * query.radius ^ 2
  local disc = ar2 - (cx * cx + cy * cy + cz * cz)
  if disc <= ar2 * 1e-12 then
    return
  end
  local t = (x * x + y * y + z * z - query.radius ^ 2) / (-b + math.sqrt(disc))
  if t >= -1e-12 and t <= query.limit then
    return math.max(0, t)
  end
end

local function contact(query, t, x, y, z)
  local scale = 1 / math.sqrt(x * x + y * y + z * z)
  query.limit, query.hx, query.hy, query.hz = t, x * scale, y * scale, z * scale
end

local function segment(query, a, b, nx, ny, nz)
  local tx, ty, tz = b.x - a.x, b.y - a.y, b.z - a.z
  local length2 = tx * tx + ty * ty + tz * tz
  local center, d = query.center, query.delta
  local x, y, z = center.x - a.x, center.y - a.y, center.z - a.z
  local u = (x * tx + y * ty + z * tz) / length2
  local closest = math.max(0, math.min(1, u))
  initial(query, x - tx * closest, y - ty * closest, z - tz * closest, nx, ny, nz)
  if query.still then
    return
  end
  local rate = (d.x * tx + d.y * ty + d.z * tz) / length2
  local qx, qy, qz = x - tx * u, y - ty * u, z - tz * u
  local vx, vy, vz = d.x - tx * rate, d.y - ty * rate, d.z - tz * rate
  local t = root(query, qx, qy, qz, vx, vy, vz)
  if t and u + rate * t >= 0 and u + rate * t <= 1 then
    contact(query, t, qx + t * vx, qy + t * vy, qz + t * vz)
  end
  t = root(query, x, y, z, d.x, d.y, d.z)
  if t then
    contact(query, t, x + t * d.x, y + t * d.y, z + t * d.z)
  end
end

local function insideEdge(a, b, x, y, z, nx, ny, nz)
  local dx, dy, dz = b.x - a.x, b.y - a.y, b.z - a.z
  x, y, z = x - a.x, y - a.y, z - a.z
  return (dy * z - dz * y) * nx + (dz * x - dx * z) * ny + (dx * y - dy * x) * nz >= 0
end

local function projectsInside(a, b, c, x, y, z, nx, ny, nz)
  return insideEdge(a, b, x, y, z, nx, ny, nz)
    and insideEdge(b, c, x, y, z, nx, ny, nz)
    and insideEdge(c, a, x, y, z, nx, ny, nz)
end

local function triangle(query, a, b, c)
  local ux, uy, uz = b.x - a.x, b.y - a.y, b.z - a.z
  local vx, vy, vz = c.x - a.x, c.y - a.y, c.z - a.z
  local nx, ny, nz = uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx
  local scale = 1 / math.sqrt(nx * nx + ny * ny + nz * nz)
  nx, ny, nz = nx * scale, ny * scale, nz * scale
  local p, d = query.center, query.delta
  local distance = (p.x - a.x) * nx + (p.y - a.y) * ny + (p.z - a.z) * nz
  if projectsInside(a, b, c, p.x, p.y, p.z, nx, ny, nz) then
    initial(query, distance * nx, distance * ny, distance * nz, nx, ny, nz)
  end
  local speed = d.x * nx + d.y * ny + d.z * nz
  if speed < 0 then
    local t = (query.radius - distance) / speed
    if t >= -1e-12 and t <= query.limit then
      t = math.max(t, 0)
      if projectsInside(a, b, c, p.x + t * d.x, p.y + t * d.y, p.z + t * d.z, nx, ny, nz) then
        query.limit, query.hx, query.hy, query.hz = t, nx, ny, nz
      end
    end
  end
  segment(query, a, b, nx, ny, nz)
  segment(query, b, c, nx, ny, nz)
  segment(query, c, a, nx, ny, nz)
end

-- Only the outside rim has vertical faces. The artificial bottom of a rim
-- quad sits below both the swept volume and its initial nearest-surface bound.
local function rim(query, a, b, bottom)
  local c, d = point(b.x, bottom, b.z), point(a.x, bottom, a.z)
  triangle(query, b, a, d)
  triangle(query, b, d, c)
end

local function scan(grid, item, center, delta, radius)
  local xMax, zMax = grid.ox + grid.cellsX * grid.sx, grid.oz + grid.cellsZ * grid.sz
  local bound = radius
  local inside = false
  if center.x >= grid.ox and center.x <= xMax and center.z >= grid.oz and center.z <= zMax then
    local depth = item.field:surface(center.x, center.z) - center.y
    inside = depth > 0
    if inside then
      bound = math.max(bound, depth)
    end
  end
  local query = {
    center = center,
    delta = delta,
    radius = radius,
    nearest = math.huge,
    limit = 1,
    inside = inside,
    still = delta.x == 0 and delta.y == 0 and delta.z == 0,
  }
  local function range(low, high, origin, spacing, count)
    return math.max(0, math.ceil((low - origin) / spacing) - 1),
      math.min(count - 1, math.floor((high - origin) / spacing))
  end
  local z0, z1 = range(
    math.min(center.z - bound, center.z + delta.z - radius),
    math.max(center.z + bound, center.z + delta.z + radius),
    grid.oz,
    grid.sz,
    grid.cellsZ
  )
  local lowY = math.min(center.y - bound, center.y + delta.y - radius)
  local stride = grid.cellsX + 1
  for j = z0, z1 do
    local row = grid.oz + j * grid.sz
    local first, last = 0, 1
    if delta.z ~= 0 then
      local a = (row - radius - center.z) / delta.z
      local b = (row + grid.sz + radius - center.z) / delta.z
      first, last = math.max(0, math.min(a, b)), math.min(1, math.max(a, b))
    end
    local left, right = math.huge, -math.huge
    if first <= last then
      local a, b = center.x + delta.x * first, center.x + delta.x * last
      left, right = math.min(a, b) - radius, math.max(a, b) + radius
    end
    -- A deep embedded start can need a wider search for its nearest exit.
    if inside and center.z + bound >= row and center.z - bound <= row + grid.sz then
      left, right = math.min(left, center.x - bound), math.max(right, center.x + bound)
    end
    local x0, x1 = range(left, right, grid.ox, grid.sx, grid.cellsX)
    for i = x0, x1 do
      local k = j * stride + i + 1
      local a, b, c, d =
        item.corners[k], item.corners[k + 1], item.corners[k + stride], item.corners[k + stride + 1]
      if math.max(a.y, b.y, c.y, d.y) >= lowY then
        triangle(query, a, c, b)
        triangle(query, b, c, d)
        local bottom = math.min(lowY, a.y, b.y, c.y, d.y) - math.max(1, bound)
        if i == 0 then
          rim(query, a, c, bottom)
        end
        if j == 0 then
          rim(query, b, a, bottom)
        end
        if i == grid.cellsX - 1 then
          rim(query, d, b, bottom)
        end
        if j == grid.cellsZ - 1 then
          rim(query, c, d, bottom)
        end
      end
    end
  end
  local distance = math.sqrt(query.nearest)
  if inside or radius - distance > radius * 1e-10 then
    return 0, point(query.nx, query.ny, query.nz), inside and radius + distance or radius - distance
  end
  if query.hx then
    return query.limit, point(query.hx, query.hy, query.hz), 0
  end
end

local stationary = point(0, 0, 0)

return function(grid, item, feet, delta, radius)
  local center = point(feet.x, feet.y + radius, feet.z)
  local t, normal, depth = scan(grid, item, center, delta, radius)
  if t == 0 and depth > 0 then
    -- At a concave join, resolving the nearest face can push into its neighbor.
    -- Verify the correction. A downward cast from above yields a clear vertical
    -- exit for this downward-filled field if one face alone is insufficient.
    local _, _, remaining = scan(grid, item, add(center, normal, depth), stationary, radius)
    if remaining and remaining > radius * 1e-9 then
      local high = item.bounds[#item.bounds].y + 2 * radius
      local lift = high - center.y
      local entry = scan(grid, item, point(center.x, high, center.z), point(0, -lift, 0), radius)
      if entry then
        return 0, point(0, 1, 0), (1 - entry) * lift
      end
    end
  end
  return t, normal, depth
end
