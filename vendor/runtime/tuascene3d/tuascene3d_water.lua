local waterShader = [[
extern Image panorama;
extern float hasReflection;
extern vec3 eye;
extern vec2 windDirection, extent;
extern float phase, windStrength, daylight;

vec4 effect(vec4 tint, Image state, vec2 uv, vec2 screen) {
  vec3 sampleData = Texel(state, uv).rgb;
  float depth = sampleData.r;
  float ripple = sampleData.g - 0.502;
  vec2 p = (uv - 0.5) * extent;
  float along = dot(p, windDirection);
  float across = dot(p, vec2(-windDirection.y, windDirection.x));
  float bend = sin(across * 2.8 + along * 0.7 - phase * 0.4);
  float swell = along * 7.0 + bend * 1.7 - phase;
  float curl = sin(across * 4.4 - along * 1.7 + phase * 0.3);
  float wave = sin(swell + curl * 0.6);

#ifdef SHORE
  // The scene's water pass shades the shallows from the depth behind the
  // moving surface and draws the waves.
  vec3 water = vec3(0.06, 0.36, 0.45);
#else
  // A brushed jade shelf, a turquoise middle band and a deep blue-green center.
  float pigment = depth + bend * 0.022 + curl * 0.012;
  vec3 water = mix(vec3(0.53, 0.70, 0.42), vec3(0.18, 0.64, 0.56),
                   smoothstep(0.06, 0.12, pigment));
  water = mix(water, vec3(0.055, 0.44, 0.46), smoothstep(0.19, 0.25, pigment));
  water = mix(water, vec3(0.045, 0.30, 0.37), smoothstep(0.40, 0.46, pigment));
#endif

  vec3 normal = normalize(vec3((sampleData.b - 0.502) * 1.6 - windDirection.x * wave * 0.085 * windStrength,
                               1.0, ripple * 1.6 - windDirection.y * wave * 0.085 * windStrength));
  vec3 incoming = normalize(vec3(p.x, 0.0, p.y) - eye);
  vec3 ray = reflect(incoming, normal);
  float elevation = asin(clamp(ray.y, 0.0, 1.0)) * 0.63662;
  vec2 skyUV = vec2(atan(ray.x, ray.z) * 0.159155, 1.0 - elevation);
  float trees = Texel(panorama, skyUV).a * hasReflection;
  vec3 sky = mix(vec3(0.82, 0.84, 0.68), vec3(0.33, 0.66, 0.76), smoothstep(0.10, 0.52, elevation));
  vec3 reflected = mix(sky, vec3(0.10, 0.29, 0.23), smoothstep(0.25, 0.72, trees));
  float grazing = 1.0 - clamp(-dot(incoming, normal), 0.0, 1.0);
  water = mix(water, reflected, 0.10 + 0.70 * grazing * grazing);

#ifdef SHORE
  float fleck = 0.0;
#else
  // Broken strokes across sunlit crests; raindrop and wading slopes catch the same light.
  float fleck = smoothstep(0.78, 0.94, wave + ripple * 3.0)
              * smoothstep(0.30, 0.65, curl) * windStrength;
#endif
  float glint = max(fleck, smoothstep(0.035, 0.12, ripple));
  water = mix(water, vec3(0.81, 0.95, 0.82), glint * (0.39 + 0.35 * clamp(daylight, 0.0, 1.0)));
#ifndef SHORE
  // Painted bank foam. A moving shore instead draws foam in the scene's
  // water pass, where the surface meets the ground.
  float bank = depth - 0.068 - bend * 0.031 - wave * 0.021;
  float foam = (1.0 - smoothstep(0.008, 0.037, abs(bank))) * smoothstep(-0.38, 0.32, curl + bend * 0.6);
  water = mix(water, vec3(0.94, 0.94, 0.71), foam * 0.9);
#endif
  return vec4(water, 1.0);
}
]]

-- Water level through one wash, from -0.5 to 0.5 of the rise: a quick rush
-- up the shore for the first 30 percent, then a slower pull back.
local function washLevel(s)
  if s < 0.3 then
    local k = s / 0.3
    return 0.5 - (1 - k) * (1 - k)
  end
  local k = (s - 0.3) / 0.7
  return 0.5 - k * k * (3 - 2 * k)
end

local unpack = unpack or table.unpack

local function finite(n)
  return type(n) == "number" and n == n and math.abs(n) < math.huge
