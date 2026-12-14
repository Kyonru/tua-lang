---
icon: lucide/repeat-2
---

# Lua Interop

Tua supports mixed Lua and typed source in the same project. Ordinary
`.lua` files can live beside `.tua` and `.luau` files, and the generated
output uses ordinary Lua modules at runtime.

!!! info "One project, one Lua module system"
    `require("module")` is the runtime module mechanism for both Lua and Tua.
    A static literal `require(...)` adds project resolution and
    editor guarantees; it still emits a normal `require(...)` call.

For a first two-file project, start with [Modules And Imports](modules.md).
This guide focuses on mixed Lua/Tua projects, migration, and LuaDoc contracts.

## Choose A Module Form

| Form | Use it for | Runtime output |
| --- | --- | --- |
| `require("module")` | Lua packages, mixed Lua/Tua modules, and dynamic module names | Preserved as `require("module")` |
| `require("shared")` | Statically known Tua project modules | Lowered to `require("shared")` |
| `require("./player")` | A child Tua module relative to the current source file | Lowered to the configured project module path |

Static imports reject parent traversal such as `require("../shared")`. Use a
project module name such as `require("shared")` or `require("engine.shared")`
instead. Use `require(...)` when a module comes from an external package or its
name is computed at runtime.

A typical mixed project needs no special directory:

```text
src/
|-- main.tua
|-- player.luau
`-- legacy.lua
```

During `tua build`, Tua sources emit as Lua and plain Lua sources are copied
unchanged when the source and output roots differ. Both are then loaded through
the same runtime module paths under `build/`.

Set `language = "luau"` in `tua.toml` for standard Luau syntax and checking
in both typed suffixes. Generated files pass a final Lua 5.1 syntax check
before Tua returns an emission artifact. Plain `.lua` modules can use
LuaJIT syntax such as `goto`, labels and number suffixes. When Luau
cannot parse that syntax, a statically known export or a LuaCATS
contract supplies the module's types. With a LuaJIT target, a statically
known long-long or imaginary literal keeps its cdata type in the checked
module interface. In LuaJIT source using this syntax, hover and inlay hints
can show the type of a scalar literal assigned to a local with no later assignment.
See the [migration guide](luau-migration.md) for adopting existing typed
projects and target restrictions.

In ordinary Lua, arithmetic on decimal string literals and numeric literals
keeps its stock Lua meaning. For example, `"2.5" + 3` has a checked numeric
result in a Lua module. In a typed Luau file, use a numeric expression or
convert a string explicitly with `tonumber`.

Lua files that use `---@param` and `---@return` to fully describe top-level
local functions can retain their authored bodies for upstream checking when
Luau accepts the source syntax. This includes top-level `---@alias`
declarations, unbounded `---@generic` parameters, and scripts that do not
return a module value. Hover and diagnostics use the original Lua locations.
Importers see checked contracts for exported functions. The build copies
the original Lua file unchanged.

When a Lua module has a paired declaration, importers use the declaration's
types. Opening the Lua runtime in the editor gives you inlay hints from its
current code when Luau accepts its syntax, including unsaved edits.

A LuaCATS contract can also use a type exported by a project module. For
example, with `local Types = require("types")`, a parameter can use
`---@param input Types.Payload`. A generated interface for LuaJIT-only
source keeps that checked type dependency and its original source location.

Lua-only projects also validate authored Lua syntax in `tua check` and
`tua build`. A LuaJIT script with no static export can receive syntax
diagnostics in the editor. Importing it from checked Luau still requires a
qualified module interface. In an adopted project, an incomplete member
expression such as `State.` can still use an intact `require` to complete
checked fields. The syntax diagnostic stays visible while editing.

## Use Typed Lua Standard Libraries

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

## Migrate Singleton Tables And Mixins

Keep existing modules running while adding types at their public boundaries.
A Lua singleton returned by `require` already shares one runtime value; changing
its file extension does not require converting it to a class. Annotate stable
parameters and return shapes first, retaining dynamic vendor libraries as Lua.

When a singleton's hidden state makes tests or multiple game sessions difficult,
pass that state explicitly to a service function:

```tua title="src/counter.tua"
export type Counter = { value: number }

