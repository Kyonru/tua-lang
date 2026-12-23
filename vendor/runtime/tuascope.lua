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

-- Lua errors may be arbitrary objects, including ones with a broken __tostring.
local function describeError(value)
  local ok, text = pcall(tostring, value)
  if ok and type(text) == "string" then
    return text
  end
  return "<unprintable " .. type(value) .. " error>"
end

-- Each factory owns a fresh child. Only a completed, live instance escapes.
function Scope:spawn(factory)
  assert(type(factory) == "function", "expected a spawn function")
  local child = self:child()
  local ok, instance = pcall(factory, child)
  if ok and instance ~= nil and not child.closed then
    return instance
  end

  local reason = instance
  if ok then
    reason = child.closed and "spawn cancelled" or "spawn must return an instance"
  end
  local cleaned, failure = pcall(child.close, child)
  if not cleaned then
    error(describeError(reason) .. "\nrollback: " .. describeError(failure), 0)
  end
  error(reason, 0)
end

-- Drain either a stack of cleanup functions or a batch sharing one disposer.
local function drain(entries, dispose)
  local errors
  for index = #entries, 1, -1 do
    local entry = entries[index]
    entries[index] = nil
    local ok, message
    if dispose then
      ok, message = pcall(dispose, entry)
    else
      ok, message = pcall(entry)
    end
    if not ok then
      errors = errors or {}
      errors[#errors + 1] = describeError(message)
    end
  end
  if errors then
    error(table.concat(errors, "\n"), 0)
  end
end

-- A batch pays for one child and one cleanup. Keep ownership separate from
-- the public list so sorting or filtering it never changes what gets released.
function Scope:spawnBatch(placements, create, dispose)
  assert(type(placements) == "table", "expected a placement array")
  assert(type(create) == "function", "expected a spawn function")
  assert(type(dispose) == "function", "expected a batch cleanup function")
  return self:spawn(function(life)
    local owned, items = {}, {}
    life:defer(function()
      drain(owned, dispose)
    end)
    for i, placement in ipairs(placements) do
      local item = create(placement)
      if item == nil then
        error("batch factory must return an instance at index " .. i)
      end
      if life.closed then
        -- The parent closed during create, after draining earlier entries.
        dispose(item)
        error("spawn cancelled")
      end
      owned[i], items[i] = item, item
    end
    return { life = life, items = items }
  end)
end

-- Every cleanup runs even when an earlier one fails.
function Scope:close()
  if self.closed then
    return
  end
  self.closed = true
  detach(self)
  drain(self.cleanups)
end

return {
  new = new,
}
