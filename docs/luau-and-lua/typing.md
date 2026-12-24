---
icon: lucide/binary
---

# Luau typing {#typing-in-tua}

Tua uses upstream Luau type analysis for both `.tua` and `.luau` files by
default. Types power diagnostics and editor features.
Type annotations erase when Tua builds the project for stock Lua.

Use annotations where they express a contract that the initializer
cannot establish. Let the checker infer straightforward local values and
Tua's game-specific shapes. Do not annotate every ECS system parameter,
Signal payload or Store watcher merely to obtain editor assistance.

## Start With Boundaries

```luau
type Player = {
  name: string,
  health: number,
}

local function damage(player: Player, amount: number): number
  player.health -= amount
  return player.health
end

local player = { name = "Mina", health = 100 }
damage(player, 25)
```

The emitted Lua has the same table and function without the alias or
annotations. Types do not add runtime wrappers or change table layout.

## Type Forms

### Primitives And `any`

Use `number`, `string`, `boolean`, and `nil` for ordinary Lua data.
`unknown` models a value whose type is not proven, so a consumer must
refine it. `never` is an impossible type. An explicit `any` is a trust
boundary: use it only when the caller genuinely cannot statically
describe a dynamic Lua API. It is not a fix for inaccurate domain
inference.

```luau
local function describe(value: unknown): string
  if type(value) == "number" then
    return string.format("%.1f", value)
  end
  return tostring(value)
end
```

### Aliases And Table Shapes

```luau
type Position = { x: number, y: number }
type Enemy = {
  position: Position,
  health: number,
  label: string?,
}

local enemy: Enemy = { position = { x = 0, y = 0 }, health = 10 }
```

A field of type `T?` can be nil or missing. A required field must be
present with a compatible value. A type alias is erased; it is not a
runtime constructor. Read-only properties use standard `read`:
`type Size = { read width: number, read height: number }`.

### Generic Type Aliases

```luau
type Box<T> = { value: T }

local function wrap<T>(value: T): Box<T>
  return { value = value }
end

local points = wrap(10)
local title = wrap("Round one")
local numberValue: number = points.value
local textValue: string = title.value
```

Generic functions infer their parameters from calls. Generic type
applications in annotations and all type declarations erase. Preserve
actual type arguments through module boundaries.

### Protocol Contracts

Structural function-valued tables replace legacy protocol declarations.

```luau
type UpdateTask = { update: (number) -> () }
local task: UpdateTask = {
  update = function(dt: number)
    print(dt)
  end,
}
```

Objects from unrelated subsystems can conform to the same shape.
See [Objects, Prototypes And Structural Contracts](classes.md).

### Arrays, Dictionaries, And LuaDoc Tuples

A homogeneous array of numbers is `{ number }`. A dictionary uses
`{ [KeyType]: ValueType }`. Lua remains one-based for ordinary arrays.

```luau
local scores: { number } = {}
table.insert(scores, 10)
local scoresByPlayer: { [string]: number } = { Ada = 10, Bea = 7 }
for name, score in pairs(scoresByPlayer) do
  print(name, score)
end
```

For a finite record whose values have different types, use actual named
field types and singleton-key access. Do not assume a general
heterogeneous `pairs` iterator preserves the relationship between each
key and value. LuaCATS contracts can describe documented external
tuple-like returns; multiple Luau results are type packs rather than
TypeScript tuples.

### Unions, Nilable Values, And Literal Choices

```luau
type Mode = "idle" | "walking" | "paused"
local mode: Mode = "idle"
local distance: number? = nil
local function setMode(nextMode: Mode)
  mode = nextMode
end
```

A required string singleton does not accept arbitrary strings.
Conditional expressions can produce exact literal choices while
preserving normal Lua runtime behavior. If a value may be absent,
refine it before reading its members.

### Function Types

```luau
type OnDamage = (amount: number) -> ()
type Measure = (number) -> (number, number)

local function heal(hp: number, amount: number?): number
  local change = if amount == nil then 5 else amount
  return hp + change
end

local function dimensions(): (number, number)
  return 320, 180
end
```

`()` represents no results rather than one nil result. Defaults
are explicit nil checks or conditional expressions in the body. That
preserves false, zero and an empty string. Use the actual function
signature at a module or callback boundary.

## Inference And Assignment

Locals, field reads, generic results, method calls and return packs
come from upstream inference. For a delayed initialization or an empty
container, an annotation establishes the intended wider shape.