local function increment(counter: Counter, amount: number): number
  counter.value += amount
  return counter.value
end

return { increment = increment }
```

```tua title="src/main.tua"
local counters = require("counter")
type Counter = counters.Counter
local session: Counter = { value = 0 }
print(counters.increment(session, 1))
```

Use ordinary typed factories, shared prototypes and structural contracts
when instance identity or shared behavior is helpful. Keep independent
behaviors as explicit collaborators, or adapt unrelated objects to a
small typed record of functions. Call receiver methods with colon
syntax and preserve constructor/default evaluation order.
See [Objects and prototypes](classes.md).

Before changing a legacy game's runtime, preserve its LOVE version and dependency
licenses, then compare the original and emitted application under the same
runtime. In particular, LOVE 0.10 and 11 use different color ranges; changing
source syntax does not upgrade those APIs. Keep LuaJIT-only `goto` code in `.lua`
modules. For loaders that require every directory entry, either filter for
`.lua` or set `emit_maps = false` in `tua.toml` so map sidecars are not treated as
modules. This trades source-mapped errors for compatibility with that loader.

## Keep Existing Timers And Engine Services

The porting trials used different timer APIs. HUMP returns handles from
`timer:after(delay, action)`; BYTEPATH's EnhancedTimer also accepts a leading
string tag. Anchor-style tagged timers use another argument order. Preserve the
installed library's calling convention and update/cancellation behavior when
adding types; renaming a file does not make those APIs interchangeable.

For HUMP's instance API, copy `examples/type-libraries/hump/timer.lua` into your
project's `types/hump` directory and configure:

```toml
[[type_libraries]]
path = "types/hump"
declaration_prefix = "hump"
runtime_prefix = "libraries.hump"
```

Keep the real HUMP runtime at `src/libraries/hump/timer.lua`, including its
license. The declaration file covers `new`, instance `update`, `after`, `every`,
`during`, `cancel` and `clear`; it is not a runtime implementation or a complete
contract for tweening, scripts, module-level forwarding or custom extensions.

```tua
local Timer = require("libraries.hump.timer")
local timer = Timer.new()
local handle = timer:after(0.5, function()
  print("ready")
end)
timer:during(1, function(dt, remaining)
  print(dt, remaining) -- both parameters infer number
end)
-- In your update callback: timer:update(dt)
-- Cancel pending work with: timer:cancel(handle)
```

When game code should not depend on a vendor timer, copy the small
`examples/features/src/timer_services.tua` adapter. It exposes typed `after` and
`update` functions and returns a cancellation closure, keeping the vendor's
handle inside the adapter. Inject that `Scheduler` service into gameplay code
instead of reading a global timer. The adapter binds the receiver, so use
`scheduler.after(...)` and `scheduler.update(dt)` with dots. Call `update` exactly
once per frame for each timer; adding an adapter must not introduce a second
update loop. Cancel outstanding work when its owning entity or scene exits.

Use the same boundary for other dynamic engine services: define a small record
of functions the game actually calls, bind the engine receiver in one adapter,
and pass that record explicitly. Keep dynamic mixin installation and vendor
runtime code on the Lua side. This gives completion and checked arguments
without inventing inheritance relationships between unrelated objects.

## Use Tua Runtimes From Lua

Plain Lua does not receive Tua's compiler-injected globals. Import the runtime
you need with a literal `require(...)` instead:

```lua title="src/game.lua"
local vec2 = require("brinevector")
local store = require("tuastore")
local StateMachine = require("tuastatemachine")
local input = require("baton")

