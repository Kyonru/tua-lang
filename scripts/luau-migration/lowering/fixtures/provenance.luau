-- café: lowering must preserve UTF-8 and authored comments.
local function mark(log, name, result)
  log[#log + 1] = name
  return result
end

local log = {}
local result = if mark(log, "first", false) then 0
  elseif mark(log, "second", true) then false -- branch note
  elseif mark(log, "third", true) then 2
  else 3

assert(result == false)
assert(table.concat(log, ",") == "first,second")
print("source-backed fallback passed")
