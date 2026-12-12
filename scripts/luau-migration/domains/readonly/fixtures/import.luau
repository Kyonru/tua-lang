local Factory = require("factory")
local rows = Factory.read()
local item = rows[1]
local kind: "flat" | "multiply" = item.kind
local before: number = item.payload.score
Factory.change()
assert(rows[1].payload.score == 4)
for _, row in ipairs(rows) do
  local score: number = row.payload.score
end
return before
