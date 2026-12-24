---
icon: lucide/message-square-text
---

# Comments And Documentation

Use comments to explain intent and documentation comments to describe an API.
Tua also reads supported LuaDoc/LuaCATS annotations in `.tua`, `.luau` and
`.lua` files. Write these annotations in line comments so they stay separate
from runtime code.

## Ordinary Comments

```tua
-- Keep the previous frame's position for interpolation.
local previousX = 0

--[[
The simulation updates at a fixed rate.
Rendering interpolates between simulation steps.
]]
```

`--` comments extend to the end of the line. Lua long comments can span several
lines; use matching `--[=[ ... ]=]` delimiters if the text contains `]]`.
Ordinary comments and TODO notes do not establish types or API documentation.

## Document A Function

Put a contiguous `---` block immediately above the declaration. Avoid a blank
line or an ordinary `--` comment between that block and the declaration.

```tua
--- Clamp incoming damage to the remaining health.
---@param health number Current health before the hit.
---@param amount number Incoming damage.
---@return number Remaining health, never below zero.
local function applyDamage(health: number, amount: number): number
  return math.max(0, health - amount)
end

print(applyDamage(100, 25))
```

The Luau `: number` annotations describe the checked signature. The `---` text
explains behavior, and the `---@param` and `---@return` descriptions enrich
editor documentation. Keep types in comments consistent with the signature.

For plain Lua, the same comments can provide types without native annotations:

```lua
--- Clamp incoming damage to the remaining health.
---@param health number Current health before the hit.
---@param amount number Incoming damage.
---@return number Remaining health, never below zero.
local function applyDamage(health, amount)
  return math.max(0, health - amount)
end
```

A comma-separated return list describes multiple returned values:

```tua
--- Return the panel's logical dimensions.
---@return number, number Width and height in pixels.
local function dimensions(): (number, number)
  return 320, 180
end
```

Native multiple-return signatures use parentheses. The LuaDoc return list does
not. A LuaDoc tuple such as `[number, string]` describes one positional table
value; it is not a multiple-return list. Named return slots and repeated
`---@return` lines are not a substitute for the supported comma-separated list.

## Document a prototype method {#document-a-class-method}

Shared Lua prototype functions use the same documentation comments:

```tua
type HealthData = { value: number }
local Health = {}
Health.__index = Health

--- Apply damage and report whether health is exhausted.
---@param amount number Incoming damage.
---@return boolean Whether health reached zero.
function Health.damage(self: HealthData, amount: number): boolean
  self.value = math.max(0, self.value - amount)
  return self.value == 0
end
```

The actual typed function signature supplies the semantic receiver and
parameter types. Documentation tags supplement rather than replace it.
See [Objects and prototypes](classes.md) and the
[runnable example](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/comments.tua).

## Choose The Right Annotation

| Need | Use |
| --- | --- |
| Type a Luau parameter, local, or return | Use `: Type` where an explicit annotation helps. |
| Describe a Lua function contract | `---@param`, `---@return`, `---@vararg`, `---@overload`. |
| Describe a Lua record or module shape | `---@class`, `---@field`, `---@alias`, `---@type`. |
| Mark a resolved API as deprecated | `---@deprecated` with optional replacement guidance. |
| Warn about a discarded direct call result | `---@nodiscard`. |
| Map a declaration library to runtime modules | Configured `type_libraries` and `---@meta`. |
| Suppress a Tua diagnostic | `-- tua-ignore-line TLxxxx`, `-- tua-ignore-next-line TLxxxx`, or `-- tua-ignore-file TLxxxx`. |

`---@class` describes a type; it does not construct a runtime class.

Unbounded `---@generic T` binds the parameter in documented function
`---@param`, `---@vararg`, and `---@return` annotations. Bounded LuaDoc generic
parameters and generic methods are diagnosed or unsupported; native generic
functions and aliases use the same inference model.

Tags including `@cast`,
`@as`, and `@diagnostic` are recognized metadata
without their full LuaLS type checking behavior. In particular, use Tua's ignore
directives instead of expecting `---@diagnostic disable` to suppress a Tua
diagnostic.

The [LuaDoc reference](lua-interop/contracts.md#luadoc-support) owns the complete supported
tag list and type forms. [Luau typing](typing.md) explains declaration annotations.

## Use The Extension

- Type `---@` and invoke completion to see supported tags. Hover a tag to
  read its syntax and purpose, even while the function body is incomplete.
- In supported annotation type positions, complete builtins and project aliases,
  for example after `---@param player Pl`. In typed files, the suggestions
  also follow imported namespaces, as in `---@param player Types.Pl`.
- On a line containing only `---` immediately above a simple function declaration,
  invoke completion and select **document function**. It inserts parameter and
  explicit return annotations with description placeholders. It can use
  inferred `number`, `string`, and `boolean` parameter types from Luau.
  Fill in each placeholder with the meaning of the parameter or return value.
- Hover a documented usage, use signature help while entering arguments, or go
  to definition to read its source documentation. Resolved imported functions
  and methods can carry documentation across files.
- Enable malformed-annotation diagnostics in `tua.toml`:

```toml
[diagnostics]
doc_annotations = true
```

The matching VS Code setting is `tua.diagnostics.docAnnotations`. This option
is off by default. It validates supported annotation syntax; it does not
promise typo detection for arbitrary tags or synchronization with every rename.

The generator supports simple type names, literal types, unions, and fixed
return lists. Invoke it on a bare comment to create a block. Edit existing
descriptions directly when the signature changes.

To include type comments in generated Lua, set `[emit].annotation_mode =
"luacats"`. This separate output option does not control whether the editor
reads your source comments. See [annotation-preserving emission](lua-interop/modules.md#preserve-types-for-lua-tools).

The [annotation guide](annotations.md) lists every recognized tag and its actual
effect. In VS Code, **Tua: Open Annotation Guide (Offline)** opens the bundled
copy. Tag completion and hover use the same catalog.
