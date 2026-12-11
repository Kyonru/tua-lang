--!strict
local function source(value: number): number?
  return value
end
local function wrapper(value: number)
  local resolved = source(value)
  if resolved and resolved < 0 then
    return nil
  end
  return resolved
end
local result = wrapper(1)
local expected: number? = result
if result then
  local number: number = result
  print(number)
end
