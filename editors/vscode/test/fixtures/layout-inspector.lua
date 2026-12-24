local assets, runtime = arg[1], arg[2]
package.path = runtime .. "/?.lua;" .. package.path
local clicks, presented, outlined = 0, 0, 0
local function noop() end
love = {
  mouse = {
    isDown = function()
      return true
    end,
    getPosition = function()
      return 22, 12
    end,
  },
  handlers = {
    mousepressed = function()
      clicks = clicks + 1
    end,
    mousereleased = function()
      clicks = clicks + 1
    end,
  },
  graphics = {
    present = function()
      presented = presented + 1
    end,
    push = noop,
    pop = noop,
    origin = noop,
    setShader = noop,
    setScissor = noop,
    intersectScissor = noop,
    setColor = noop,
    setLineWidth = noop,
    rectangle = function()
      outlined = outlined + 1
    end,
  },
}
local originalLoadfile = loadfile
loadfile = function(name)
  if name == assets .. "/transport.lua" then
    return function()
      return function()
        return noop
      end
    end
  end
  return originalLoadfile(name)
end
local function attach(categories)
  return assert(loadfile(assets .. "/shim.lua"))(assets, 1, "test", { categories = categories })
end
local off = attach({})
local Layout = require("tualayout")
local original = Layout.box
local plain = Layout.box()
assert(not off.layouts and rawget(plain, "arrange") == nil)
assert(not off.snapshot():find("layouts"))
local inspect = attach({ layouts = true })
local layouts = inspect.layouts
assert(require("tualayout").box ~= original)
local box = Layout.box
assert(require("tualayout").box == box)
layouts.frame()
local calls = 0
local first = Layout.box({
  minWidth = 92,
  height = Layout.fit,
  measure = function()
    calls = calls + 1
    return 92, 50
  end,
})
local second = Layout.box({ width = 80 })
local root = Layout.stack({ children = { first, second }, padding = 5 })
local viewport = Layout.rect(0, 0, 94, 60)
local actual = Layout.inspect(root, viewport)
local before = calls
local stats = actual.stats
local measured = stats.measured
local sample = layouts.snapshot()
assert(#sample.rows == 1 and not sample.detail)
local rootId = sample.rows[1].id
assert(layouts.command("open", rootId))
sample = layouts.snapshot()
assert(#sample.rows == 3)
local firstId, secondId = sample.rows[2].id, sample.rows[3].id
assert(layouts.command("select", firstId))
local info = layouts.snapshot().detail
local expected = actual.entries[2]
assert(info.availableWidth == expected.width.available and info.minWidth == expected.width.minimum)
assert(info.overflowX == 8 and info.measured == measured)
assert(info.anchorX == expected.anchorX and info.requestedHeight == expected.height.requested)
assert(calls == before and stats.measured == measured)
assert(not layouts.command("width", secondId, 50))
assert(layouts.command("width", firstId, 70))
root:setPadding(6)
layouts.frame()
assert(not layouts.snapshot().detail)
root:arrange(viewport)
assert(layouts.snapshot().detail.temporary == 70)
assert(layouts.command("reset", firstId))
root:setPadding(5)
root:arrange(viewport)
assert(layouts.command("select", secondId))
-- Multiple groups share a reset, while a successful game setter owns only
-- its group. A rejected game write never drops a valid trial.
assert(layouts.command("height", secondId, 35))
assert(layouts.command("padding", secondId, 4))
assert(layouts.command("top", secondId, 9))
local changed = layouts.snapshot().detail
assert(changed.inner.height == 22 and changed.inner.width == 72)
assert(changed.changes.height.mode == "fill" and changed.changes.padding.top == 0)
assert(not pcall(second.setPadding, second, -1))
assert(second.top == 9 and second.bottom == 4)
assert(layouts.command("fillWidth", secondId, 3))
assert(layouts.command("minWidth", secondId, 20))
assert(layouts.command("maxWidth", secondId, 68))
assert(second.minWidth == 20 and second.maxWidth == 68 and second.weightX == 3)
assert(layouts.command("maxWidth", secondId, 1))
assert(layouts.snapshot().detail.editError and second.maxWidth == 68)
assert(layouts.command("uncapWidth", secondId, 0))
assert(second.maxWidth == math.huge)
assert(layouts.command("fitWidth", secondId, 1))
assert(second.weightX == 0 and second.minWidth == 20)
second:setHeight(35)
assert(layouts.command("reset", secondId))
assert(second.bounds.width == 80 and second.bounds.height == 35 and second.top == 0)
second:setHeight(Layout.fill)
root:arrange(viewport)
assert(layouts.command("padding", secondId, 7))
assert(layouts.command("width", secondId, 45))
second:setConstraints({ width = 80 })
root:arrange(viewport)
assert(layouts.snapshot().detail.changes.padding and not layouts.snapshot().detail.changes.width)
assert(layouts.command("select", firstId))
assert(second.left == 0 and second.bounds.width == 80)
assert(layouts.command("select", secondId))
assert(layouts.command("width", secondId, 100))
assert(not pcall(second.setWidth, second, -1))
assert(layouts.snapshot().detail.temporary == 100)
second:setWidth(100)
assert(not layouts.command("reset", secondId))
assert(second.bounds.width == 100 and not layouts.snapshot().detail.temporary)
assert(layouts.command("width", secondId, 110))
second:setConstraints({ width = 110 })
layouts.reset()
assert(second.bounds.width == 110 and second.minWidth == 110)
second:setWidth(80)
root:arrange(viewport)
assert(layouts.command("select", firstId))
assert(layouts.command("width", firstId, 70))
assert(layouts.snapshot().detail.temporary == 70)
assert(layouts.command("width", firstId, 75))
assert(layouts.command("reset", firstId))
assert(first.bounds.width == expected.bounds.width and first.weightX == expected.width.weight)
assert(layouts.command("width", firstId, 45))
layouts.reset()
assert(first.bounds.width == expected.bounds.width)
assert(layouts.command("select", firstId))
assert(layouts.command("width", firstId, 60))
package.loaded.main = {}
layouts.frame()
assert(first.bounds.width == expected.bounds.width and not layouts.snapshot().detail.temporary)
before = calls
local view = { label = "Player 2", bounds = Layout.rect(20, 10, 50, 30), clip = Layout.rect(20, 10, 30, 30), order = 3 }
package.loaded.main = { layoutPresentation = { [first] = view } }
assert(layouts.snapshot().rows[2].label == "Player 2")
local function pick(x)
  layouts.command("pick", 0)
  love.graphics.present()
  love.handlers.mousepressed(x, 12, 1)
  assert(not love.mouse.isDown(1) and love.mouse.isDown(1, 2))
  love.handlers.mousereleased(x, 12, 1)
  return layouts.snapshot().selected
end
assert(pick(22) == firstId, "explicit draw order")
assert(pick(51) == secondId, "respect clip")
assert(pick(15) == secondId, "respect presented bounds")
assert(clicks == 0 and presented == 3 and outlined > 0)
assert(layouts.command("guides", 255))
local draws = outlined
love.graphics.present()
assert(outlined > draws and layouts.snapshot().guides == 255)
assert(layouts.command("guides", 0))
draws = outlined
love.graphics.present()
assert(outlined == draws and calls == before)
layouts.command("hover", secondId, 256)
love.graphics.present()
assert(outlined > draws and layouts.snapshot().guides == 0)
layouts.command("hover", secondId, 0)
local baseline = outlined
love.graphics.present()
assert(outlined == baseline)
layouts.reset()
love.graphics.present()
love.handlers.mousepressed(0, 0, 1)
love.handlers.mousereleased(0, 0, 1)
assert(clicks == 2 and love.mouse.isDown(1) and outlined == baseline)
assert(layouts.command("select", secondId))
root:remove(second)
root:arrange(viewport)
assert(not layouts.snapshot().selected and not layouts.command("select", secondId))
assert(layouts.command("close", rootId))
local many = {}
for i = 1, 1000 do
  many[i] = Layout.box()
end
local large = Layout.column({ children = many })
large:arrange(viewport)
local summary = layouts.snapshot()
assert(layouts.command("locate", 117))
local lookup = layouts.snapshot()
assert(lookup.request == 117 and lookup.searchLimited and #lookup.catalogue <= 80)
local repeated = lookup.catalogue[4]
assert(layouts.command("select", repeated.id))
assert(not layouts.snapshot().detail.unique)
layouts.command("close", summary.rows[2].id)
assert(#summary.rows == 2)
layouts.command("open", summary.rows[2].id)
local bounded = layouts.snapshot()
assert(bounded.limited and #bounded.rows <= 80)
io.write(inspect.snapshot(), "\n")

large:setVisible(false)
root:setVisible(false)
local layers = {}
for i = 1, 600 do
  layers[i] = Layout.box()
end
local stack = Layout.stack({ children = layers })
stack:arrange(viewport)
local stackId = layouts.snapshot().rows[1].id
assert(pick(22) == stackId - 1, "last child must be in front")
assert(layouts.snapshot().pickLimited)
package.loaded.main.layoutPresentation[layers[599]] = { order = 2 }
assert(pick(22) == stackId - 2, "explicit order overrides sibling order")
layouts.reset()
stack:setVisible(false)

local screens = {}
for i = 1, 16 do
  screens[i] = Layout.box()
  screens[i]:arrange(viewport)
  screens[i]:setVisible(false)
  screens[i]:arrange(viewport)
end
local current = Layout.box()
current:arrange(viewport)
local currentId = layouts.snapshot().rows[1].id
assert(pick(22) == currentId)
for _, screen in ipairs(screens) do
  screen:setVisible(true)
  screen:arrange(viewport)
end
assert(layouts.snapshot().limited)
screens[16]:setVisible(false)
assert(not layouts.snapshot().limited)
screens[16]:setVisible(true)
screens[16]:arrange(viewport)
assert(layouts.snapshot().limited)
current:setVisible(false)
local restored = layouts.snapshot()
assert(#restored.rows == 16 and not restored.limited)
current:setVisible(true)
current:arrange(viewport)
assert(layouts.snapshot().limited)
screens[1] = nil
collectgarbage()
collectgarbage()
assert(not layouts.snapshot().limited and layouts.command("select", currentId))

local function checkSizes()
  local fill = Layout.box({ height = 40 })
  fill:setContentSize(200, 50)
  assert(not fill:arrange(Layout.rect(0, 0, 100, 156)))
  local fact = fill:describe()
  assert(fact.width.required == 200 and fact.width.shortfall == 100)
  assert(fact.height.assigned == 40 and fact.height.shortfall == 10 and fact.height.limit == "fixed")
  local sibling = Layout.box({ width = Layout.fill(2) })
  local group = Layout.row({ children = { fill, sibling } })
  assert(not group:arrange(Layout.rect(0, 0, 300, 156)))
  assert(fill:describe().width.limit == "share" and sibling.bounds.width == 200)
  local inventory = Layout.grid({ count = 10000, cellWidth = 40, cellHeight = 40 })
  local footer = Layout.box({ height = 20 })
  footer:setContentSize(5, 30)
  local panel = Layout.column({ children = { inventory, footer } })
  assert(not panel:arrange(Layout.rect(0, 0, 80, 100)))
  assert(inventory:scrollLimit() > 0 and #inventory.children == 0)
  assert(footer:describe().height.shortfall == 10)
  assert(not panel:arrange(Layout.rect(0, 0, 30, 100)))
  assert(inventory:describe().width.shortfall == 10)
end
checkSizes()
