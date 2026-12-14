local source: { { score: number } } = { { score = 4 } }
local view: Readonly<{ { score: number } }> = source
local destination: { { score: number } } = { { score = 0 } }
table.move(view, 1, 1, 1, destination)
table.move(view, 1, 1, 1)
table.concat(view, ",")
local item = unpack(view)
item.score = 9
local read = rawget(view, 1)
assert(read)
read.score = 3
local numbers: { number } = { 1 }
local readonlyNumbers: Readonly<{ number }> = numbers
local text = table.concat(readonlyNumbers, false)
local wrong = rawget(readonlyNumbers, "not a number")
