-- Run from the checkout root with Lua or LuaJIT. No graphics host required.
package.path = "vendor/runtime/?.lua;" .. package.path
local Layout = require("tualayout")
local clock = os.clock
local samples = 51
local warmup = 200

-- A column of equally tall toolbars, each with a portrait, name and coin label.
-- All approaches retain their outputs and skip work when their inputs permit it.
local function build(mode, count)
  local rows = {}
  local root = mode == "tree" and Layout.column() or nil
  for i = 1, count do
    local row = { coins = 100 }
    if root then
      local portrait = Layout.box({ width = 64 })
      local name = Layout.box()
      local label = Layout.box({ width = Layout.fit })
      label:setContentSize(100, 20)
      root:insert(Layout.row({ height = 32, gap = 12, children = { portrait, name, label } }))
      row.label = label
      row.portrait, row.name, row.amount = portrait.bounds, name.bounds, label.bounds
    else
      row.portrait = Layout.rect(0, 0, 0, 0)
      row.name = Layout.rect(0, 0, 0, 0)
      row.amount = Layout.rect(0, 0, 0, 0)
    end
    rows[i] = row
  end

  local viewport = Layout.rect(0, 0, 800, count * 32)
  local area = Layout.rect(0, 0, 0, 0)
  local function position(i)
    local row = rows[i]
    local width, y = viewport.width, (i - 1) * 32
    if mode == "manual" then
      local a, b, c = row.portrait, row.name, row.amount
      a.x, a.y, a.width, a.height = 0, y, 64, 32
      b.x, b.y, b.width, b.height = 76, y, width - 88 - row.coins, 32
      c.x, c.y, c.width, c.height = width - row.coins, y, row.coins, 32
    else
      Layout.rect(0, y, width, 32, area)
      area:split("x", 64, 12, row.portrait, area)
      area:split("x", area.width - 12 - row.coins, 12, row.name, row.amount)
    end
  end
  local previousWidth
  local function update(width, coins, stats)
    local changed = rows[1].coins ~= coins
    rows[1].coins = coins
    Layout.rect(0, 0, width, count * 32, viewport)
    if root then
      if changed then
        rows[1].label:setContentSize(coins, 20)
      end
      assert(root:arrange(viewport, stats))
    elseif previousWidth ~= width then
      for i = 1, count do
        position(i)
      end
    elseif changed then
      position(1)
    end
    previousWidth = width
    return rows[1].name.width
  end
  local function verify()
    for i, row in ipairs(rows) do
      local y = (i - 1) * 32
      local function check(rect, x, w)
        assert(rect.x == x and rect.y == y and rect.width == w and rect.height == 32)
      end
      check(row.portrait, 0, 64)
      check(row.name, 76, viewport.width - 88 - row.coins)
      check(row.amount, viewport.width - row.coins, row.coins)
    end
  end
  return update, verify
end

local function percentile(times, fraction)
  table.sort(times)
  return times[math.ceil(#times * fraction)]
end

local function profile(mode, count, batch)
  local construction, first = {}, {}
  for i = 1, samples do
    collectgarbage("collect")
    local start = clock()
    local step = build(mode, count)
    local built = clock()
    assert(step(800, 100) == 612)
    construction[i] = (built - start) * 1e6
    first[i] = (clock() - built) * 1e6
  end
  collectgarbage("collect")
  local base = collectgarbage("count")
  local step, verify = build(mode, count)
  step(800, 100)
  collectgarbage("collect")
  local retained = collectgarbage("count") - base
  print(
    ("%s %d rows | build %.2f/%.2f us | first %.2f/%.2f us | retained %.1f KiB"):format(
      mode,
      count,
      percentile(construction, 0.5),
      percentile(construction, 0.95),
      percentile(first, 0.5),
      percentile(first, 0.95),
      retained
    )
  )
  for _, kind in ipairs({ "unchanged", "label", "resize" }) do
    local deltaW = kind == "resize" and 160 or 0
    local deltaC = kind == "label" and 40 or 0
    local function run(n)
      local sum = 0
      for i = 1, n do
        local t = i % 2
        sum = sum + step(800 + t * deltaW, 100 + t * deltaC)
      end
      assert(sum == (612 + (deltaW - deltaC) / 2) * n)
    end
    -- Keep the caller interpreted so the JIT cannot hoist a whole cache
    -- hit out of a tight repeated loop. Leave the functions under test hot.
    if jit then
      jit.off(run)
    end
    run(warmup)
    local stats = {}
    step(800 + deltaW, 100 + deltaC, stats)
    verify()
    step(800, 100)
    verify()
    local times = {}
    for i = 1, samples do
      local start = clock()
      run(batch)
      times[i] = (clock() - start) * 1e6 / batch
    end
    collectgarbage("collect")
    collectgarbage("stop")
    local before = collectgarbage("count")
    run(batch)
    local bytes = (collectgarbage("count") - before) * 1024 / batch
    collectgarbage("restart")
    local counters = ""
    if stats.visited then
      counters = (" | visited/measured/arranged %d/%d/%d"):format(
        stats.visited,
        stats.measured,
        stats.arranged
      )
    end
    print(
      ("  %-10s %8.3f/%8.3f us | %.2f B/update%s"):format(
        kind,
        percentile(times, 0.5),
        percentile(times, 0.95),
        bytes,
        counters
      )
    )
  end
end

print(
  jit and jit.version or _VERSION,
  jit and jit.status() and "JIT on" or "interpreter",
  samples .. " batches, median/p95 CPU time"
)
for _, mode in ipairs({ "manual", "direct", "tree" }) do
  profile(mode, 4, 1000)
  profile(mode, 256, 200)
end
