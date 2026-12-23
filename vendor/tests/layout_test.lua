local Layout = require("tualayout")

local function bounds(rect, x, y, width, height)
  local rx, ry, rw, rh = rect:unpack()
  assert(rx == x and ry == y and rw == width and rh == height)
  local cx, cy = rect:center()
  assert(cx == x + width / 2 and cy == y + height / 2)
end

local screen = Layout.rect(0, 0, 800, 480)
local safe = screen:inset(24)
local panel = safe:align(320, 180)
bounds(screen, 0, 0, 800, 480)
bounds(safe, 24, 24, 752, 432)
bounds(panel, 240, 150, 320, 180)
assert(panel:contains(240, 150))
assert(panel:contains(559.9, 329.9))
assert(not panel:contains(560, 150))
assert(not panel:contains(240, 330))
assert(not panel:contains(239, 150))

-- Opposing insets collapse inside each axis independently.
bounds(screen:inset({ left = 10, bottom = 30 }), 10, 0, 790, 450)
bounds(screen:inset(300), 300, 240, 200, 0)
bounds(screen:inset({ left = 950 }), 800, 0, 0, 480)
bounds(screen:inset({ right = 950 }), 0, 0, 0, 480)
local empty = screen:inset(1000)
bounds(empty, 400, 240, 0, 0)
assert(not empty:contains(400, 240))

local area = Layout.rect(-2, 0.5, 10, 20)
for i, anchor in ipairs({
  "topLeft",
  "top",
  "topRight",
  "left",
  "center",
  "right",
  "bottomLeft",
  "bottom",
  "bottomRight",
}) do
  local column = (i - 1) % 3
  local row = math.floor((i - 1) / 3)
  bounds(area:align(2, 4, anchor), -2 + 4 * column, 0.5 + 8 * row, 2, 4)
end
bounds(area:align(12, 24), -3, -1.5, 12, 24)
local left, right = area:split("x", 4)
bounds(left, -2, 0.5, 4, 20)
bounds(right, 2, 0.5, 6, 20)
assert(not left:contains(2, 1) and right:contains(2, 1))
local top, bottom = area:split("y", 5, 2)
bounds(top, -2, 0.5, 10, 5)
bounds(bottom, -2, 7.5, 10, 13)
local _, exhausted = area:split("x", 7, 100)
bounds(exhausted, 8, 0.5, 0, 20)
local full, none = area:split("y", 30)
bounds(full, -2, 0.5, 10, 20)
bounds(none, -2, 20.5, 10, 0)

-- A caller can reuse the source as either output, including the remainder.
local header, content = screen:split("y", 48, 8, top, screen)
assert(header == top and content == screen)
bounds(content, 0, 56, 800, 424)
local side, main = content:split("x", 80, 0, content, right)
assert(side == content and main == right)
bounds(main, 80, 56, 720, 424)
assert(main:inset(4, main) == main)
assert(main:align(10, 10, "bottomRight", main) == main)
bounds(main, 786, 466, 10, 10)
assert(Layout.rect(0, 0, 1, 1, main) == main)
bounds(main, 0, 0, 1, 1)

assert(not pcall(Layout.rect, 0 / 0, 0, 1, 1))
assert(not pcall(Layout.rect, 0, math.huge, 1, 1))
assert(not pcall(Layout.rect, 0, 0, -1, 1))
assert(not pcall(area.inset, area, { top = -1 }))
assert(not pcall(area.align, area, 2, 3, "middle"))
assert(not pcall(area.split, area, "z", 2))
assert(not pcall(area.split, area, "x", 2, -1))
assert(not pcall(area.split, area, "y", 2, 0, area, area))
assert(not pcall(area.split, area, "y", 2, 0, area, {}))
bounds(area, -2, 0.5, 10, 20)

-- Minimums are reserved before weights. A capped share flows to the other boxes.
local one = Layout.box({ minWidth = 20 })
local two = Layout.box({ width = Layout.fill(2), maxWidth = 300 })
local row = Layout.row({ children = { one, two }, padding = 10, gap = 4 })
assert(row:arrange(Layout.rect(1, 2, 584, 44)))
bounds(one.bounds, 11, 12, 260, 24)
bounds(two.bounds, 275, 12, 300, 24)
assert(row:arrange(Layout.rect(0, 0, 344, 44)))
bounds(one.bounds, 10, 10, 120, 24)
bounds(two.bounds, 134, 10, 200, 24)
assert(not row:arrange(Layout.rect(0, 0, 30, 10)))
assert(row.overflowX == 14 and row.overflowY == 10)
bounds(one.bounds, 10, 5, 20, 0)
bounds(two.bounds, 34, 5, 0, 0)

