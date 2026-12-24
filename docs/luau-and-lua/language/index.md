---
icon: lucide/code-2
---

# Luau in Tua {#language}

Tua uses standard [Luau syntax](https://luau.org/syntax/) and upstream
[Luau type analysis](https://luau.org/types/). It compiles Luau to Lua
5.1-compatible source for stock Lua, LuaJIT, and LÖVE. The target in
`tua.toml` determines which runtime operations are available.

Both typed suffixes use the same Luau grammar and type checker by default.
They work with or without an explicit `language = "luau"` setting, including
when opened as standalone files.

| File | How Tua handles it |
| --- | --- |
| `.tua` or `.luau` | Checks Luau and emits Lua. Both suffixes can be used in the same project. |
| `.lua` | Keeps ordinary Lua source. LuaCATS annotations can describe module APIs. |
| `.d.tua` or `.d.luau` | Reads a Luau declaration interface for analysis. Emits no runtime file. |
| `.tdialogue` | Reads a [dialogue script](../../features/dialogue/index.md) and builds Lua data for the player. |

## Names And Keywords

Use ordinary Lua identifiers, locals and blocks. Luau supports annotations,
type aliases, generics, conditional expressions, interpolated strings,
`continue`, and compound assignments. Use the libraries available on your
selected target. Builds use stock Lua execution, and analysis only runs
trusted, built-in type functions.

## Find A Feature

### Types And Data

- [Luau typing](../typing.md) covers annotations, aliases, records,
  arrays, dictionaries, unions, narrowing and generic types.
- [Read-only borrowed views](../typing.md#read-only-borrowed-views) describe
  immutable access without changing the original mutable object.

### Functions And Objects

- [Function types](../typing.md#function-types) covers parameters, optional
  arguments, result packs and ordinary generic functions.
- [Objects and prototypes](../classes.md) covers table/metatable constructors,
  methods, composition and structural contracts.

### Modules And Lua

- [Modules and imports](../modules.md) explains canonical runtime modules,
  explicit exported types and erased type-only dependencies.
- [Lua interop](../lua-interop/index.md) covers existing Lua files, LuaCATS and
  declaration interfaces.
- [Lua basics](../../getting-started/lua-basics.md) gives a portable runtime foundation.

## Overview

Upstream Luau defines the grammar and general type system. Tua supplies
stock-runtime definitions, inference for supported game APIs, and tools that
understand project assets and layout. The CLI, language server, local API, and
MCP use the same project analysis. Save source files as UTF-8, and use a
string escape such as `"\0"` to represent a zero byte.

## Source-To-Source Model

```luau
type Player = { name: string, hp: number }
local player: Player = { name = "Mina", hp = 100 }
player.hp -= 10
```

The compiler writes portable Lua with the same state and evaluation order:

```lua
local player = { name = "Mina", hp = 100 }
player.hp = player.hp - 10
```

Standard Luau type aliases, annotations and assertions erase. Syntax
lowering and target qualification are separate from type checking:
a valid Luau expression can use an operation that does not exist in
stock Lua 5.1. Tua diagnoses an unqualified target operation instead
of assuming Luau VM behavior.

## Semantic Model

Upstream inference determines general local, module, function and
table types. Generated LÖVE and Tua declarations describe real
runtime signatures. Trusted native extensions specialize actual
component handles, Signal payloads, Store fields, Save schemas and
configuration-derived names, including contextual callback parameters.

Unknown or ambiguous module requirements and incompatible game
contracts are diagnostics. An explicit dynamic boundary stays local;
do not add `any` or repetitive casts to hide a wrong type.

## Literal Choices And Enums

Use a union of string literals to describe named choices.

```luau
type Mode = "idle" | "walking" | "paused"
local mode: Mode = if moving then "walking" else "idle"
```

Tua can infer game API names from configuration tables that already declare them.

## Modules And Interop

Use ordinary `require("project.module")` or `require("./relative")`.
The project resolver emits one canonical Lua module identity. Both
source suffixes can coexist with plain Lua. `export type` describes an
erased type. A runtime require always executes even if its binding is
used only in an annotation; see [erased type-only modules](../modules.md#share-types-without-loading-code).

## LOVE APIs And Game Runtime Helpers {#love-focused-layer}

### LOVE API Catalog

Tua is designed around LOVE projects, so the language server includes built-in
Lua and LOVE catalogs. Those catalogs power completions, hover, signature help,
simple call diagnostics, virtual definitions, and object method knowledge.

Luau source can use Tua's game-math helpers on `math` and `love.math`.

```tua
local angle: number = math.tau
local health: number = math.clamp(rawHealth, 0, 100)
local x: number = love.math.lerp(startX, targetX, amount)
local orange = love.math.rgb(255, 128, 0)
local faded = love.math.rgba(40, 80, 255, 128)
```

The complete set is `tau`, `clamp`, `lerp`, `inverseLerp`, `remap`, `sign`,
`round`, `smoothstep`, `damp`, `rgb`, `rgba`, `hsvToRgb`, and `rgbToHsv`. Each
helper adds a small guarded Lua definition only to a generated file that uses
it. See [Game Math Helpers](../../features/vectors.md#game-math-helpers) for every signature
and usage examples.

### Read-only Views

Use `Readonly<T>` for a statically checked, deep borrowed view of records and
collections. Reads retain payload types; writes and mutable parameter escapes
are rejected. This annotation erases without freezing mutable aliases or copying
snapshots. See [read-only contracts](../typing.md#read-only-borrowed-views).

Read [LÖVE assets and callbacks](love.md) for typed asset loaders,
uniform checking, object methods and callbacks.

### Feature Guides

Use these guides for optional game APIs and their runtime requirements.

- [Sprites And Animation](../../features/sprites.md)
- [Vectors And Game Math](../../features/vectors.md)
- [Hex grids](../../features/hex-grids.md)
- [Layout](../../features/layout.md)
- [Square grids](../../features/square-grids.md)
- [Signals](../../features/signals.md)
- [State Stores](../../features/stores.md)
- [Typed Save Contracts](../../features/save-contracts.md)
- [State Machines](../../features/state-machines.md)
- [Typed resources](../../features/resources.md)
- [Screens and scene management](../../features/screens.md)
- [Cleanup scopes](../../features/scope.md)
- [Level authoring](../../features/levels/index.md) and [prefabs](../../features/levels/prefabs.md)
- [Timers and scheduling](../../features/timers.md)
- [Fixed-step simulation](../../features/fixed-step.md)
- [Collision and physics](../../features/collision/index.md)
- [Input](../../features/input.md)
- [Tweening](../../features/tweening.md)
- [Named motion, springs, inverse kinematics and ropes](../../features/motion/index.md)
- [Camera](../../features/camera.md)
- [Shader Graph](../../features/shader-graph/index.md) and [shader tooling](../../tooling/shaders.md)
- [Shöve virtual resolution and render layers](../../features/shove.md)
- [Experimental 3D boxes](../../features/experimental-3d/scene3d.md)
- [Procedural Game Helpers](../../features/roguelike.md)
- [Behavior Trees](../../features/behavior-trees.md)
- [Entity Component Systems](../../features/ecs.md)
- [Object Pooling](../../features/object-pooling.md)
- [Data structures](../../features/data-structures/index.md): [Bounded Queues](../../features/data-structures/bounded-queues.md)
  and [Priority Queues](../../features/data-structures/priority-queues.md)
- [Audio Systems](../../features/audio/index.md)
- [Dialogue](../../features/dialogue/index.md) and its [script dialect](../../features/dialogue/syntax/index.md)

Helpers lower to ordinary LOVE calls or bundled Lua modules. The build includes
a helper runtime only when the source uses that feature, and a compatible
project-provided module can replace the bundled implementation.

## Primitive Types

Use `number`, `string`, `boolean`, `nil`, `unknown`, `never` and
explicit `any` trust boundaries. See [Typing](../typing.md#type-forms).

## Inferred Local Reassignment

Use inference for ordinary local initializers; declare a wider
contract when it is not established by the initializer.
`local target: Enemy? = nil` describes a delayed value precisely.

## Type Aliases

`type Name = ...` and `export type Name = ...` are erased.
Generic aliases such as `type Box<T> = { value: T }` preserve concrete
type arguments.

## Table Shapes

`type Player = { name: string, hp: number }` describes an ordinary
Lua record. No new constructor or runtime representation is implied.

## Optional Fields

Use `field: T?` for a field that can be nil or absent. Guard a nullable
value before using it. Standard read-only properties express read
access without changing runtime data.

## Arrays, Dictionaries, And LuaDoc Tuples

Use `{ number }` for a homogeneous array, `{ [string]: number }`
for a dictionary. Stock Lua is one-based for ordinary arrays.
Multiple return values use type packs: `(number, string)`.

## Union Types

Use `number | string` and discriminated record unions. Narrow
with an actual type check, nil guard or singleton discriminant.

## Runtime Identity Checks

Use ordinary `type(value)`, metatable tests or named runtime
predicates. Legacy runtime `is` syntax is not standard Luau. A
standard `::` assertion erases but does not perform a runtime test.

## Objects and prototypes {#classes}

Use typed factories, ordinary metatables, and structural contracts to share
behavior across objects. See [Objects and prototypes](../classes.md).

## Functions, Parameters, And Returns

```luau
local function heal(hp: number, amount: number?): number
  local change = if amount == nil then 5 else amount
  return hp + change
end
```

Trailing optional arguments use nullable types. Apply defaults
inside the body rather than in a signature, and preserve nil versus
false. Multiple result types use a return pack.

## Function Types

Use `(number) -> string` or `() -> ()` (no results). Generic
functions use standard declaration binders such as
`local function identity<T>(value: T): T return value end`.
The call infers T. Actual host callback declarations and qualified
Tua domain rules supply contextual types.

## Practical Metatable Typing

Use an ordinary shared prototype, explicit receiver annotation and
real `setmetatable` construction. Preserve shared methods, constructor
order and private mutable instance defaults. Do not assume
Luau-specific table metamethods are supported by Lua 5.1 or LuaJIT.
See [Objects and prototypes](../classes.md).

## Compound Assignment

Supported operators:

- `+=`
- `-=`
- `*=`
- `/=`
- `%=`

Supported left-hand sides:

- simple names, such as `score`;
- plain field chains, such as `player.hp` or `world.player.hp`;
- indexed targets, such as `items[index].age`, `values[nextKey()]`, or `getPlayer().hp`.

```tua
score += 5
player.hp -= amount
```

Emitted Lua:

```lua
score = score + 5
player.hp = player.hp - amount
```

The right-hand side keeps its grouping, so `x *= a + b` emits
`x = x * (a + b)`.

When the target's type defines the operator through a metatable, the
right-hand side is checked against that operator. For a `Vec2`,
`velocity *= 0.98` is valid and `velocity += 2` is an error.

Indexed targets capture their receiver and final key once, before reading the old
value and evaluating the right-hand side. The update writes back to that captured
location even if the right-hand side changes the original variable or index.
Generated temporaries are scoped and avoid names already present in the source.
They introduce no function call, so varargs and coroutine yields retain their context.
A bare call such as `getPlayer() += 1` is not an assignable target.

```tua
items[nextIndex()].age += dt
```

This evaluates `nextIndex()` once. The emitter uses ordinary Lua 5.1 locals and a
`do ... end` block for the captured location. Operand type checking, comments,
and source-map provenance remain available for indexed updates.

## Boundaries

Tua targets stock Lua and LÖVE, not a Roblox environment. It does
not introduce a new runtime object system, bytecode format, package
manager or executable third-party compiler plugin registry.
Unsupported Luau VM conveniences are rejected unless a stock-compatible
implementation is qualified. Analysis never runs user project code or
authored executable type functions.

See [Typing](../typing.md), [Configuration](../../getting-started/configuration/index.md),
[Architecture](../../project/architecture.md) and [Releases](../../project/releases.md).



## Section links

Find a specific section or follow an older bookmark.

??? info "LÖVE assets and callbacks"

    - <span id="love-assets-and-callbacks"></span>[LOVE Assets And Callbacks](love.md#love-assets-and-callbacks)
    - <span id="asset-loaders"></span>[Asset Loaders](love.md#asset-loaders)
    - <span id="love-methods-and-callbacks"></span>[LOVE Methods And Callbacks](love.md#love-methods-and-callbacks)
    - <span id="love-color-values"></span>[LOVE Color Values](love.md#love-color-values)
