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

print("Scope checks passed")
