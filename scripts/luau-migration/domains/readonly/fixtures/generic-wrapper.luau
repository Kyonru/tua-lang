local function identity<U>(item: U): U
  return item
end
local function borrow<T>(value: T): Readonly<T>
  return identity(value)
end
local function forward<T>(value: Readonly<T>): Readonly<T>
  return identity(value)
end
local owned = { value = 1, nested = { name = "game" } }
local value = forward(borrow(owned))
local n: number = value.value
local name: string = value.nested.name
owned.nested.name = "updated"
local mutable = identity(owned)
mutable.nested.name = "normal"
assert(rawequal(value, owned))
assert(rawequal(value.nested, owned.nested))
assert(n == 1 and name == "game" and value.nested.name == "normal")
