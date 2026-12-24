-- Retained painted mesh lighting. The world owns render resources; instances borrow art.
local Daylight = {}
local unpack = table.unpack or unpack
local Sun = {}
Sun.__index = Sun
local Instance = {}
Instance.__index = Instance
local white = { 1, 1, 1 }
local noRim = { 0, 0, 0, 0 }
local noSpec = { 0, 0, 0 }
-- Shader values for the shadow filter; 0 turns shadow sampling off.
local FILTERS = { hard = 1, soft = 2 }

local function scalar(x)
  return type(x) == "number" and x == x and math.abs(x) < math.huge
end

local function xyz(p)
  assert(p and scalar(p.x) and scalar(p.y) and scalar(p.z), "expected finite x, y, z")
  return { p.x, p.y, p.z }
end

local function unit(x, y, z)
  local length = math.sqrt(x * x + y * y + z * z)
  assert(length > 0 and scalar(length), "expected a nonzero direction")
  return { x / length, y / length, z / length }
end

local function cross(a, b)
  return { a[2] * b[3] - a[3] * b[2], a[3] * b[1] - a[1] * b[3], a[1] * b[2] - a[2] * b[1] }
end

local function castsShadow(model, part)
  return model.castShadow ~= false and not part.material.grass and part.material.castShadow ~= false
end

-- Only a model that draws into the shadow map makes the map stale.
local function casting(model)
  for _, part in ipairs(model.parts) do
    if castsShadow(model, part) then
      return true
    end
  end
  return false
end

local function shadowResolution(resolution)
  assert(scalar(resolution) and resolution >= 1 and resolution == math.floor(resolution),
    "expected positive integer shadow resolution")
  return resolution
end

function Sun:setDirection(rays)
  assert(self.world.solids and not self.world.drawing, "world is unavailable")
  local v = xyz(rays)
  local l = unit(-v[1], -v[2], -v[3])
  if self.light and self.light[1] == l[1] and self.light[2] == l[2] and self.light[3] == l[3] then
    return
  end
  self.light = l
  self.dirty = true
end

function Sun:setColor(color, intensity)
  assert(self.world.solids and not self.world.drawing, "world is unavailable")
  intensity = intensity or 1
  assert(scalar(intensity) and intensity >= 0, "invalid sun intensity")
  local result = {}
  for i = 1, 3 do
    assert(scalar(color[i]) and color[i] >= 0, "invalid sun color")
    result[i] = color[i] * intensity
  end
  self.color = result
end

