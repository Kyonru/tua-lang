-- Experimental static box geometry. World units, Y up, +Z forward.
---@class ScenePoint
---@field x number
---@field y number
---@field z number

---@class SceneBox Place the geometric center in world units. Size gives the full width, height and depth. Positive Y points up.
---@field center ScenePoint geometric center in world units; Y is up
---@field size ScenePoint full extents in world units
---@field color? number[] opaque RGB channels from zero to one

---@alias SceneRayDistance number Inclusive maximum distance in world units. Zero tests the ray origin.

---@class SceneRay Supply a world-space origin and a nonzero direction. The world normalizes the direction before measuring distance.
---@field origin ScenePoint
---@field direction ScenePoint

---@class SceneInstance

---@class SceneHit
---@field instance SceneInstance
---@field distance number
---@field point ScenePoint
---@field normal ScenePoint
---@field inside boolean true only when the ray origin is strictly inside the box

---@class SceneOrthoOptions
---@field projection "orthographic"
---@field span number vertical viewport size in world units

---@class ScenePerspectiveOptions
---@field projection "perspective"
---@field fovY number vertical field of view in radians

---@class SceneProjection
---@field x? number logical screen coordinate when projectable
---@field y? number logical screen coordinate when projectable
---@field depth number signed forward distance
---@field visible boolean inside viewport and clipping range

---@class SceneCamera
---@field project fun(self: SceneCamera, position: ScenePoint): SceneProjection
---@field lookAt fun(self: SceneCamera, eye: ScenePoint, target: ScenePoint)
---@field setViewport fun(self: SceneCamera, x: number, y: number, width: number, height: number)
---@field screenRay fun(self: SceneCamera, x: number, y: number): SceneRay

---@class SceneBillboardStyle
---@field height number positive height in world units
---@field anchor? "feet"|"center"
---@field facing? "camera"|"upright"

---@class SceneStackLayout
---@field columns number
---@field rows number
---@field slices number
---@field order? "bottomToTop"

---@class SceneStackPose
---@field position ScenePoint bottom center in world units
---@field yaw? number radians around world Y

---@class SceneStackSize
---@field width number
---@field depth number
---@field height number

---@class SceneStackAsset

---@class SceneFrame
---@field stack fun(self: SceneFrame, asset: SceneStackAsset, pose: SceneStackPose, size: SceneStackSize)
---@field billboard fun(self: SceneFrame, image: Image, position: ScenePoint, style: SceneBillboardStyle)

---@class SceneWorld
---@field addBox fun(self: SceneWorld, spec: SceneBox): SceneInstance
---@field raycast fun(self: SceneWorld, ray: SceneRay, maxDistance: SceneRayDistance): SceneHit?
---@field draw fun(self: SceneWorld, camera: SceneCamera, mode?: "wireframe"|"solid", submit?: fun(frame: SceneFrame))

local axes = { "x", "y", "z" }

local function finite(n)
  return type(n) == "number" and n > -math.huge and n < math.huge
end

local function point(x, y, z)
  return { x = x, y = y, z = z }
end

local function isRecord(v)
  local kind = type(v)
  return kind == "table" or kind == "userdata" or kind == "cdata"
end

local function checkPoint(v, message)
  assert(
    isRecord(v) and finite(v.x) and finite(v.y) and finite(v.z),
    message or "expected finite x, y, z"
  )
  return v
end

local function offset(a, b, t)
  return point(a.x + b.x * t, a.y + b.y * t, a.z + b.z * t)
end

local function dot(a, b)
  return a.x * b.x + a.y * b.y + a.z * b.z
end

local function unit(v, message)
  -- Scale before squaring so even very large and very small directions retain their length ratio.
  local scale = math.max(math.abs(v.x * 1.0), math.abs(v.y * 1.0), math.abs(v.z * 1.0))
  assert(scale > 0 and finite(scale), message or "expected a nonzero finite direction")
  local x, y, z = v.x / scale, v.y / scale, v.z / scale
  local length = math.sqrt(x * x + y * y + z * z)
  return point(x / length, y / length, z / length)
end

local function cross(a, b)
  return point(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x)
end

local Camera = {}
Camera.__index = Camera

