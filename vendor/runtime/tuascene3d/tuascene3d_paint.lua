local Painter = {}
Painter.__index = Painter
local Art = {}
Art.__index = Art

local function finite(n)
  return type(n) == "number" and n > -math.huge and n < math.huge
end

local function vertex(p, x, y)
  assert(finite(x) and finite(y), "paint coordinates must be finite")
  local m = p.matrix
  local u, v = m[1] * x + m[3] * y + m[5], m[2] * x + m[4] * y + m[6]
  local c = p.color
  p.vertices[#p.vertices + 1] = { u, v, c[1], c[2], c[3], c[4] }
  p.radius = math.max(p.radius, math.sqrt(u * u + v * v))
end

local function quad(p, ax, ay, bx, by, cx, cy, dx, dy)
  vertex(p, ax, ay)
  vertex(p, bx, by)
  vertex(p, cx, cy)
  vertex(p, ax, ay)
  vertex(p, cx, cy)
  vertex(p, dx, dy)
end

function Painter:setColor(r, g, b, a)
  a = a or 1
  for _, v in ipairs({ r, g, b, a }) do
    assert(finite(v) and v >= 0 and v <= 1, "paint color channels must be in [0,1]")
  end
  assert(finite(r) and finite(g) and finite(b), "paint color needs RGB")
  self.color = { r, g, b, a }
end

function Painter:setLineWidth(w)
  assert(finite(w) and w > 0, "stroke width must be finite and positive")
  self.width = w
end

function Painter:push()
  local m = self.matrix
  self.saved[#self.saved + 1] = { matrix = m, color = self.color, width = self.width }
  self.matrix = { m[1], m[2], m[3], m[4], m[5], m[6] }
end

function Painter:pop()
  local state = assert(table.remove(self.saved), "paint pop needs a matching push")
  self.matrix, self.color, self.width = state.matrix, state.color, state.width
end

function Painter:translate(x, y)
  assert(finite(x) and finite(y), "translation must be finite")
  local m = self.matrix
  m[5], m[6] = m[5] + m[1] * x + m[3] * y, m[6] + m[2] * x + m[4] * y
end

function Painter:scale(x, y)
  y = y or x
  assert(finite(x) and finite(y), "scale must be finite")
  local m = self.matrix
  m[1], m[2], m[3], m[4] = m[1] * x, m[2] * x, m[3] * y, m[4] * y
end

function Painter:rotate(angle)
  assert(finite(angle), "rotation must be finite radians")
  local m, c, s = self.matrix, math.cos(angle), math.sin(angle)
  m[1], m[2], m[3], m[4] =
    m[1] * c + m[3] * s, m[2] * c + m[4] * s, m[3] * c - m[1] * s, m[4] * c - m[2] * s
end

function Painter:line(x, y, u, v)
  local dx, dy = u - x, v - y
  local length = math.sqrt(dx * dx + dy * dy)
  if length == 0 then
    return
  end
  local nx, ny = -dy * self.width / (2 * length), dx * self.width / (2 * length)
  quad(self, x + nx, y + ny, u + nx, v + ny, u - nx, v - ny, x - nx, y - ny)
end

function Painter:rectangle(mode, x, y, w, h)
  assert(finite(w) and finite(h) and w > 0 and h > 0, "rectangle needs positive dimensions")
  if mode == "fill" then
    quad(self, x, y, x + w, y, x + w, y + h, x, y + h)
    return
  end
  assert(mode == "line", "expected fill or line")
  local t = self.width / 2
  local l, r, bottom, top = x - t, x + w + t, y + h + t, y - t
  if w <= 2 * t or h <= 2 * t then
    quad(self, l, top, r, top, r, bottom, l, bottom)
    return
  end
  quad(self, l, top, r, top, r - 2 * t, top + 2 * t, l + 2 * t, top + 2 * t)
  quad(self, r, top, r, bottom, r - 2 * t, bottom - 2 * t, r - 2 * t, top + 2 * t)
  quad(self, r, bottom, l, bottom, l + 2 * t, bottom - 2 * t, r - 2 * t, bottom - 2 * t)
  quad(self, l, bottom, l, top, l + 2 * t, top + 2 * t, l + 2 * t, bottom - 2 * t)
end

function Painter:circle(mode, x, y, radius)
  assert(mode == "fill" or mode == "line", "expected fill or line")
  assert(finite(radius) and radius > 0, "circle radius must be finite and positive")
  local outer = mode == "line" and radius + self.width / 2 or radius
  local inner = mode == "line" and math.max(0, radius - self.width / 2) or 0
  local ax, ay = 1, 0
  for i = 1, 32 do
    local angle = i * math.pi / 16
    local bx, by = math.cos(angle), math.sin(angle)
    if inner > 0 then
      quad(
        self,
        x + ax * outer,
        y + ay * outer,
        x + bx * outer,
        y + by * outer,
        x + bx * inner,
        y + by * inner,
        x + ax * inner,
        y + ay * inner
      )
    else
      vertex(self, x, y)
      vertex(self, x + ax * outer, y + ay * outer)
      vertex(self, x + bx * outer, y + by * outer)
    end
    ax, ay = bx, by
  end
end

local format = { { "VertexPosition", "float", 2 }, { "VertexColor", "float", 4 } }

function Art:getMesh()
  if #self.vertices == 0 then
    return
  end
  self.mesh = self.mesh or love.graphics.newMesh(format, self.vertices, "triangles", "static")
  return self.mesh
end

function Art:draw()
  local mesh = self:getMesh()
  if mesh then
    love.graphics.draw(mesh)
  end
end

local instanceFormat = {
  { "PaintOriginOpacity", "float", 4 },
  { "PaintHorizontal", "float", 3 },
  { "PaintVertical", "float", 3 },
}

local function drawInstances(world, items, first, last)
  local mesh = items[first].art:getMesh()
  if not mesh then
    return
  end
  local count = last - first + 1
  if not world.paintInstances or world.paintInstances:getVertexCount() < count then
    local capacity = 1
    while capacity < count do
      capacity = capacity * 2
    end
    local stream = love.graphics.newMesh(instanceFormat, capacity, "points", "stream")
    if world.paintInstances then
      world.paintInstances:release()
    end
    world.paintInstances = stream
    world.paintRows = {}
  end
  local rows = world.paintRows
  for i = 1, count do
    local item = items[first + i - 1]
    local p, r, d = item.position, item.right, item.down
    local row = rows[i] or {}
    row[1], row[2], row[3], row[4] = p.x, p.y, p.z, item.opacity
    row[5], row[6], row[7] = r.x, r.y, r.z
    row[8], row[9], row[10] = d.x, d.y, d.z
    rows[i] = row
  end
  local stream = world.paintInstances
  stream:setVertices(rows, 1, count)
  for _, field in ipairs(instanceFormat) do
    mesh:attachAttribute(field[1], stream, "perinstance")
  end
  local ok, message = pcall(love.graphics.drawInstanced, mesh, count)
  for _, field in ipairs(instanceFormat) do
    mesh:detachAttribute(field[1])
  end
  if not ok then
    error(message, 0)
  end
end

local function drawTransient(world, art)
  local count = #art.vertices
  if count == 0 then
    return
  end
  if not world.paintMesh or world.paintMesh:getVertexCount() < count then
    local capacity = 3
    while capacity < count do
      capacity = capacity * 2
    end
    local mesh = love.graphics.newMesh(format, capacity, "triangles", "stream")
    if world.paintMesh then
      world.paintMesh:release()
    end
    world.paintMesh = mesh
  end
  world.paintMesh:setVertices(art.vertices)
  world.paintMesh:setDrawRange(1, count)
  love.graphics.draw(world.paintMesh)
end

local function create(paint)
  local p = setmetatable({
    matrix = { 1, 0, 0, 1, 0, 0 },
    color = { 1, 1, 1, 1 },
    width = 0.05,
    radius = 0,
    saved = {},
    vertices = {},
  }, Painter)
  local ok, message = pcall(paint, p)
  local art = setmetatable({ vertices = p.vertices, radius = p.radius }, Art)
  setmetatable(p, nil)
  p.vertices = nil
  if not ok then
    error(message, 0)
  end
  assert(#p.saved == 0, "unbalanced painter push and pop")
  return art
end

return {
  create = create,
  drawInstances = drawInstances,
  drawTransient = drawTransient,
  isArt = function(v)
    return getmetatable(v) == Art
  end,
}
