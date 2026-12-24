local Layout = require("tualayout")
local function near(a, b)
  assert(math.abs(a - b) < 1e-8)
end
local function target(x, y)
  return { bounds = Layout.rect(x, y, 10, 10) }
end
-- A local pivot, reflection, non-uniform scale and two rotated ancestors.
local outer =
  { x = 100, y = 200, angle = math.pi / 2, scaleX = 2, clip = Layout.rect(0, 0, 30, 40) }
local inner = {
  parent = outer,
  x = 10,
  y = 15,
  angle = -math.pi / 2,
  scaleX = -2,
  scaleY = 3,
  pivotX = 4,
  pivotY = 6,
  clip = Layout.rect(0, 0, 8, 10),
}
local targets = {
  { bounds = Layout.rect(0, 0, 300, 300) },
  { bounds = Layout.rect(0, 0, 10, 10), transform = inner },
}
local x, y = Layout.toLocal(66, 226, inner)
near(x, 5)
near(y, 7)
assert(Layout.pick(targets, 66, 226) == 2)
assert(Layout.pick(targets, 66, 226, function(i)
  return i ~= 2
end) == 1)
outer.clip = Layout.rect(0, 0, 12, 40)
assert(Layout.pick(targets, 66, 226) == 1)
outer.clip = nil
inner.scaleY = 0
assert(Layout.pick(targets, 66, 226) == 1)
inner.scaleY = 3
targets[2].visible = false
assert(Layout.pick(targets, 66, 226) == 1)
outer.parent = inner
assert(not pcall(Layout.toLocal, 1, 2, inner))
outer.parent = nil

-- The window stays fixed while its children scroll beneath the clip.
local viewport = { x = 70, y = 50, clip = Layout.rect(0, 0, 80, 60) }
local list = { parent = viewport }
local rows = {}
for i = 1, 8 do
  rows[i] = { bounds = Layout.rect(0, (i - 1) * 23, 80, 20), transform = list }
end
for frame = 0, 120 do
  list.y = -frame * 0.75
  for py = 45, 115 do
    local top = py - 50 - list.y
    local valid = py >= 50 and py < 110 and top % 23 < 20
    local expected = valid and math.floor(top / 23) + 1 or nil
    assert(Layout.pick(rows, 70, py) == expected)
    assert(Layout.pick(rows, 150, py) == nil)
  end
end
assert(Layout.neighbor(rows, 7, "down") == 8, "navigation may reveal an offscreen row")
local items = { target(0, 0), target(4, 3), target(4, -3), target(5, 0), target(-10, 0) }
assert(Layout.neighbor(items, 1, "right") == 4, "prefer smaller cross-axis drift")
items[4].visible = false
assert(Layout.neighbor(items, 1, "right") == 2, "final tie uses array order")
local function eligible(i)
  return i ~= 2
end
assert(Layout.neighbor(items, 1, "right", eligible) == 3)
assert(Layout.neighbor(items, 1, "right", eligible, 2) == nil)
assert(Layout.neighbor(items, 1, "right", eligible, 5) == 5)
assert(Layout.neighbor(items, 1, "right", nil, false) == nil)
items[2].transform = { x = -6, y = 0 }
assert(Layout.neighbor(items, 1, "left") == 2)
items[2].transform.scaleX = 0
assert(Layout.neighbor(items, 1, "left") == 5)
assert(not pcall(Layout.neighbor, items, 1, "diagonal"))
local focused = #items
table.remove(items, focused)
assert(Layout.neighbor(items, focused, "up") == nil)

local area = Layout.rect(0, 0, 40, 20)
local grid = Layout.grid({ count = 9, cellWidth = 10, cellHeight = 10 })
grid:arrange(area)
assert(grid:neighbor(4, "right") == nil and grid:neighbor(5, "left") == nil)
assert(grid:neighbor(6, "down") == 9 and grid:neighbor(9, "up") == 5)
assert(grid:neighbor(6, "up", eligible) == 1)
assert(grid:neighbor(1, "right", eligible) == 3)
assert(grid:neighbor(1, "right", eligible, 2) == nil)
assert(grid:neighbor(1, "left", nil, 4) == 4)
assert(grid:neighbor(1, "down", nil, false) == nil)
assert(grid:neighbor(3, "down", function(i)
  return i >= 9
end) == 9)
grid:setCount(8)
grid:arrange(area)
assert(grid:neighbor(9, "up") == nil)
grid:setCount(0)
grid:arrange(area)
assert(grid:neighbor(1, "down") == nil)
grid:setCount(1000000)
grid:arrange(area)
assert(grid:neighbor(999996, "down") == 1000000)
