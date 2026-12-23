-- High-level shapes own a fixed clock. Custom graphs expose step directly.
local FixedStep = require("tuafixedstep")
local Verlet = require("tuaverlet")
local Shapes = {}
local Shape = {}
Shape.__index = Shape
local maxTicks = 8

local function finite(value)
  assert(type(value) == "number" and math.abs(value) < math.huge, "expected a finite coordinate")
  return value
end

local function positive(value)
  assert(finite(value) > 0, "expected a positive dimension")
  return value
end

local function count(value)
  assert(positive(value) % 1 == 0, "expected an integer count")
  return value
end

local function new(options, gravity, drag)
  local graph = Verlet.new({
    gravityX = options.gravityX,
    gravityY = options.gravityY or options.gravity or gravity,
    drag = options.drag or drag,
    iterations = options.iterations or 8,
  })
  return setmetatable({
    graph = graph,
    clock = FixedStep.new(120, { maxTicksPerUpdate = maxTicks }),
    moving = {},
  }, Shape)
end

local function strand(options, length, segments, gravity, drag, stiffness, horizontal)
  options = options or {}
  local self = new(options, gravity, drag)
  self.segments = count(options.segments or segments)
  self.stiffness = finite(options.stiffness or stiffness)
  assert(self.stiffness >= 0 and self.stiffness <= 1, "stiffness must be between zero and one")
  local spacing = positive(options.length or length) / self.segments
  self.dx = horizontal and -spacing or 0
  self.dy = horizontal and 0 or spacing
  for i = 0, self.segments do
    self.graph:add(i * self.dx, i * self.dy, i == 0)
    if i > 0 then
      self.graph:link(i, i + 1, spacing)
    end
  end
  return self
end

function Shapes.rope(options)
  return strand(options, 120, 8, 500, 2, 0, false)
end

function Shapes.tail(options)
  return strand(options, 64, 8, 200, 6, 0.7, true)
end

function Shapes.hair(options)
  return strand(options, 36, 6, 600, 5, 0.15, false)
end

local function point(self, column, row)
  if not self.columns then
    return column
  end
  assert(count(column) <= self.columns and count(row) <= self.rows, "invalid cloth point")
  return (row - 1) * self.columns + column
end

function Shapes.cloth(options)
  options = options or {}
  local self = new(options, 500, 3)
  local columns, rows = count(options.columns or 8), count(options.rows or 8)
  assert(columns >= 2 and rows >= 2, "cloth needs at least two columns and rows")
  self.columns, self.rows = columns, rows
  local dx = positive(options.width or 80) / (columns - 1)
  local dy = positive(options.height or 80) / (rows - 1)
  local x, y = finite(options.x or 0), finite(options.y or 0)
  local graph = self.graph
  for row = 1, rows do
    for column = 1, columns do
      local corner = row == 1 and (column == 1 or column == columns)
      local id = graph:add(x + (column - 1) * dx, y + (row - 1) * dy, corner)
      if column > 1 then
        graph:link(id - 1, id)
      end
      if row > 1 then
        graph:link(id - columns, id)
        if column > 1 then
          graph:link(id - columns - 1, id)
          graph:link(id - columns, id - 1)
        end
      end
    end
  end
  return self
end

function Shape:position(column, row)
  return self.graph:position(point(self, column, row))
end

function Shape:tip()
  return self.graph:position(self.segments + 1)
end

function Shape:pin(a, b, x, y)
  local id = 1
  if self.columns then
    id = point(self, a, b)
  elseif not self.placed then
    return self:reset(a, b)
  else
    x, y = a, b
  end
  local p = self.graph.points[id]
  local oldX, oldY, pinned = p.x, p.y, p.pinned
  self.graph:pin(id, x, y)
  if pinned and not self.moving[id] and not self.clock:isPaused() then
    p.fromX, p.fromY = oldX, oldY
    self.moving[id] = p
  end
end

function Shape:release(column, row)
  local id = self.columns and point(self, column, row) or 1
  self.moving[id] = nil
  self.graph:release(id)
  self.placed = true
end

-- Reset the whole strand on spawn or teleport, preserving no old velocity.
function Shape:reset(x, y)
  finite(x)
  finite(y)
  self.moving[1] = nil
  for i = 0, self.segments do
    self.graph:pin(i + 1, x + i * self.dx, y + i * self.dy)
    if i > 0 then
      self.graph:release(i + 1)
    end
  end
  self.placed = true
  self.clock:reset()
end

local function simulate(dt, tick, self, start, span)
  local graph = self.graph
  -- Pinned points keep their frame destination in px/py. Sample the path
  -- at tick boundaries, including the fractional tick from the last frame.
  local fraction = math.min(1, (tick - start) / span)
  for _, p in pairs(self.moving) do
    p.x = p.fromX + (p.px - p.fromX) * fraction
    p.y = p.fromY + (p.py - p.fromY) * fraction
  end
  -- Pull a strand toward its rest pose before projecting link lengths.
  if self.stiffness and self.stiffness > 0 and graph.points[1].pinned then
    local root = graph.points[1]
    local gain = self.stiffness * 900 * dt * dt
    for i = 1, self.segments do
      local p = graph.points[i + 1]
      p.px = p.px - (root.x + self.dx * i - p.x) * gain
      p.py = p.py - (root.y + self.dy * i - p.y) * gain
    end
  end
  graph:step(dt)
end

function Shape:update(dt)
  local clock = self.clock
  local start = clock:tickCount() + clock:alpha()
  local span = math.min(dt * clock:tickRate(), maxTicks - clock:alpha())
  clock:update(dt, simulate, self, start, span)
  for id, p in pairs(self.moving) do
    p.x, p.y = p.px, p.py
    self.moving[id] = nil
  end
end

function Shape:pause()
  self.clock:pause()
end

function Shape:resume()
  self.clock:resume()
end

return Shapes
