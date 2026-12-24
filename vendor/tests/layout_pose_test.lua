local Layout = require("tualayout")
local area = Layout.rect(10, 20, 200, 160)
local pi = math.pi
local function near(x, y)
  assert(math.abs(x - y) < 1e-8, tostring(x) .. " differs from " .. tostring(y))
end
local function check(group, index, x, y, angle)
  local px, py, rotation = group:pose(index)
  near(px, x)
  near(py, y)
  near(rotation, angle)
end

-- Closed wheels omit the repeated endpoint. Open arcs include both ends.
local wheel = Layout.arc({ count = 4, itemWidth = 40, itemHeight = 20 })
assert(not pcall(wheel.pose, wheel, 1))
assert(wheel:arrange(area))
check(wheel, 1, 110, 30, -pi / 2)
check(wheel, 2, 180, 100, 0)
check(wheel, 3, 110, 170, pi / 2)
check(wheel, 4, 40, 100, pi)
wheel:setCount(1)
assert(wheel:arrange(area))
check(wheel, 1, 110, 30, -pi / 2)
wheel:setCount(0)
assert(wheel:arrange(area))
assert(not pcall(wheel.pose, wheel, 1))
local arc = Layout.arc({ count = 3, sweep = -pi, startAngle = 0, radius = 60 })
assert(arc:arrange(area))
check(arc, 1, 170, 100, 0)
check(arc, 2, 110, 40, -pi / 2)
check(arc, 3, 50, 100, -pi)
arc:setCount(1)
arc:arrange(area)
check(arc, 1, 110, 40, -pi / 2)
local reverse = Layout.arc({ count = 7, sweep = -pi * 2, radius = 100 })
assert(not reverse:arrange(area))
near(reverse.overflowY, 40)
local _, _, lastAngle = reverse:pose(7)
near(lastAngle, -pi / 2 - 12 * pi / 7)

local function compare(a, b, children, viewport)
  assert(a:arrange(viewport) == b:arrange(viewport))
  local previous
  for i, child in ipairs(children) do
    local x, y, angle, ox, oy = a:pose(i)
    check(b, i, x, y, angle)
    near(child.bounds.x, x - ox)
    near(child.bounds.y, y - oy)
    near(child.bounds.width, 2 * ox)
    near(child.bounds.height, 2 * oy)
    if a.kind == "fan" then
      assert(not previous or x >= previous)
      if viewport.width >= 2 * ox then
        assert(x - ox >= viewport.x - 1e-8 and x + ox <= viewport.x + viewport.width + 1e-8)
      end
      previous = x
    end
  end
end

for _, n in ipairs({ 0, 1, 2, 5, 8, 17 }) do
  local children = {}
  for i = 1, n do
    children[i] = Layout.box()
  end
  local opts = { itemWidth = 50, itemHeight = 70, count = n, spread = 36, lift = 14, spacing = 42 }
  local direct = Layout.fan(opts)
  opts.children, opts.count = children, nil
  local retained = Layout.fan(opts)
  for _, width in ipairs({ 600, 201, 131, 50, 35, 0, 190 }) do
    local viewport = Layout.rect(12, -5, width, 120)
    for i = 0, n do
      direct:setFocus(i > 0 and i or nil)
      retained:setFocus(children[i])
      compare(direct, retained, children, viewport)
      if i > 0 then
        local x, y = direct:pose(i, true)
        check(direct, i, x, y - 14, 0)
      end
    end
    assert(not pcall(direct.pose, direct, n + 1))
  end
  local slots = {}
  for i = 1, n do
    slots[i] = Layout.box()
  end
  compare(
    Layout.arc({ count = n, itemWidth = 24, itemHeight = 32 }),
    Layout.arc({ children = slots, itemWidth = 24, itemHeight = 32 }),
    slots,
    area
  )
end

-- A retained focus travels with the child, including while hidden.
local card = Layout.box()
local fan = Layout.fan({
  children = { Layout.box(), card, Layout.box() },
  itemWidth = 40,
  itemHeight = 60,
  spacing = 36,
  curve = 10,
  lift = 20,
  spread = 12,
})
local root = Layout.column({ padding = 10, children = { fan } })
local stats = {}
fan:setFocus(card)
assert(root:arrange(area))
check(fan, 2, 110, 85, 0)
local left = fan:pose(1)
near(left, 62)
fan:insert(card, 1)
assert(root:arrange(area))
check(fan, 1, 74, 95, 0)
card:setVisible(false)
assert(root:arrange(area) and fan.count == 2)
assert(card.bounds.width == 0)
card:setVisible(true)
assert(root:arrange(area) and fan.count == 3)
check(fan, 1, 74, 95, 0)
fan:setFocus(card)
assert(root:arrange(area, stats) and stats.arranged == 0 and stats.measured == 0)
fan:remove(card)
fan:insert(card, 1)
assert(root:arrange(area))
check(fan, 1, 74, 115, -pi / 12)
root:setVisible(false)
root:arrange(area)
assert(not pcall(fan.pose, fan, 1))
root:setVisible(true)
assert(root:arrange(area))
check(fan, 1, 74, 115, -pi / 12)

local single = Layout.fan({ count = 1, itemWidth = 40, itemHeight = 60, lift = 20 })
single:setFocus(1)
single:setCount(0)
single:setCount(1)
single:arrange(area)
check(single, 1, 110, 110, 0)
assert(not pcall(single.setFocus, single, 2))
assert(not pcall(single.pose, single, 0.5))
assert(not pcall(fan.setFocus, fan, Layout.box()))
assert(not pcall(Layout.arc, { count = 1, children = {} }))
assert(not pcall(Layout.arc, { sweep = 7 }))
assert(not pcall(Layout.arc, { radius = -1 }))
assert(not pcall(Layout.fan, { itemWidth = 10, itemHeight = 10, spacing = -1 }))
