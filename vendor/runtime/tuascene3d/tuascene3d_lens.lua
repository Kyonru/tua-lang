-- Optional camera lens: a pixel view, tilt-shift and depth of field.
--
-- The blur follows the scatter-as-gather design in Jasper Flick's
-- "Depth of Field" tutorial (Catlike Coding): a signed circle of
-- confusion, a disc of samples split into background and foreground, and
-- a final blend with the sharp image. Samples use a Vogel spiral.
local Lens = {}

-- Blur runs on a copy small enough that the largest radius is about this
-- many pixels, so 48 samples still cover the disc evenly.
local BLUR_PIXELS = 8
local MAX_BLUR = 0.05

local function finite(n)
  return type(n) == "number" and n == n and math.abs(n) < math.huge
end

local function number(value, default, low, high, message)
  if value == nil then
    return default
  end
  assert(finite(value) and value >= low and value <= high, message)
  return value
end

function Lens.height(height)
  if height == nil then
    return nil
  end
  assert(
    finite(height) and height == math.floor(height) and height >= 8 and height <= 4096,
    "camera resolution must be a whole number of pixels from 8 to 4096"
  )
  return height
end

function Lens.tiltShift(spec)
  assert(type(spec) == "table", "setTiltShift expects a settings table or nil")
  local angle = number(spec.angle, 0, -math.huge, math.huge, "tilt-shift angle must be finite")
  return {
    center = number(spec.center, 0.5, 0, 1, "tilt-shift center must be in [0,1]"),
    width = number(spec.width, 0.2, 0, 1, "tilt-shift width must be in [0,1]"),
    falloff = number(spec.falloff, 0.3, 1e-6, math.huge, "tilt-shift falloff must be positive"),
    blur = number(spec.blur, 0.01, 0, MAX_BLUR, "tilt-shift blur must be in [0,0.05]"),
    axisX = -math.sin(angle),
    axisY = math.cos(angle),
  }
end

function Lens.depthOfField(spec)
  assert(type(spec) == "table", "setDepthOfField expects a settings table or nil")
  local focus = spec.focus
  assert(finite(focus) and focus >= 0, "depth of field needs a finite focus distance")
  local near = spec.near
  assert(near == nil or type(near) == "boolean", "depth of field near must be a boolean")
  return {
    focus = focus,
    range = number(spec.range, 0, 0, math.huge, "depth of field range must be nonnegative"),
    falloff = number(
      spec.falloff,
      math.max(focus, 1),
      1e-6,
      math.huge,
      "depth of field falloff must be positive"
    ),
    blur = number(spec.blur, 0.01, 0, MAX_BLUR, "depth of field blur must be in [0,0.05]"),
    near = near ~= false,
  }
end

-- OpenGL ES pixel shaders default to medium precision, which mobile GPUs
-- run as 16-bit floats. That cannot hold one minus a far depth or a texel
-- position on a wide canvas, so depth and texture positions ask for high
-- precision where the GPU has it. LÖVE's GLSL 1 Texel is a function with
-- default-precision parameters, so lensTexel calls the built-in sampler,
-- after removing LÖVE's alias that reserves the name texture. Both are
-- defined for every pass.
local cocSource = [[
uniform vec4 tiltBand;
uniform vec2 tiltAxis;
uniform float aspect;
uniform LENS_HIGHP vec4 focusBand;
uniform LENS_HIGHP vec2 depthScale;
uniform float nearBlur;
uniform float cocScale;
uniform LENS_HIGHP Image depthMap;

// Signed blur radius as a share of the largest radius. Negative values lie
// in front of the focus band and may spread over sharper pixels.
float lensCoc(LENS_HIGHP vec2 uv) {
  float coc = 0.0;
#ifdef LENS_TILT
  vec2 p = vec2((uv.x - 0.5) * aspect, uv.y - tiltBand.x);
  float distance = abs(dot(p, tiltAxis));
  coc = tiltBand.w * clamp((distance - tiltBand.y) * tiltBand.z, 0.0, 1.0);
#endif
#ifdef LENS_DEPTH
  LENS_HIGHP float d = lensTexel(depthMap, uv).r;
  // Clear depth is sky, even when the orthographic far plane is close.
  if (d >= 1.0) return max(coc, focusBand.w) * cocScale;
  LENS_HIGHP float z = depthScale.y > 0.5 ? depthScale.x / max(1.0 - d, 1e-7) : depthScale.x * d;
  LENS_HIGHP float delta = z - focusBand.x;
  float amount = focusBand.w * clamp((abs(delta) - focusBand.y) * focusBand.z, 0.0, 1.0);
  if (delta < 0.0) amount *= -nearBlur;
  if (abs(amount) > coc) coc = amount;
#endif
  return coc * cocScale;
}
]]