function Sun:setPointLights(lights)
  assert(self.world.solids and not self.world.drawing, "world is unavailable")
  assert(type(lights) == "table" and #lights <= 4, "expected up to four point lights")
  local positions, colors = {}, {}
  for i, light in ipairs(lights) do
    local p = xyz(light.position)
    local intensity = light.intensity or 1
    assert(scalar(light.range) and light.range > 0, "point light range must be positive")
    assert(scalar(intensity) and intensity >= 0, "invalid point light intensity")
    local color = {}
    for k = 1, 3 do
      assert(scalar(light.color[k]) and light.color[k] >= 0, "invalid point light color")
      color[k] = light.color[k] * intensity
    end
    p[4] = light.range
    positions[i], colors[i] = p, color
  end
  self.pointPositions, self.pointColors = positions, colors
end

function Sun:setShadows(settings)
  assert(self.world.solids and not self.world.drawing, "world is unavailable")
  assert(type(settings) == "table", "expected shadow settings")
  local enabled, resolution, filter = settings.enabled, settings.resolution, settings.filter
  assert(enabled == nil or type(enabled) == "boolean", "shadow enabled must be a boolean")
  assert(filter == nil or FILTERS[filter], 'shadow filter must be "soft" or "hard"')
  if resolution ~= nil then
    shadowResolution(resolution)
  end
  if enabled ~= nil and enabled ~= self.shadowsEnabled then
    self.shadowsEnabled = enabled
    self.dirty = true
  end
  if resolution ~= nil and resolution ~= self.resolution then
    self.resolution = resolution
    self.dirty = true
  end
  -- The filter is a draw-time uniform, so it leaves the map valid.
  self.shadowFilter = filter or self.shadowFilter
end

function Sun:getShadows()
  return { enabled = self.shadowsEnabled, resolution = self.resolution, filter = self.shadowFilter }
end

function Sun:filterValue()
  return self.shadowsEnabled and FILTERS[self.shadowFilter] or 0
end

function Daylight.attach(world, resolution, fogSource, bindFog)
  local sun = setmetatable({ world = world, models = {}, color = white, shadowUpdates = 0 }, Sun)
  sun.fogSource, sun.bindFog = fogSource, bindFog
  sun.resolution = shadowResolution(resolution or 1024)
  sun.shadowsEnabled, sun.shadowFilter = true, "soft"
  sun.right, sun.up, sun.low, sun.span = { 1, 0, 0 }, { 0, 1, 0 }, { 0, 0, 0 }, { 1, 1, 1 }
  sun:setDirection({ x = -0.35, y = -0.85, z = 0.4 })
  world.sun = sun
end

local function quaternion(pose)
  assert(
    scalar(pose.yaw or 0) and scalar(pose.pitch or 0) and scalar(pose.roll or 0),
    "expected finite model angles"
  )
  local y, p, r = (pose.yaw or 0) / 2, (pose.pitch or 0) / 2, (pose.roll or 0) / 2
  local sy, cy, sp, cp, sr, cr =
    math.sin(y), math.cos(y), math.sin(p), math.cos(p), math.sin(r), math.cos(r)
  return {
    cy * sp * cr + sy * cp * sr,
    sy * cp * cr - cy * sp * sr,
    cy * cp * sr - sy * sp * cr,
    cy * cp * cr + sy * sp * sr,
  }
end

function Sun:add(asset, pose, overrides)
  assert(self.world.solids and not self.world.drawing, "world is unavailable")
  local parts = asset.parts or asset.meshes
  assert(parts and #parts > 0, "expected a model with mesh parts")
  local model = setmetatable({ owner = self, parts = {} }, Instance)
  for i, part in ipairs(parts) do
    local mesh = part.mesh or part
    assert(mesh.buffer and mesh.extent, "expected a live Scene3D mesh")
    local material = overrides and overrides[i] or part.material or {}
    local foliage
    if material.foliage then
      foliage = {}
      -- Frame validates the foliage metatable, so copy once per instance.
      for key, value in pairs(material.foliage) do
        foliage[key] = value
      end
      setmetatable(foliage, getmetatable(material.foliage))
    end
    model.parts[i] = { mesh = mesh, material = material, foliage = foliage }
  end
  -- A ground mesh's paint layer draws as one more part, cut out where the
  -- paint is clear, casting no shadow of its own.
  for i = 1, #parts do
    local layer = model.parts[i].mesh.overlay
    if layer then
      local material = {}
      for key, value in pairs(model.parts[i].material) do
        material[key] = value
      end
      material.castShadow = false
      model.parts[#model.parts + 1] = { mesh = layer, material = material }
    end
  end
  model:setTransform(pose)
  self.models[#self.models + 1] = model
  return model
end

function Instance:setTransform(pose)
  local sun = self.owner
  assert(sun and sun.world.solids and not sun.world.drawing, "instance is unavailable")
  local p = xyz(pose.position)
  local scale = xyz(pose.scale or { x = 1, y = 1, z = 1 })
  assert(math.min(scale[1], scale[2], scale[3]) > 0, "expected positive model scale")
  local previous = self.pose
  local yaw, pitch, roll = pose.yaw or 0, pose.pitch or 0, pose.roll or 0
  if previous and previous.yaw == yaw and previous.pitch == pitch and previous.roll == roll
    and self.origin[1] == p[1] and self.origin[2] == p[2] and self.origin[3] == p[3]
    and self.scale[1] == scale[1] and self.scale[2] == scale[2] and self.scale[3] == scale[3] then
    return
  end
  self.rotation = quaternion(pose)
  self.origin = p
  self.scale = scale
  self.pose = {
    position = { x = p[1], y = p[2], z = p[3] },
    scale = { x = scale[1], y = scale[2], z = scale[3] },
    yaw = yaw,
    pitch = pitch,
    roll = roll,
  }
  if casting(self) then
    sun.dirty = true
  end
end

function Instance:setPosition(position)
  local sun = self.owner
  assert(sun and sun.world.solids and not sun.world.drawing, "instance is unavailable")
  local p = xyz(position)
  if p[1] == self.origin[1] and p[2] == self.origin[2] and p[3] == self.origin[3] then
    return
  end
  self.origin = p
  self.pose.position = { x = p[1], y = p[2], z = p[3] }
  if casting(self) then
    sun.dirty = true
  end
end

function Instance:setCastShadow(enabled)
  local sun = self.owner
  assert(sun and sun.world.solids and not sun.world.drawing, "instance is unavailable")
  assert(type(enabled) == "boolean", "expected a boolean")
  if (self.castShadow ~= false) == enabled then
    return
  end
  local before = casting(self)
  self.castShadow = enabled
  if before or casting(self) then
    sun.dirty = true
  end
end

function Sun:remove(model)
  assert(model.owner == self and not self.world.drawing, "foreign or removed instance")
  for i, item in ipairs(self.models) do
    if item == model then
      table.remove(self.models, i)
      model.owner = nil
      if casting(model) then
        self.dirty = true
      end
      return
    end
  end
end

function Sun:foliage(frame, seconds)
  for _, model in ipairs(self.models) do
    for _, part in ipairs(model.parts) do
      if part.foliage then
        part.foliage.light = self.light
        part.foliage.sunColor = self.color
        frame:foliage(part.mesh, model.pose, part.foliage, seconds)
      end
    end
  end
end

local function fit(sun)
  local l = sun.light
  local right = math.abs(l[2]) < 0.99 and unit(l[3], 0, -l[1]) or unit(0, -l[3], l[2])
  local up = cross(right, l)
  local basis = { right, up, l }
  local lo, hi = { math.huge, math.huge, math.huge }, { -math.huge, -math.huge, -math.huge }
  for _, handle in ipairs(sun.world.visible) do
    local solid = sun.world.solids[handle.index]
    for _, p in ipairs(solid.bounds or solid.corners) do
      for i, a in ipairs(basis) do
        local center = p.x * a[1] + p.y * a[2] + p.z * a[3]
        lo[i] = math.min(lo[i], center - 0.1)
        hi[i] = math.max(hi[i], center + 0.1)
      end
    end
  end
  for _, model in ipairs(sun.models) do
    -- Project rigid bounds in model space. Camera-facing foliage keeps a rotation-independent radius.
    local q = model.rotation
    local inverse = { -q[1], -q[2], -q[3] }
    local localAxes = {}
    for i, axis in ipairs(basis) do
      local t = cross(inverse, axis)
      local u = cross(inverse, t)
      localAxes[i] = {}
      for j = 1, 3 do
        localAxes[i][j] = math.abs(axis[j] + 2 * (q[4] * t[j] + u[j]))
      end
    end
    for _, part in ipairs(model.parts) do
      if castsShadow(model, part) then
        local e, k = part.mesh.extent, model.scale
        local radius = math.sqrt((e.x * k[1]) ^ 2 + (e.y * k[2]) ^ 2 + (e.z * k[3]) ^ 2) + 0.1
        for i, a in ipairs(basis) do
          local p = model.origin
          local center = p[1] * a[1] + p[2] * a[2] + p[3] * a[3]
          local axis = localAxes[i]
          local half = part.foliage and radius
            or axis[1] * e.x * k[1] + axis[2] * e.y * k[2] + axis[3] * e.z * k[3] + 0.1
          lo[i] = math.min(lo[i], center - half)
          hi[i] = math.max(hi[i], center + half)
        end
      end
    end
  end
  if lo[1] == math.huge then
    return right, up, { 0, 0, 0 }, { 1, 1, 1 }
  end
  return right, up, lo, { hi[1] - lo[1], hi[2] - lo[2], hi[3] - lo[3] }
end

local function transform(shader, model)
  shader:send("origin", model.origin)
  shader:send("rotation", model.rotation)
  shader:send("scale", model.scale)
end

local shared = [[
extern highp vec3 shadowRight, shadowUp, sun, shadowLow, shadowSpan;
highp vec3 sunSpace(highp vec3 point) {
    highp vec3 p = vec3(dot(point,shadowRight), dot(point,shadowUp), dot(point,sun));
    p = (p-shadowLow)/shadowSpan;
    return vec3(p.x, p.y, 1.-p.z);
}
]]

local depth = [[
extern highp vec3 origin, scale;
extern highp vec4 rotation;
extern float resolution, cardMode, cardSize, cardOffset, cutoff;
extern bool flipV, masked;
extern Image mask;
varying highp float distanceToSun;
#ifdef VERTEX
attribute vec3 VertexNormal;
vec3 rotated(vec3 p) { return p+2.*cross(rotation.xyz,cross(rotation.xyz,p)+rotation.w*p); }
vec4 position(mat4 projection, vec4 vertex) {
    vec3 p = vertex.xyz * scale;
    vec3 n = normalize(VertexNormal);
    if (cardMode > 1.5) {
        vec3 v = (p + n*cardOffset)*cardSize;
        p = shadowRight*v.x-shadowUp*v.y+sun*v.z;
    } else {
        p = rotated(p);
        if (cardMode > .5) {
            vec2 d = 2.*VertexTexCoord.xy-1.;
            if (!flipV) d.y = -d.y;
            d /= max(length(d),.0001);
            p += cardSize*(shadowRight*d.x*scale.x-shadowUp*d.y*scale.y)+rotated(n*scale)*cardOffset;
        }
    }
    vec3 coord = sunSpace(origin+p);
    distanceToSun = coord.z;
    vec4 clip = projection * vec4(coord.xy * resolution, 0., 1.);
    clip.z = coord.z*2.-1.;
    return clip;
}
#endif
#ifdef PIXEL
vec4 effect(vec4 color, Image base, vec2 uv, vec2 screen) {
    if (masked && Texel(mask, vec2(uv.x,flipV ? 1.-uv.y : uv.y)).a < cutoff) discard;
    highp float value = clamp(distanceToSun, 0., .99999)*255.;
    return vec4(floor(value)/255., fract(value), 0., 1.);
}
#endif
]]

local reception = [[
// 0 skips shadows, 1 compares the nearest texel and 2 blends four.
extern float shadowFilter;
float sunlight(highp vec3 pointWS, highp vec3 normal) {
    if (shadowFilter < .5) return 1.;
    highp float texel = max(shadowSpan.x,shadowSpan.y)/resolution;
    highp vec3 coord = sunSpace(pointWS + sun*.008 + normal*texel*.7);
    if (any(lessThan(coord,vec3(0.))) || any(greaterThan(coord.xy,vec2(1.)))) return 1.;
    // Extrapolate the receiving surface to the sampled texel center.
    highp float facing = dot(normal, sun);
    highp float denom = (facing < 0. ? -1. : 1.) * max(abs(facing), .2);
    highp vec2 slope = vec2(dot(normal, shadowRight), dot(normal, shadowUp))
        * shadowSpan.xy / (denom * shadowSpan.z);
    highp vec2 pixel = coord.xy * resolution - .5;
    highp vec2 first = (floor(pixel) + .5) / resolution;
    highp vec2 fraction = fract(pixel);
    if (shadowFilter < 1.5) {
        highp vec2 uv = first + step(.5, fraction) / resolution;
        highp vec2 depth = Texel(shadowMap, uv).rg;
        highp float receiver = min(.99999, coord.z + dot(uv - coord.xy, slope));
        return step(receiver, depth.x + depth.y / 255.);
    }
    highp float lit = 0.;
    for (int y = 0; y < 2; y++) {
        for (int x = 0; x < 2; x++) {
            highp vec2 corner = vec2(float(x), float(y));
            highp vec2 weights = mix(1. - fraction, fraction, corner);
            highp vec2 uv = first + corner / resolution;
            highp vec2 depth = Texel(shadowMap, uv).rg;
            highp float receiver = min(.99999, coord.z + dot(uv - coord.xy, slope));
            lit += weights.x * weights.y * step(receiver, depth.x + depth.y / 255.);
        }
    }
    return lit;
}
]]
local lit = [[
extern highp vec3 eye, rightAxis, upAxis, forwardAxis;
extern highp vec3 origin, scale;
extern highp vec4 rotation;
extern highp vec2 center, pixelScale;
extern highp float perspective, orthoFar, nearPlane, time;
extern vec2 wind;
extern bool grass;
varying highp vec3 normalWS, pointWS;
#ifdef VERTEX
attribute vec3 VertexNormal;
vec3 rotateVector(vec3 v) {
    return v + 2.0 * cross(rotation.xyz, cross(rotation.xyz, v) + rotation.w * v);
}
vec4 position(mat4 projection, vec4 vertex) {
    pointWS = origin + rotateVector(vertex.xyz * scale);
    normalWS = rotateVector(VertexNormal / scale);
    if (grass) {
        float height = clamp(VertexTexCoord.y, 0.0, 1.0);
        float phase = dot(pointWS.xz, vec2(.7, .55)) + time * wind.y * 6.;
        pointWS.x += .5 * wind.x * sin(phase) * height * height;
    }
    vec3 delta = pointWS - eye;
    float depth = dot(delta, forwardAxis);
    float w = mix(1.,depth,perspective);
    vec2 screen = center * w + pixelScale * vec2(dot(delta,rightAxis), -dot(delta,upAxis));
    vec4 clip = projection * vec4(screen, 0., w);
    clip.z = mix(2.*depth/orthoFar-1.,depth-2.*nearPlane,perspective);
    return clip;
}
#endif
#ifdef PIXEL
extern Image ramp, shadowMap;
extern float resolution;
]] .. reception .. [[
#ifdef POINT_COUNT
extern highp vec4 pointPositions[POINT_COUNT];
extern vec3 pointColors[POINT_COUNT];
vec3 localLight(vec3 n) {
    vec3 result = vec3(0.);
    for (int i = 0; i < POINT_COUNT; i++) {
        highp vec3 d = pointPositions[i].xyz - pointWS;
        highp float d2 = max(dot(d, d), .0001);
        float fade = max(0., 1. - d2 / (pointPositions[i].w * pointPositions[i].w));
        result += pointColors[i] * max(dot(n, d * inversesqrt(d2)), 0.) * fade * fade / max(1., d2);
    }
    return result;
}
#endif
#ifdef SCENE_FOG
#define fogOffset (pointWS - eye)
#define fogDepth dot(fogOffset, forwardAxis)
// CAMERA_FOG
#else
#define shadeFog(rgb, screen) (rgb)
#endif
extern vec3 sunColor, rimColor, specColor, spec;
extern vec4 rim;
extern float bias, cutoff;
float pixelWidth(float value) {
#if !defined(GL_ES) || __VERSION__ >= 300 || defined(GL_OES_standard_derivatives)
    return .5 * fwidth(value);
#else
    return 0.;
#endif
}
vec4 effect(vec4 color, Image base, vec2 uv, vec2 screen) {
    vec3 n = normalize(normalWS);
    float lit = dot(n, sun);
    vec4 albedo = Texel(base, grass ? vec2(uv.x,1.-uv.y) : uv);
    if (albedo.a < cutoff) discard;
    float visibility = sunlight(pointWS,n);
    if (grass) {
        vec3 blade = Texel(ramp, vec2(uv.y, .5)).rgb;
        vec3 rgb = blade * (.72 + .28 * max(lit,0.)) * sunColor * mix(vec3(.55,.63,.72),vec3(1.),visibility);
        return vec4(shadeFog(rgb, screen), 1.);
    }
    // A face turned from the sun shadows itself. Sampling the map there
    // only finds the face's own depth and draws stripes, so fade to full
    // shadow across the terminator instead.
    visibility *= smoothstep(0., .1, lit);
    vec3 view = normalize(eye-pointWS);
    vec3 paint = Texel(ramp,vec2(clamp(.5+.5*lit-bias,0.,1.),.5)).rgb;
    float edge = 1.-rim.y-lit*rim.z;
    float rimDistance = 1. - dot(n, view) - edge;
    float width = max(max(.0001, .5 * rim.w), pixelWidth(rimDistance));
    paint = mix(paint, rimColor, rim.x * smoothstep(-width, width, rimDistance));
    vec3 halfway = normalize(sun+view);
    float shine = pow(clamp(.5+.5*dot(n,halfway),0.,1.),max(.001,100.*(1.-spec.y)*(1.-spec.y)));
    width = max(max(.0001, .1 * spec.z), pixelWidth(shine));
    paint = mix(paint,specColor,visibility*spec.x*smoothstep(.5-width,.5+width,shine));
    vec3 illumination = paint * sunColor * mix(vec3(.55,.63,.72),vec3(1.),visibility);
#ifdef POINT_COUNT
    illumination += localLight(n);
#endif
    return vec4(shadeFog(color.rgb * albedo.rgb * illumination, screen), 1.);
}
#endif
]]

function Sun:receiverSource()
  return shared
    .. "extern Image shadowMap;\nextern float resolution;\nextern vec3 daylightColor;\n"
    .. reception
end

function Sun:bindReceiver(shader)
  shader:send("shadowMap", self.map or self.defaultRamp)
  shader:send("shadowFilter", self:filterValue())
  shader:send("resolution", self.resolution)
  shader:send("daylightColor", self.color)
  shader:send("shadowRight", self.right)
  shader:send("shadowUp", self.up)
  shader:send("shadowLow", self.low)
  shader:send("shadowSpan", self.span)
  shader:send("sun", self.light)
end

function Sun:prepare(primitiveMesh)
  if self.primitiveMesh ~= primitiveMesh then
    self.dirty = true
  end
  if not self.dirty then
    return
  end
  local g = love.graphics
  if not self.shader then
    self.shader = g.newShader(shared .. lit)
    self.caster = g.newShader(shared .. depth)
    local pixels = love.image.newImageData(2, 1)
    pixels:setPixel(0, 0, 0.28, 0.32, 0.4, 1)
    pixels:setPixel(1, 0, 1, 1, 1, 1)
    self.defaultRamp = g.newImage(pixels)
    self.defaultRamp:setFilter("linear", "linear")
    pixels:release()
  end
  -- Free the map while shadows are off, and rebuild it at a new size.
  local map = self.map
  if map and (not self.shadowsEnabled or self.mapSize ~= self.resolution) then
    map:release()
    self.map = nil
  end
  if self.shadowsEnabled and not self.map then
    self.map = g.newCanvas(self.resolution, self.resolution, { format = "rgba8", dpiscale = 1 })
    self.map:setFilter("nearest", "nearest")
    self.mapSize = self.resolution
  end
  local right, up, lo, span = fit(self)
  self.right, self.up, self.low, self.span = right, up, lo, span
  for _, shader in ipairs({ self.shader, self.caster }) do
    shader:send("shadowRight", right)
    shader:send("shadowUp", up)
    shader:send("shadowLow", lo)
    shader:send("shadowSpan", span)
    shader:send("sun", self.light)
    shader:send("resolution", self.resolution)
  end
  self.primitiveMesh = primitiveMesh
  self.dirty = false
  if not self.shadowsEnabled then
    self.shader:send("shadowMap", self.defaultRamp)
    return
  end
  g.push("all")
  g.setCanvas({ self.map, depth = true })
  g.origin()
  g.clear(1, 1, 1, 1, 0, 1)
  g.setColor(1, 1, 1, 1)
  g.setDepthMode("less", true)
  g.setBlendMode("replace")
  g.setShader(self.caster)
  self.caster:send("cardMode", 0)
  self.caster:send("masked", false)
  self.caster:send("mask", self.defaultRamp)
  if primitiveMesh then
    self.caster:send("origin", { 0, 0, 0 })
    self.caster:send("rotation", { 0, 0, 0, 1 })
    self.caster:send("scale", { 1, 1, 1 })
    g.draw(primitiveMesh)
  end
  for _, model in ipairs(self.models) do
    transform(self.caster, model)
    for _, part in ipairs(model.parts) do
      if castsShadow(model, part) then
        local leaf = part.foliage
        local mask = leaf and leaf.shape or part.mesh.buffer:getTexture()
        self.caster:send("masked", mask ~= nil)
        self.caster:send("mask", mask or self.defaultRamp)
        self.caster:send("cutoff", leaf and leaf.cutoff or part.material.alphaCutoff or 0.5)
        self.caster:send("flipV", leaf and leaf.flipV or false)
        self.caster:send("cardMode", leaf and leaf.facing or 0)
        self.caster:send("cardSize", leaf and leaf.size or 1)
        self.caster:send("cardOffset", leaf and leaf.offset or 0)
        g.draw(part.mesh.buffer)
      end
    end
  end
  g.pop()
  self.shader:send("shadowMap", self.map)
  self.shadowUpdates = self.shadowUpdates + 1
end

function Sun:draw(camera, target, far)
  if #self.models == 0 then
    return
  end
  local g, shader = love.graphics, self.shader
  local count = self.pointPositions and #self.pointPositions or 0
  if count > 0 or camera.fog then
    local key = camera.fog and "fog" .. count or count
    self.pointShaders = self.pointShaders or {}
    shader = self.pointShaders[key]
    if not shader then
      local prefix = count > 0 and "#define POINT_COUNT " .. count .. "\n" or ""
      local source = lit
      if camera.fog then
        prefix = prefix .. "#define SCENE_FOG\n"
        source = source:gsub("// CAMERA_FOG", function() return self.fogSource end)
      end
      shader = g.newShader(prefix .. shared .. source)
      self.pointShaders[key] = shader
    end
    if count > 0 then
      shader:send("pointPositions", unpack(self.pointPositions))
      shader:send("pointColors", unpack(self.pointColors))
    end
    if camera.fog then self.bindFog(shader, camera.fog) end
    shader:send("shadowMap", self.map or self.defaultRamp)
    shader:send("resolution", self.resolution)
    shader:send("shadowRight", self.right)
    shader:send("shadowUp", self.up)
    shader:send("shadowLow", self.low)
    shader:send("shadowSpan", self.span)
    shader:send("sun", self.light)
  end
  g.push("all")
  g.setColor(1, 1, 1, 1)
  g.setShader(shader)
  shader:send("eye", xyz(camera.eye))
  shader:send("rightAxis", xyz(camera.right))
  shader:send("upAxis", xyz(camera.up))
  shader:send("forwardAxis", xyz(camera.forward))
  local w, h = target:getDimensions()
  shader:send("center", {
    w * (0.5 + camera.offsetX / camera.width),
    h * (0.5 + camera.offsetY / camera.height),
  })
  shader:send("pixelScale", {
    camera.height * w / (2 * camera.halfHeight * camera.width),
    h / (2 * camera.halfHeight),
  })
  shader:send("nearPlane", camera.near)
  shader:send("perspective", camera.perspective and 1 or 0)
  shader:send("orthoFar", far)
  shader:send("sunColor", self.color)
  shader:send("shadowFilter", self:filterValue())
  shader:send("time", love.timer.getTime())
  for _, model in ipairs(self.models) do
    local transformed = false
    for _, part in ipairs(model.parts) do
      local extent, scale = part.mesh.extent, model.scale
      local radius = math.sqrt((extent.x * scale[1])^2 + (extent.y * scale[2])^2
        + (extent.z * scale[3])^2)
      if part.material.grass then radius = radius + .5 * math.abs(part.material.windStrength or 0) end
      if not part.foliage and camera:sphereVisible(model.pose.position, radius) then
        if not transformed then
          transform(shader, model)
          transformed = true
        end
        local m = part.material
        shader:send("grass", m.grass == true)
        shader:send("wind", { m.windStrength or 0, m.windSpeed or 1 })
        shader:send("cutoff", m.alphaCutoff or 0.5)
        shader:send("bias", m.bias or 0)
        shader:send("ramp", m.ramp or self.defaultRamp)
        shader:send("rim", m.rim or noRim)
        shader:send("rimColor", m.rimColor or white)
        shader:send("spec", m.specular or noSpec)
        shader:send("specColor", m.specularColor or white)
        g.draw(part.mesh.buffer)
      end
    end
  end
  g.pop()
end

function Sun:far(camera, far)
  for _, model in ipairs(self.models) do
    local p, eye, f = model.origin, camera.eye, camera.forward
    local z = (p[1] - eye.x) * f.x + (p[2] - eye.y) * f.y + (p[3] - eye.z) * f.z
    for _, part in ipairs(model.parts) do
      local e, k = part.mesh.extent, model.scale
      far = math.max(far, z + math.sqrt((e.x * k[1]) ^ 2 + (e.y * k[2]) ^ 2 + (e.z * k[3]) ^ 2) + 1)
    end
  end
  return far
end

function Sun:release()
  for _, model in ipairs(self.models) do
    model.owner = nil
  end
  self.models = {}
  for _, shader in pairs(self.pointShaders or {}) do
    shader:release()
  end
  for _, key in ipairs({ "shader", "caster", "map", "defaultRamp" }) do
    if self[key] then
      self[key]:release()
    end
  end
end

return Daylight