-- A translated label changes the width of its fitted group and its neighbor.
local label = Layout.box({ width = Layout.fit, height = Layout.fit })
local badge = Layout.box({ width = 8, height = 8, anchor = "bottomRight" })
local group = Layout.column({
  width = Layout.fit,
  height = Layout.fit,
  gap = 3,
  padding = { left = 5, top = 2 },
  children = { label, badge },
})
local body = Layout.box({ minWidth = 20 })
local bar = Layout.row({ align = "left", children = { group, body }, gap = 4 })
local view = Layout.rect(10, 20, 100, 50)
label:setContentSize(31, 11)
assert(bar:arrange(view))
bounds(group.bounds, 10, 33, 36, 24)
bounds(badge.bounds, 38, 49, 8, 8)
bounds(body.bounds, 50, 20, 60, 50)
label:setContentSize(101, 11)
assert(not bar:arrange(view))
assert(bar.overflowX == 30)
local retained = body.bounds
group:setVisible(false)
assert(bar:arrange(view))
bounds(label.bounds, 0, 0, 0, 0)
bounds(body.bounds, 10, 20, 100, 50)
group:setVisible(true)
label:setContentSize(31, 11)
bar:insert(body, 1)
assert(bar:arrange(view))
assert(body.bounds == retained)
bounds(retained, 10, 20, 60, 50)
bar:remove(group)
assert(bar:arrange(view))
bounds(body.bounds, 10, 20, 100, 50)

-- A stack anchors overlapping children independently of their order.
local overlay = Layout.stack({ align = "center", padding = 4, children = { bar } })
overlay:insert(badge)
assert(overlay:arrange(view))
bounds(badge.bounds, 98, 58, 8, 8)
assert(group:arrange(view))
bounds(group.bounds, 10, 20, 36, 13)
local corner = Layout.box({ width = 80, height = 20, anchor = "topRight" })
overlay:insert(corner)
assert(overlay:arrange(view))
bounds(corner.bounds, 26, 24, 80, 20)
assert(not pcall(bar.insert, bar, overlay))
assert(not pcall(bar.insert, bar, corner, 9))
assert(not pcall(overlay.remove, overlay, body))
assert(not pcall(bar.arrange, bar, view))
assert(overlay:arrange(view))
bounds(corner.bounds, 26, 24, 80, 20)

-- Check vertical distribution, consecutive caps, alignment and descendant overflow.
local a = Layout.box({ maxHeight = 10 })
local b = Layout.box({ maxHeight = 16 })
local c = Layout.box({ maxHeight = 20, width = Layout.fit, maxWidth = 10 })
local col = Layout.column({ align = "bottom", children = { a, b, c } })
c:setContentSize(20, 0)
assert(not col:arrange(view))
assert(c.overflowX == 10 and col.overflowX == 0)
bounds(c.bounds, 55, 50, 10, 20)
c:setContentSize(10, 0)
assert(col:arrange(Layout.rect(0, 0, 100, 44)))
bounds(a.bounds, 0, 0, 100, 10)
bounds(b.bounds, 0, 10, 100, 16)
bounds(c.bounds, 45, 26, 10, 18)
local free = Layout.box()
assert(not pcall(Layout.row, { children = { free, free } }))
assert(free:arrange(view))
assert(not pcall(Layout.box, { minWidth = 8, maxWidth = 4 }))
assert(not pcall(Layout.box, { width = 1, minWidth = 5 }))
assert(not pcall(Layout.fill, 0))
assert(not pcall(Layout.row, { gap = -1 }))
assert(not pcall(Layout.stack, { align = "middle" }))
assert(not pcall(label.setContentSize, label, 10, math.huge))

local wide = Layout.box({ width = Layout.fill(1e308) })
local same = Layout.box({ width = Layout.fill(1e308) })
local hugeWeights = Layout.row({ children = { wide, same } })
assert(hugeWeights:arrange(view))
bounds(wide.bounds, 10, 20, 50, 50)
bounds(same.bounds, 60, 20, 50, 50)