local position = vec2(20, 40)
local game = store({ score = 0 })
local flow = StateMachine.create({
  initial = "menu",
  events = {
    { name = "start", from = "menu", to = "playing" },
  },
})
local controls = input.new({
  controls = { jump = { "key:space" } },
})
```

This is a supported source boundary, not a manual vendoring workaround. The
language server types the imported APIs and preserves configuration-derived
Store state, state-machine names, input controls, audio names, and object-pool
values. `tua build` detects the static import in copied Lua and writes the
required bundled runtime beside the project output. This also works for
in-place builds and for transitive runtime dependencies such as
`tuaaudio`'s signal and Store modules.

As with other unannotated Lua, these inferred shapes improve hover, completion,
signatures, and typed member access without making every local assignment
rigid. Add LuaDoc when the Lua file itself needs an enforced variable or
parameter contract.

| Tua source helper | Explicit Lua import and call |
| --- | --- |
| `vec2(x, y)` | `local vec2 = require("brinevector")`; `vec2(x, y)` |
| `signal()` | `local signal = require("tuasignal")`; `signal()` |
| `store(initial)` | `local store = require("tuastore")`; `store(initial)` |
| `objectPool(options)` | `local objectPool = require("tuaobjectpool")`; `objectPool(options)` |
| `stateMachine(options)` | `local StateMachine = require("tuastatemachine")`; `StateMachine.create(options)` |
| `input(config)` | `local input = require("baton")`; `input.new(config)` |
| `audioSystem(config)` | `local audioSystem = require("tuaaudio")`; `audioSystem(config)` |
| `ECS` | `local ECS = require("tuaecs")` |
| `Tween` | `local Tween = require("tuatween")` |
| `Camera` | `local Camera = require("tuacamera")` |
| `Rot` | `local Rot = require("tuarot")` |
| `BehaviorTree` | `local BehaviorTree = require("tuabehavior")` |
| `AudioDesign` | `local AudioDesign = require("tua.audio.design")` |

Global assignments to `Camera`, `Tween`, `Rot`, `BehaviorTree`, or `AudioDesign` in project source files reserve
those names for the project across files, suppressing implicit built-in imports
and built-in editor descriptions. This does not establish runtime initialization
order or infer an exact cross-file global contract: load the defining file
before use, or use explicit local imports for typed member access. Computed
global writes such as `_G[name] = value` do not establish this ownership.

The older `ecs` and `tween` globals remain available in Tua source and can be
imported with the same explicit Lua modules when maintaining existing code.

The local name is your choice; Tua recognizes the required module, not a
special alias. Runtime discovery intentionally requires a statically visible
string literal. A computed call such as `require(runtimeName)` remains dynamic
and must provide its dependency separately. A project-owned runtime file with
the same module name takes precedence and is never overwritten.

Local bindings and parameters can use helper names such as `image`, `input`,
or `vec2`. Calls through those bindings retain ordinary Lua behavior; Tua only
lowers calls that resolve to its built-in helpers. This also applies to helper
calls inside default parameter expressions.

Compiler transformations such as type erasure, asset helper lowering, and
vector-expression fusion apply to the typed sources. A `.tua` or `.luau`
module can export their ordinary Lua results to a plain Lua caller.

## Use A Lua Module From Tua

Tua can infer simple Lua module exports, but LuaDoc annotations provide stable
types and documentation at the boundary.

For an ordinary Lua function with a documented parameter and no declared
return type, Luau can infer the return type from the function body. If
`---@param name string` documents a factory that returns
`{ name = name, hp = 10 }`, callers receive a record with a string `name`
and numeric `hp`. Signature help shows the authored parameter description
alongside the checked function type.

Inference follows the module's statically visible returned value rather than
requiring a separate declaration file. It understands primitive values, nested
tables, named and anonymous function returns, multiple returns, staged table
assignments, direct local aliases, conservative conditional fields, and the
common `setmetatable` constructor pattern:

```lua title="src/player.lua"
local Player = {}
Player.__index = Player

function Player.new(name)
  return setmetatable({
    name = name,
    x = 0,
    active = true,
  }, Player)
end

function Player:update(dt)
  self.x = self.x + 100 * dt
end

return Player
```

```tua title="src/main.tua"
local Player = require("player")
local player = Player.new("Ada")

player.x += 10        -- number
player.active = false -- boolean
player:update(0.016)  -- method retained from Player.__index
```

Lua modules may also return a function directly. Its inferred return values
flow through the require binding:

```lua title="src/status.lua"
return function(message)
  return message, true
end
```

```tua title="src/main.tua"
local status = require("status")
local message, ok = status("ready") -- any, boolean
```

These module surfaces are cached with the parsed Lua file. Importers are
invalidated only when the inferred public surface changes, so hovering or
completing a required module does not recursively analyze files.

```lua title="src/legacy.lua"
---@alias EnemyKind "friendly" | "hostile"

