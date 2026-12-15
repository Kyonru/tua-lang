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
| `.tdialogue` | Reads a [dialogue script](dialogue/index.md) and builds Lua data for the player. |

## Names And Keywords

Use ordinary Lua identifiers, locals and blocks. Luau supports annotations,
type aliases, generics, conditional expressions, interpolated strings,
`continue`, and compound assignments. Use the libraries available on your
selected target. Builds use stock Lua execution, and analysis only runs
trusted, built-in type functions.

## Find A Feature

### Types And Data

- [Luau typing](typing.md) covers annotations, aliases, records,
  arrays, dictionaries, unions, narrowing and generic types.
- [Read-only borrowed views](typing.md#read-only-borrowed-views) describe
  immutable access without changing the original mutable object.

### Functions And Objects

- [Function types](typing.md#function-types) covers parameters, optional
  arguments, result packs and ordinary generic functions.
- [Objects and prototypes](classes.md) covers table/metatable constructors,
  methods, composition and structural contracts.

### Modules And Lua

- [Modules and imports](modules.md) explains canonical runtime modules,
  explicit exported types and erased type-only dependencies.
- [Lua interop](lua-interop.md) covers existing Lua files, LuaCATS and
  declaration interfaces.
- [Lua basics](lua-basics.md) gives a portable runtime foundation.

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
used only in an annotation; see [erased type-only modules](modules.md#share-types-without-loading-code).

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
`round`, `smoothstep`, `rgb`, and `rgba`. Each helper adds a small guarded Lua
definition only to a generated file that uses it. See
[Game Math Helpers](vectors.md#game-math-helpers) for every signature and
usage examples.

### Read-only Views

Use `Readonly<T>` for a statically checked, deep borrowed view of records and
collections. Reads retain payload types; writes and mutable parameter escapes
are rejected. This annotation erases without freezing mutable aliases or copying
snapshots. See [read-only contracts](typing.md#read-only-borrowed-views).

### Feature Guides

Use these guides for optional game APIs and their runtime requirements.

- [Sprites And Animation](sprites.md)
- [Vectors And Game Math](vectors.md)
- [Signals](signals.md)
- [State Stores](stores.md)
- [Typed Save Contracts](save-contracts.md)
- [State Machines](state-machines.md)
- [Input](input.md)
- [Tweening](tweening.md)
- [Camera](camera.md)
- [Shöve virtual resolution and render layers](shove.md)
- [Experimental 3D boxes](scene3d.md)
- [Procedural Game Helpers](roguelike.md)
- [Behavior Trees](behavior-trees.md)
- [Entity Component Systems](ecs.md)
- [Object Pooling](object-pooling.md)
- [Bounded Queues](bounded-queues.md)
- [Audio Systems](audio.md)
- [Dialogue](dialogue/index.md) and its [script dialect](dialogue/dialect.md)

Helpers lower to ordinary LOVE calls or bundled Lua modules. The build includes
a helper runtime only when the source uses that feature, and a compatible
project-provided module can replace the bundled implementation.

## Primitive Types

Use `number`, `string`, `boolean`, `nil`, `unknown`, `never` and
explicit `any` trust boundaries. See [Typing](typing.md#type-forms).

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
behavior across objects. See [Objects and prototypes](classes.md).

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

## LOVE Assets And Callbacks

Tua includes built-in LOVE knowledge for common game code. Asset loader helpers
infer LOVE object types and emit ordinary LOVE API calls:

### Asset Loaders

```tua
local player = image "assets/player.png"
local jump = sound "assets/jump.wav"
local theme = music "assets/theme.ogg"
local ui = font("assets/ui.ttf", 18)
local wave = shader "assets/wave.glsl"
local pixels = imageData "assets/player.png"
local target = canvas(320, 180)
local frame = quad(0, 0, 16, 16, 64, 64)
local batch = spriteBatch(player, 128)
local sparks = particles(player, 64)
```

Emitted Lua:

```lua
local player = love.graphics.newImage("assets/player.png")
local jump = love.audio.newSource("assets/jump.wav", "static")
local theme = love.audio.newSource("assets/theme.ogg", "stream")
local ui = love.graphics.newFont("assets/ui.ttf", 18)
local wave = love.graphics.newShader("assets/wave.glsl")
local pixels = love.image.newImageData("assets/player.png")
local target = love.graphics.newCanvas(320, 180)
local frame = love.graphics.newQuad(0, 0, 16, 16, 64, 64)
local batch = love.graphics.newSpriteBatch(player, 128)
local sparks = love.graphics.newParticleSystem(player, 64)
```

Values inferred as LOVE objects expose method completions, hover, and signature
help:

```tua
player:setFilter("nearest")
local width = player:getWidth()
jump:play()
```

Asset tooling follows lexical bindings: a local, parameter or global function
that shadows a loader such as `image` is treated as your function. Its strings
are not asset references, path suggestions or asset-file rename targets. A
shadowed `love` table is likewise excluded from native constructor metadata.
Builtin loaders keep path suggestions while their strings are unfinished.

Asset-path completion works in helpers such as `image "..."` and native LÖVE
constructors such as `love.graphics.newImage("...")`. Suggestions are filtered
by loader kind. Hover shows asset metadata, Go to Definition opens the
indexed asset, and Find All References locates checked loader calls in the
owning project. Direct LÖVE loaders in stock LuaJIT files keep their asset
navigation when the file uses LuaJIT-only syntax. Diagnostics report missing
files, unsupported formats, and loader mismatches. See
[Language Server](lsp.md) for editor behavior and limitations.

A local that holds a shader asset also checks the uniform names it is sent.
LOVE raises an error at runtime when `Shader:send` or `Shader:sendColor` names
a uniform the shader does not declare, so Tua reports `TL2013` for a literal
name that no `uniform` or `extern` declaration in the shader file matches:

```tua
local wave = shader "assets/wave.glsl" -- declares `extern number time;`
wave:send("time", love.timer.getTime())
wave:send("tim", 0) -- TL2013: did you mean `time`?
wave:send("light" .. tostring(index), color) -- needs a uniform such as `light2`
```

A name built around one value, as in `"light" .. index .. "Color"` or
`string.format("light%dColor", index)`, is expanded when the value comes from a
numeric `for` loop with literal bounds. Each generated name is checked, so a
loop that runs one step past the declared uniforms is reported:

```tua
for i = 1, 4 do -- the shader declares light1Color through light3Color
  wave:send("light" .. i .. "Color", { 1, 1, 1 }) -- TL2013: no `light4Color`
end
```

Other runtime values only require some declared uniform that fits the pattern.

LOVE also rejects a declared uniform that the shader never reads, because the
GLSL compiler removes it. Tua reports warning `TL2014` when such a uniform is
sent. For optional uniforms, use `if shader:hasUniform("time") then` around
the send. Within that branch, Tua skips `TL2014` for the same local shader
and uniform name. A reassignment or nested function ends that guarantee.
Tua still checks the name and the value type.

Tua reports error `TL2015` when a sent value is provably incompatible with the
uniform's GLSL type: scalars need numbers or booleans, vectors need component
tables, matrices accept flat tables or rows (`mat4` also accepts a LOVE
`Transform`), and texture uniforms need compatible textures or canvases.
Literal vector and matrix tables are checked for missing components;
`sendColor` requires `vec3` or `vec4` and accepts three or four components.

```tua
wave:send("time", {}) -- TL2015: time expects a number
wave:send("time", 0)  -- accepted
```

These checks preserve `any` and uncertain unions. Unknown table lengths are
not checked for component count. Numeric strings, raw `Data` sends, matrix
layout overloads, and extra values ignored by LOVE remain accepted. Texture
dimensions and raw-data sizes are not statically checked.

For optional or platform-dependent uniforms, `ShaderScan.safe_send` checks
`Shader:hasUniform` before sending. A missing or optimized-out uniform is
skipped and warned about once per shader and name; the function returns
`false`. A successful send returns `true`:

```tua
local wave = shader "assets/wave.glsl"
ShaderScan.safe_send(wave, "desktopOnlyGlow", glow)
```

Using `ShaderScan` bundles its small runtime module into the build. For
required uniforms, prefer ordinary `:send` so Tua can report misspelled names
and incompatible values directly. The optional-send behavior is inspired by
the MIT-licensed [LÖVE ShaderScan project](https://github.com/idbrii/love-shaderscan);
Tua provides its own implementation and editor integration.

The editor also completes uniform names, shows their declarations and expected
Lua values on hover, and navigates to GLSL declarations (including both stage
sections). See [shader uniform editing](lsp.md#shader-uniform-editing).

Names held in variables are not checked, and neither are shaders whose
uniforms come from uniform blocks or preprocessor macros.

Shader files with neither an `effect` nor a `position` entry point report
`TL2017` at their loader, including when external shader validation is disabled.
Macro-generated declarations and unsupported shader constructs are left to the
external validator. This check does not require LÖVE to be installed.

Enable `[shaders] warn_unsent = true` for the optional `TL2018` warning when a
read uniform has no traced send anywhere in the project. Uniform initializers
and unread uniforms are excluded. Returning, storing, aliasing, reassigning,
or passing a shader to unknown code suppresses this warning for that asset;
dynamic shader loading suppresses the project-wide lint. Static sends in other
files and matching dynamic-name patterns count as possible sends. This is a
conservative hint about the initial value, not proof of a rendering bug.

Literal long strings passed as the single argument to
`love.graphics.newShader([[ ... ]])` share uniform name/value checks,
completion, hover, and definition with shader assets. Definitions and compiler
errors point into the original Luau or Lua string. Metadata is built during file
analysis, so editor requests do not parse GLSL or read files. The optional
external validator runs in its existing background worker.

Concatenated/generated shader source, quoted source strings, and separate
vertex/pixel arguments are outside this inline support. Long strings containing
ordinary asset paths keep file-based behavior. The unsent-uniform lint currently
covers file assets only.

### LOVE Methods And Callbacks

Prefer `:` for LOVE object methods. These methods usually need `self`, and Lua
passes `self` automatically for colon calls. When a call to a known LOVE method
omits the receiver, `TL4018` suggests a colon call such as
`player:setFilter("nearest")`. Luau also checks the actual argument types.
Editor completions for LOVE methods prefer
colon-call snippets; accepting a method completion after `player.setF` can
replace the dot with `:`.

Completion after `function love.` inserts callback snippets. Known callbacks
infer unannotated parameter types, such as `dt: number` in `love.update(dt)`.
Explicit annotations take precedence, and a local `love` table keeps its own
types. Unused trailing parameters may be omitted; incompatible declarations
report `TL5006`.

Code actions can fix callback-name typos and colon calls, convert supported
constructors to helpers, add missing core callbacks, and organize imports.
See [Language Server](lsp.md) for the available editor actions.

### LOVE Color Values

Use the built-in `LoveColor` alias for shared color fields and parameters:

```tua
local background: LoveColor = { 0.1, 0.2, 0.3 }
local shadow: LoveColor = { 0, 0, 0, 0.5 }
love.graphics.setColor(background)
```

`LoveColor` is a `{ number }` alias. Supply RGB or RGBA components in LOVE's
usual 0–1 range; the type checker validates component types, but does not
enforce array length or numeric bounds.

## Practical Metatable Typing

Use an ordinary shared prototype, explicit receiver annotation and
real `setmetatable` construction. Preserve shared methods, constructor
order and private mutable instance defaults. Do not assume
Luau-specific table metamethods are supported by Lua 5.1 or LuaJIT.
See [Objects and prototypes](classes.md).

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

See [Typing](typing.md), [Configuration](configuration.md),
[Architecture](architecture.md) and [Releases](releases.md).