local prepareSource = [[
// A custom void effect() must declare the drawn texture itself.
uniform Image MainTex;
// Half a blur pixel in scene texture units. Each bilinear tap averages
// four scene pixels, so four taps cover a 4x4 block.
uniform LENS_HIGHP vec2 sampleOffset;

void effect() {
  LENS_HIGHP vec2 uv = VaryingTexCoord.xy;
#ifdef LENS_DOWNSAMPLE
  LENS_HIGHP vec2 o = sampleOffset;
  LENS_HIGHP vec2 a = uv + vec2(-o.x, -o.y);
  LENS_HIGHP vec2 b = uv + vec2(o.x, -o.y);
  LENS_HIGHP vec2 c = uv + vec2(-o.x, o.y);
  LENS_HIGHP vec2 d = uv + vec2(o.x, o.y);
  vec4 color = 0.25 * (lensTexel(MainTex, a) + lensTexel(MainTex, b) + lensTexel(MainTex, c) + lensTexel(MainTex, d));
  float ka = lensCoc(a);
  float kb = lensCoc(b);
  float kc = lensCoc(c);
  float kd = lensCoc(d);
  float high = max(max(ka, kb), max(kc, kd));
  float low = min(min(ka, kb), min(kc, kd));
  float coc = high >= -low ? high : low;
#else
  vec4 color = lensTexel(MainTex, uv);
  float coc = lensCoc(uv);
#endif
  love_Canvases[0] = color;
  love_Canvases[1] = vec4(coc * 0.5 + 0.5, 0.0, 0.0, 1.0);
}
]]

-- The disc offsets come from a uniform array filled once per shader, so
-- the loop does no trigonometry. Small GPUs spend most of the pass there.
local bokehSource = [[
uniform vec3 kernel[SAMPLES];
uniform Image MainTex;
uniform Image cocMap;
// The largest radius in texture units, and in blur pixels.
uniform LENS_HIGHP vec2 reach;
uniform float radius;

float weigh(float coc, float r) {
  return clamp((coc - r + 2.0) / 2.0, 0.0, 1.0);
}

// Only pixels in front of the focus spread over their neighbors. Without
// the gate, sharp pixels next to the center would count as foreground
// whenever the blur radius is small.
float spread(float coc, float r) {
  return weigh(-coc, r) * clamp(-coc, 0.0, 1.0);
}

void effect() {
  LENS_HIGHP vec2 uv = VaryingTexCoord.xy;
  float center = (lensTexel(cocMap, uv).r * 2.0 - 1.0) * radius;
  vec4 centerColor = lensTexel(MainTex, uv);
  float backgroundWeight = weigh(max(0.0, center), 0.0);
  float foregroundWeight = spread(center, 0.0);
  vec4 background = centerColor * backgroundWeight;
  vec4 foreground = centerColor * foregroundWeight;
  for (int i = 0; i < SAMPLES; i++) {
    vec3 k = kernel[i];
    float r = k.z * radius;
    LENS_HIGHP vec2 at = uv + k.xy * reach;
    vec4 color = lensTexel(MainTex, at);
    float coc = (lensTexel(cocMap, at).r * 2.0 - 1.0) * radius;
    float bw = weigh(max(0.0, min(center, coc)), r);
    float fw = spread(coc, r);
    background += color * bw;
    foreground += color * fw;
    backgroundWeight += bw;
    foregroundWeight += fw;
  }
  background /= max(backgroundWeight, 1e-4);
  foreground /= max(foregroundWeight, 1e-4);
  float coverage = min(1.0, foregroundWeight * 3.14159265 / float(SAMPLES + 1));
  love_Canvases[0] = mix(background, foreground, coverage);
  love_Canvases[1] = vec4(coverage, 0.0, 0.0, 1.0);
}
]]