---@class Enemy
---@field name string display name
---@field hp number remaining health
---@field kind EnemyKind

---@param name string
---@return Enemy
local function makeEnemy(name)
  return {
    name = name,
    hp = 20,
    kind = "hostile",
  }
end

return {
  makeEnemy = makeEnemy,
}
```

The returned table becomes the module export surface:

```tua title="src/main.tua"
local Legacy = require("legacy")

local enemy = Legacy.makeEnemy("slime")
enemy.hp -= 5
```

The editor can complete `Legacy.makeEnemy`, show its signature and
documentation, infer `enemy` as `Enemy`, and complete `enemy.name`, `enemy.hp`,
and `enemy.kind`. When that returned table is statically known, accessing a
field outside its export surface reports `TL1012` instead of allowing a call
that would read `nil` at runtime. Unresolved modules, `any` values, and modules
with a dynamic `__index` remain permissive.

Statically named nested assignments and functions, such as
`function camera.smooth.damped(speed) ... end`, also contribute to the export
surface. Re-exporting `camera.smooth` preserves those members, including when
the returned table uses `setmetatable` to make the module callable. An explicit
local `any` annotation opts out of that inferred module contract.

!!! tip "Keep exports statically visible"
    Return a table literal, or return a local that contains a clear table
    literal, when you want Tua to understand a Lua module's fields. Runtime
    mutation, computed export names, and complex metatable construction remain
    dynamic and may produce `any`.

Unannotated function parameters remain `any`: Tua does not guess contracts from
parameter names or a handful of call sites. Add LuaDoc when callers need a
checked parameter contract, documentation, overloads, or a stable name for a
recursive shape. Computed keys, data-dependent module assembly, and unknown
external calls also stay permissive.

### Large Generated Modules

Use an explicit row type in generated `.tua` or `.luau` data. A standard
Luau annotation such as `local rooms: { RoomRecord }` gives the checker
an expected type for each row.

Existing Lua generators can keep emitting Lua-compatible syntax and
LuaCATS contracts. Put `--!tua generated` within the first eight lines
to use the comments as checked data contracts:

```lua title="src/rooms.tua"
--!tua generated
-- Generated by tools/generate_rooms.mjs. Do not edit.

---@class RoomRecord
---@field name string
---@field minX number
---@field maxX number

---@type RoomRecord[]
local rooms = {
  { name = "Level1", minX = -320, maxX = 4096 },
  { name = "Level2", minX = -128, maxX = 6144 },
}

local Rooms = {}

---@return RoomRecord[]
function Rooms.all()
  return rooms
end

return Rooms
```

Tua gives the original rows their expected types from the `---@type`
and `---@class` declarations. In a Luau project, an invalid value
reports `TL1100` at the source row. The checked type also reaches typed
importers. The resulting Lua table is mutable at runtime.

## Import Tua Modules Statically

In an adopted Luau project, standard literal `require` resolves typed
and plain Lua modules through the shared project resolver:

```tua
local Player = require("./player")
local Shared = require("shared")
```

The emitted module key is canonical and retains ordinary Lua
`package.loaded` identity. Use a project module name when the source
is outside the current module's directory. Configuration aliases in
`.luaurc` are resolved by the same shared host resolver. A missing,
ambiguous or unqualified dependency is diagnosed.

## Share Types Without Runtime Imports

Use `export type` and an existing runtime module binding if loading
that module is already required:

```tua
local Players = require("player")
type Player = Players.Player
```

For a pure type dependency, use the standard erased
`index<typeof(require("./shared_types")), "Player">` expression and
an actual analysis-only type interface. See
[Share Types Without Loading Code](modules.md#share-types-without-loading-code)
for the complete multi-file example. Both `.d.tua` and `.d.luau`
declaration files emit no runtime module.

Only an actual type expression erases a require. An ordinary runtime
require binding still loads its module even when a later type alias
uses it. Do not introduce a side effect or a runtime cycle just to
share a type.

## Use A Tua Module From Lua

!!! warning "Lua loads emitted modules"
    To use a `.tua` or `.luau` module from Lua, build the project first.
    Run Lua from the configured output directory and require the emitted
    module path.

=== "Tua"

    ```tua title="src/player.tua"
    type Player = {
      name: string,
      hp: number,
    }

    local function makePlayer(name: string): Player
      return {
        name = name,
        hp = 100,
      }
    end

    return {
      makePlayer = makePlayer,
    }
    ```

=== "Generated Lua"

    ```lua title="build/player.lua"
    local function makePlayer(name)
      return {
        name = name,
        hp = 100,
      }
    end

    return {
      makePlayer = makePlayer,
    }
    ```

Lua code running from `build/` can load the module normally:

```lua
local Player = require("player")
local player = Player.makePlayer("Ada")
```

### Preserve Types For Lua Tools

Tua erases annotations by default. If generated Lua will be consumed in an
editor that understands LuaCATS/LuaLS comments, enable annotation-preserving
emission:

```toml title="tua.toml"
[emit]
annotation_mode = "luacats"
```

The runtime code stays plain Lua, while useful aliases, locals, function
signatures, and stable module exports receive generated comments:

```lua
---@alias Player { name: string, hp: number }

