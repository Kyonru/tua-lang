local Layout = require("tualayout")
local viewport = Layout.rect(10, 20, 368, 156)
local scene = Layout.box({ width = 124 })
local name = Layout.box({ minWidth = 260, height = Layout.fit, anchor = "bottom" })
name:setContentSize(90, 40)
local extra = Layout.box({ visible = false })
local card = Layout.row({ padding = 16, gap = 16, children = { scene, extra, name } })
local first = Layout.inspect(card, viewport)
local panel, image, text = first.entries[1], first.entries[2], first.entries[3]
assert(not first.fits and first.stats.measured == 3 and first.stats.arranged == 3)
assert(#first.entries == 3 and panel.node == card and panel.parentIndex == nil)
assert(panel.inner.width == 336 and panel.inner.x == 26 and panel.gap == 16)
assert(panel.overflowX == 64 and panel.overflowY == 0)
assert(image.width.mode == "fixed" and image.width.maximum == 124)
assert(text.parentIndex == 1 and text.node == name and text.kind == "box")
assert(text.width.mode == "fill" and text.width.weight == 1 and not text.width.maximum)
assert(text.width.available == 196 and text.width.minimum == 260 and text.width.requested == 260)
assert(text.height.mode == "fit" and text.height.requested == 40 and text.height.available == 124)
assert(text.anchorX == 166 and text.anchorY == 160)
assert(text.measured == 1 and text.arranged)
local cached = Layout.inspect(card, viewport)
assert(not cached.fits and cached.stats.visited == 1)
for _, entry in ipairs(cached.entries) do
  assert(entry.measured == 0 and not entry.arranged)
end
Layout.rect(10, 20, 500, 156, viewport)
local wider = Layout.inspect(card, viewport)
assert(wider.fits and wider.entries[3].width.available == 328)
assert(wider.entries[3].arranged and not wider.entries[2].arranged)
assert(text.bounds.width == 260 and panel.inner.width == 336, "snapshots must not follow edits")

-- Inspecting the latest pass must preserve the normal incremental path.
name:setContentSize(120, 40)
local edited = Layout.inspect(card, viewport)
assert(edited.stats.measured == 2 and edited.entries[2].measured == 0)
assert(edited.entries[3].measured == 1 and not edited.entries[1].arranged)
local stats = {}
assert(card:arrange(viewport, stats) and stats.visited == 1 and stats.measured == 0)
assert(not pcall(Layout.inspect, name, viewport))
card:setVisible(false)
assert(#Layout.inspect(card, viewport).entries == 0)
card:setVisible(true)
assert(#Layout.inspect(card, viewport).entries == 3)

-- Retained slots report their actual constraints. A count of a million
-- does not create a million debug entries.
local virtual = Layout.grid({ count = 1000000, cellWidth = 24, cellHeight = 20 })
assert(#Layout.inspect(virtual, viewport).entries == 1)
local slot = Layout.box({ minWidth = 100 })
local grid = Layout.grid({ children = { slot }, cellWidth = 80, cellHeight = 50 })
local header = Layout.box({ height = 40 })
local root = Layout.column({ gap = 10, children = { header, grid } })
local nested = Layout.inspect(root, viewport)
assert(not nested.fits and nested.entries[3].height.available == 106)
local cell = nested.entries[4]
assert(cell.parentIndex == 3 and cell.width.available == 80 and cell.height.available == 50)
local fan = Layout.fan({ children = { Layout.box() }, itemWidth = 64, itemHeight = 90 })
assert(Layout.inspect(fan, viewport).entries[2].width.available == 64)
local line = Layout.wrap({ children = { Layout.box({ width = 600, height = 15 }) } })
local wrapped = Layout.inspect(line, viewport)
assert(wrapped.entries[2].width.available == 500 and wrapped.entries[2].height.available == 15)
local total = 0
for _, entry in ipairs(wrapped.entries) do
  total = total + entry.measured
end
assert(total == wrapped.stats.measured)

-- A normal cached frame must not inspect the descendants or copy any bounds.
local plain = Layout.stack({ children = { Layout.box() } })
plain:arrange(viewport)
local children = plain.children
plain.children = true
local inset = plain.bounds.inset
plain.bounds.inset = function()
  error("unexpected inspection")
end
assert(plain:arrange(viewport, stats) and stats.visited == 1)
plain.children = children
plain.bounds.inset = inset

-- Ordinary stats may supply a default for absent counters.
local counters = setmetatable({}, {
  __index = function()
    return 0
  end,
})
plain:invalidate()
assert(plain:arrange(viewport, counters))
assert(counters.measured == 2 and counters.arranged == 2 and counters.visited == 2)
for key in pairs(counters) do
  assert(type(key) == "string")
end