local compositeSource = [[
uniform Image blurMap;
uniform Image coverageMap;
uniform LENS_HIGHP vec2 sceneSize;
uniform LENS_HIGHP vec2 blurTexel;
uniform float scenePixels;
uniform float snap;

vec4 effect(vec4 tint, Image scene, vec2 position, vec2 screen) {
  LENS_HIGHP vec2 uv = VaryingTexCoord.xy;
  if (snap > 0.5) uv = (floor(uv * sceneSize) + 0.5) / sceneSize;
  vec4 sharp = lensTexel(scene, uv);
  float strength = smoothstep(0.1, 1.0, abs(lensCoc(uv)) * scenePixels);
  LENS_HIGHP vec2 o = blurTexel * 0.5;
  vec4 blurred = 0.25 * (lensTexel(blurMap, uv + vec2(-o.x, -o.y)) + lensTexel(blurMap, uv + vec2(o.x, -o.y))
    + lensTexel(blurMap, uv + vec2(-o.x, o.y)) + lensTexel(blurMap, uv + vec2(o.x, o.y)));
  float coverage = 0.25 * (lensTexel(coverageMap, uv + vec2(-o.x, -o.y)).r
    + lensTexel(coverageMap, uv + vec2(o.x, -o.y)).r
    + lensTexel(coverageMap, uv + vec2(-o.x, o.y)).r
    + lensTexel(coverageMap, uv + vec2(o.x, o.y)).r);
  float t = strength + coverage - strength * coverage;
  return mix(sharp, blurred, t) * tint;
}
]]

local shaders = {}

-- Points of a Vogel spiral filling the unit disc: offset and distance.
local function vogel(count)
  local points = {}
  for i = 0, count - 1 do
    local distance = math.sqrt((i + 0.5) / count)
    local angle = i * 2.39996323
    points[i + 1] = { math.cos(angle) * distance, math.sin(angle) * distance, distance }
  end
  return points
end

local function shader(kind, tilt, depth, downsample, samples)
  local key = kind
    .. (tilt and "t" or "")
    .. (depth and "d" or "")
    .. (downsample and "s" or "")
    .. (samples or "")
  local compiled = shaders[key]
  if compiled then
    return compiled
  end
  local defines = "#define LENS_HIGHP LOVE_HIGHP_OR_MEDIUMP\n"
    .. "#if __VERSION__ >= 130\n#undef texture\n#define lensTexel texture\n#else\n#define lensTexel texture2D\n#endif\n"
  if tilt then
    defines = defines .. "#define LENS_TILT\n"
  end
  if depth then
    defines = defines .. "#define LENS_DEPTH\n"
  end
  if downsample then
    defines = defines .. "#define LENS_DOWNSAMPLE\n"
  end
  if samples then
    defines = defines .. "#define SAMPLES " .. samples .. "\n"
  end
  local body
  if kind == "prepare" then
    body = cocSource .. prepareSource
  elseif kind == "bokeh" then
    body = bokehSource
  else
    body = cocSource .. compositeSource
  end
  compiled = love.graphics.newShader(defines .. body)
  if samples then
    compiled:send("kernel", unpack(vogel(samples)))
  end
  shaders[key] = compiled
  return compiled
end

local depthFormat

