--!strict
local scanner = ShaderScan.new()
scanner.on_compiled = function(name, path, replacement, previous)
  local text = name .. path
  replacement:send("time", 1)
  if previous then
    previous:release()
  end
  print(text)
end
return scanner
