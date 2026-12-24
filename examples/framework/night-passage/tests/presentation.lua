-- Run from the repository root after building Night Passage. Screens is
-- supplied by the test host. The standalone example has no screen stack.
package.path = "examples/framework/night-passage/build/?.lua;vendor/runtime/?.lua;" .. package.path
local Layout = require("tualayout")
local Screens = require("tuascreens")
local Presentation = require("presentation")

local function near(actual, expected)
  assert(math.abs(actual - expected) < 1e-7, tostring(actual) .. " expected " .. tostring(expected))
end

local function exercise(hz)
  local dt = 1 / hz
  local order = { 1, 2, 3 }
  local wheel = Layout.arc({ count = 6, radius = 100 })
  local hand = Layout.fan({
    count = 3,
    itemWidth = 80,
    itemHeight = 120,
    lift = 28,
    spread = 24,
    height = 180,
  })
  local root = Layout.column({ children = { wheel, hand } })
  local area = Layout.rect(0, 0, 800, 500)
  local stats = {}
  local stack = Screens.new()
  local view
  local scene = {
    enter = function(visit)
      view = Presentation.new(hand, wheel, order)
      assert(root:arrange(area))
      view.resize()
      visit:defer(view.dispose)
    end,
    update = function(seconds)
      view.update(seconds)
    end,
  }
  local function wheelCenter()
    local x, y = wheel.bounds:center()
    local dx, dy = view.offset()
    return x + dx, y + dy
  end
  local function resize(w, h)
    local x, y, angle = view.pose(2)
    local cx, cy = wheelCenter()
    assert(root:arrange(Layout.rect(0, 0, w, h, area)))
    view.resize()
    view.update(0)
    local px, py, a = view.pose(2)
    local wx, wy = wheelCenter()
    near(px, x)
    near(py, y)
    near(a, angle)
    near(wx, cx)
    near(wy, cy)
  end

  stack:switch(scene)
  stack:update(0)
  resize(480, 400)
  local half = math.floor(hz / 10)
  for i = 1, half do
    stack:update(dt)
    assert(root:arrange(area, stats))
    assert(stats.arranged == 0 and stats.measured == 0)
  end
  near(wheelCenter(), 240 + 160 * (1 - half * dt / 0.2) ^ 2)
  resize(800, 500)
  local before = wheelCenter()
  stack:update(dt)
  assert(wheelCenter() > before and wheelCenter() < 400)
  for i = 1, hz do
    stack:update(dt)
  end
  near(wheelCenter(), 400)
  near(view.pose(2), 400)

  -- A held card stays under the pointer. Redirect it just after release.
  view.drag(1, 315, 177)
  view.retarget()
  view.update(dt, 1)
  near(view.pose(1), 315)
  view.retarget()
  stack:update(dt)
  local x, y, angle = view.pose(1)
  assert(x > 315 and y > 177)
  order[1], order[2] = order[2], order[1]
  hand:setFocus(2)
  assert(root:arrange(area))
  view.retarget()
  local px, py, a = view.pose(2)
  near(px, x)
  near(py, y)
  near(a, angle)

  -- Close during both animations. A stale tick cannot move the old visit.
  resize(540, 450)
  stack:update(dt)
  local old = view
  local frozen = old.pose(2)
  local dx = old.offset()
  assert(dx > 0 and frozen ~= hand:pose(2))
  stack:close()
  old.update(1)
  near(old.pose(2), frozen)
  near(old.offset(), dx)
  stack = Screens.new()
  stack:switch(scene)
  assert(old ~= view)
  near(view.offset(), 0)
  near(view.pose(2), hand:pose(2))
  stack:close()
end

for _, hz in ipairs({ 30, 60, 120, 144 }) do
  exercise(hz)
end
print("PRESENTATION_OK retarget, reuse, reorder, teardown and re-entry at 30/60/120/144 Hz")
