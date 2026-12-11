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
value.value = 2
value.nested.name = "illegal"
local function leak<T>(value: Readonly<T>): T
  return identity(value)
end
local function leakOther<T, U>(value: Readonly<T>, witness: U): U
  return value
end
local function leakOtherIdentity<T, U>(value: Readonly<T>, witness: U): U
  return identity(value)
end
local concreteLeak: typeof(owned) = value