local function readableDepthFormat()
  if depthFormat == nil then
    local formats = love.graphics.getCanvasFormats(true)
    depthFormat = false
    for _, format in ipairs({ "depth24", "depth32f", "depth16" }) do
      if formats[format] then
        depthFormat = format
        break
      end
    end
  end
  return depthFormat or nil
end

local blurSupported

local function canBlur()
  if blurSupported == nil then
    blurSupported = (love.graphics.getSystemLimits().multicanvas or 1) >= 2
  end
  return blurSupported
end

-- Each camera keeps its canvases and replaces one only when its size or
-- sample count changes.
local function canvas(camera, name, width, height, settings)
  local canvases = camera.lensCanvases
  if not canvases then
    canvases = {}
    camera.lensCanvases = canvases
  end
  local current = canvases[name]
  local msaa = settings.msaa or 0
  if
    current
    and current:getWidth() == width
    and current:getHeight() == height
    and current:getMSAA() == msaa
  then
    return current
  end
  local replacement = love.graphics.newCanvas(width, height, settings)
  canvases[name] = replacement
  if current then
    current:release()
  end
  return replacement
end

function Lens.release(camera)
  local canvases = camera.lensCanvases
  if canvases then
    for _, current in pairs(canvases) do
      current:release()
    end
    camera.lensCanvases = nil
  end
end

local function sendCoc(target, camera, tilt, dof, largest, width, height, scale)
  if tilt then
    local half = tilt.width / 2
    target:send("tiltBand", { tilt.center, half, 1 / tilt.falloff, tilt.blur })
    target:send("tiltAxis", { tilt.axisX, tilt.axisY })
    target:send("aspect", width / height)
  end
  if dof then
    target:send("focusBand", { dof.focus, dof.range / 2, 1 / dof.falloff, dof.blur })
    target:send("depthScale", { scale, camera.perspective and 1 or 0 })
    target:send("nearBlur", dof.near and 1 or 0)
    target:send("depthMap", camera.lensCanvases.depth)
  end
  target:send("cocScale", 1 / largest)
end

local function pass(source, destination, coc, effect, scaleX, scaleY)
  local g = love.graphics
  g.setCanvas(destination, coc)
  g.setShader(effect)
  g.draw(source, 0, 0, 0, scaleX, scaleY)
end

-- Render the scene into the camera's canvas, blur it if needed, then leave
-- the composite parameters ready. Runs inside a graphics push.
local function render(world, camera, renderSolid, items, paint, background, foliage, ramp, plan)
  local g = love.graphics
  local scene = canvas(camera, "scene", plan.width, plan.height, { dpiscale = 1, msaa = plan.msaa })
  local depth
  if plan.dof then
    depth = canvas(camera, "depth", plan.width, plan.height, {
      format = plan.depthFormat,
      readable = true,
      dpiscale = 1,
    })
    depth:setFilter("nearest", "nearest")
  end
  plan.scale = renderSolid(
    world,
    camera,
    scene,
    items,
    paint,
    false,
    background,
    depth,
    foliage,
    ramp,
    plan.waters
  )
  if not plan.blur then
    return
  end
  local width, height, divisor = plan.width, plan.height, plan.divisor
  local blurWidth, blurHeight = math.ceil(width / divisor), math.ceil(height / divisor)
  plan.blurWidth, plan.blurHeight = blurWidth, blurHeight
  local color = canvas(camera, "color", blurWidth, blurHeight, { dpiscale = 1 })
  local coc = canvas(camera, "coc", blurWidth, blurHeight, { dpiscale = 1 })
  local blurred = canvas(camera, "blurred", blurWidth, blurHeight, { dpiscale = 1 })
  local coverage = canvas(camera, "coverage", blurWidth, blurHeight, { dpiscale = 1 })
  scene:setFilter("linear", "linear")
  coc:setFilter("nearest", "nearest")
  g.origin()
  g.setScissor()
  g.setDepthMode()
  g.setStencilTest()
  g.setWireframe(false)
  g.setColorMask(true, true, true, true)
  g.setColor(1, 1, 1, 1)
  g.setBlendMode("replace", "premultiplied")
  local tilt, dof = plan.tilt, plan.dof
  local prepare = shader("prepare", tilt ~= nil, dof ~= nil, divisor > 1)
  sendCoc(prepare, camera, tilt, dof, plan.largest, width, height, plan.scale)
  if divisor > 1 then
    local spread = math.min(divisor, 4) / 4
    prepare:send("sampleOffset", { spread / width, spread / height })
  end
  pass(scene, color, coc, prepare, blurWidth / width, blurHeight / height)
  -- Keep the spiral's sample spacing near or under two blur pixels.
  local radius = plan.largest * height / divisor
  local samples = radius <= 2 and 12 or radius <= 4 and 24 or 48
  local bokeh = shader("bokeh", nil, nil, nil, samples)
  bokeh:send("cocMap", coc)
  bokeh:send("reach", { radius / blurWidth, radius / blurHeight })
  bokeh:send("radius", radius)
  pass(color, blurred, coverage, bokeh, 1, 1)
