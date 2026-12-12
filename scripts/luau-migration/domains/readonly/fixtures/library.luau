local source: { number } = { 1, 2 }
local view: Readonly<{ number }> = source
local destination: { number } = { 0 }
local result = table.move(view, 1, 2, 1, destination)
result[1] = 3
local text: string = table.concat(view, ",")
local value: number? = rawget(view, 1)
assert(value == 1)
local nested: { { score: number } } = { { score = 4 } }
local borrowed: Readonly<{ { score: number } }> = nested
local first = unpack(borrowed)
local score: number = first.score
local record: Readonly<{ row: { score: number } }> = { row = nested[1] }
local row = rawget(record, "row")
assert(row ~= nil)
local other: number = row.score
assert(text == "1,2" and score == 4 and other == 4)
return result
