--!strict
local scanner = require("scanner")
local alias = scanner
alias["on_compiled"] = function(name, path, replacement, previous)
  print(name .. path)
  replacement:send("time", 1)
  if previous then
    previous:release()
  end
end
return scanner
