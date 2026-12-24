-- Incremental layout must agree with freshly built trees, including exact
-- cache hits for an overflowing tree and reused viewport objects.
local Layout = require("tualayout")
local stats = {}
local viewport = Layout.rect(0, 0, 320, 240)
local first = Layout.box({ width = Layout.fit })
local second = Layout.box()
local row = Layout.row({ height = 40, children = { first, second } })
local other = Layout.row({ children = { Layout.box(), Layout.box() } })
local root = Layout.column({ children = { row, other } })

first:setContentSize(60, 20)
assert(root:arrange(viewport, stats))
assert(stats.visited == 7 and stats.measured == 7 and stats.arranged == 7)
first:setContentSize(60, 20)
first:setVisible(true)
first:setConstraints({ width = Layout.fit })
assert(root:arrange(Layout.rect(0, 0, 320, 240), stats))
assert(stats.visited == 1 and stats.measured == 0 and stats.arranged == 0)

first:setContentSize(70, 20)
assert(root:arrange(viewport, stats))
assert(stats.visited == 4 and stats.measured == 3 and stats.arranged == 3)
assert(second.bounds.x == 70 and second.bounds.width == 250)
-- A change inside an already edited branch may change its distribution
-- without changing its preferred size.
first:setContentSize(0, 0)
first:setConstraints({ width = Layout.fill(3) })
assert(root:arrange(viewport))
assert(first.bounds.width == 240)
first:setContentSize(2, 2)
first:setConstraints({ width = Layout.fill(1) })
assert(root:arrange(viewport))
assert(first.bounds.width == 160)
assert(not pcall(first.setConstraints, first, { width = 5, height = -1 }))
assert(root:arrange(viewport, stats))
assert(stats.arranged == 0)
Layout.rect(10, 12, 400, 240, viewport)
assert(root:arrange(viewport, stats))
assert(stats.measured == 0 and first.bounds.width == 200 and second.bounds.x == 210)
other:invalidate()
assert(root:arrange(viewport, stats))
assert(stats.measured == 4 and stats.arranged == 4)
root:invalidate()
assert(root:arrange(viewport, stats))
assert(stats.measured == 7 and stats.arranged == 7)

-- A previous root can become a child and later return to the same viewport.
local fixed = Layout.box({ width = 500 })
assert(not fixed:arrange(viewport))
assert(not fixed:arrange(viewport, stats))
assert(stats.visited == 1 and stats.arranged == 0 and fixed.overflowX == 100)
local wide = Layout.stack({ children = { fixed } })
assert(wide:arrange(Layout.rect(10, 12, 600, 240)))
assert(fixed.overflowX == 0)
wide:remove(fixed)
assert(not fixed:arrange(viewport))
assert(fixed.overflowX == 100)

-- Replay a deterministic sequence on one persistent tree and compare every
-- attached node with an independent construction from the current inputs.
local function tree()
  local left = Layout.column({ gap = 3, padding = 2 })
  local right = Layout.column({ gap = 5, width = Layout.fill(2) })
  local base = Layout.row({ gap = 7, children = { left, right } })
  return { base, left, right }
end

local live = tree()
local cells = {}
local order = { {}, {} }
local function attach(id, side)
  local cell = cells[id]
  if cell.side then
    local list = order[cell.side]
    for i, value in ipairs(list) do
      if value == id then
        table.remove(list, i)
        break
      end
    end
  end
  if side then
    local list = order[side]
    table.insert(list, 1, id)
    live[side + 1]:insert(cell.node, 1)
  elseif cell.side then
    live[cell.side + 1]:remove(cell.node)
  end
  cell.side = side
end

for id = 1, 8 do
  local cell = { width = 0, visible = true, limits = {} }
  if id % 2 == 0 then
    cell.measure = function(width)
      local limit = math.max(1, width or cell.width)
      return math.min(limit, cell.width), 10 * math.ceil(cell.width / limit)
    end
  end
  cell.node = Layout.box({ measure = cell.measure })
  cells[id] = cell
  attach(id, 1 + id % 2)
end

local function equal(a, b)
  assert(a.overflowX == b.overflowX and a.overflowY == b.overflowY)
  local r, s = a.bounds, b.bounds
  assert(r.x == s.x and r.y == s.y and r.width == s.width and r.height == s.height)
end

local function compare()
  local fresh = tree()
  local boxes = {}
  for side, list in ipairs(order) do
    fresh[side + 1]:setVisible(live[side + 1].visible)
    for _, id in ipairs(list) do
      local cell = cells[id]
      local box = Layout.box({ measure = cell.measure })
      box:setConstraints(cell.limits)
      box:setVisible(cell.visible)
      if not cell.measure then
        box:setContentSize(cell.width, cell.width / 2)
      end
      fresh[side + 1]:insert(box)
      boxes[id] = box
    end
  end
  fresh[1]:setVisible(live[1].visible)
  local fits = fresh[1]:arrange(viewport)
  assert(live[1]:arrange(viewport) == fits)
  for i, node in ipairs(fresh) do
    equal(live[i], node)
  end
  for id, box in pairs(boxes) do
    equal(cells[id].node, box)
  end
  assert(live[1]:arrange(viewport, stats) == fits)
  assert(stats.visited == 1 and stats.measured == 0 and stats.arranged == 0)
end

local seed = 413
local function pick(count)
  seed = seed * 48271 % 2147483647
  return 1 + seed % count
end

compare()
for step = 1, 500 do
  for edit = 1, pick(4) do
    local id, action = pick(#cells), pick(10)
    local cell = cells[id]
    if action <= 2 then
      cell.width = pick(210)
      if cell.measure then
        cell.node:invalidate()
      else
        cell.node:setContentSize(cell.width, cell.width / 2)
      end
    elseif action <= 4 then
      cell.limits = {
        height = pick(2) == 1 and Layout.fit or Layout.fill(pick(3)),
        minHeight = pick(20),
        maxHeight = 40 + pick(60),
        width = pick(2) == 1 and Layout.fill or Layout.fit,
      }
      cell.node:setConstraints(cell.limits)
    elseif action == 5 then
      cell.visible = not cell.visible
      cell.node:setVisible(cell.visible)
    elseif action == 6 then
      local group = live[pick(3)]
      group:setVisible(not group.visible)
    elseif action == 7 then
      Layout.rect(pick(5), -pick(5), pick(500), pick(300), viewport)
    elseif action == 8 then
      cell.node:invalidate()
    elseif action == 9 then
      attach(id, nil)
    else
      attach(id, pick(2))
    end
  end
  compare()
end
