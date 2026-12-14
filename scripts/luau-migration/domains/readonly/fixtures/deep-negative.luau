type Item = { score: number, meta: { label: string } }
local source: { Item } = { { score = 1, meta = { label = "A" } } }
local view: Readonly<{ Item }> = source
local function identity<T>(value: T): T
  return value
end
local inferred = identity(view)
inferred[1] = source[1]
inferred[1]["score"] = 9
inferred[1].score += 1
local insert = table.insert
insert(view, source[1])
table.remove(view, 1)
table.sort(view, function(a, b)
  return a.score < b.score
end)
table.clear(view)
table.move(view, 1, 2, 1)
rawset(view, 1, source[1])
local iterator, state = ipairs(view)
state[1] = source[1]
local _, item = next(view)
item.meta.label = "bad"
local function mutate(values: { number })
  values[1] = 1
end
local numbers: { number } = { 1 }
local readonlyNumbers: Readonly<{ number }> = numbers
mutate(readonlyNumbers)
