---
icon: lucide/file-code
---

# LuaCATS and library contracts

Describe Lua modules to the checker using existing annotations, declaration libraries and the supported host APIs.

[← Lua Interop overview](index.md)

## Use Typed Lua Standard Libraries {#use-typed-lua-standard-libraries}

Tua supplies types for common Lua and LuaJIT globals. For `os.date`, the
result depends on the literal format: `"*t"` and `"!*t"` return an
`OsDateTable`, while an ordinary format or no format returns a string.

```tua
local date: OsDateTable = os.date("*t")
local year: number = date.year
local daylightSaving: boolean = date.isdst
local label: string = os.date("%Y-%m-%d")
```

`OsDateTable` has numeric `year`, `month`, `day`, `hour`, `min`, `sec`, `wday`,
and `yday` fields, plus boolean `isdst`. A format supplied through a dynamic
string can return either a string or a date table, so its result is
`string | OsDateTable`. `os.time` accepts `OsDateInput`, which requires
`year`, `month`, and `day` and permits optional clock and daylight-saving
fields. An `OsDateTable` can be passed back to `os.time`. Tua leaves Lua's
runtime date formatting to the host. See the
[Lua 5.1 OS library reference](https://www.lua.org/manual/5.1/manual.html#5.8)
for runtime details.

`os.time` can return `nil` if the host cannot represent the requested time.
Guard its result before using it as a number. `os.remove` and `os.rename`
return a success flag, or `nil` followed by an error message and error code.

## LuaDoc Support {#luadoc-support}

LuaHelper/LuaLS-style annotations describe plain `.lua` contracts for
typed consumers. Standard Luau annotations describe `.tua` and `.luau`
contracts.
For comment placement, prototype methods, and editor generation, start with
[Comments And Documentation](../comments.md).

### Type-Bearing Tags {#type-bearing-tags}

| Tag | Current use |
| --- | --- |
| `---@class` | Declares a named table or object shape. |
| `---@field` | Adds a typed field, optional field, visibility metadata, documentation, or a dictionary-style index signature such as `[string]`. Repeated callable fields declare overloads with separate complete parameter lists. |
| `---@alias` | Declares a reusable type alias or literal union, on one line or as a bare `---@alias Name` followed by `---\| member` lines. |
| `---@type` | Types an attached local or value where the relationship is statically clear. |
| `---@param` | Types and documents a function parameter. |
| `---@return` | Types and documents a comma-separated list of return values, such as `number, string`. |
| `---@overload` | Adds another callable signature to a known function. |
| `---@vararg` | Types extra `...` arguments. |

These annotations can contribute to checking, module export inference, hover,
completion, signature help, semantic highlighting, and parameter
documentation. Index signatures keep a class open to keyed values without
appearing as literal field names in completion.

### Typing Legacy Class Builders {#typing-legacy-class-builders}

Dynamic class builders such as `Object:extend()` do not by themselves tell Tua
the shape of each instance or the type of an assigned field. Declare the
receiver and the fields used by the method explicitly. In a dot-form method
declaration, the first parameter is the receiver; existing colon-form calls
still pass it normally. Include the receiver in a function-valued field's type
when that field is called with `:`:

```tua
type Timer = {
  after: (self: any, delay: number, action: () -> nil) -> any,
}
type Director = { timer: Timer, [string]: any }

local Director: any = Object:extend()
function Director.scheduleWave(self: Director)
  self.timer:after(1, function() end)
end
```

The function type includes `self` for the runtime call contract; completion and
signature help omit that receiver from the displayed arguments. Replace the
open `[string]: any` index with declared fields where the legacy class shape is
known.

### External Declaration Libraries {#external-declaration-libraries}

Third-party packages can keep their runtime and declarations separate. Add a
[`type_libraries`](../../getting-started/configuration/project.md#declaration-only-type-libraries) entry and
Tua connects each `---@meta` identity to the configured runtime `require`
prefix. The declarations participate in module exports, aliases, classes,
overloads, hover, signature help, definition lookup, and completion, but never
enter emitted output.

For example, Feel can remain installed under `lib/feel` while its published
`types` directory describes `feel`, `feel.love`, and related declaration
modules. Mapping `feel` to `lib.feel` lets this source use those types:

```tua
local feel = require("lib.feel")

feel.define("button.press", {
  { kind = "emit", event = "sound", payload = { cue = "click" } },
  { kind = "animate", duration = 0.06, to = { scale = 0.92 } },
})
```

Table-constructor completion is expected-type driven rather than tied to Feel.
LuaCATS unions with literal discriminator fields suggest the available literal
values, narrow later fields after a discriminator such as `kind = "animate"`,
and contextually type callback parameters. Recursive aliases are cycle-safe:
Tua keeps the surrounding table or union shape but treats the recursive
back-edge, such as a nested `parallel.steps` sequence, as `any`. The same
behavior applies to any declaration-typed Lua table DSL.

Completion remains bounded by the declarations. A field typed as plain
`string` has no literal values to suggest, runtime registrations such as
`feel.define("button.press", ...)` are not indexed as name catalogs, and a
generic `table<string, number>` cannot infer keys from a particular runtime
target.

### Supported Type Forms {#supported-type-forms}

| Shape | Example |
| --- | --- |
| Primitive or alias | `number`, `string`, `boolean`, `nil`, `Enemy` |
| Union or literal choice | `number \| nil`, `"static" \| "stream"` |
| Optional shorthand | `number?` |
| Array | `Image[]` |
| Tuple | `[number, string]` |
| Dictionary | `{ [string]: Source }` |
| LuaDoc key-value table | `table<string, Image>` |
| Function | `fun(path: string): Image` |
| Receiver identity | Explicit receiver type in ordinary typed methods |

The LuaHelper `identifier` type is treated as `string`. LuaDoc
`fun(value: number, ...: string): string` and Luau
`(value: number, ...string) -> string` lower to the same semantic function
type.

### Overloads And Typed Varargs {#overloads-and-typed-varargs}

Use overloads for a small set of distinct call shapes:

```lua
---@overload fun(path: string): Image
---@overload fun(path: string, mode: "stream"): Source
local function loadAsset(path, mode)
  if mode == "stream" then
    return love.audio.newSource(path, mode)
  end

  return love.graphics.newImage(path)
end
```

Signature help selects among known overloads, and call diagnostics use a
matching overload when Tua can prove one applies.

Use `---@vararg` to type flexible Lua functions:

```lua
---@param message string
---@vararg identifier
local function logLabels(message, ...)
  print(message, ...)
end
```

### Parsed Metadata {#parsed-metadata}

Tua also recognizes `---@generic`, `---@version`, `---@enum`, `---@meta`,
`---@module`, `---@diagnostic`, `---@cast`, `---@as`, `---@deprecated`, and
`---@nodiscard`. `---@deprecated` is resolved across local declarations and
module exports: uses report `TL4056`, hover shows optional replacement guidance,
and completion plus semantic tokens identify deprecated APIs.

A direct call
statement that discards the result of a resolved `---@nodiscard` function reports
`TL4068`; assigning, returning, or passing that result is valid.

Other
metadata-only tags are preserved with source spans and documentation but do not
currently change type checking. `---@meta` also identifies declaration-library
modules when configured through `type_libraries`; `---@diagnostic` does not
replace Tua's `-- tua-ignore-*` directives.

!!! note "Recognition does not imply full LuaLS semantics"
    Tua implements the practical annotation subset needed for typed Lua
    boundaries. Unbounded `---@generic T` binds documented function
    `---@param`, `---@vararg`, and `---@return` types and participates in
    first-order call inference. In plain Lua, definition, references and
    rename for these type parameters follow their authored LuaCATS
    function contract, including within LuaJIT sources. Use structural
    contracts to express bounds. Standard Luau signatures can describe
    generic receiver methods in typed modules.

Malformed supported annotations can report diagnostics when enabled:

```toml title="tua.toml"
[diagnostics]
doc_annotations = true
```

## Builtins, LOVE, And External APIs {#builtins-love-and-external-apis}

LOVE image decoders accept filenames, `File` objects and `Data` subclasses
such as `FileData` and `ByteData`. `love.filesystem.newFileData(file)` also accepts
a `File`. The shared catalog corrections reflect LOVE 11.5's
[image wrappers](https://github.com/love2d/love/blob/11.5/src/modules/image/wrap_Image.cpp)
and [filesystem conversions](https://github.com/love2d/love/blob/11.5/src/modules/filesystem/wrap_Filesystem.cpp).
The input still needs valid encoded image contents; a type check cannot validate
the decoder's input bytes. Rewind a file before reading it again.

Tua includes a curated Lua catalog and a LOVE 11.x catalog generated from a
pinned `love2d-community/love-api` revision. These catalogs provide completion,
hover, signature help, literal choices, callback validation, object methods,
and object inheritance without requiring project stubs.

Values returned from known LOVE constructors retain object types:

```tua
local player = love.graphics.newImage("assets/player.png")
local jump = love.audio.newSource("assets/jump.wav", "static")

player:setFilter("nearest")
jump:play()
```

Use colon syntax for object methods. When Tua proves a LOVE receiver, a
dot-style call such as `player.setFilter("nearest")` reports `TL4018`, and
completion can rewrite the separator.

For libraries outside the built-in catalogs, keep their Lua modules in the
project and annotate public boundaries, or provide simple annotated Lua stub
modules that return the same export shape as the runtime library.
