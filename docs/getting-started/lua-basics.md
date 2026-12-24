---
icon: lucide/book-open
---

# Lua Basics For Tua

Lua's runtime rules also apply to Luau code compiled by Tua. Try these examples
in a [new Tua project](quickstart.md). The `.tua` and `.luau` files can use the
Luau annotations shown here. The built files run as ordinary Lua.

## Values And Locals

Use `local` for variables and functions that belong to the current scope.
Assigning an undeclared name writes a global, which can make dependencies hard
to see. Use explicit modules to share code.

```luau
local score = 0
local name = "Mina"
local active = true
local selected: string | nil = nil

score = score + 10
selected = name
```

`nil` represents absence. Only `false` and `nil` are false in a condition;
`0` and `""` are true. `and` and `or` return operands, not necessarily booleans.
For example, `value or fallback` replaces both `nil` and `false`. If `false`
is a meaningful value, check `value == nil` explicitly.

Luau infers a type from a known initializer. Use an annotation when a
variable starts as `nil` but will later hold a value, or when an empty table
needs an element type. See [Inference And Assignment](../luau-and-lua/typing.md#inference-and-assignment).

## Tables, Arrays, And Dictionaries

Lua uses tables for records, sequences, and dictionaries:

```luau
local player = { name = "Mina", health = 100 }
local names: { string } = { "Mina", "Rin" }
local scores: { [string]: number } = { Mina = 10, Rin = 20 }

print(player.name, names[1], scores["Rin"])
table.insert(names, "Sol")
```

Sequence indexing starts at **1**. Use `#names` for a contiguous sequence's
length; it is not a dictionary entry count. Avoid holes in a sequence: `#`
is not a reliable count of elements when keys are missing, and `ipairs` stops
at the first absent element. For vectors, use `vector.length`, not `#vector`.

`player.name` is shorthand for `player["name"]`. Reading a missing key returns
`nil`; assigning `nil` to a key removes it. Types do not add runtime bounds or
missing-key checks, so validate external keys and indices yourself.

Assignment shares a table reference; it does not copy its fields:

```luau
local original = { score = 1 }
local same = original
same.score = 2
assert(original.score == 2)
```

Use an explicit copy when you need independent state. Nested tables need their
own copies too. `==` normally compares table identity, not field-by-field equality.

## Control Flow

Lua blocks close with `end`. Numeric `for` loops include their final bound:

```luau
for i = 1, 3 do
  print(i)
end

local names = { "Mina", "Rin" }
for index, name in ipairs(names) do
  if name ~= "" then
    print(index, name)
  end
end

local scores = { Mina = 10, Rin = 20 }
for name, score in pairs(scores) do
  print(name, score)
end
```

Use `ipairs` for a contiguous sequence and `pairs` for table entries. Iteration
with `pairs` has no guaranteed order. `break` exits the loop. Luau's
`continue` skips to the next iteration, and Tua lowers it for stock Lua.
Use a conditional guard in plain Lua files.

## Functions And Multiple Returns

Functions can return several values without creating a table:

```luau
local function dimensions(): (number, number)
  return 320, 180
end

local width, height = dimensions()
local first = dimensions()
assert(width == first and height == 180)
```

A single assignment keeps the first return. A final function call in an
assignment, argument list, or table constructor can expand to multiple values;
a call in another position contributes one value. Parenthesizing the call also
reduces it to one value. Missing assignment values become `nil`.

Functions are values and can capture locals. A captured local remains available
after its declaring function returns. See [Function Types](../luau-and-lua/typing.md#function-types)
to describe callbacks.

## Dot And Colon Calls

`object:method(value)` passes `object` as the first argument, conventionally
named `self`. `object.method(value)` does not.

```luau
local text = love.graphics.newText(love.graphics.getFont(), "Hello")
local width = text:getWidth()
```

Use colon calls for LÖVE object methods and for methods that take a receiver.
Module functions such as `love.graphics.print(...)` generally use dots. Keep
the receiver when passing a method as a callback:

```luau
local measure = function(): number
  return text:getWidth()
end
```

## Common Syntax Differences

| Intent | Syntax | Where to use it |
| --- | --- | --- |
| Not equal | `a ~= b` | Lua and Luau |
| Logical operators | `and`, `or`, `not` | Lua and Luau |
| Join strings | `"Score: " .. tostring(score)` | Lua and Luau |
| Optional value type | `string \| nil` | Luau annotation |
| Optional record field | `{ nickname: string? }` | Luau annotation |
| Array type | `{ number }` | Luau annotation |
| Function type | `(value: number) -> number` | Luau annotation |
| Return a module API | `return { update = update }` | Lua and Luau |
| Import a runtime module | `local Game = require("game")` | Lua and Luau |

Use [ordinary tables and shared methods](../luau-and-lua/classes.md) to model objects.
Luau type aliases and functions can use generic parameters. Use a
`::` type assertion when you have to tell the checker a type it cannot infer.
An assertion erases at build time, so validate external data with runtime
checks. See [Typing](../luau-and-lua/typing.md) for type inference and narrowing.

Continue with [Learn Luau with Tua](learn.md) or [Modules and Imports](../luau-and-lua/modules.md).
