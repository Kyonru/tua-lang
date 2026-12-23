-- Row-major world-space vertex samples. All surface queries share the B-C diagonal.
local function finite(v)
  return type(v) == "number" and v > -math.huge and v < math.huge
end

local fields = setmetatable({}, { __mode = "k" })

local function create(spec, samples)
  local generated = type(samples) == "function"
  assert(
    type(spec) == "table" and (generated or type(samples) == "table"),
    "heightfield expects a grid and a sample array or function"
  )
  local cellsX, cellsZ = spec.cellsX, spec.cellsZ
  assert(finite(cellsX) and cellsX > 0 and cellsX % 1 == 0, "cellsX must be a positive integer")
  assert(finite(cellsZ) and cellsZ > 0 and cellsZ % 1 == 0, "cellsZ must be a positive integer")
  local ox, oz = spec.originX, spec.originZ
  local sx, sz = spec.spacingX, spec.spacingZ
  assert(finite(ox) and finite(oz), "heightfield origin must be finite")
  assert(
    finite(sx) and finite(sz) and sx > 0 and sz > 0,
    "heightfield spacing must be finite and positive"
  )
  assert(finite(ox + cellsX * sx) and finite(oz + cellsZ * sz), "heightfield bounds must be finite")
  local count = (cellsX + 1) * (cellsZ + 1)
  if not generated then
    assert(#samples == count, "heightfield sample count mismatch")
  end
  local heights = {}
  for i = 1, count do
    local value
    if generated then
      local column = (i - 1) % (cellsX + 1)
      local row = math.floor((i - 1) / (cellsX + 1))
      value = samples(ox + column * sx, oz + row * sz)
    else
      value = samples[i]
    end
    if not finite(value) then
      error("expected a finite height at sample " .. i)
    end
    heights[i] = value
  end

  local function corners(i, j)
    local index = j * (cellsX + 1) + i + 1
    return heights[index],
      heights[index + 1],
      heights[index + cellsX + 1],
      heights[index + cellsX + 2]
  end

  local function cellIndex(grid, count)
    return math.max(0, math.min(count - 1, math.floor(grid)))
  end

  local function facePlane(a, b, c, d, upper)
    if upper then
      return b + c - d, d - c, d - b
    end
    return a, b - a, c - a
  end

  local function surface(x, z)
    local u, v = (x - ox) / sx, (z - oz) / sz
    local i, j = cellIndex(u, cellsX), cellIndex(v, cellsZ)
    u, v = u - i, v - j
    local a, b, c, d = corners(i, j)
    local base, gx, gz = facePlane(a, b, c, d, u + v > 1)
    return base + gx * u + gz * v, gx / sx, gz / sz
  end

  -- Extrema of each clipped triangle occur at a rectangle corner or where
  -- the cell diagonal crosses the rectangle boundary.
  local function footprintRange(x0, z0, x1, z1)
    local left, right = (x0 - ox) / sx, (x1 - ox) / sx
    local near, far = (z0 - oz) / sz, (z1 - oz) / sz
    if left < 0 or near < 0 or right > cellsX or far > cellsZ or left >= right or near >= far then
      return nil, nil
    end
    local low, high = math.huge, -math.huge
    for j = math.floor(near), math.ceil(far) - 1 do
      for i = math.floor(left), math.ceil(right) - 1 do
        local u0, u1 = math.max(0, left - i), math.min(1, right - i)
        local v0, v1 = math.max(0, near - j), math.min(1, far - j)
        local a, b, c, d = corners(i, j)
        local function sample(u, v)
          local base, gx, gz = facePlane(a, b, c, d, u + v > 1)
          local h = base + gx * u + gz * v
          low, high = math.min(low, h), math.max(high, h)
        end
        sample(u0, v0)
        sample(u0, v1)
        sample(u1, v0)
        sample(u1, v1)
        local first, last = math.max(u0, 1 - v1), math.min(u1, 1 - v0)
        if first <= last then
          sample(first, 1 - first)
          sample(last, 1 - last)
        end
      end
    end
    return low, high
  end

  local function crossing(pos, dir, cell)
    if dir == 0 then
      return math.huge
    end
    local edge = dir > 0 and cell + 1 or cell
    return (edge - pos) / dir
  end

  local function axisInterval(pos, dir, extent)
    if dir == 0 then
      if pos < 0 or pos > extent then
        return math.huge, -math.huge
      end
      return -math.huge, math.huge
    end
    local first, last = -pos / dir, (extent - pos) / dir
    return math.min(first, last), math.max(first, last)
  end

  -- Walk the crossed grid cells and intersect their two triangular faces.
  local function rayDepth(x, y, z, dx, dy, dz)
    local u, v = (x - ox) / sx, (z - oz) / sz
    local du, dv = dx / sx, dz / sz
    local enterX, exitX = axisInterval(x - ox, dx, cellsX * sx)
    local enterZ, exitZ = axisInterval(z - oz, dz, cellsZ * sz)
    local entry, limit = math.max(0, enterX, enterZ), math.min(exitX, exitZ)
    if entry > limit then
      return math.huge
    end
    if y + dy * entry <= surface(x + dx * entry, z + dz * entry) then
      return entry
    end
    local i = cellIndex(u + du * entry, cellsX)
    local j = cellIndex(v + dv * entry, cellsZ)
    while i >= 0 and i < cellsX and j >= 0 and j < cellsZ do
      local tx, tz = crossing(u, du, i), crossing(v, dv, j)
      local leave = math.min(tx, tz)
      local a, b, c, d = corners(i, j)
      local nearest = math.huge
      for face = 1, 2 do
        local base, gx, gz = facePlane(a, b, c, d, face == 2)
        local rate = dy - (gx * du + gz * dv)
        if rate < 0 then
          local t = (base + gx * (u - i) + gz * (v - j) - y) / rate
          local diagonal = u - i + v - j + (du + dv) * t
          if
            t >= entry
            and t <= leave
            and t <= limit
            and ((face == 1 and diagonal <= 1.000001) or (face == 2 and diagonal >= 0.999999))
          then
            nearest = math.min(nearest, math.max(0, t))
          end
        end
      end
      if nearest < math.huge or leave >= limit then
        return nearest
      end
      if tx <= tz then
        i = i + (du > 0 and 1 or -1)
      end
      if tz <= tx then
        j = j + (dv > 0 and 1 or -1)
      end
      entry = leave
    end
    return math.huge
  end

  local field = {}
  function field:grid()
    return {
      originX = ox,
      originZ = oz,
      spacingX = sx,
      spacingZ = sz,
      cellsX = cellsX,
      cellsZ = cellsZ,
    }
  end
  function field:surface(x, z)
    assert(finite(x) and finite(z), "expected finite surface coordinates")
    return surface(x, z)
  end
  function field:footprintRange(x0, z0, x1, z1)
    assert(
      finite(x0) and finite(z0) and finite(x1) and finite(z1),
      "expected finite footprint bounds"
    )
    return footprintRange(x0, z0, x1, z1)
  end
  function field:corners(i, j)
    assert(
      finite(i)
        and i >= 0
        and i < cellsX
        and i % 1 == 0
        and finite(j)
        and j >= 0
        and j < cellsZ
        and j % 1 == 0,
      "cell outside heightfield"
    )
    return corners(i, j)
  end
  function field:rayDepth(x, y, z, dx, dy, dz)
    assert(
      finite(x) and finite(y) and finite(z) and finite(dx) and finite(dy) and finite(dz),
      "expected a finite origin and direction"
    )
    return rayDepth(x, y, z, dx, dy, dz)
  end
  fields[field] =
    { cellsX = cellsX, cellsZ = cellsZ, ox = ox, oz = oz, sx = sx, sz = sz, heights = heights }
  return field
end

local function geometry(field)
  local grid = assert(fields[field], "addTerrain expects a Scene3D heightfield")
  local points, faces, edges = {}, {}, {}
  local low, high = math.huge, -math.huge
  local stride = grid.cellsX + 1
  for j = 0, grid.cellsZ do
    for i = 0, grid.cellsX do
      local a = j * stride + i + 1
      low, high = math.min(low, grid.heights[a]), math.max(high, grid.heights[a])
      points[a] = { x = grid.ox + i * grid.sx, y = grid.heights[a], z = grid.oz + j * grid.sz }
      if i < grid.cellsX then
        edges[#edges + 1] = { a, a + 1 }
      end
      if j < grid.cellsZ then
        edges[#edges + 1] = { a, a + stride }
      end
      if i < grid.cellsX and j < grid.cellsZ then
        local b, c, d = a + 1, a + stride, a + stride + 1
        edges[#edges + 1] = { b, c }
        faces[#faces + 1] = { a, c, b, 1 }
        faces[#faces + 1] = { b, c, d, 1 }
      end
    end
  end
  local bounds = {}
  for _, x in ipairs({ grid.ox, grid.ox + grid.cellsX * grid.sx }) do
    for _, y in ipairs({ low, high }) do
      for _, z in ipairs({ grid.oz, grid.oz + grid.cellsZ * grid.sz }) do
        bounds[#bounds + 1] = { x = x, y = y, z = z }
      end
    end
  end
  return points, faces, edges, bounds
end

local function hit(field, origin, direction, limit)
  local t = field:rayDepth(origin.x, origin.y, origin.z, direction.x, direction.y, direction.z)
  if t > limit then
    return nil
  end
  local x, y, z = origin.x + t * direction.x, origin.y + t * direction.y, origin.z + t * direction.z
  local h, gx, gz = field:surface(x, z)
  local grid = fields[field]
  if y < h then
    if x <= grid.ox then
      return t, { x = -1, y = 0, z = 0 }, false
    end
    if x >= grid.ox + grid.cellsX * grid.sx then
      return t, { x = 1, y = 0, z = 0 }, false
    end
    if z <= grid.oz then
      return t, { x = 0, y = 0, z = -1 }, false
    end
    if z >= grid.oz + grid.cellsZ * grid.sz then
      return t, { x = 0, y = 0, z = 1 }, false
    end
    if t == 0 then
      return 0, { x = 0, y = 0, z = 0 }, true
    end
  end
  local length = math.sqrt(1 + gx * gx + gz * gz)
  return t, { x = -gx / length, y = 1 / length, z = -gz / length }, false
end

local sweepTerrain = require("tuascene3d_terrain_sweep")
local function sweep(item, feet, delta, radius)
  return sweepTerrain(fields[item.field], item, feet, delta, radius)
end

-- Shelves every `step` world units above `base`. Each rise takes the middle
-- `1 - hardness` of its step: hardness 0 keeps the slope as painted, and 1
-- makes flat shelves that rise between two neighboring samples.
local function terraced(y, step, hardness, base)
  if y <= base then
    return y
  end
  local t = (y - base) / step
  local shelf = math.floor(t)
  local within = t - shelf
  local width = 1 - hardness
  local rise
  if width <= 0 then
    rise = within < 0.5 and 0 or 1
  else
    rise = math.max(0, math.min(1, (within - 0.5) / width + 0.5))
  end
  return base + (shelf + rise) * step
end

local function isRecord(v)
  local kind = type(v)
  return kind == "table" or kind == "userdata"
end

-- A grayscale height image as a heightfield. The source is a path, LÖVE image
-- data or a decoded PGM. Each pixel is a grid corner: columns run along +X and
-- rows along +Z from the top-left corner, and the red channel maps black to
-- `low` and white to `high`.
local function fromImage(source, settings)
  assert(type(settings) == "table", "heightmap expects settings with low and high")
  local low, high = settings.low, settings.high
  assert(
    finite(low) and finite(high) and high > low,
    "heightmap needs finite low and high, with high above low"
  )
  local spacing = settings.spacing
  if spacing == nil then
    spacing = 1
  end
  assert(finite(spacing) and spacing > 0, "heightmap spacing must be finite and positive")
  local terrace, step, hardness, base = settings.terrace, nil, 0, low
  if terrace ~= nil then
    assert(type(terrace) == "table", "terrace must be a table with step and hardness")
    step, hardness = terrace.step, terrace.hardness
    if terrace.base ~= nil then
      base = terrace.base
    end
    assert(finite(step) and step > 0, "terrace step must be finite and positive")
    assert(
      finite(hardness) and hardness >= 0 and hardness <= 1,
      "terrace hardness must be from 0 to 1"
    )
    assert(finite(base), "terrace base must be finite")
  end
  local owned = false
  if type(source) == "string" then
    assert(love and love.image, "heightmap needs love.image to read " .. source)
    source = love.image.newImageData(source)
    owned = true
  end
  local width, height, read
  if isRecord(source) and type(source.getPixel) == "function" then
    width, height = source:getDimensions()
    read = function(column, row)
      local red = source:getPixel(column, row)
      return red
    end
  elseif isRecord(source) and type(source.get) == "function" then
    local top = source.maxValue
    assert(finite(top) and top > 0, "heightmap expects a PGM with a positive maxValue")
    width, height = source.width, source.height
    read = function(column, row)
      return source:get(column, row) / top
    end
  else
    error("heightmap expects an image path, image data or a decoded PGM")
  end
  assert(
    finite(width)
      and finite(height)
      and width % 1 == 0
      and height % 1 == 0
      and width >= 2
      and height >= 2,
    "heightmap needs an image at least 2 pixels wide and tall"
  )
  local originX, originZ = settings.originX, settings.originZ
  if originX == nil then
    originX = -(width - 1) * spacing / 2
  end
  if originZ == nil then
    originZ = -(height - 1) * spacing / 2
  end
  local samples, range = {}, high - low
  for row = 0, height - 1 do
    for column = 0, width - 1 do
      local y = low + read(column, row) * range
      if step then
        y = terraced(y, step, hardness, base)
      end
      samples[row * width + column + 1] = y
    end
  end
  if owned then
    source:release()
  end
  return create({
    originX = originX,
    originZ = originZ,
    cellsX = width - 1,
    cellsZ = height - 1,
    spacingX = spacing,
    spacingZ = spacing,
  }, samples)
end

-- Ground styling. Each facet takes one flat color: the cliff color of the
-- height band under its center when it is steeper than cliffAngle, else a
-- painted pixel, else the band's speckle or base color.

local function checkColor(color, name)
  assert(type(color) == "table", name .. " needs RGB channels in [0, 1]")
  for i = 1, 3 do
    local channel = color[i]
    assert(
      finite(channel) and channel >= 0 and channel <= 1,
      name .. " needs RGB channels in [0, 1]"
    )
  end
  return { color[1], color[2], color[3] }
end

local function checkBands(bands)
  assert(type(bands) == "table" and #bands > 0, "groundMesh needs at least one band in style.bands")
  local checked, below = {}, -math.huge
  for index, band in ipairs(bands) do
    local name = "groundMesh bands[" .. index .. "]"
    assert(type(band) == "table", name .. " must be a table with a color")
    local top = band.top
    if top == nil then
      assert(index == #bands, name .. " needs a top; only the last band may leave it out")
      top = math.huge
    else
      assert(finite(top), name .. ".top must be finite")
      assert(top > below, name .. ".top must be above the band before it")
    end
    below = top
    local entry = { top = top, color = checkColor(band.color, name .. ".color") }
    if band.cliff ~= nil then
      entry.cliff = checkColor(band.cliff, name .. ".cliff")
    end
    local speckle = band.speckle
    if speckle ~= nil then
      assert(type(speckle) == "table", name .. ".speckle needs a color and a share")
      entry.speckle = checkColor(speckle.color, name .. ".speckle.color")
      entry.share = speckle.share
      assert(
        finite(entry.share) and entry.share >= 0 and entry.share <= 1,
        name .. ".speckle.share must be from 0 to 1"
      )
    end
    checked[index] = entry
  end
  return checked
end

-- A repeatable value in [0, 1) for each facet. Squaring modulo a prime
-- below 2^26 stays exact in doubles, so every platform picks the same
-- facets, and the squares break up the rows a linear hash would leave.
local PRIME = 67108859
local function speckle(i, j, half)
  local h = (i * 7919 + j * 104729 + half * 15485863 + 1) % PRIME
  for _ = 1, 3 do
    h = (h * h + 12345) % PRIME
  end
  return h / PRIME
end

local function ground(field, style)
  local grid = assert(fields[field], "groundMesh expects a Scene3D heightfield")
  assert(type(style) == "table", "groundMesh expects a style with bands")
  local bands = checkBands(style.bands)
  local cliffAngle = style.cliffAngle
  if cliffAngle == nil then
    cliffAngle = math.pi / 4
  end
  assert(
    finite(cliffAngle) and cliffAngle > 0 and cliffAngle <= math.pi / 2,
    "groundMesh cliffAngle must be in radians, above 0 and at most pi/2"
  )
  local steep = math.cos(cliffAngle)
  local paint, owned = style.paint, false
  if type(paint) == "string" then
    assert(love and love.image, "groundMesh needs love.image to read " .. paint)
    paint = love.image.newImageData(paint)
    owned = true
  end
  local paintWidth, paintHeight
  if paint ~= nil then
    assert(
      isRecord(paint) and type(paint.getPixel) == "function",
      "groundMesh paint expects an image path or image data"
    )
    paintWidth, paintHeight = paint:getDimensions()
  end

  local colors, keys = {}, {}
  local function swatch(color)
    local r = math.floor(color[1] * 255 + 0.5)
    local g = math.floor(color[2] * 255 + 0.5)
    local b = math.floor(color[3] * 255 + 0.5)
    local key = r * 65536 + g * 256 + b
    local index = keys[key]
    if not index then
      index = #colors + 1
      keys[key] = index
      colors[index] = { r / 255, g / 255, b / 255 }
    end
    return index
  end

  local cellsX, cellsZ, ox, oz, sx, sz =
    grid.cellsX, grid.cellsZ, grid.ox, grid.oz, grid.sx, grid.sz
  local heights, stride = grid.heights, grid.cellsX + 1
  local spanX, spanZ = cellsX * sx, cellsZ * sz
  local facets = {}
  local function facet(i, j, half, ax, ay, az, bx, by, bz, cx, cy, cz)
    local ux, uy, uz = bx - ax, by - ay, bz - az
    local vx, vy, vz = cx - ax, cy - ay, cz - az
    local nx, ny, nz = uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx
    local length = math.sqrt(nx * nx + ny * ny + nz * nz)
    if ny < 0 then
      nx, ny, nz = -nx, -ny, -nz
    end
    nx, ny, nz = nx / length, ny / length, nz / length
    local mx, my, mz = (ax + bx + cx) / 3, (ay + by + cy) / 3, (az + bz + cz) / 3
    local band = bands[#bands]
    for _, candidate in ipairs(bands) do
      if my < candidate.top then
        band = candidate
        break
      end
    end
    local color
    if band.cliff and ny < steep then
      color = band.cliff
    end
    if not color and paint then
      local column = math.min(paintWidth - 1, math.floor((mx - ox) / spanX * paintWidth))
      local row = math.min(paintHeight - 1, math.floor((mz - oz) / spanZ * paintHeight))
      local r, g, b, a = paint:getPixel(column, row)
      if a >= 0.5 then
        color = { r, g, b }
      end
    end
    if not color and band.speckle and speckle(i, j, half) < band.share then
      color = band.speckle
    end
    facets[#facets + 1] = {
      swatch(color or band.color),
      nx,
      ny,
      nz,
      ax,
      ay,
      az,
      bx,
      by,
      bz,
      cx,
      cy,
      cz,
    }
  end

  local extent = { x = 0, y = 0, z = 0 }
  for j = 0, cellsZ - 1 do
    for i = 0, cellsX - 1 do
      local a = j * stride + i + 1
      local x0, z0 = ox + i * sx, oz + j * sz
      local x1, z1 = x0 + sx, z0 + sz
      local y00, y10, y01, y11 =
        heights[a], heights[a + 1], heights[a + stride], heights[a + stride + 1]
      -- The same B-C diagonal as the collision surface.
      facet(i, j, 0, x0, y00, z0, x1, y10, z0, x0, y01, z1)
      facet(i, j, 1, x1, y10, z0, x1, y11, z1, x0, y01, z1)
      extent.x = math.max(extent.x, math.abs(x0), math.abs(x1))
      extent.z = math.max(extent.z, math.abs(z0), math.abs(z1))
      extent.y = math.max(extent.y, math.abs(y00), math.abs(y10), math.abs(y01), math.abs(y11))
    end
  end
  if owned then
    paint:release()
  end

  -- One texel per color, in rows of up to 256.
  local width = math.min(#colors, 256)
  local height = math.ceil(#colors / width)
  local rows = {}
  for _, f in ipairs(facets) do
    local texel = f[1] - 1
    local u = (texel % width + 0.5) / width
    local v = (math.floor(texel / width) + 0.5) / height
    for corner = 0, 2 do
      local k = 5 + corner * 3
      rows[#rows + 1] = { f[k], f[k + 1], f[k + 2], u, v, f[2], f[3], f[4] }
    end
  end
  return { rows = rows, colors = colors, width = width, height = height, extent = extent }
end

return {
  create = create,
  fromImage = fromImage,
  geometry = geometry,
  ground = ground,
  hit = hit,
  sweep = sweep,
}
