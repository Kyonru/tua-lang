local function first<T>(values: Readonly<{ T }>): Readonly<T>
  return values[1]
end
local items: { { value: number } } = { { value = 1 } }
local item = first(items)
type View = Readonly<{ { value: number } }>
local alias: View = items
local aliasItem = first(alias)
local aliasValue: number = aliasItem.value
local value: number = item.value
item.value = 3
