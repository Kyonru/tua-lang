local loader = require("tuascene3d_model")
local Instance = {}
Instance.__index = Instance

local function multiply(a, b)
  local m = {}
  for col = 0, 3 do
    for row = 1, 4 do
      local i = col * 4
      m[i + row] = a[row] * b[i + 1]
        + a[row + 4] * b[i + 2]
        + a[row + 8] * b[i + 3]
        + a[row + 12] * b[i + 4]
    end
  end
  return m
end

local function transform(t, q, s)
  local x, y, z, w = q[1], q[2], q[3], q[4]
  return {
    s[1] * (1 - 2 * (y * y + z * z)),
    s[1] * 2 * (x * y + z * w),
    s[1] * 2 * (x * z - y * w),
    0,
    s[2] * 2 * (x * y - z * w),
    s[2] * (1 - 2 * (x * x + z * z)),
    s[2] * 2 * (y * z + x * w),
    0,
    s[3] * 2 * (x * z + y * w),
    s[3] * 2 * (y * z - x * w),
    s[3] * (1 - 2 * (x * x + y * y)),
    0,
    t[1],
    t[2],
    t[3],
    1,
  }
end

local function interpolate(a, b, t, property)
  local u, v = 1 - t, t
  if property == "r" then
    local d = a[1] * b[1] + a[2] * b[2] + a[3] * b[3] + a[4] * b[4]
    local sign = d < 0 and -1 or 1
    d = math.abs(d)
    if d < 0.9995 then
      local angle = math.acos(d)
      u, v = math.sin(u * angle) / math.sin(angle), math.sin(v * angle) / math.sin(angle)
    end
    v = v * sign
  end
  local out = {}
  for i = 1, #a do
    out[i] = u * a[i] + v * b[i]
  end
  if property == "r" then
    local length = math.sqrt(out[1] ^ 2 + out[2] ^ 2 + out[3] ^ 2 + out[4] ^ 2)
    for i = 1, 4 do
      out[i] = out[i] / length
    end
  end
  return out
end

local function sample(track, time)
  local times, values = track.times, track.values
  local lo, hi = 1, #times
  if time <= times[lo] then
    return values[lo]
  end
  if time >= times[hi] then
    return values[hi]
  end
  while hi - lo > 1 do
    local mid = math.floor((lo + hi) / 2)
    if time < times[mid] then
      hi = mid
    else
      lo = mid
    end
  end
  local a, b = values[lo], values[hi]
  if track.mode == "STEP" then
    return a
  end
  local t = (time - times[lo]) / (times[hi] - times[lo])
  return interpolate(a, b, t, track.property)
end

local function deform(vertices, palette)
  local rows, extent = {}, { x = 0, y = 0, z = 0 }
  for i, v in ipairs(vertices) do
    local x, y, z, nx, ny, nz = 0, 0, 0, 0, 0, 0
    for j = 1, 4 do
      local w = v[j + 12]
      if w > 0 then
        local m = palette[v[j + 8]]
        x = x + w * (m[1] * v[1] + m[5] * v[2] + m[9] * v[3] + m[13])
        y = y + w * (m[2] * v[1] + m[6] * v[2] + m[10] * v[3] + m[14])
        z = z + w * (m[3] * v[1] + m[7] * v[2] + m[11] * v[3] + m[15])
        local n = m.normals
        nx = nx + w * (n[1] * v[4] + n[4] * v[5] + n[7] * v[6])
        ny = ny + w * (n[2] * v[4] + n[5] * v[5] + n[8] * v[6])
        nz = nz + w * (n[3] * v[4] + n[6] * v[5] + n[9] * v[6])
      end
    end
    local len = math.sqrt(nx * nx + ny * ny + nz * nz)
    if len > 0 then
      nx, ny, nz = nx / len, ny / len, nz / len
    end
    rows[i] = { x, y, z, v[7], v[8], nx, ny, nz }
    extent.x, extent.y, extent.z =
      math.max(extent.x, math.abs(x)),
      math.max(extent.y, math.abs(y)),
      math.max(extent.z, math.abs(z))
  end
  return { rows = rows, extent = extent }
end

local function jointMatrix(node, inverseBind)
  local m = multiply(node, inverseBind)
  local a, b, c, d, e, f, g, h, i = m[1], m[2], m[3], m[5], m[6], m[7], m[9], m[10], m[11]
  local n = {
    e * i - f * h,
    f * g - d * i,
    d * h - e * g,
    c * h - b * i,
    a * i - c * g,
    b * g - a * h,
    b * f - c * e,
    c * d - a * f,
    a * e - b * d,
  }
  local det = a * n[1] + b * n[2] + c * n[3]
  if det ~= 0 then
    for j = 1, 9 do
      n[j] = n[j] / det
    end
  end
  m.normals = n
  return m
end

local function poses(instance)
  local asset, clip = instance.asset, instance.clip
  assert(asset.resources.meshes, "animated model was released")
  local rig, changes = asset.rig, {}
  if clip then
    for _, track in ipairs(clip.tracks) do
      local pose = changes[track.node] or {}
      changes[track.node] = pose
      pose[track.property] = sample(track, instance.time)
    end
  end
  local blend = instance.blend
  if blend then
    local weight = blend.elapsed / blend.duration
    for i, node in ipairs(rig.nodes) do
      if not node.matrix then
        local from, to = blend.from[i] or node, changes[i] or node
        changes[i] = {
          t = interpolate(from.t or node.t, to.t or node.t, weight, "t"),
          r = interpolate(from.r or node.r, to.r or node.r, weight, "r"),
          s = interpolate(from.s or node.s, to.s or node.s, weight, "s"),
        }
      end
    end
  end
  return changes
