---
icon: lucide/folders
---

# Modules And Imports

In a standard Luau Tua project (`language = "luau"` in `tua.toml`), a
runtime module returns an ordinary Lua value. An exported type alias
describes values and erases from the generated Lua. The compiler keeps
those two roles distinct.

## Choose An Import

| You need | Write | Runtime effect |
| --- | --- | --- |
| A runtime module | `local Player = require("player")` | Loads the module. |
| A child-relative runtime module | `local Player = require("./player")` | Loads the resolved canonical project module. |
| A type from an existing runtime binding | `type Player = Players.Player` | The type alias erases; the original require still executes. |
| An erased type-only dependency | `type Player = index<typeof(require("./types")), "Player">` | Loads nothing. |

Runtime and declaration files can use either `.tua` or `.luau`. Plain
`.lua` modules interoperate and are copied without changing their code.
A bare `require("setup")` can run a plain `.lua` script for its side effects.
Bind the result of a require when the provider exports a checked value.
Tua does not install packages for you. See [Lua Interop](lua-interop.md) for
describing existing Lua APIs with LuaCATS and explicit interfaces.

## Build A Two-File Module

With `source = "src"`, create these files:

```luau title="src/player.tua"
export type Player = {
  name: string,
  health: number,
}

local function new(name: string): Player
  return { name = name, health = 100 }
end

local function damage(player: Player, amount: number)
  player.health = math.max(0, player.health - amount)
end

return { new = new, damage = damage }
```

```luau title="src/main.luau"
local Players = require("./player")
type Player = Players.Player

local player = Players.new("Mina")
Players.damage(player, 25)
assert(player.health == 75)
```

Run `tua check` and `tua build` from the folder containing `tua.toml`.
The output contains `build/player.lua` and `build/main.lua`. Both files
use the same upstream type analysis regardless of their source suffix.
The annotations and aliases disappear; the require and calls remain.

Run the result from the output folder with stock Lua or LuaJIT:

```sh
cd build
lua main.lua
```

## Resolve Paths From The Project

Tua resolves static string requirements against the configured source and
require roots. `require("combat.enemy")` selects
`src/combat/enemy.tua` or its qualified Lua/Luau equivalent.
`require("./enemy")` inside `src/combat/system.tua` resolves the same
module. Both spellings emit one canonical runtime key, preserving Lua's
`package.loaded` identity and side effects.

A `.luaurc` can configure aliases for the Luau analyzer. Tua resolves a
qualified static alias to the same portable Lua key. Paths must remain
within configured project roots. Colliding module identities, case
mismatches and ambiguous source/declaration pairs are diagnosed rather than
chosen arbitrarily. Asset paths are separate from module specifiers.

## Share Types Without Loading Code

A runtime binding that already exists can expose exported aliases:

```luau
local Players = require("./player")
type Player = Players.Player
```

Do not add a runtime require solely to name a type if loading that module
would introduce side effects, a dependency cycle or a missing file. Tua
supports the upstream `index` type function and erased `typeof(require(...))`
form. For shared declarations, publish their actual types through an
analysis-only module:

```luau title="src/types.d.luau"
export type Position = { x: number, y: number }
export type Velocity = { dx: number, dy: number }

type TypeExports = {
  Position: Position,
  Velocity: Velocity,
}

local function interface(): TypeExports
  error("analysis-only type interface")
end

return interface()
```

```luau title="src/main.tua"
type Position = index<typeof(require("./types")), "Position">
local position: Position = { x = 10, y = 20 }
```

Declaration-only `.d.tua` and `.d.luau` files are checked source
interfaces and never produce Lua or source maps. The error body above
does not run. This mechanism uses standard Luau syntax and actual types,
not a dummy runtime module or an `any` cast. A paired declaration can
also describe an existing Lua library whose runtime file is copied as
authored.

Use the same standard type expression to re-export a contract from
another type-only namespace. The module graph still records the
analysis dependency, and an ordinary require is **never** erased just
because its binding is later used only in a type.

## Understand Loading And Reloading

Lua owns module execution, caching, and side effects. Keep one exported
table identity where a subsystem shares mutable state. Type-only
dependencies change neither the runtime load order nor the reload graph.

See [Hot Reload](hot-reload.md) for the runtime reload policy and
[Configuration](configuration.md) for project roots and output ownership.

## When Types Become Dynamic

A computed call such as `require(moduleName)` keeps stock Lua's runtime
lookup and has a checked result of `unknown`. Narrow that result before
using it. Use a literal module name for exact project resolution, or an
authored LuaCATS contract or paired declaration for an existing Lua
library. Unresolved and ambiguous literal requirements produce diagnostics.

The separate [migration utility](plans/luau-migration.md) documents how
legacy `import(...)` and `import type` sources are reviewed and converted
without accidentally introducing a runtime load.
