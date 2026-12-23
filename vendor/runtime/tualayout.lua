---Headless rectangles in logical viewport coordinates.
local Layout = {}
local Rect = {}
Rect.__index = Rect

local min = math.min
local huge = math.huge

local function finite(value, name)
  if type(value) ~= "number" or not (value > -huge and value < huge) then
    error("Layout " .. name .. " must be a finite number", 3)
  end
  return value
end

local function size(value, name)
  if finite(value, name) < 0 then
    error("Layout " .. name .. " must be nonnegative", 3)
  end
  return value
end

local function output(out)
  if out == nil then
    return setmetatable({}, Rect)
  end
  if getmetatable(out) ~= Rect then
    error("Layout output must be a Layout.rect", 3)
  end
  return out
end

local function write(rect, x, y, width, height)
  rect.x = x
  rect.y = y
  rect.width = width
  rect.height = height
  return rect
end

function Layout.rect(x, y, width, height, out)
  finite(x, "x")
  finite(y, "y")
  size(width, "width")
  size(height, "height")
  return write(output(out), x, y, width, height)
end

function Rect:unpack()
  return self.x, self.y, self.width, self.height
end

function Rect:center()
  return self.x + self.width * 0.5, self.y + self.height * 0.5
end

function Rect:contains(x, y)
  return x >= self.x and y >= self.y and x < self.x + self.width and y < self.y + self.height
end

local function edge(value, name)
  if value == nil then
    return 0
  end
  return size(value, name)
end

-- If opposite insets meet, collapse the axis inside the source rectangle.
local function insetAxis(length, before, after)
  if after >= length - before then
    return math.max(0, min(length, length * 0.5 + (before - after) * 0.5)), 0
  end
  return before, length - before - after
end

function Rect:inset(padding, out)
  local left, right, top, bottom
  if type(padding) == "table" then
    left = edge(padding.left, "left")
    right = edge(padding.right, "right")
    top = edge(padding.top, "top")
    bottom = edge(padding.bottom, "bottom")
  else
    left = size(padding, "padding")
    right, top, bottom = left, left, left
  end
  local dx, width = insetAxis(self.width, left, right)
  local dy, height = insetAxis(self.height, top, bottom)
  return write(output(out), self.x + dx, self.y + dy, width, height)
end

local anchors = {
  topLeft = { 0, 0 },
  top = { 0.5, 0 },
  topRight = { 1, 0 },
  left = { 0, 0.5 },
  center = { 0.5, 0.5 },
  right = { 1, 0.5 },
  bottomLeft = { 0, 1 },
  bottom = { 0.5, 1 },
  bottomRight = { 1, 1 },
}

function Rect:align(width, height, anchor, out)
  size(width, "width")
  size(height, "height")
  if anchor == nil then
    anchor = "center"
  end
  local factors = anchors[anchor]
  if not factors then
    error("Layout.align expected a valid anchor", 2)
  end
  local x = self.x + (self.width - width) * factors[1]
  local y = self.y + (self.height - height) * factors[2]
  return write(output(out), x, y, width, height)
end

function Rect:split(axis, amount, gap, firstOut, restOut)
  if axis ~= "x" and axis ~= "y" then
    error("Layout.split axis must be 'x' or 'y'", 2)
  end
  if firstOut ~= nil and firstOut == restOut then
    error("Layout.split requires distinct outputs", 2)
  end
  -- Either destination may reuse the source. Read all fields before writing.
  local x, y, width, height = self:unpack()
  local length = axis == "x" and width or height
  local firstSize = min(size(amount, "amount"), length)
  local offset = min(firstSize + edge(gap, "gap"), length)
  local first = output(firstOut)
  local rest = output(restOut)
  if axis == "x" then
    write(first, x, y, firstSize, height)
    write(rest, x + offset, y, width - offset, height)
  else
    write(first, x, y, width, firstSize)
    write(rest, x, y + offset, width, height - offset)
  end
  return first, rest
end

return Layout
