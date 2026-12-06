-- Optional material implementation. The base renderer owns projection, fog and depth.
local Foliage = {}
local Material = {}
local white = {1,1,1}
local modes = { fixed = 0, leaf = 1, object = 2 }

local function scalar(value, default, low, high)
  if value == nil then return default end
  assert(type(value) == "number" and value == value and math.abs(value) < math.huge
    and value >= low and value <= high, "invalid foliage material number")
  return value
end

local function texture(value)
  assert(value and (value:typeOf("Image") or value:typeOf("Canvas")), "expected foliage texture")
  return value
end

local function direction(value, default)
  value = value or default
  local x = scalar(value.x, 0, -math.huge, math.huge)
  local y = scalar(value.y, 0, -math.huge, math.huge)
  local z = scalar(value.z, 0, -math.huge, math.huge)
  local length = math.sqrt(x*x + y*y + z*z)
  assert(length > 0 and length < math.huge, "expected a nonzero foliage direction")
  return { x/length, y/length, z/length }
end

function Foliage.material(spec)
  local mode = modes[spec.facing or "fixed"]
  assert(mode, "expected fixed, leaf or object foliage facing")
  local shape = texture(spec.shape)
  local rim = spec.rimColor or {}
  return setmetatable({
    shape = shape,
    ramp = texture(spec.ramp),
    fill = spec.fill and texture(spec.fill) or shape,
    facing = mode,
    flipV = spec.flipV == true,
    size = scalar(spec.cardSize, 1, 0, math.huge),
    offset = scalar(spec.normalOffset, 0, -math.huge, math.huge),
    cutoff = scalar(spec.alphaCutoff, .5, 0, 1),
    fillScale = scalar(spec.fillScale, 1, 0, math.huge),
    impact = spec.fill and scalar(spec.fillAmount, 1, 0, 1) or 0,
    light = direction(spec.lightDirection, { x = .3, y = .85, z = -.45 }),
    wind = direction(spec.windDirection, { x = 1 }),
    strength = scalar(spec.windStrength, 0, 0, math.huge),
    speed = scalar(spec.windSpeed, 1, 0, math.huge),
    rim = { scalar(rim[1], 1, 0, 1), scalar(rim[2], 1, 0, 1),
      scalar(rim[3], 1, 0, 1), scalar(rim[4], 0, 0, 1) },
    rimPower = math.max(.001, scalar(spec.rimPower, 1, 0, math.huge)),
    rimStart = scalar(spec.rimStart, .5, 0, 1),
  }, Material)
end

function Foliage.check(material)
  assert(getmetatable(material) == Material, "expected Scene3D.foliageMaterial")
end

function Foliage.bind(shader, m)
  shader:send("leafShape", m.shape)
  shader:send("leafRamp", m.ramp)
  shader:send("leafFill", m.fill)
  shader:send("leafLight", m.light)
  shader:send("leafSunColor", m.sunColor or white)
  shader:send("leafWind", m.wind)
  shader:send("leafFacing", { m.facing, m.size, m.offset, m.flipV and 1 or 0 })
  shader:send("leafPaint", { m.cutoff, m.fillScale, m.impact, m.rimPower })
  shader:send("leafRim", m.rim)
  shader:send("leafMotion", { m.strength, m.speed, m.rimStart })
end

Foliage.vertex = [[
attribute vec3 VertexNormal;
extern bool foliageEnabled;
extern highp vec4 leafFacing;
extern highp vec3 leafMotion;
extern vec3 leafWind;
extern float leafTime;
varying mediump vec3 canopyNormal;
vec3 placeLeaf(vec3 local, vec2 uv, vec3 placed, vec4 rx, vec4 ry, vec4 rz,
               vec3 right, vec3 up, vec3 forward) {
  vec3 origin = vec3(rx.w, ry.w, rz.w);
  mat3 basis = mat3(rx.xyz, ry.xyz, rz.xyz);
  vec3 scale = vec3(length(vec3(rx.x, ry.x, rz.x)), length(vec3(rx.y, ry.y, rz.y)),
                    length(vec3(rx.z, ry.z, rz.z)));
  vec3 n = normalize(VertexNormal);
  canopyNormal = (n / (scale * scale)) * basis;
  vec3 p = local * scale;
  if (leafFacing.x > 1.5) {
    vec3 v = (p + n * leafFacing.z) * leafFacing.y;
    placed = origin + right * v.x + up * v.y - forward * v.z;
  } else if (leafFacing.x > .5) {
    vec2 d = uv * 2. - 1.;
    if (leafFacing.w < .5) d.y = -d.y;
    d /= max(length(d), .0001);
    placed += (right * d.x * scale.x + up * d.y * scale.y) * leafFacing.y;
    placed += (n * basis) * leafFacing.z;
  }
  float phase = dot(origin + p, vec3(.7,.35,.55)) + leafTime * leafMotion.y * 6.;
  return placed + leafWind * leafMotion.x * .5 * sin(phase) * min(length(p),1.);
}
]]

Foliage.pixel = [[
extern bool foliageEnabled;
extern Image leafShape, leafRamp, leafFill;
extern highp vec4 leafFacing;
extern vec4 leafPaint, leafRim;
extern highp vec3 leafMotion, forwardAxis;
extern vec3 leafLight, leafSunColor;
varying mediump vec3 canopyNormal;
vec3 shadeLeaf(vec2 uv) {
  if (leafFacing.w > .5) uv.y = 1. - uv.y;
  if (Texel(leafShape,uv).a < leafPaint.x) discard;
  vec3 n = normalize(canopyNormal);
  float fill = pow(Texel(leafFill,uv*leafPaint.y).r, 2.2);
  float light = .5 + .5*dot(n,leafLight);
  float t = clamp(light * mix(1.,fill,leafPaint.z),0.,1.);
  float fresnel = pow(1.-clamp(dot(n,-forwardAxis),0.,1.),leafPaint.w);
  float rim = smoothstep(min(leafMotion.z,.9999),1.,fresnel);
  return (Texel(leafRamp,vec2(t,.5)).rgb + leafRim.rgb * leafRim.a * rim) * leafSunColor;
}
]]
return Foliage
