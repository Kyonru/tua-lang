---@param value number
---@param min number
---@param max number
---@return number
local function clamp(value, min, max)
  if value < min then
    return min
  end
  if value > max then
    return max
  end
  return value
end

---@param label string
---@param value unknown
---@return string
local function describe(label, value)
  return label .. ": " .. tostring(value)
end

return { clamp = clamp, describe = describe }
