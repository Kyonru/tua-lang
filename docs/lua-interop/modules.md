---
icon: lucide/repeat-2
---

# Share modules between Lua and Luau

Call typed modules from Lua, import Lua modules into Luau, and share interfaces across the language boundary.

[← Lua Interop overview](../lua-interop.md)

## Use Tua Runtimes From Lua {#use-tua-runtimes-from-lua}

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

### Use your own global with a helper's name {#project-globals}

If your project sets a global that has a helper's name, your global is used:

```lua
-- main.tua
Camera = require("lib.camera")

-- scene.tua
local view = Camera.new()
```

Every file then uses your `Camera`. Tua does not import the built-in or show its
completions, and it treats the global as `any`. This works for every helper,
including `signal`, `input` and asset loaders such as `image`. The assignment
can be in a `.tua`, `.luau` or `.lua` file, and `function Camera() end` and
`_G.Camera = value` count too.

- Load the file that sets the global before any file that uses it. Tua does not
  change the load order.
- For typed members, use a local import: `local Camera = require("lib.camera")`.
- The assignment still reports a warning, normally `TL4038`, in case the name was
  reused by accident. Add `--!nolint BuiltinGlobalWrite` to that file to hide it.
- Tua cannot see computed names, so `_G[name] = value` does not replace a helper.
  A project with a computed write to `_G` cannot use helpers that need a runtime
  module, because the write could also replace `require`.
- A global set in a test file does not replace the helper in the game's files.
- `Camera = Camera` does not make the name yours, and reports `TL2010`.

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

## Use A Lua Module From Tua {#use-a-lua-module-from-tua}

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
field outside its checked export surface produces a Luau type diagnostic.
Explicit `any` values and dynamic `__index` implementations can limit how much
the checker knows about that surface.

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

### Large Generated Modules {#large-generated-modules}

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

## Import Tua Modules Statically {#import-tua-modules-statically}

Standard literal `require` resolves typed and plain Lua modules through the
shared project resolver.

```tua
local Player = require("./player")
local Shared = require("shared")
```

The emitted module key is canonical and retains ordinary Lua
`package.loaded` identity. Use a project module name when the source
is outside the current module's directory. Configuration aliases in
`.luaurc` are resolved by the same shared host resolver. A missing,
ambiguous or unqualified dependency is diagnosed.

## Share Types Without Runtime Imports {#share-types-without-runtime-imports}

Use `export type` and an existing runtime module binding if loading
that module is already required:

```tua
local Players = require("player")
type Player = Players.Player
```

For a pure type dependency, use the standard erased
`index<typeof(require("./shared_types")), "Player">` expression and
an actual analysis-only type interface. See
[Share Types Without Loading Code](../modules.md#share-types-without-loading-code)
for the complete multi-file example. Both `.d.tua` and `.d.luau`
declaration files emit no runtime module.

Only an actual type expression erases a require. An ordinary runtime
require binding still loads its module even when a later type alias
uses it. Do not introduce a side effect or a runtime cycle just to
share a type.

## Use a compiled Luau module from Lua {#use-a-tua-module-from-lua}

!!! warning "Lua loads emitted modules"
    To use a `.tua` or `.luau` module from Lua, build the project first.
    Run Lua from the configured output directory and require the emitted
    module path.

=== "Luau source"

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

### Preserve Types For Lua Tools {#preserve-types-for-lua-tools}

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