end

-- Waves sum five swells: the longest runs downwind and four shorter ones
-- cross it at angles to either side. Each scales the wave length, turns
-- away from the wind and takes a share of the height. The shares stay close
-- and the lengths share no simple ratios, so the crests and troughs scatter
-- instead of falling into diagonal rows. The water shader expects five.
local SWELLS = {
  { length = 1, turn = 0, share = 0.3 },
  { length = 0.71, turn = 0.6, share = 0.22 },
  { length = 0.57, turn = -0.5, share = 0.19 },
  { length = 0.43, turn = 1.15, share = 0.16 },
  { length = 0.33, turn = -1.25, share = 0.13 },
}

-- A grid over the ellipse. Mapping a square grid onto a disc keeps the cells
-- close to even in size and the rim smooth.
local function waveGrid(rx, rz, cells)
  local vertices, indices = {}, {}
  local normal = { x = 0, y = 1, z = 0 }
  for row = 0, cells do
    local b = 2 * row / cells - 1
    for col = 0, cells do
      local a = 2 * col / cells - 1
      local x = a * math.sqrt(1 - b * b / 2)
      local z = b * math.sqrt(1 - a * a / 2)
      vertices[#vertices + 1] = {
        position = { x = rx * x, y = 0, z = rz * z },
        normal = normal,
        u = 0.5 + 0.5 * x,
        v = 0.5 + 0.5 * z,
      }
    end
  end
  for row = 0, cells - 1 do
    for col = 0, cells - 1 do
      local i = row * (cells + 1) + col + 1
      local below = i + cells + 1
      indices[#indices + 1] = i
      indices[#indices + 1] = below
      indices[#indices + 1] = i + 1
      indices[#indices + 1] = i + 1
      indices[#indices + 1] = below
      indices[#indices + 1] = below + 1
    end
  end
  return vertices, indices
end

-- Shore surfaces share two tiling noise textures: a wave pattern in red and
-- a two-channel pull that bends it. They are built once, on first use.
local waveNoise, wavePull

local function waveTextures()
  if waveNoise then
    return waveNoise, wavePull
  end
  local tau = 2 * math.pi
  local noise = love.math.noise
  -- Sampling 4D noise on two circles makes the texture wrap in both
  -- directions. The frequencies give the number of features across and
  -- down one tile.
  local function tiled(width, height, col, row, across, down, seed)
    local a, b = col / width * tau, row / height * tau
    local ra, rb = across / tau, down / tau
    return noise(
      seed + ra * math.cos(a),
      ra * math.sin(a),
      seed + rb * math.cos(b),
      rb * math.sin(b)
    )
  end
  -- The wave pattern runs across the wind along its width and downwind along
  -- its height. Its features are three times longer across the wind, so the
  -- crests come out as dashes, but one tile still covers a square of water.
  -- A tile any shorter downwind repeats often enough that copies of a crest
  -- line up toward the horizon.
  local pattern = love.image.newImageData(128, 512)
  pattern:mapPixel(function(col, row)
    local value = 0.6 * tiled(128, 512, col, row, 10, 30, 3)
      + 0.3 * tiled(128, 512, col, row, 20, 60, 17)
      + 0.1 * tiled(128, 512, col, row, 40, 120, 41)
    return value, value, value, 1
  end)
  local pull = love.image.newImageData(128, 128)
  pull:mapPixel(function(col, row)
    return tiled(128, 128, col, row, 3, 3, 59), tiled(128, 128, col, row, 3, 3, 83), 0, 1
  end)
  waveNoise, wavePull = love.graphics.newImage(pattern), love.graphics.newImage(pull)
  pattern:release()
  pull:release()
  for _, image in ipairs({ waveNoise, wavePull }) do
    image:setWrap("repeat", "repeat")
    image:setFilter("linear", "linear")
  end
  return waveNoise, wavePull
end

-- Check shore settings and fill in their defaults.
local function readShore(shore)
  assert(type(shore) == "table", "expected shore settings")
  local settings = {
    rise = shore.rise,
    period = shore.period or 5,
    foam = shore.foam or 0.12,
    clarity = shore.clarity or 0.6,
  }
  assert(
    finite(settings.rise) and settings.rise >= 0 and settings.rise <= 1,
    "shore rise must be from 0 to 1"
  )
  assert(finite(settings.period) and settings.period > 0, "shore period must be positive")
  assert(finite(settings.foam) and settings.foam > 0, "shore foam must be positive")
  assert(finite(settings.clarity) and settings.clarity >= 0, "shore clarity must not be negative")
  if shore.waves ~= nil then
    assert(type(shore.waves) == "table", "expected wave settings")
    local waves = {
      height = shore.waves.height,
      length = shore.waves.length or 4,
      period = shore.waves.period or 3,
    }
    assert(finite(waves.height) and waves.height >= 0, "wave height must not be negative")
    assert(finite(waves.length) and waves.length > 0, "wave length must be positive")
    assert(finite(waves.period) and waves.period > 0, "wave period must be positive")
    settings.waves = waves
  end
  return settings
end

local function copyShore(shore)
  local waves = shore.waves
  return {
    rise = shore.rise,
    period = shore.period,
    foam = shore.foam,
    clarity = shore.clarity,
    waves = waves and {
      height = waves.height,
      length = waves.length,
      period = waves.period,
    } or nil,
  }
end

local function create(spec, indexedMesh)
  local c, size = spec.center, spec.size
  assert(c and finite(c.x) and finite(c.y) and finite(c.z), "waterSurface needs a finite center")
  assert(size and finite(size.x) and size.x > 0 and finite(size.z) and size.z > 0, "expected positive water extents")
  assert(spec.shape == nil or spec.shape == "ellipse", "unsupported water shape")
  local shore = spec.shore ~= nil and readShore(spec.shore) or nil
  local waves = shore and shore.waves
  local cx, cz, level, rx, rz = c.x, c.z, c.y, size.x / 2, size.z / 2
  -- Current offset of the surface from its resting level.
  local rise = shore and shore.rise * washLevel(0) or 0
  local terrain = spec.terrain
  assert(terrain == nil or type(terrain.surface) == "function", "expected a heightfield")
  local function ground(x, z)
    if terrain then return terrain:surface(x, z) end
    return level - 1
  end
  local function outside(x, z)
    return ((x - cx) / rx) ^ 2 + ((z - cz) / rz) ^ 2 >= 1
  end
  -- Wave state shared with the shore pass: each swell's travel direction,
  -- wave number and phase, and its current height from crest to center.
  local swellX, swellZ, swellK, swellPhase, swellLift = {}, {}, {}, {}, {}
  local phase, directionX, directionZ, windStrength = 0, 1, 0, 0
  local function refreshSwells()
    for i, swell in ipairs(SWELLS) do
      local turn = swell.turn
      swellX[i] = directionX * math.cos(turn) - directionZ * math.sin(turn)
      swellZ[i] = directionX * math.sin(turn) + directionZ * math.cos(turn)
      swellK[i] = waves and 2 * math.pi / (waves.length * swell.length) or 0
      -- The wind sets how high they stand.
      swellLift[i] = waves and waves.height / 2 * swell.share * windStrength or 0
      swellPhase[i] = swellPhase[i] or 0
    end
  end
  refreshSwells()
  local function waveAt(x, z)
    if not waves then
      return 0
    end
    local dx, dz, sum = x - cx, z - cz, 0
    for i = 1, #SWELLS do
      sum = sum
        + swellLift[i] * math.sin(swellK[i] * (dx * swellX[i] + dz * swellZ[i]) - swellPhase[i])
    end
    return sum
  end
  local function depthAt(_, x, z)
    assert(finite(x) and finite(z), "expected finite water coordinates")
    if outside(x, z) then return 0 end
    return math.max(0, level + rise + waveAt(x, z) - ground(x, z))
  end
  local w, h = 49, 37
  local current, previous, depths, wet = {}, {}, {}, {}
  local data = love.image.newImageData(w, h)
  local image = love.graphics.newImage(data)
  image:setFilter("linear", "linear")
  -- Depth of still water over the ground at each ripple cell. Ripples move
  -- only through wet interior cells, and a cell that dries loses its ripple.
  local function measureDepths()
    wet = {}
    for row = 0, h - 1 do
      for col = 0, w - 1 do
        local x, z = cx + rx * (2 * col / (w - 1) - 1), cz + rz * (2 * row / (h - 1) - 1)
        local i = row * w + col + 1
        current[i], previous[i] = current[i] or 0, previous[i] or 0
        depths[i] = outside(x, z) and 0 or math.max(0, level - ground(x, z))
        if depths[i] > 0 and col > 0 and row > 0 and col < w - 1 and row < h - 1 then
          wet[#wet + 1] = i
        elseif depths[i] == 0 then
          current[i], previous[i] = 0, 0
        end
      end
    end
  end
  measureDepths()
  -- Waves need vertices to move: about five per shortest swell, up to a 128
  -- by 128 grid. Without waves a flat fan of 32 triangles covers the water.
  local function gridCells(settings)
    if not settings then
      return 0
    end
    local spacing = settings.length * SWELLS[#SWELLS].length / 5
    return math.max(16, math.min(128, math.ceil(2 * math.max(rx, rz) / spacing)))
  end
  local function surfaceGeometry(cells)
    if cells > 0 then
      return waveGrid(rx, rz, cells)
    end
    local normal = { x = 0, y = 1, z = 0 }
    local vertices = { { position = { x = 0, y = 0, z = 0 }, normal = normal, u = 0.5, v = 0.5 } }
    local indices = {}
    for i = 0, 31 do
      local angle = 2 * math.pi * i / 32
      local x, z = math.cos(angle), math.sin(angle)
      vertices[#vertices + 1] = {
        position = { x = rx * x, y = 0, z = rz * z },
        normal = normal,
        u = 0.5 + 0.5 * x,
        v = 0.5 + 0.5 * z,
      }
      indices[#indices + 1] = 1
      indices[#indices + 1] = 2 + (i + 1) % 32
      indices[#indices + 1] = 2 + i
    end
    return vertices, indices
  end
  local g = love.graphics
  local surfaceScale = 3
  local canvas = g.newCanvas(w * surfaceScale, h * surfaceScale, { dpiscale = 1 })
  canvas:setFilter("linear", "linear")
  local shader = g.newShader(shore and "#define SHORE\n" .. waterShader or waterShader)
  local direction = { 1, 0 }
  local view = { 0, 0, 0 }
  shader:send("extent", { rx * 2, rz * 2 })
  local version = 0
  local function setReflection(_, texture)
    shader:send("panorama", texture or image)
    shader:send("hasReflection", texture and 1 or 0)
    version = version + 1
  end
  setReflection(nil, spec.reflection)
  local meshCells = gridCells(waves)
  local vertices, indices = surfaceGeometry(meshCells)
  local mesh = indexedMesh(canvas, vertices, indices, true)
  local center = { x = cx, y = level + rise, z = cz }
  local pose = { position = center }
  local function impulse(x, z, strength)
    local u, v = (x - cx) / rx, (z - cz) / rz
    if u * u + v * v >= 1 then
      return false
    end
    local i = math.floor((v + 1) * (h - 1) / 2 + 0.5) * w
      + math.floor((u + 1) * (w - 1) / 2 + 0.5)
      + 1
    if depths[i] > 0 then
      current[i] = math.max(-1, math.min(1, current[i] + strength))
      return true
    end
    return false
  end
  local elapsed = 0
  local live = true
  local function wakeEmitter()
    assert(live, "water surface was released")
    local foot, travel = 1, 0
    local lastX, lastZ
    local function move(_, x, feet, z, dt)
      assert(live and finite(x) and finite(feet) and finite(z) and finite(dt) and dt >= 0, "invalid wake move")
      if lastX and lastZ then
        local dx, dz = x - lastX, z - lastZ
        local distance = math.sqrt(dx * dx + dz * dz)
        local surface = level + rise + waveAt(x, z)
        if distance > 1.0 or outside(x, z) or feet >= surface or ground(x, z) >= surface then
          travel = 0
        elseif distance > 0 then
          local pace = math.min(1, distance / math.max(dt, 0.001) / 8)
          local stride = 0.72 + 0.40 * pace
          travel = travel + distance
          if travel >= stride then
            travel = travel - stride
            local ux, uz = dx / distance, dz / distance
            local fx, fz = x + foot * uz * 0.17, z - foot * ux * 0.17
            local strength = 0.58 + 0.38 * pace
            -- Push a short crest ahead of the foot and leave a trough behind it.
            if impulse(fx, fz, -strength) then
              local frontX, frontZ = fx + ux * 0.28, fz + uz * 0.28
              impulse(frontX, frontZ, strength)
              impulse(frontX + uz * 0.22, frontZ - ux * 0.22, strength * 0.45)
              impulse(frontX - uz * 0.22, frontZ + ux * 0.22, strength * 0.45)
            end
            foot = -foot
          end
        end
      end
      lastX, lastZ = x, z
    end
    return { move = move }
  end
  local dirty = true
  -- Each drift wraps at one texture tile, so it never jumps on screen. The
  -- slanted crest layer scrolls 1.25 times as fast, so it keeps its own
  -- scroll: wrapping a shared one would move it a quarter tile at once.
  local washTime, waveScroll, crossScroll = 0, 0, 0
  local pullX, pullZ, patchX, patchZ = 0, 0, 0, 0
  local function update(_, dt, wind)
    assert(live and finite(dt) and dt >= 0, "expected a live surface and nonnegative dt")
    local wx, wz = 0, 0
    if wind then
      wx, wz = wind.x, wind.z
      assert(finite(wx) and finite(wz), "expected finite wind velocity")
    end
    local speed = math.sqrt(wx * wx + wz * wz)
    if speed > 0.001 then
      directionX, directionZ = wx / speed, wz / speed
    end
    windStrength = math.min(1, speed * 0.4)
    phase = (phase + speed * dt) % (20 * math.pi)
    if shore then
      washTime = (washTime + dt) % shore.period
      rise = shore.rise * washLevel(washTime / shore.period)
      center.y = level + rise
      -- Waves drift downwind, faster in a stronger wind: 0.27 to 1.9 units a
      -- second over a tile 13.3 units long.
      local scroll = dt * (0.04 + 0.1 * windStrength) / 6
      waveScroll = (waveScroll + scroll) % 1
      crossScroll = (crossScroll + 1.25 * scroll) % 1
      pullX, pullZ = (pullX + dt * 0.013) % 1, (pullZ + dt * 0.007) % 1
      -- Calm and choppy patches move downwind, slower than the crests.
      local patchSpeed = dt * (0.002 + 0.004 * windStrength)
      patchX = (patchX - directionX * patchSpeed) % 1
      patchZ = (patchZ - directionZ * patchSpeed) % 1
    end
    if waves then
      -- Swells travel downwind. A shorter swell takes less time per wave, as
      -- on deep water.
      for i, swell in ipairs(SWELLS) do
        local seconds = waves.period * math.sqrt(swell.length)
        swellPhase[i] = (swellPhase[i] + 2 * math.pi * dt / seconds) % (2 * math.pi)
      end
    end
    refreshSwells()
    elapsed = math.min(0.15, elapsed + dt)
    while elapsed >= 0.05 do
      elapsed = elapsed - 0.05
      for _, i in ipairs(wet) do
        local lap = current[i - 1]
          + current[i + 1]
          + current[i - w]
          + current[i + w]
          - 4 * current[i]
        previous[i] = current[i] + 0.96 * (current[i] - previous[i]) + 0.35 * lap
      end
      current, previous = previous, current
      dirty = true
    end
  end
  local function pixel(x, y)
    local i = y * w + x + 1
    local slope = current[math.min(#current, i + w)] - current[i]
    local crossSlope = current[math.min(#current, i + 1)] - current[i]
    return depths[i],
      math.max(0, math.min(1, 0.5 + 0.5 * slope)),
      math.max(0, math.min(1, 0.5 + 0.5 * crossSlope)),
      1
  end
  local lastVersion, lastX, lastY, lastZ, lastSun
  local light = 1
  local function texture(_, eye, sun)
    assert(live and eye and finite(eye.x) and finite(eye.y) and finite(eye.z), "expected a live surface and eye position")
    sun = sun or 1
    assert(finite(sun), "expected finite light intensity")
    light = sun
    if dirty then
      data:mapPixel(pixel)
      image:replacePixels(data)
      dirty = false
      version = version + 1
    end
    if lastVersion ~= version or eye.x ~= lastX or eye.y ~= lastY or eye.z ~= lastZ or sun ~= lastSun then
      lastVersion, lastX, lastY, lastZ, lastSun = version, eye.x, eye.y, eye.z, sun
      direction[1], direction[2] = directionX, directionZ
      g.push("all")
      g.setCanvas(canvas)
      g.origin()
      g.setScissor()
      g.setColorMask(true, true, true, true)
      g.setStencilTest()
      g.setShader(shader)
      g.setColor(1, 1, 1, 1)
      g.setDepthMode()
      g.setBlendMode("replace")
      view[1], view[2], view[3] = eye.x - cx, eye.y - level, eye.z - cz
      shader:send("eye", view)
      shader:send("daylight", sun)
      shader:send("windDirection", direction)
      shader:send("windStrength", windStrength)
      shader:send("phase", phase)
      g.draw(image, 0, 0, 0, surfaceScale, surfaceScale)
      g.pop()
    end
    return canvas
  end
  local function draw(self, frame, sun)
    texture(self, frame.camera.eye, sun)
    frame:mesh(mesh, pose)
    if shore then
      frame:_shore(self)
    end
  end
  local foamSettings, flow, drift = { 0, 0, 0 }, { 1, 0, 0, 0 }, { 0, 0, 0, 0 }
  local swellWaves, swellLifts, swellCenter = {}, {}, { cx, cz, 0 }
  for i = 1, #SWELLS do
    swellWaves[i], swellLifts[i] = { 1, 0, 0 }, { 0, 0 }
  end
  local pattern, pull
  if shore then
    pattern, pull = waveTextures()
  end
  -- Settings for the scene's depth-reading water pass.
  local function bindShore(_, target)
    foamSettings[1], foamSettings[2] = shore.foam, shore.clarity
    foamSettings[3] = light
    flow[1], flow[2], flow[3], flow[4] = directionX, directionZ, waveScroll, windStrength
    drift[1], drift[2], drift[3], drift[4] = pullX, pullZ, patchX, patchZ
    target:send("shoreFoam", foamSettings)
    target:send("waveFlow", flow)
    target:send("waveDrift", drift)
    target:send("crossScroll", crossScroll)
    target:send("waveNoise", pattern)
    target:send("wavePull", pull)
    local peak = 0
    for i = 1, #SWELLS do
      local wave, lift = swellWaves[i], swellLifts[i]
      wave[1], wave[2], wave[3] = swellX[i], swellZ[i], swellK[i]
      lift[1], lift[2] = swellLift[i], swellPhase[i]
      peak = peak + swellLift[i]
    end
    swellCenter[3] = peak
    target:send("swellWave", unpack(swellWaves))
    target:send("swellLiftPhase", unpack(swellLifts))
    target:send("swellCenter", swellCenter)
  end
  -- Change the shore settings in place. The wash keeps its place in time,
  -- and the surface switches between a flat fan and a wave grid as needed.
  local function setShore(_, settings)
    assert(live, "water surface was released")
    assert(shore, "setShore needs a surface created with shore settings")
    local changed = readShore(settings)
    local cells = gridCells(changed.waves)
    if cells ~= meshCells then
      -- Build the new surface before releasing the old one.
      local nextVertices, nextIndices = surfaceGeometry(cells)
      local replacement = indexedMesh(canvas, nextVertices, nextIndices, true)
      mesh:release()
      mesh, meshCells = replacement, cells
    end
    shore, waves = changed, changed.waves
    washTime = washTime % shore.period
    rise = shore.rise * washLevel(washTime / shore.period)
    center.y = level + rise
    refreshSwells()
  end
  local function getShore()
    assert(live, "water surface was released")
    return shore and copyShore(shore) or nil
  end
  -- Measure depths over another heightfield, for example after the ground
  -- was reshaped. Ripples keep running where the water stays wet.
  local function setTerrain(_, field)
    assert(live, "water surface was released")
    assert(
      field == nil or (type(field) == "table" and type(field.surface) == "function"),
      "setTerrain expects a heightfield or nil"
    )
    terrain = field
    measureDepths()
    dirty = true
  end
  local function release()
    if not live then return end
    live = false
    mesh:release()
    canvas:release()
    shader:release()
    image:release()
    data:release()
  end
  return {
    disturb = function(_, x, z, options)
      assert(live and finite(x) and finite(z) and options and finite(options.strength), "invalid water impulse")
      return impulse(x, z, options.strength)
    end,
    depthAt = depthAt,
    level = function(_, x, z)
      if x == nil and z == nil then
        return level + rise
      end
      assert(finite(x) and finite(z), "expected finite water coordinates")
      return level + rise + waveAt(x, z)
    end,
    wakeEmitter = wakeEmitter,
    update = update,
    _draw = draw,
    _bindShore = bindShore,
    release = release,
    texture = texture,
    setReflection = setReflection,
    setShore = setShore,
    getShore = getShore,
    setTerrain = setTerrain,
  }
end
return { create = create }
