local Scope = require("tuascope")

-- Cleanups run once, last added first. A child closes with its parent.
local order = {}
local scope = Scope.new()
scope:defer(function()
  order[#order + 1] = "first"
end)
local child = scope:child()
child:defer(function()
  order[#order + 1] = "child"
end)
local grandchild = child:child()
grandchild:defer(function()
  order[#order + 1] = "grandchild"
end)
scope:defer(function()
  order[#order + 1] = "last"
  return true, "values are ignored"
end)
assert(not scope:isClosed() and not child:isClosed())
scope:close()
scope:close()
assert(table.concat(order, ",") == "last,grandchild,child,first", table.concat(order, ","))
assert(scope:isClosed() and child:isClosed() and grandchild:isClosed())

-- A closed scope refuses new work, and a cleanup must be a function.
local ok, message = pcall(scope.defer, scope, function() end)
assert(not ok and message:find("scope is closed", 1, true), message)
ok, message = pcall(scope.child, scope)
assert(not ok and message:find("scope is closed", 1, true), message)
local open = Scope.new()
ok, message = pcall(open.defer, open, 42)
assert(not ok and message:find("expected a cleanup function", 1, true), message)
open:close()

-- A failing cleanup does not stop the others. Every error is reported once,
-- after the last cleanup, newest first.
local ran = {}
local failing = Scope.new()
failing:defer(function()
  ran[#ran + 1] = "a"
end)
failing:defer(function()
  error("first failure")
end)
failing:defer(function()
  ran[#ran + 1] = "b"
end)
failing:defer(function()
  error("second failure")
end)
ok, message = pcall(failing.close, failing)
assert(not ok and failing:isClosed())
assert(table.concat(ran, ",") == "b,a", table.concat(ran, ","))
local second = message:find("second failure", 1, true)
local first = message:find("first failure", 1, true)
assert(second and first and second < first, message)
assert(pcall(failing.close, failing), "a failed scope closes only once")

-- A child's errors reach the parent's close, and the parent still finishes.
local parentRan = false
local parent = Scope.new()
parent:defer(function()
  parentRan = true
end)
parent:child():defer(function()
  error("child failure")
end)
ok, message = pcall(parent.close, parent)
assert(not ok and message:find("child failure", 1, true) and parentRan, message)

-- A cleanup cannot add to the scope that is closing, and closing it again
-- from inside does nothing.
local nested = Scope.new()
local after = false
nested:defer(function()
  after = true
end)
nested:defer(function()
  nested:close()
  nested:defer(function() end)
end)
ok, message = pcall(nested.close, nested)
assert(not ok and message:find("scope is closed", 1, true) and after, message)

-- A child closed early runs its cleanups once and leaves its parent, so a
-- long-lived parent does not keep finished children.
local owner = Scope.new()
local closes = 0
local children = setmetatable({}, { __mode = "k" })
for _ = 1, 100 do
  local visit = owner:child()
  children[visit] = true
  visit:defer(function()
    closes = closes + 1
  end)
  visit:close()
  visit:close()
end
collectgarbage()
collectgarbage()
assert(next(children) == nil, "closed children are still held")
assert(closes == 100)
local kept = owner:child()
kept:defer(function()
  closes = closes + 1
end)
owner:close()
assert(closes == 101 and kept:isClosed())


-- A failed spawn owns only its child. Preserve both causes if rollback fails.
local level = Scope.new()
local unwound = {}
local function fail(life)
  life:defer(function()
    table.insert(unwound, "body")
  end)
  life:defer(function()
    table.insert(unwound, "handler")
    error("teardown failed")
  end)
  error("factory failed")
end
ok, message = pcall(level.spawn, level, fail)
assert(not ok and message:find("factory failed") and message:find("teardown failed"))
assert(table.concat(unwound, ",") == "handler,body")
assert(not level:isClosed() and #level.cleanups == 0)

local broken = setmetatable({}, {
  __tostring = function()
    error("conversion failed")
  end,
})
local cleaned = 0
ok, message = pcall(level.spawn, level, function(life)
  life:defer(function()
    cleaned = cleaned + 1
    error("last cleanup")
  end)
  life:defer(function()
    error(broken)
  end)
  error(broken)
end)
assert(not ok and cleaned == 1 and #level.cleanups == 0)
assert(message:find("<unprintable table error>\nrollback: <unprintable table error>", 1, true))
assert(message:find("last cleanup", 1, true))
ok, message = pcall(level.spawn, level, function()
  error(broken)
end)
assert(not ok and message == broken)

local batches = Scope.new()
local released = {}
local function release(item)
  table.insert(released, item.id)
end
local function make(id)
  return { id = id }
end
local batch = batches:spawnBatch({ 1, 2, 3 }, make, release)
assert(#batches.cleanups == 1 and #batch.items == 3)
table.remove(batch.items, 1)
batch.life:close()
batch.life:close()
assert(table.concat(released, ",") == "3,2,1" and #batches.cleanups == 0)
for _, mode in ipairs({ "error", "nil" }) do
  released = {}
  ok, message = pcall(batches.spawnBatch, batches, { 1, 2, 3, 4 }, function(id)
    if id == 3 then
      if mode == "nil" then
        return nil
      end
      error("failed item")
    end
    return make(id)
  end, function(item)
    release(item)
    if item.id == 2 then
      error(broken)
    end
  end)
  assert(not ok and message:find(mode == "nil" and "index 3" or "failed item"))
  assert(message:find("unprintable") and table.concat(released, ",") == "2,1")
  assert(#batches.cleanups == 0)
end
released = {}
ok, message = pcall(batches.spawnBatch, batches, { 1, 2, 3 }, function(id)
  if id == 2 then
    batches:close()
  end
  return make(id)
end, release)
assert(not ok and message:find("cancelled") and table.concat(released, ",") == "1,2")

for _, cancel in ipairs({ true, false }) do
  local released = 0
  ok, message = pcall(level.spawn, level, function(life)
    life:defer(function()
      released = released + 1
    end)
    if cancel then
      life:close()
      return {}
    end
    return nil
  end)
  assert(not ok and released == 1 and #level.cleanups == 0)
end
local live = level:spawn(function(life)
  return { life = life }
end)
assert(not live.life:isClosed())
ok, message = pcall(level.spawn, level, function()
  level:close()
  return {}
end)
assert(not ok and message:find("cancelled") and live.life:isClosed())
assert(not pcall(level.spawn, level, function() return {} end))
print("Scope checks passed")
