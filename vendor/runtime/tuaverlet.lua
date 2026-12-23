-- Equal-mass points and distance constraints for visual 2D motion.
local Verlet = {}
local Graph = {}
Graph.__index = Graph

local function finite(x)
  return type(x) == "number" and math.abs(x) < math.huge
end

function Verlet.new(options)
  options = options or {}
  local gx, gy = options.gravityX or 0, options.gravityY or 0
  local drag, iterations = options.drag or 0, options.iterations or 6
  assert(finite(gx) and finite(gy), "expected finite gravity")
  assert(finite(drag) and drag >= 0, "expected nonnegative drag")
  assert(
    finite(iterations) and iterations > 0 and iterations % 1 == 0,
    "expected positive iteration count"
  )
  return setmetatable({
    points = {},
    links = {},
    gx = gx,
    gy = gy,
    drag = drag,
    iterations = iterations,
  }, Graph)
end

function Graph:add(x, y, pinned)
  assert(finite(x) and finite(y), "expected a finite point")
  local id = #self.points + 1
  self.points[id] = { x = x, y = y, px = x, py = y, pinned = pinned }
  return id
end

local function point(self, id)
  return assert(self.points[id], "unknown point")
end

function Graph:link(first, second, length)
  local a, b = point(self, first), point(self, second)
  assert(a ~= b, "a link needs two distinct points")
  length = length or math.sqrt((b.x - a.x) ^ 2 + (b.y - a.y) ^ 2)
  assert(finite(length) and length > 0, "expected positive link length")
  self.links[#self.links + 1] = { a = a, b = b, length = length }
end

function Graph:position(id)
  local p = point(self, id)
  return p.x, p.y
end

function Graph:pin(id, x, y)
  assert(finite(x) and finite(y), "expected a finite pin")
  local p = point(self, id)
  p.x, p.y, p.px, p.py = x, y, x, y
  p.pinned = true
end

function Graph:release(id)
  point(self, id).pinned = false
end

local function constrain(link)
  local a, b = link.a, link.b
  if a.pinned and b.pinned then
    return
  end
  local x, y = b.x - a.x, b.y - a.y
  local d = math.sqrt(x * x + y * y)
  if d == 0 then
    x, y = -link.length, 0
  else
    local scale = (d - link.length) / d
    x, y = x * scale, y * scale
  end
  if not a.pinned and not b.pinned then
    x, y = x * 0.5, y * 0.5
  end
  if not a.pinned then
    a.x, a.y = a.x + x, a.y + y
  end
  if not b.pinned then
    b.x, b.y = b.x - x, b.y - y
  end
end

function Graph:step(dt)
  assert(finite(dt) and dt > 0, "expected a positive fixed step")
  local decay = math.exp(-self.drag * dt)
  local ax, ay = self.gx * dt * dt, self.gy * dt * dt
  for _, p in ipairs(self.points) do
    if not p.pinned then
      local x, y = p.x, p.y
      p.x = x + (x - p.px) * decay + ax
      p.y = y + (y - p.py) * decay + ay
      p.px, p.py = x, y
    end
  end
  for _ = 1, self.iterations do
    for _, link in ipairs(self.links) do
      constrain(link)
    end
  end
end

return Verlet
