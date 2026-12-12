-- Analytic, continuously looping billboards. Upload immutable spawn data once.
local Fields = {}
local Field = {}
Field.__index = Field

local function finite(value)
  return type(value) == "number" and math.abs(value) < math.huge
end

local function vector(p)
  assert(p and finite(p.x) and finite(p.y) and finite(p.z), "expected a finite particle vector")
  return { p.x, p.y, p.z }
end

local function tint(color)
  for i = 1, 4 do
    assert(
      finite(color[i]) and color[i] >= 0 and color[i] <= 1,
      "expected normalized particle RGBA"
    )
  end
  return { color[1], color[2], color[3], color[4] }
end

local corners = { { 0, 0 }, { 1, 0 }, { 1, 1 }, { 0, 1 } }
local triangles = { 1, 2, 3, 1, 3, 4 }
local format = {
  { "VertexPosition", "float", 3 },
  { "VertexTexCoord", "float", 2 },
  { "BirthPhase", "float", 1 },
}

function Field:setPosition(position)
  assert(self.world and not self.world.drawing, "particle field is unavailable")
  self.center = vector(position)
end

function Field:release()
  if not self.world then
    return
  end
  local world = self.world
  assert(not world.drawing, "cannot release a particle field during draw")
  for i, field in ipairs(world.fields) do
    if field == self then
      table.remove(world.fields, i)
      break
    end
  end
  world.fieldCount = world.fieldCount - self.count
  self.mesh:release()
  self.mesh, self.world = nil, nil
end

function Fields.new(world, spec)
  local count = spec.count
  assert(
    finite(count) and count > 0 and count == math.floor(count),
    "expected a positive particle field count"
  )
  assert(
    count <= world.particleLimit - (world.fieldCount or 0) - #(world.liveParticles or {}),
    "particle field exceeds available particle budget"
  )
  assert(finite(spec.lifetime) and spec.lifetime > 0, "expected a positive particle field lifetime")
  local zero = { x = 0, y = 0, z = 0 }
  local extent = vector(spec.extent or zero)
  assert(
    math.min(extent[1], extent[2], extent[3]) >= 0,
    "expected nonnegative particle field extents"
  )
  local size = spec.size
  local final = spec.endSize or size
  assert(
    finite(size) and size >= 0 and finite(final) and final >= 0,
    "expected nonnegative particle sizes"
  )
  local spin = spec.angularVelocity or 0
  assert(finite(spin), "expected finite particle angular velocity")
  local blend = spec.blendMode or "alpha"
  assert(blend == "alpha" or blend == "add", "expected alpha or add particle blending")
  local seed = spec.seed or 1
  assert(finite(seed) and seed == math.floor(seed), "expected an integer particle seed")
  local field = setmetatable({
    center = vector(spec.position),
    velocity = vector(spec.velocity or zero),
    acceleration = vector(spec.acceleration or zero),
    lifetime = spec.lifetime,
    sizes = { size, final },
    spin = spin,
    count = count,
    time = 0,
    blend = blend,
    startColor = tint(spec.color or { 1, 1, 1, 1 }),
    endColor = tint(spec.endColor or spec.color or { 1, 1, 1, 1 }),
  }, Field)
  local squared = 0
  for i = 1, 3 do
    local reach = extent[i]
      + math.abs(field.velocity[i]) * field.lifetime
      + 0.5 * math.abs(field.acceleration[i]) * field.lifetime ^ 2
    squared = squared + reach * reach
  end
  field.radius = math.sqrt(squared) + math.max(size, final)
  local random = love.math.newRandomGenerator(seed)
  local vertices, indices = {}, {}
  for i = 1, count do
    local x, y, z =
      (2 * random:random() - 1) * extent[1],
      (2 * random:random() - 1) * extent[2],
      (2 * random:random() - 1) * extent[3]
    local phase = (i - 1 + random:random()) / count
    local base = #vertices
    for _, uv in ipairs(corners) do
      vertices[#vertices + 1] = { x, y, z, uv[1], uv[2], phase }
    end
    for _, j in ipairs(triangles) do
      indices[#indices + 1] = base + j
    end
  end
  field.mesh = love.graphics.newMesh(format, vertices, "triangles", "static")
  local ok, message = pcall(function()
    field.mesh:setVertexMap(indices)
    if spec.texture then
      field.mesh:setTexture(spec.texture)
    end
  end)
  if not ok then
    field.mesh:release()
    error(message, 0)
  end
  field.textured = spec.texture ~= nil
  field.world = world
  world.fields = world.fields or {}
  world.fields[#world.fields + 1] = field
  world.fieldCount = (world.fieldCount or 0) + count
  return field
end

local vertex = [[
attribute float BirthPhase;
extern highp vec3 center, velocity, acceleration;
extern highp float seconds, lifetime;
extern float spin;
extern vec2 sizes;
varying float progress;
vec4 position(mat4 projection, vec4 vertex) {
  progress = fract(seconds/lifetime + BirthPhase);
  float t = progress*lifetime;
  vec3 origin = center + vertex.xyz + t*(velocity + 0.5*t*acceleration);
  vec2 uv = (VertexTexCoord.xy - 0.5)*mix(sizes.x, sizes.y, progress);
  float c = cos(t*spin), s = sin(t*spin);
  vec2 corner = mat2(c, s, -s, c)*uv;
  return projectWorld(projection, origin + rightAxis*corner.x - upAxis*corner.y);
}
]]

local pixel = [[
extern vec4 startColor, endColor;
extern bool textured;
varying float progress;
vec4 effect(vec4 color, Image texture, vec2 uv, vec2 screen) {
  vec4 c = mix(startColor, endColor, progress) * Texel(texture, uv);
  if (!textured) c.a *= 1.0-smoothstep(0.5, 1.0, length(2.0*uv-1.0));
  return vec4(shadeFog(c.rgb, screen), c.a);
}
]]

function Fields.draw(world, camera, target, far, projection, fogSource, bindView, bindFog)
  local g = love.graphics
  local key = camera.fog and "fieldFogShader" or "fieldShader"
  local shader = world[key]
  if not shader then
    local define = camera.fog and "#define SCENE_FOG\n" or ""
    local fogInputs =
      "#ifdef SCENE_FOG\nextern highp vec3 eye;\nvarying highp vec3 fogOffset;\nvarying highp float fogDepth;\n#endif\n"
    shader = g.newShader(define .. fogInputs .. fogSource .. pixel, define .. projection .. vertex)
    world[key] = shader
  end
  g.setShader(shader)
  g.setDepthMode("lequal", false)
  bindView(shader, camera, target)
  shader:send("orthoFar", far)
  if camera.fog then
    bindFog(shader, camera.fog)
  end
  for _, field in ipairs(world.fields) do
    local p = field.center
    if camera:sphereVisible({ x = p[1], y = p[2], z = p[3] }, field.radius) then
      g.setBlendMode(field.blend, "alphamultiply")
      shader:send("center", p)
      shader:send("velocity", field.velocity)
      shader:send("acceleration", field.acceleration)
      shader:send("seconds", field.time)
      shader:send("lifetime", field.lifetime)
      shader:send("spin", field.spin)
      shader:send("sizes", field.sizes)
      shader:sendColor("startColor", field.startColor)
      shader:sendColor("endColor", field.endColor)
      shader:send("textured", field.textured)
      g.draw(field.mesh)
    end
  end
end

return Fields
