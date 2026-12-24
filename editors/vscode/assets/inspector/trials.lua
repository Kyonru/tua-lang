-- Temporary property changes belong to one selection. Keep the exact original
-- arguments per setter so game writes can reclaim just the group they own.
local records, nodes, changed = ...
local trial
local M = {}
local setters = {
  width = "setWidth",
  height = "setHeight",
  padding = "setPadding",
  gap = "setGap",
}
local groups = {
  width = "width", fillWidth = "width", fitWidth = "width",
  minWidth = "width", maxWidth = "width", uncapWidth = "width",
  height = "height", fillHeight = "height", fitHeight = "height",
  minHeight = "height", maxHeight = "height", uncapHeight = "height",
  padding = "padding", left = "padding", right = "padding", top = "padding", bottom = "padding",
  gap = "gap",
}
local gaps = { row = true, column = true, wrap = true, grid = true }

local function reclaim(group)
  trial.before[group] = nil
  if not next(trial.before) then
    trial = nil
  end
end

local function gameSetter(method, group)
  return function(node, ...)
    local record = records[node]
    record[method](node, ...)
    if trial and trial.id == record.id then
      if group then
        reclaim(group)
      else
        reclaim("width")
        if trial then
          reclaim("height")
        end
      end
      changed()
    end
  end
end

local wrappers = { setConstraints = gameSetter("setConstraints") }
for group, method in pairs(setters) do
  wrappers[method] = gameSetter(method, group)
end

function M.wrap(node, record)
  for name, wrapper in pairs(wrappers) do
    if type(node[name]) == "function" then
      record[name] = node[name]
      node[name] = wrapper
    end
  end
end

local function read(node, group)
  if group == "padding" then
    return { left = node.left, right = node.right, top = node.top, bottom = node.bottom }
  elseif group == "gap" then
    return { value = node.gap }
  end
  local width = group == "width"
  local low = width and node.minWidth or node.minHeight
  local high = width and node.maxWidth or node.maxHeight
  local weight = width and node.weightX or node.weightY
  return {
    mode = weight > 0 and "fill" or low == high and "fixed" or "fit",
    minimum = low,
    maximum = high < math.huge and high or nil,
    weight = weight,
    assigned = node.bounds[group],
  }
end

local function write(node, group, data)
  local setter = records[node][setters[group]]
  if group == "padding" then
    setter(node, data)
  elseif group == "gap" then
    setter(node, data.value)
  else
    local size = data.mode == "fill" and { weight = data.weight }
      or data.mode == "fit" and "fit" or data.minimum
    setter(node, size, data.minimum, data.maximum)
  end
end

local function equal(a, b)
  for key, value in pairs(a) do
    if key ~= "assigned" and b[key] ~= value then
      return false
    end
  end
  return a.maximum == b.maximum
end

function M.restore()
  if not trial then
    return
  end
  local node, before = nodes[trial.id], trial.before
  trial = nil
  if node then
    for group, data in pairs(before) do
      write(node, group, data)
    end
    return node
  end
end

function M.current()
  return trial
end

function M.edit(node, id, field, value, stamp)
  local group = groups[field]
  if not group or not records[node][setters[group]] or (group == "gap" and not gaps[node.kind])
    or type(value) ~= "number" or value < 0 or value > 65535 or value % 1 ~= 0 then
    return false
  end
  local data = read(node, group)
  local original = read(node, group)
  if group == "padding" then
    if field == group then
      data.left, data.right, data.top, data.bottom = value, value, value, value
    else
      data[field] = value
    end
  elseif group == "gap" then
    data.value = value
  elseif field == group then
    data.mode, data.minimum, data.maximum = "fixed", value, value
  elseif field:match("^fit") or field:match("^fill") then
    if data.mode == "fixed" then
      data.minimum, data.maximum = 0, nil
    end
    data.mode = field:match("^fit") and "fit" or "fill"
    data.weight = value
  elseif data.mode == "fixed" then
    return false
  elseif field:match("^min") then
    data.minimum = value
  elseif field:match("^max") then
    data.maximum = value
  else
    data.maximum = nil
  end
  if not pcall(write, node, group, data) then
    return false
  end
  if not trial then
    trial = { id = id, before = {}, main = package.loaded.main, stamp = stamp() }
  end
  trial.before[group] = trial.before[group] or original
  if equal(trial.before[group], read(node, group)) then
    reclaim(group)
  end
  return true
end

return M
