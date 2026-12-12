local function bad<T>(values: Readonly<{ T }>): T
  return values[1]
end
local items: { { value: number } } = { { value = 1 } }
local x = bad(items)
x.value = 3
local function bad2<T>(value: Readonly<T>): T
  return value
end
local y = bad2(items[1])
y.value = 9