function Camera:lookAt(eye, target)
  local forward = unit(offset(checkPoint(target), checkPoint(eye), -1))
  local up = math.abs(forward.y) > 0.9999 and point(0, 0, 1) or point(0, 1, 0)
  self.eye = point(eye.x, eye.y, eye.z)
  self.forward = forward
  self.right = unit(cross(up, forward))
  self.up = cross(forward, self.right)
end

function Camera:setViewport(x, y, width, height)
  assert(
    finite(x) and finite(y) and finite(width) and width > 0 and finite(height) and height > 0,
    "viewport needs a finite origin and positive dimensions"
  )
  self.x, self.y, self.width, self.height = x, y, width, height
end

local function screenPosition(camera, relative, depth)
  local scale = camera.height / (2 * camera.halfHeight)
  if camera.perspective then
    scale = scale / depth
  end
  return camera.x + camera.width / 2 + dot(relative, camera.right) * scale,
    camera.y + camera.height / 2 - dot(relative, camera.up) * scale
end

function Camera:project(position)
  local relative = offset(checkPoint(position), self.eye, -1)
  local depth = dot(relative, self.forward)
  if self.perspective and depth <= 0 then
    return { depth = depth, visible = false }
  end
  local x, y = screenPosition(self, relative, depth)
  return {
    x = x,
    y = y,
    depth = depth,
    visible = depth >= self.near
      and x >= self.x
      and x < self.x + self.width
      and y >= self.y
      and y < self.y + self.height,
  }
end

function Camera:screenRay(x, y)
  assert(finite(x) and finite(y), "expected finite screen coordinates")
  local scale = 2 * self.halfHeight / self.height
  local dx = (x - self.x - self.width / 2) * scale
  local dy = (self.y + self.height / 2 - y) * scale
  if self.perspective then
    local direction = unit(offset(offset(self.forward, self.right, dx), self.up, dy))
    return { origin = point(self.eye.x, self.eye.y, self.eye.z), direction = direction }
  end
  local origin = offset(offset(self.eye, self.right, dx), self.up, dy)
  return { origin = origin, direction = point(self.forward.x, self.forward.y, self.forward.z) }
end

local World = {}
World.__index = World

