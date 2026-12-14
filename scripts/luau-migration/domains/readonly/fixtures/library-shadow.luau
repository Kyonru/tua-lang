local numbers: { number } = { 1, 2 }
local ownedText: string = table.concat(numbers, ",")
local ownedFirst: number = unpack(numbers)
local copied = table.move(numbers, 1, 2, 1, { 0 })
copied[1] = 9
local source: { { score: number } } = { { score = 4 } }
local view: Readonly<{ { score: number } }> = source
local read = rawget
local value = read(view, 1)
assert(value ~= nil)
local score: number = value.score

-- Lexically unrelated names never select the trusted stock reader hook.
local rawget = function(value: string, key: number): string
  return value .. key
end
local ordinary = rawget("item", 1)
assert(ordinary == "item1" and ownedText == "1,2" and ownedFirst == 1 and score == 4)
