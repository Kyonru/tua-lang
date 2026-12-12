local Factory = require("factory")
local rows = Factory.read()
rows[1].payload.score = 9
rows[1] = { kind = "flat", payload = { score = 1 } }
local mutable: { Factory.Item } = rows
