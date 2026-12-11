--!strict
local function named(name: number)
  print(name + 1)
end
local scanner = ShaderScan.new()
scanner.on_compiled = named
return scanner
