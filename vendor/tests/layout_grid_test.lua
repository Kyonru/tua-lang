local Layout = require("tualayout")
local function same(a, b)
  assert(a.x == b.x and a.y == b.y and a.width == b.width and a.height == b.height)
end

-- A virtual grid and a small tree use identical slots. The final row is sparse.
local children = {}
for i = 1, 17 do
  children[i] = Layout.box()
end
local options = { cellWidth = 25, cellHeight = 13, padding = 3, gap = 4, count = #children }
local grid = Layout.grid(options)
options.count = nil
options.children = children
local retained = Layout.grid(options)
local area = Layout.rect(12, -3, 0, 0)
local out = Layout.rect(0, 0, 0, 0)
local stats = {}
for _, width in ipairs({ 118, 60, 31, 30, 0, 144, 490, 600 }) do
  for _, height in ipairs({ 42, 6, 8, 10, 19, 23, 40, 120 }) do
    Layout.rect(12, -3, width, height, area)
    assert(grid:arrange(area) == retained:arrange(area))
    for i, child in ipairs(children) do
      same(child.bounds, grid:cell(i, nil, out))
    end
    local view = grid.viewport
    for _, scroll in ipairs({ -1, 0, 1, 12.5, 13, 14, 16, 17, 25, 51, 999 }) do
      local first, last = grid:visibleRange(scroll)
      local actual = math.max(0, math.min(scroll, grid:scrollLimit()))
      for i, child in ipairs(children) do
        local x, y, w, h = child.bounds:unpack()
        y = y - actual
        local visible = view.height > 0
          and view.width > 0
          and y + h > view.y
          and y < view.y + view.height
        assert((i >= first and i <= last) == visible)
        if visible then
          local cell = grid:cell(i, scroll, out)
          assert(cell.x == x and cell.y == y)
          assert(grid:indexAt(x, math.max(y, view.y), scroll) == i)
        end
      end
    end
    grid:arrange(area, stats)
    assert(stats.visited == 1 and stats.arranged == 0 and stats.measured == 0)
  end
end
grid:arrange(Layout.rect(0, 0, 118, 100))
assert(grid.columns == 4 and grid.rows == 5)
assert(grid:indexAt(3, 3) == 1 and grid:indexAt(28, 3) == nil)
assert(grid:indexAt(3, 16) == nil and grid:indexAt(32, 3) == 2)
assert(grid:indexAt(3, 71) == 17 and grid:indexAt(32, 71) == nil)
assert(grid:indexAt(2, 3) == nil and grid:indexAt(115, 3) == nil)
assert(not pcall(grid.insert, grid, children[1]))
assert(not pcall(retained.setCount, retained, 1))
assert(not pcall(grid.setCount, grid, 1.5))
assert(not pcall(grid.cell, grid, 18))
assert(not pcall(Layout.grid, { cellWidth = 0, cellHeight = 1 }))
assert(not pcall(Layout.grid, { cellWidth = 5, cellHeight = 5, count = 3, children = {} }))
children[2]:setVisible(false)
retained:arrange(area)
assert(retained.count == 16 and children[2].bounds.width == 0)
same(children[3].bounds, retained:cell(2))
grid:setCount(0)
assert(grid:arrange(area))
local first, last = grid:visibleRange()
assert(first > last and grid.contentHeight == 0 and grid.rows == 0 and grid:scrollLimit() == 0)
grid:setCount(10000)
assert(not grid:arrange(Layout.rect(0, 0, 118, 40)))
assert(grid.columns == 4 and grid.rows == 2500 and grid.contentHeight == 42496)
assert(grid:reveal(10000) == grid:scrollLimit())
first, last = grid:visibleRange(grid:scrollLimit())
assert(first == 9993 and last == 10000)
assert(#grid.children == 0)
grid:setVisible(false)
assert(grid:arrange(area))
first, last = grid:visibleRange()
assert(first > last and grid:indexAt(12, 0) == nil)
grid:setVisible(true)
grid:arrange(area)
assert(grid.count == 10000 and grid.columns > 0)

-- Reveal is a pure query. Oversized options anchor at their leading edge.
local view = Layout.rect(50, 100, 100, 60)
assert(view:scrollLimit(200) == 140)
assert(view:reveal(Layout.rect(50, 140, 10, 20), 200, 15) == 15)
assert(view:reveal(Layout.rect(50, 110, 10, 20), 200, 15) == 10)
assert(view:reveal(Layout.rect(50, 170, 10, 20), 200, 15) == 30)
assert(view:reveal(Layout.rect(50, 140, 10, 90), 200, 80) == 40)

-- Wrapped rows settle before the following sibling, including height changes
-- from a nested measuring box, a hidden item and per-line weighted fill.
local tag = Layout.box({ width = 40, height = 12 })
local flexible = Layout.box({
  minWidth = 25,
  height = Layout.fit,
  measure = function(w)
    return w, w < 50 and 24 or 12
  end,
})
local lastTag = Layout.box({ width = 30, height = 8 })
local tags = Layout.wrap({ height = Layout.fit, gap = 5, children = { tag, flexible, lastTag } })
local after = Layout.box({ height = 10 })
local panel = Layout.column({ children = { tags, after } })
assert(panel:arrange(Layout.rect(0, 0, 105, 100)))
assert(flexible.bounds.width == 25 and lastTag.bounds.y == 0 and after.bounds.y == 24)
assert(panel:arrange(Layout.rect(0, 0, 100, 100)))
assert(flexible.bounds.width == 55 and lastTag.bounds.y == 17 and after.bounds.y == 25)
tag:setVisible(false)
assert(panel:arrange(Layout.rect(0, 0, 100, 100)))
assert(flexible.bounds.width == 65 and after.bounds.y == 12)
assert(panel:arrange(Layout.rect(0, 0, 45, 100)))
assert(flexible.bounds.width == 45 and lastTag.bounds.y == 29 and after.bounds.y == 37)
assert(not panel:arrange(Layout.rect(0, 0, 20, 100)))
assert(tags.overflowX == 10)

-- Filling the available space should fit even with fractional shares.
for _, count in ipairs({ 5, 7 }) do
  local items = {}
  for i = 1, count do
    items[i] = Layout.box({ height = 20 })
  end
  local line = Layout.wrap({ gap = 4, children = items })
  for width = 320, 1920 do
    assert(line:arrange(Layout.rect(0, 0, width, 20)))
    assert(line.overflowX == 0)
  end
end

-- Even a compensated sum can end one representable value above the
-- viewport when the input itself comes from division.
for _, count in ipairs({ 7, 100 }) do
  local items = {}
  for i = 1, count do
    items[i] = Layout.box({ width = 450 / count, height = 20 })
  end
  local line = Layout.wrap({ children = items })
  for width = 450, 520 do
    for _, item in ipairs(items) do
      item:setConstraints({ width = width / count, height = 20 })
    end
    assert(line:arrange(Layout.rect(0, 0, width, 20)))
    assert(items[count].bounds.y == 0)
  end
end

for _, container in ipairs({ Layout.wrap, Layout.row, Layout.column }) do
  local items = {}
  for i = 1, 10 do
    items[i] = Layout.box({ width = 20.3, height = 20.3 })
  end
  local line = container({ children = items })
  assert(line:arrange(Layout.rect(0, 0, 203, 203)))
  if container == Layout.wrap then
    assert(items[10].bounds.y == 0)
    assert(line:arrange(Layout.rect(0, 0, 202.999, 203)))
    assert(items[10].bounds.y == 20.3)
    assert(not line:arrange(Layout.rect(0, 0, 20.299, 203)))
    assert(line.overflowX > 0)
  end
end

-- The inverse query must agree with generated fractional cell edges without
-- introducing a tolerance that would steal pixels from a neighboring gap.
local fractional = Layout.grid({ count = 10000, cellWidth = 10.1, cellHeight = 15.2, gap = 1.3 })
fractional:arrange(Layout.rect(79.3, 37.5, 160, 120))
for i = 1, fractional.count do
  local scroll = fractional:reveal(i)
  local r = fractional:cell(i, scroll, out)
  assert(fractional:indexAt(r.x, r.y, scroll) == i)
  assert(fractional:indexAt(r.x + r.width, r.y, scroll) == nil)
  assert(fractional:indexAt(r.x, r.y + r.height, scroll) == nil)
end
