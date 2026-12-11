type Item = { score: number, nested: { number } }
local source: { Item } = { { score = 1, nested = { 1 } } }
local view: Readonly<{ Item }> = source
local function identity<T>(value: T): T
  return value
end
local inferred = identity(view)
local count: number = inferred[1].nested[1]
for i, item in ipairs(inferred) do
  local n: number = item.score
  count += i + n
end
for key, item in pairs(inferred) do
  local n: number = item.score
  count += key + n
end
local _, item = next(inferred)
local n: number = item.score
local record: Readonly<{ a: Item, b: Item }> = { a = source[1], b = source[1] }
for key, item in pairs(record) do
  local score: number = item.score
end
local dynamic: any = view
table.insert(dynamic, source[1])
source[1].score = 9
return view
