-- Sweep the lower sphere center against a wedge extruded down by the distance
-- between capsule centers. The core is a convex polygon in XY times a Z interval.
local function crossing(times, distance, speed)
  if speed ~= 0 then
    local t = -distance / speed
    if t > 0 and t < 1 then
      times[#times + 1] = t
    end
  end
end

local function edge(edges, times, x, y, dx, dy, tx, ty, length, px, py)
  local nx, ny = ty, -tx
  local along = (px - x) * tx + (py - y) * ty
  local side = (px - x) * nx + (py - y) * ny
  local travel = dx * tx + dy * ty
  local outward = dx * nx + dy * ny
  edges[#edges + 1] = {
    tx = tx,
    ty = ty,
    nx = nx,
    ny = ny,
    length = length,
    along = along,
    side = side,
    travel = travel,
    outward = outward,
  }
  -- At these boundaries the closest feature can change between the interior,
  -- edge line and endpoint. Within each interval the separation is affine.
  crossing(times, side, outward)
  crossing(times, along, travel)
  crossing(times, along - length, travel)
end

local function separation(edges, z, dz, halfDepth, t)
  local nearest2 = math.huge
  local qx, qy, vx, vy
  local maxSide, nx, ny, nz = -math.huge, 0, 0, 0
  for _, e in ipairs(edges) do
    local side = e.side + t * e.outward
    if side > maxSide then
      maxSide, nx, ny = side, e.nx, e.ny
    end
    local along = e.along + t * e.travel
    local gap = along - math.max(0, math.min(e.length, along))
    local d2 = side * side + gap * gap
    if d2 < nearest2 then
      nearest2 = d2
      qx, qy = side * e.nx + gap * e.tx, side * e.ny + gap * e.ty
      local tangent = gap ~= 0 and e.travel or 0
      vx, vy = e.outward * e.nx + tangent * e.tx, e.outward * e.ny + tangent * e.ty
    end
  end
  if maxSide <= 0 then
    qx, qy, vx, vy = 0, 0, 0, 0
  end
  local pz = z + t * dz
  local qz = pz - math.max(-halfDepth, math.min(halfDepth, pz))
  local sideZ = math.abs(pz) - halfDepth
  if sideZ > maxSide then
    maxSide, nx, ny, nz = sideZ, 0, 0, pz >= 0 and 1 or -1
  end
  return qx, qy, qz, vx, vy, qz ~= 0 and dz or 0, maxSide, nx, ny, nz
end

return function(box, origin, delta, radius, height)
  local w, h, depth = box.rampHalf.x, box.rampHalf.y, box.rampHalf.z
  local x, y, z = origin.x - box.center.x, origin.y - box.center.y + radius, origin.z - box.center.z
  local dx, dy, dz = delta.x, delta.y, delta.z
  local extension = height - 2 * radius
  if
    math.min(x, x + dx) > w + radius
    or math.max(x, x + dx) < -w - radius
    or math.min(y, y + dy) > h + radius
    or math.max(y, y + dy) < -h - extension - radius
    or math.min(z, z + dz) > depth + radius
    or math.max(z, z + dz) < -depth - radius
  then
    return
  end
  local times, edges = { 0, 1 }, {}
  local bottom = -h - extension
  edge(edges, times, -w, bottom, dx, dy, 1, 0, 2 * w, x, y)
  edge(edges, times, w, bottom, dx, dy, 0, 1, h - bottom, x, y)
  local slope = box.slopeNormal
  edge(edges, times, w, h, dx, dy, -slope.y, slope.x, 2 * w / slope.y, x, y)
  if extension > 0 then
    edge(edges, times, -w, -h, dx, dy, 0, -1, extension, x, y)
  end
  crossing(times, z - depth, dz)
  crossing(times, z + depth, dz)
  local qx, qy, qz, _, _, _, side, nx, ny, nz = separation(edges, z, dz, depth, 0)
  if side <= 0 then
    return 0, { x = nx, y = ny, z = nz }, radius - side
  end
  local distance = math.sqrt(qx * qx + qy * qy + qz * qz)
  if radius - distance > radius * 1e-10 then
    return 0, { x = qx / distance, y = qy / distance, z = qz / distance }, radius - distance
  end
  if dx == 0 and dy == 0 and dz == 0 then
    return
  end
  table.sort(times)
  for i = 2, #times do
    local first, last = times[i - 1], times[i]
    if last > first then
      local mid = (first + last) / 2
      local mx, my, mz, vx, vy, vz = separation(edges, z, dz, depth, mid)
      local offset = first - mid
      qx, qy, qz = mx + vx * offset, my + vy * offset, mz + vz * offset
      local a = vx * vx + vy * vy + vz * vz
      local b = qx * vx + qy * vy + qz * vz
      local c = qx * qx + qy * qy + qz * qz - radius * radius
      -- Compare the line’s perpendicular clearance to the radius. Subtracting
      -- b² - a*c loses precision on long sweeps and can turn tangency into a hit.
      local cx, cy, cz = qy * vz - qz * vy, qz * vx - qx * vz, qx * vy - qy * vx
      local scaledRadius2 = a * radius * radius
      local disc = scaledRadius2 - (cx * cx + cy * cy + cz * cz)
      if b < 0 and disc > 1e-12 * scaledRadius2 then
        local step = math.max(0, c / (-b + math.sqrt(disc)))
        if step <= last - first then
          local hx, hy, hz = qx + step * vx, qy + step * vy, qz + step * vz
          local len = math.sqrt(hx * hx + hy * hy + hz * hz)
          return first + step, { x = hx / len, y = hy / len, z = hz / len }, 0
        end
      end
    end
  end
end
