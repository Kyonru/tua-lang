local function identity<U>(item: U): U
  return item
end
local function borrow<T>(value: T): Readonly<T>
  return identity(value)
end
local function forward<T>(value: Readonly<T>): Readonly<T>
  return identity(value)
end
return { borrow = borrow, forward = forward }
