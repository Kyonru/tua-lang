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