end

local function evaluate(instance)
  local asset = instance.asset
  local rig, changes = asset.rig, poses(instance)
  for i, node in ipairs(rig.nodes) do
    local pose = changes[i] or node
    local m = node.matrix or transform(pose.t or node.t, pose.r or node.r, pose.s or node.s)
    instance.nodes[i] = node.parent > 0 and multiply(instance.nodes[node.parent], m) or m
  end
  local palettes = {}
  for i, part in ipairs(rig.parts) do
    if part.skin then
      local palette = palettes[part.skin]
      if not palette then
        palette = {}
        local skin = rig.skins[part.skin]
        for j, joint in ipairs(skin.joints) do
          palette[j] = jointMatrix(instance.nodes[joint], skin.inverse[j])
        end
        palettes[part.skin] = palette
      end
      instance.geometry[i] = deform(asset.primitives[i].vertices, palette)
    end
  end
end

function Instance:play(name, loop)
  self.clip = assert(self.asset.clips[name], "unknown model clip: " .. tostring(name))
  self.time, self.playing, self.loop, self.blend = 0, true, loop ~= false, nil
  self.previousTime = nil
  evaluate(self)
end

function Instance:transitionTo(name, seconds, loop)
  assert(
    type(seconds) == "number" and seconds >= 0 and seconds < math.huge,
    "invalid transition duration"
  )
  local clip = assert(self.asset.clips[name], "unknown model clip: " .. tostring(name))
  if seconds == 0 then
    self:play(name, loop)
    return
  end
  self.blend = { from = poses(self), elapsed = 0, duration = seconds }
  self.previousTime = nil
  self.clip, self.time, self.playing, self.loop = clip, 0, true, loop ~= false
  evaluate(self)
end

function Instance:playbackState()
  assert(self.asset.resources.meshes, "animated model was released")
  if not self.clip then
    return "idle"
  end
  if self.playing then
    return "playing"
  end
  if not self.loop and self.time == self.clip.duration then
    return "finished"
  end
  return "paused"
end

function Instance:pause()
  self.playing = false
end

function Instance:resume()
  self.playing = self.clip ~= nil
end

function Instance:seek(time)
  assert(
    self.clip and type(time) == "number" and time >= 0 and time < math.huge,
    "expected a clip and finite nonnegative time"
  )
  self.blend = nil
  self.previousTime = nil
  self.time = math.min(time, self.clip.duration)
  evaluate(self)
end

function Instance:update(dt)
  assert(
    type(dt) == "number" and dt >= 0 and dt < math.huge,
    "expected finite nonnegative animation dt"
  )
  self.previousTime = nil
  if not self.playing or dt == 0 then
    return
  end
  if self.blend then
    self.blend.elapsed = self.blend.elapsed + dt
    if self.blend.elapsed >= self.blend.duration then
      self.blend = nil
    end
  end
  local t, duration = self.time + dt, self.clip.duration
  self.previousTime, self.wraps = self.time, 0
  if t >= duration then
    if self.loop and duration > 0 then
      self.wraps = math.floor(t / duration)
      t = t % duration
    else
      t, self.playing = duration, self.blend ~= nil
    end
  end
  self.time = t
  evaluate(self)
end

function Instance:markerCrossings(name, seconds)
  assert(self.asset.resources.meshes, "animated model was released")
  local clip = assert(self.asset.clips[name], "unknown model clip: " .. tostring(name))
  assert(
    type(seconds) == "number" and seconds > 0 and seconds <= clip.duration,
    "expected a marker after zero and within the clip duration"
  )
  if clip ~= self.clip or self.previousTime == nil then
    return 0
  end
  local count = self.wraps
  if seconds <= self.time then
    count = count + 1
  end
  if seconds <= self.previousTime then
    count = count - 1
  end
  return count
end

function Instance:draw(frame, pose)
  assert(self.asset.resources.meshes, "animated model was released")
  for i, mesh in ipairs(self.asset.resources.meshes) do
    local part = self.asset.rig.parts[i]
    local node
    if not part.skin then
      node = self.nodes[part.node]
    end
    frame:_modelMesh(mesh, pose, node, self.geometry[i])
  end
end

local Model = {}
Model.__index = Model

function Model:clipNames()
  assert(self.resources.meshes, "animated model was released")
  local names = {}
  for i, clip in ipairs(self.rig.clips) do
    names[i] = clip.name
  end
  return names
end

function Model:clipDuration(name)
  assert(self.resources.meshes, "animated model was released")
  local clip = self.clips[name]
  return clip and clip.duration
end

function Model:instance()
  local instance =
    setmetatable({ asset = self, nodes = {}, geometry = {}, time = 0, playing = false }, Instance)
  evaluate(instance)
  return instance
end

function Model:release()
  self.resources:release()
end

local function load(prefix, textures, parts, rig)
  local resources = loader.load(prefix, textures, parts, rig)
  local model =
    setmetatable({ resources = resources, clips = {}, primitives = parts, rig = rig }, Model)
  for _, clip in ipairs(rig.clips) do
    model.clips[clip.name] = clip
  end
  return model
end

return { load = load }
