-- café: lowering must preserve UTF-8 and authored comments.
local function mark(log, name, result)
  log[#log + 1] = name
  return result
end

local log = {}
local result = (( mark(log, "first", false) ) and { ( 0
  ) } or (( mark(log, "second", true) ) and { ( false -- branch note
  ) } or (( mark(log, "third", true) ) and { ( 2
  ) } or { ( 3) })))[1]

assert(result == false)
assert(table.concat(log, ",") == "first,second")
print("source-backed fallback passed")