```luau
local score = 0
local names: { string } = {}
local selected: Enemy? = nil
```

Do not annotate an ordinary initialized number or string unnecessarily.
Keep design-time data as literal configuration when that is the API
contract: Tua's bounded domain rules can infer exact names and shapes
from actual typed values.

For example, an ECS system's argument types come from the ordered
component list:

```luau
local Position = ECS.component("Position", { x = "number", y = "number" })
local Velocity = ECS.component("Velocity", { x = "number", y = "number" })
local world = ECS.world()
local movement = ECS.system(world, { Position, Velocity }, function(_, position, velocity, dt)
  position.x += velocity.x * dt
  position.y += velocity.y * dt
end)
```

No callback annotations are necessary. The analyzer checks the body
against the actual components. An unknown member or incompatible
component is a diagnostic, not an inferred `any` value.

## Narrowing

Narrow values with ordinary nil tests, type tests, guards and
discriminated unions. The discriminant determines the relevant fields.

```luau
type Result = { kind: "ok", value: number } | { kind: "error", message: string }
local function show(result: Result): string
  if result.kind == "ok" then
    return tostring(result.value)
  end
  return result.message
end
```

A standard Luau assertion `value :: Type` erases from runtime Lua;
prefer a real guard or a correct declared type. A runtime identity test
uses ordinary Lua predicates or metatables, not legacy `is` syntax.

## Sharing Types Between Modules

Use `export type` in the provider and the existing runtime require
binding to name the exported alias:

```luau
local Actors = require("./actors")
type Actor = Actors.Actor
```

An ordinary require always executes at runtime. The qualified erased
`index<typeof(require("./types")), "Actor">` mechanism and analysis-only
record interfaces share types without loading code or introducing
cycles. See [Share Types Without Loading Code](modules.md#share-types-without-loading-code).

### Declaration-Only `.d.tua` Files

Both `.d.tua` and `.d.luau` are analysis interfaces. Tua checks them
but never emits or executes them. A paired declaration describes a
separate runtime Lua module and preserves its canonical identity.

## Structural types and host objects {#structural-and-nominal-types}

Ordinary table shapes are structural. An actual host object, such as
a LÖVE Image or a checked game-domain handle, carries the library's
type identity and methods. Use the required API rather than
constructing a guessed table of the same name.

## Checking And Editor Feedback

`tua check` uses the same upstream project facts as the LSP, local API
and MCP. Configured native library declarations and trusted bounded
Tua inference extensions supply game-specific precision, including
heterogeneous ECS callbacks and schema-derived members.
The emitted code is separately qualified for the selected stock runtime.

## Practical Guidelines

- Prefer ordinary Lua and standard Luau syntax; write the smallest
  useful annotation at a real boundary.
- Keep shared module types precise and keep runtime requirements explicit.
- Use the inferred callback context for Tua game APIs. Fix an actual
  type or schema error instead of adding casts.
- Use explicit portable iterators and stock Lua/LÖVE APIs. A type
  accepted by Luau is not proof that its runtime operation is available
  in Lua 5.1.
- Keep a deliberate dynamic boundary local and documented.

## Current Boundaries

Tua does not implement Roblox's environment or depend on a Luau game
VM. Unsupported runtime builtins and VM-only constructs are rejected.
Authored executable type functions are not run by analysis. Tua's
trusted domain extensions operate on actual upstream types with bounded
source-aware facts.

## Read-only borrowed views

Use standard read-only record properties for ordinary read-only
parameters. The Tua `Readonly<T>` contract additionally preserves deep
borrowed views of records and collections, so callers can retain a
mutable original alias without introducing a runtime copy or freeze.
The checker rejects nested and indexed writes through the borrowed view,
including standard table mutators and calls that would expose it as mutable.

When a settings record includes named fields and `[string]: nil`,
`Readonly<T>` checks for extra non-nil named fields on incoming records.
This lets [prefab factories](../features/levels/prefabs.md#spawn-an-ecs-enemy) accept
settings stored in a variable or returned by a helper while catching common
misspellings. Omit the indexer to allow extra fields. This check uses static
types and cannot validate data loaded at runtime.

See the [read-only feature example](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/readonly.tua)
for supported uses.

## Imported values and callback results

Actual inferred module results retain their concrete shapes through
require and re-exports. Generated definitions and source-aware Tua
domain extensions preserve the parameter and result types of
game-specific callbacks. An explicit `unknown` or `any` boundary
changes what the checker can prove; neither should be inserted just
to make a rejected configuration type-check.
