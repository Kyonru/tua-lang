--!strict
local function make()
  return {
    on_compiled = function(value: number): number
      return value
    end,
  }
end
local scanner = make()
scanner.on_compiled = function(name)
  return name + 1
end
local n: number = scanner.on_compiled(3)
return n