---@param name string
---@return Player
local function makePlayer(name)
  return {
    name = name,
    hp = 100,
  }
end

---@class PlayerExports
---@field makePlayer fun(name: string): Player
return {
  makePlayer = makePlayer,
}
```

LuaCATS mode affects generated documentation comments only. It does not add a
runtime dependency or change Lua behavior.

When an annotation references a selected or namespace-qualified type import,
project builds emit the resolved structural contract instead of leaving names
such as `Types.Game` in the Lua output. Generated annotations are therefore
self-contained for downstream LuaLS/LuaCATS tooling even though Tua's
type-only imports have no runtime representation.

## LuaDoc Support

LuaHelper/LuaLS-style annotations describe plain `.lua` contracts for
typed consumers. Standard Luau annotations describe `.tua` and `.luau`
contracts in adopted projects.
For comment placement, native class methods, and editor generation, start with
[Comments And Documentation](comments.md).

### Type-Bearing Tags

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

### Typing Legacy Class Builders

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

### External Declaration Libraries

Third-party packages can keep their runtime and declarations separate. Add a
[`type_libraries`](configuration.md#declaration-only-type-libraries) entry and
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

### Supported Type Forms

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
`fun(value: number, ...: string): string` and native Tua
`(value: number, ...string) -> string` lower to the same semantic function
type.

### Overloads And Typed Varargs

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

### Parsed Metadata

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

## Builtins, LOVE, And External APIs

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

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| A required Lua module is `any` | Return a statically visible table and annotate its public functions or values. |
| `TL1013` reports an untyped module | Fix the syntax error at the reported location in the plain `.lua` file; its exports return once it parses. |
| A module field does not complete | Confirm the field is present in the returned export table rather than added dynamically later. |
| A module path is unresolved | Check `source`, file location, spelling, and the configured require-path separator. Use `require` for external packages. |
| A parent relative import is rejected | Replace `require("../shared")` with a project module name such as `require("shared")`. |
| Lua cannot load a Tua module | Run `tua build` and execute from the output directory so Lua sees the emitted `.lua` file. |
| Generated Lua has no type comments | Set `[emit].annotation_mode = "luacats"`; the default is `"off"`. |
| A malformed annotation stays quiet | Enable `[diagnostics].doc_annotations`. |

!!! warning "Static analysis never executes project Lua"
    Tua does not run `require(...)`, callbacks, metatable setup, or library code
    to discover types. Computed exports and runtime-only identities remain
    `any` unless a stable annotation or statically visible shape describes
    them.

## Practical Guidance

- Keep module return tables explicit.
- Annotate public parameters, returns, callbacks, and exported shapes rather
  than every internal local.
- Prefer literal `require(...)` for known Tua project modules and `require(...)`
  for Lua or dynamic package boundaries.
- Enable LuaCATS emission when generated Lua is a public or editor-consumed
  artifact.
- Use `any` deliberately when a value is genuinely dynamic.
