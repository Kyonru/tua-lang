---Cleanup scopes: each registered cleanup runs once, last added first.
local Scope = {}
Scope.__index = Scope

local function new()
  return setmetatable({ cleanups = {}, closed = false }, Scope)
end

function Scope:defer(cleanup)
  assert(not self.closed, "scope is closed")
  assert(type(cleanup) == "function", "expected a cleanup function")
  local cleanups = self.cleanups
  cleanups[#cleanups + 1] = cleanup
end

function Scope:isClosed()
  return self.closed
end

-- The parent closes the child. A child closed first leaves the parent's list,
-- so a long-lived parent does not keep finished children.
function Scope:child()
  assert(not self.closed, "scope is closed")
  local child = new()
  local function closeChild()
    child:close()
  end
  child.parent = self
  child.entry = closeChild
  local cleanups = self.cleanups
  cleanups[#cleanups + 1] = closeChild
  return child
end

local function detach(scope)
  local parent, entry = scope.parent, scope.entry
  scope.parent, scope.entry = nil, nil
  if parent == nil or parent.closed then
    return
  end
  local cleanups = parent.cleanups
  for index = #cleanups, 1, -1 do
    if cleanups[index] == entry then
      table.remove(cleanups, index)
      return
    end
  end
end

-- Every cleanup runs even when an earlier one fails. The errors are reported
-- together after the last cleanup.
function Scope:close()
  if self.closed then
    return
  end
  self.closed = true
  detach(self)
  local cleanups = self.cleanups
  local errors
  for index = #cleanups, 1, -1 do
    local cleanup = cleanups[index]
    cleanups[index] = nil
    local ok, message = pcall(cleanup)
    if not ok then
      errors = errors or {}
      errors[#errors + 1] = tostring(message)
    end
  end
  if errors then
    error(table.concat(errors, "\n"), 0)
  end
end

return {
  new = new,
}
