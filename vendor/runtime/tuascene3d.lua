-- Experimental static box geometry. World units, Y up, +Z forward.
---@class ScenePoint
---@field x number
---@field y number
---@field z number

---@class SceneBox
---@field center ScenePoint
---@field size ScenePoint full extents in world units

---@class SceneRay
---@field origin ScenePoint
---@field direction ScenePoint

---@class SceneInstance

---@class SceneHit
---@field instance SceneInstance
---@field distance number
---@field point ScenePoint
---@field normal ScenePoint
---@field inside boolean

---@class SceneCameraOptions
---@field projection "orthographic"
---@field span number vertical viewport size in world units

---@class SceneCamera
---@field lookAt fun(self: SceneCamera, eye: ScenePoint, target: ScenePoint)
---@field setViewport fun(self: SceneCamera, x: number, y: number, width: number, height: number)
---@field screenRay fun(self: SceneCamera, x: number, y: number): SceneRay

---@class SceneWorld
---@field addBox fun(self: SceneWorld, spec: SceneBox): SceneInstance
---@field raycast fun(self: SceneWorld, ray: SceneRay, maxDistance: number): SceneHit?
---@field draw fun(self: SceneWorld, camera: SceneCamera)

local axes = { "x", "y", "z" }

local function finite(n)
  return type(n) == "number" and n > -math.huge and n < math.huge
end

local function point(x, y, z)
  return { x = x, y = y, z = z }
end

local function checkPoint(v)
  assert(v and finite(v.x) and finite(v.y) and finite(v.z), "expected finite x, y, z")
  return v
end

local function offset(a, b, t)
  return point(a.x + b.x * t, a.y + b.y * t, a.z + b.z * t)
end

local function dot(a, b)
  return a.x * b.x + a.y * b.y + a.z * b.z
end

local function unit(v)
  local length = math.sqrt(dot(v, v))
  assert(length > 0 and finite(length), "expected a nonzero finite direction")
  return point(v.x / length, v.y / length, v.z / length)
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

function Camera:screenRay(x, y)
  local scale = self.span / self.height
  local origin = offset(self.eye, self.right, (x - self.x - self.width / 2) * scale)
  origin = offset(origin, self.up, (self.y + self.height / 2 - y) * scale)
  return { origin = origin, direction = point(self.forward.x, self.forward.y, self.forward.z) }
end

local World = {}
World.__index = World

function World:addBox(spec)
  local c, size = checkPoint(spec.center), checkPoint(spec.size)
  assert(size.x > 0 and size.y > 0 and size.z > 0, "box size must be positive on every axis")
  local box = { lo = offset(c, size, -0.5), hi = offset(c, size, 0.5), handle = {} }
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
  if enter >= 0 then
    normal[face] = sign
  end
  return math.max(0, enter), normal, enter < 0
end

function World:raycast(ray, maxDistance)
  assert(finite(maxDistance) and maxDistance >= 0, "ray distance must be finite and nonnegative")
  local origin, direction = checkPoint(ray.origin), unit(checkPoint(ray.direction))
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
  if za < 0 and zb < 0 then
    return
  end
  if za < 0 or zb < 0 then
    local cut = offset(a, offset(b, a, -1), za / (za - zb))
    if za < 0 then
      a = cut
    else
      b = cut
    end
  end
  local scale = camera.height / camera.span
  local cx, cy = camera.x + camera.width / 2, camera.y + camera.height / 2
  love.graphics.line(
    cx + dot(a, camera.right) * scale,
    cy - dot(a, camera.up) * scale,
    cx + dot(b, camera.right) * scale,
    cy - dot(b, camera.up) * scale
  )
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

function World:draw(camera)
  love.graphics.push("all")
  local ok, message = pcall(drawBoxes, self, camera)
  love.graphics.pop()
  if not ok then
    error(message, 0)
  end
end

---@param options SceneCameraOptions
---@return SceneCamera
local function camera(options)
  assert(options.projection == "orthographic", "expected orthographic projection")
  assert(finite(options.span) and options.span > 0, "camera span must be positive")
  local view = setmetatable({ span = options.span }, Camera)
  view:setViewport(0, 0, 1, 1)
  view:lookAt(point(0, 0, 0), point(0, 0, 1))
  return view
end

---@return SceneWorld
local function world()
  return setmetatable({ boxes = {} }, World)
end

return { world = world, camera = camera }