end

function Lens.draw(world, camera, renderSolid, items, paint, background, foliage, ramp, waters)
  local g = love.graphics
  local pixelHeight = camera.lensHeight
  local width, height
  if pixelHeight then
    height = pixelHeight
    width = math.max(1, math.floor(pixelHeight * camera.width / camera.height + 0.5))
  else
    width, height = math.ceil(camera.width), math.ceil(camera.height)
  end
  local tilt, dof = camera.tiltShift, camera.depthOfField
  if tilt and tilt.blur == 0 then
    tilt = nil
  end
  if dof and dof.blur == 0 then
    dof = nil
  end
  local depthFormatName = dof and readableDepthFormat()
  if not depthFormatName then
    dof = nil
  end
  if not ((tilt or dof) and canBlur()) then
    tilt, dof = nil, nil
  end
  local largest = math.max(tilt and tilt.blur or 0, dof and dof.blur or 0)
  local divisor = 1
  while largest * height / divisor > BLUR_PIXELS and divisor < 16 do
    divisor = divisor * 2
  end
  local blur = tilt ~= nil or dof ~= nil
  local plan = {
    width = width,
    height = height,
    -- A readable depth canvas cannot be multisampled in LÖVE 11.
    msaa = dof and 0 or world.msaa,
    depthFormat = depthFormatName,
    blur = blur,
    tilt = tilt,
    dof = dof,
    largest = largest,
    divisor = divisor,
    waters = waters,
  }
  g.push("all")
  local ok, message =
    pcall(render, world, camera, renderSolid, items, paint, background, foliage, ramp, plan)
  g.pop()
  if not ok then
    error(message, 0)
  end
  local scene = camera.lensCanvases.scene
  local filter = pixelHeight and "nearest" or "linear"
  scene:setFilter(filter, filter)
  g.origin()
  g.setDepthMode()
  g.setWireframe(false)
  g.setColor(1, 1, 1, 1)
  g.setBlendMode("alpha", "premultiplied")
  if blur then
    local canvases = camera.lensCanvases
    canvases.blurred:setFilter("linear", "linear")
    canvases.coverage:setFilter("linear", "linear")
    local composite = shader("composite", plan.tilt ~= nil, plan.dof ~= nil)
    sendCoc(composite, camera, plan.tilt, plan.dof, largest, width, height, plan.scale)
    composite:send("blurMap", canvases.blurred)
    composite:send("coverageMap", canvases.coverage)
    composite:send("sceneSize", { width, height })
    composite:send("blurTexel", { 1 / plan.blurWidth, 1 / plan.blurHeight })
    composite:send("scenePixels", largest * height)
    composite:send("snap", pixelHeight and 1 or 0)
    g.setShader(composite)
  else
    g.setShader()
  end
  g.draw(scene, camera.x, camera.y, 0, camera.width / width, camera.height / height)
  g.setShader()
end

return Lens
