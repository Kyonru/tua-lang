--!strict
local scanner = ShaderScan.new()
scanner.on_compiled = function(name, path, replacement, previous)
  local wrong: number = name
  replacement:send("time", 1)
  previous:release()
end
scanner.on_compiled = function(name: number)
  print(name)
end
scanner.on_compiled = nil
return scanner
