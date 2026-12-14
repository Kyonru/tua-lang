-- ordinary Lua input; no rewrite of this runtime source
---@return number
local function measure()
  return 1
end
return { measure = measure }