function World:addBox(spec)
  assert(isRecord(spec), "addBox expects a record with center and size")
  local c = checkPoint(spec.center, "addBox.center needs finite x, y, z at the box center")
  local size = checkPoint(spec.size, "addBox.size needs finite x, y, z giving the full dimensions")
  assert(size.x > 0 and size.y > 0 and size.z > 0, "addBox.size must be positive on every axis")
  local box = { lo = offset(c, size, -0.5), hi = offset(c, size, 0.5), handle = {} }
  local color = spec.color or { 1, 1, 1 }
  assert(isRecord(color), "addBox.color needs three RGB channels in [0, 1]")
  for i = 1, 3 do
    assert(finite(color[i]) and color[i] >= 0 and color[i] <= 1, "addBox.color needs RGB in [0, 1]")
  end
  box.color = { color[1], color[2], color[3] }
  checkPoint(box.lo)
  checkPoint(box.hi)
  -- Binary corner index: bit 0 selects high X, bit 1 high Y, bit 2 high Z.
  box.corners = {}
  for i = 0, 7 do
    box.corners[i + 1] = point(
      i % 2 == 1 and box.hi.x or box.lo.x,
      math.floor(i / 2) % 2 == 1 and box.hi.y or box.lo.y,
      i >= 4 and box.hi.z or box.lo.z
    )
  end
  self.boxes[#self.boxes + 1] = box
  return box.handle
end

local function hitBox(box, origin, direction, limit)
  local enter, leave = -math.huge, limit
  local face, sign
  for _, axis in ipairs(axes) do
    local o, d = origin[axis], direction[axis]
    if d == 0 then
      if o < box.lo[axis] or o > box.hi[axis] then
        return
      end
    else
      local a, b = (box.lo[axis] - o) / d, (box.hi[axis] - o) / d
      if a > b then
        a, b = b, a
      end
      if a > enter then
        enter, face, sign = a, axis, d > 0 and -1 or 1
      end
      leave = math.min(leave, b)
      if leave < math.max(enter, 0) then
        return
      end
    end
  end
  local normal = point(0, 0, 0)
  if enter > 0 then
    normal[face] = sign
    return enter, normal, false
  end
  -- On a closed box, the origin itself determines a zero-distance contact.
  for _, axis in ipairs(axes) do
    if origin[axis] == box.lo[axis] or origin[axis] == box.hi[axis] then
      normal[axis] = origin[axis] == box.lo[axis] and -1 or 1
      return 0, normal, false
    end
  end
  return 0, normal, true
end

function World:raycast(ray, maxDistance)
  assert(isRecord(ray), "raycast expects a ray with origin and direction")
  assert(
    finite(maxDistance) and maxDistance >= 0,
    "raycast.maxDistance must be finite and nonnegative"
  )
  local origin = checkPoint(ray.origin, "raycast.origin needs finite x, y, z")
  local direction = unit(
    checkPoint(ray.direction, "raycast.direction needs finite x, y, z"),
    "raycast.direction must be nonzero"
  )
  local best
  for _, box in ipairs(self.boxes) do
    local distance, normal, inside =
      hitBox(box, origin, direction, best and best.distance or maxDistance)
    if distance and (not best or distance < best.distance) then
      best = {
        instance = box.handle,
        distance = distance,
        normal = normal,
        inside = inside,
        point = offset(origin, direction, distance),
      }
    end
  end
  return best
end

local function drawEdge(camera, a, b)
  a, b = offset(a, camera.eye, -1), offset(b, camera.eye, -1)
  local za, zb = dot(a, camera.forward), dot(b, camera.forward)
  local near = camera.near
  if za < near and zb < near then
    return
  end
  if za < near or zb < near then
    local cut = offset(a, offset(b, a, -1), (za - near) / (za - zb))
    if za < near then
      a, za = cut, near
    else
      b, zb = cut, near
    end
  end
  local ax, ay = screenPosition(camera, a, za)
  local bx, by = screenPosition(camera, b, zb)
  love.graphics.line(ax, ay, bx, by)
end

local edges = {
  { 1, 2 },
  { 3, 4 },
  { 5, 6 },
  { 7, 8 },
  { 1, 3 },
  { 2, 4 },
  { 5, 7 },
  { 6, 8 },
  { 1, 5 },
  { 2, 6 },
  { 3, 7 },
  { 4, 8 },
}

local function drawBoxes(world, camera)
  love.graphics.intersectScissor(camera.x, camera.y, camera.width, camera.height)
  for _, box in ipairs(world.boxes) do
    for _, edge in ipairs(edges) do
      drawEdge(camera, box.corners[edge[1]], box.corners[edge[2]])
    end
  end
end

-- Keep homogeneous W until rasterization so intersecting triangles have
-- consistent depth under perspective. LÖVE's projection supplies target Y orientation.
local vertexShader = [[
extern vec3 eye, rightAxis, upAxis, forwardAxis;
extern vec2 targetSize, pixelScale;
extern float perspective, nearPlane, orthoFar;
extern bool stackEnabled;
extern vec4 stackOriginHeight, stackBasis;
vec4 position(mat4 transformProjection, vec4 vertex) {
  vec3 position3d = vertex.xyz;
  if (stackEnabled) {
    position3d = stackOriginHeight.xyz + vec3(
      vertex.x * stackBasis.x + vertex.z * stackBasis.z,
      vertex.y * stackOriginHeight.w,
      vertex.x * stackBasis.y + vertex.z * stackBasis.w);
  }
  vec3 delta = position3d - eye;
  float z = dot(delta, forwardAxis);
  float w = mix(1.0, z, perspective);
  vec2 plane = vec2(dot(delta, rightAxis), -dot(delta, upAxis));
  vec2 pixel = targetSize * (0.5 * w) + plane * pixelScale;
  vec4 clip = transformProjection * vec4(pixel, 0.0, w);
  clip.z = mix(2.0 * z / orthoFar - 1.0, z - 2.0 * nearPlane, perspective);
  return clip;
}
]]

-- Each flat-colored face owns four vertices and shares its diagonal.
local faces = {
  { 1, 2, 4, 3, 0.70 },
  { 5, 7, 8, 6, 0.70 },
  { 1, 3, 7, 5, 0.85 },
  { 2, 6, 8, 4, 0.85 },
  { 1, 5, 6, 2, 0.55 },
  { 3, 4, 8, 7, 1.00 },
}
local format = { { "VertexPosition", "float", 3 }, { "VertexColor", "byte", 4 } }

local function solidMesh(world)
  if world.meshCount == #world.boxes then
    return world.mesh
  end
  local vertices, indices = {}, {}
  for _, box in ipairs(world.boxes) do
    for _, face in ipairs(faces) do
      local base = #vertices
      for i = 1, 4 do
        local p = box.corners[face[i]]
        local color = box.color
        vertices[#vertices + 1] = {
          p.x,
          p.y,
          p.z,
          color[1] * face[5],
          color[2] * face[5],
          color[3] * face[5],
          1,
        }
      end
      for _, i in ipairs({ 1, 2, 3, 1, 3, 4 }) do
        indices[#indices + 1] = base + i
      end
    end
  end
  local mesh = love.graphics.newMesh(format, vertices, "triangles", "static")
  mesh:setVertexMap(indices)
  if world.mesh then
    world.mesh:release()
  end
  world.mesh, world.meshCount = mesh, #world.boxes
  return mesh
end

local function sendPoint(shader, name, p)
  shader:send(name, { p.x, p.y, p.z })
end

-- Alpha-cutout art writes depth only for surviving texels.
local cutoutShader = [[
vec4 effect(vec4 color, Image texture, vec2 uv, vec2 screen) {
  vec4 sampleColor = Texel(texture, uv) * color;
  if (sampleColor.a < 0.5) discard;
  return vec4(sampleColor.rgb, 1.0);
}
]]

local Frame = {}
Frame.__index = Frame

function Frame:billboard(image, position, style)
  assert(self.items, "billboard submissions belong to the current draw callback")
  checkPoint(position)
  assert(finite(style.height) and style.height > 0, "billboard height must be positive")
  local anchor = style.anchor or "feet"
  local facing = style.facing or "camera"
  assert(anchor == "feet" or anchor == "center", "expected feet or center anchor")
  assert(facing == "camera" or facing == "upright", "expected camera or upright facing")
  local width, height = image:getDimensions()
  local camera = self.camera
  local right, up = camera.right, camera.up
  if facing == "upright" then
    up = point(0, 1, 0)
    local horizontal = cross(up, camera.forward)
    right = dot(horizontal, horizontal) > 1e-10 and unit(horizontal) or camera.right
  end
  local halfWidth = style.height * width / height / 2
  local bottom = offset(position, up, anchor == "center" and -style.height / 2 or 0)
  local top = offset(bottom, up, style.height)
  local corners = {
    offset(top, right, -halfWidth),
    offset(top, right, halfWidth),
    offset(bottom, right, -halfWidth),
    offset(bottom, right, halfWidth),
  }
  self.items[#self.items + 1] = { image = image, corners = corners }
end

local spriteFormat = { { "VertexPosition", "float", 3 }, { "VertexTexCoord", "float", 2 } }
local spriteUV = { { 0, 0 }, { 1, 0 }, { 0, 1 }, { 1, 1 } }

local StackAsset = {}
StackAsset.__index = StackAsset

local function positiveInteger(value)
  return finite(value) and value >= 1 and value == math.floor(value)
end

---@param image Image
---@param layout SceneStackLayout
---@return SceneStackAsset
local function spriteStack(image, layout)
  local columns, rows, slices = layout.columns, layout.rows, layout.slices
  assert(positiveInteger(columns) and positiveInteger(rows), "expected positive integer stack grid")
  assert(
    positiveInteger(slices) and slices <= columns * rows,
    "slice count exceeds grid or is not a positive integer"
  )
  assert(layout.order == nil or layout.order == "bottomToTop", "expected bottomToTop slice order")
  local width, height = image:getPixelDimensions()
  assert(width % columns == 0 and height % rows == 0, "stack grid must divide the image dimensions")
  return setmetatable(
    { image = image, columns = columns, rows = rows, slices = slices },
    StackAsset
  )
end

-- Bake unit-sized quads once. Each placement supplies its dimensions and yaw to the shader.
function StackAsset:getMesh()
  if self.mesh then
    return self.mesh
  end
  local vertices, indices = {}, {}
  local imageWidth, imageHeight = self.image:getPixelDimensions()
  for i = 0, self.slices - 1 do
    local level = self.slices == 1 and 0 or i / (self.slices - 1)
    local column, row = i % self.columns, math.floor(i / self.columns)
    local base = #vertices
    for _, uv in ipairs(spriteUV) do
      -- Inset by half a texel to keep neighboring atlas cells out of bilinear samples.
      local u = (column + uv[1]) / self.columns + (0.5 - uv[1]) / imageWidth
      local v = (row + uv[2]) / self.rows + (0.5 - uv[2]) / imageHeight
      vertices[#vertices + 1] = { uv[1] - 0.5, level, 0.5 - uv[2], u, v }
    end
    for _, index in ipairs({ 1, 2, 3, 3, 2, 4 }) do
      indices[#indices + 1] = base + index
    end
  end
  local mesh = love.graphics.newMesh(spriteFormat, vertices, "triangles", "static")
  mesh:setVertexMap(indices)
  mesh:setTexture(self.image)
  self.mesh = mesh
  return mesh
end

function Frame:stack(asset, pose, size)
  assert(self.items, "stack submissions belong to the current draw callback")
  assert(getmetatable(asset) == StackAsset, "expected a Scene3D sprite stack asset")
  local p = checkPoint(pose.position)
  local yaw = pose.yaw or 0
  assert(finite(yaw), "expected finite stack yaw")
  assert(
    finite(size.width)
      and size.width > 0
      and finite(size.height)
      and size.height > 0
      and finite(size.depth)
      and size.depth > 0,
    "stack dimensions must be positive"
  )
  local c, s = math.cos(yaw), math.sin(yaw)
  self.items[#self.items + 1] = {
    stack = asset,
    origin = { p.x, p.y, p.z, size.height },
    basis = { size.width * c, -size.width * s, size.depth * s, size.depth * c },
  }
end

local function drawSprites(world, items, shader)
  for _, item in ipairs(items or {}) do
    if item.stack then
      shader:send("stackEnabled", true)
      shader:send("stackOriginHeight", item.origin)
      shader:send("stackBasis", item.basis)
      love.graphics.draw(item.stack:getMesh())
      shader:send("stackEnabled", false)
    else
      local mesh = world.spriteMesh
      if not mesh then
        mesh = love.graphics.newMesh(spriteFormat, 4, "strip", "stream")
        world.spriteMesh = mesh
      end
      for i, corner in ipairs(item.corners) do
        mesh:setVertex(i, corner.x, corner.y, corner.z, spriteUV[i][1], spriteUV[i][2])
      end
      mesh:setTexture(item.image)
      love.graphics.draw(mesh)
      mesh:setTexture()
    end
  end
end

local function renderSolid(world, camera, target, items)
  local g = love.graphics
  g.setCanvas({ target, depth = true })
  g.origin()
  g.setScissor()
  g.setStencilTest()
  g.setColorMask(true, true, true, true)
  g.setWireframe(false)
  g.setMeshCullMode("none")
  g.setBlendMode("replace")
  g.setColor(1, 1, 1, 1)
  g.clear(0, 0, 0, 0, 0, 1)
  g.setDepthMode("less", true)
  world.shader = world.shader or g.newShader(cutoutShader, vertexShader)
  local shader = world.shader
  g.setShader(shader)
  shader:send("stackEnabled", false)
  sendPoint(shader, "eye", camera.eye)
  sendPoint(shader, "rightAxis", camera.right)
  sendPoint(shader, "upAxis", camera.up)
  sendPoint(shader, "forwardAxis", camera.forward)
  shader:send("targetSize", { target:getWidth(), target:getHeight() })
  local verticalScale = target:getHeight() / (2 * camera.halfHeight)
  local horizontalScale = camera.height * target:getWidth() / (2 * camera.halfHeight * camera.width)
  shader:send("pixelScale", { horizontalScale, verticalScale })
  shader:send("nearPlane", camera.near)
  shader:send("perspective", camera.perspective and 1 or 0)
  local far = 1
  if not camera.perspective then
    for _, box in ipairs(world.boxes) do
      local f = camera.forward
      local x = f.x >= 0 and box.hi.x or box.lo.x
      local y = f.y >= 0 and box.hi.y or box.lo.y
      local z = f.z >= 0 and box.hi.z or box.lo.z
      far = math.max(
        far,
        (x - camera.eye.x) * f.x + (y - camera.eye.y) * f.y + (z - camera.eye.z) * f.z + 1
      )
    end
    for _, item in ipairs(items or {}) do
      if item.stack then
        local p, basis, f = item.origin, item.basis, camera.forward
        local depth = (p[1] - camera.eye.x) * f.x
          + (p[2] - camera.eye.y) * f.y
          + (p[3] - camera.eye.z) * f.z
        local extent = (
          math.abs(basis[1] * f.x + basis[2] * f.z) + math.abs(basis[3] * f.x + basis[4] * f.z)
        ) / 2
        far = math.max(far, depth + extent + math.max(0, p[4] * f.y) + 1)
      else
        for _, corner in ipairs(item.corners) do
          far = math.max(far, dot(offset(corner, camera.eye, -1), camera.forward) + 1)
        end
      end
    end
  end
  shader:send("orthoFar", far)
  if #world.boxes > 0 then
    g.draw(solidMesh(world))
  end
  drawSprites(world, items, shader)
end

local function drawSolid(world, camera, submit)
  local items
  if submit then
    items = {}
    local frame = setmetatable({ camera = camera, items = items }, Frame)
    local ok, message = pcall(submit, frame)
    frame.items, frame.camera = nil, nil
    if not ok then
      error(message, 0)
    end
  end
  if #world.boxes == 0 and (not items or #items == 0) then
    return
  end
  local g = love.graphics
  local w, h = math.ceil(camera.width), math.ceil(camera.height)
  local target = world.target
  if not target or target:getWidth() ~= w or target:getHeight() ~= h then
    local replacement = g.newCanvas(w, h, { dpiscale = 1 })
    if target then
      target:release()
    end
    world.target = replacement
    target = replacement
  end
  g.push("all")
  local ok, message = pcall(renderSolid, world, camera, target, items)
  g.pop()
  if not ok then
    error(message, 0)
  end
  g.origin()
  g.setShader()
  g.setDepthMode()
  g.setWireframe(false)
  g.setColor(1, 1, 1, 1)
  g.setBlendMode("alpha", "premultiplied")
  g.draw(target, camera.x, camera.y, 0, camera.width / w, camera.height / h)
end

function World:draw(camera, mode, submit)
  assert(mode == nil or mode == "wireframe" or mode == "solid", "expected wireframe or solid")
  assert(
    submit == nil or (mode == "solid" and type(submit) == "function"),
    "sprite submission requires solid mode"
  )
  love.graphics.push("all")
  local ok, message = pcall(mode == "solid" and drawSolid or drawBoxes, self, camera, submit)
  love.graphics.pop()
  if not ok then
    error(message, 0)
  end
end

---@param options SceneOrthoOptions|ScenePerspectiveOptions
---@return SceneCamera
local function camera(options)
  local perspective = options.projection == "perspective"
  local halfHeight
  if perspective then
    assert(
      finite(options.fovY) and options.fovY > 0 and options.fovY < math.pi,
      "vertical field of view must be between zero and pi radians"
    )
    halfHeight = math.tan(options.fovY / 2)
  else
    assert(options.projection == "orthographic", "expected perspective or orthographic projection")
    assert(finite(options.span) and options.span > 0, "camera span must be positive")
    halfHeight = options.span / 2
  end
  local view = setmetatable({
    perspective = perspective,
    halfHeight = halfHeight,
    near = perspective and 0.01 or 0,
  }, Camera)
  view:setViewport(0, 0, 1, 1)
  view:lookAt(point(0, 0, 0), point(0, 0, 1))
  return view
end

---@return SceneWorld
local function world()
  return setmetatable({ boxes = {} }, World)
end

return { world = world, camera = camera, spriteStack = spriteStack }
