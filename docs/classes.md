---
icon: lucide/boxes
---

# Objects, Prototypes And Structural Contracts

Standard Luau Tua uses ordinary Lua tables, functions, metatables and
structural types. No new runtime object system is required. Prefer typed
data for data-only values; use a prototype or composition when an object
owns methods. A project using the Luau language marker does not accept
the legacy brace-class, inheritance, protocol or `Self` syntax.

## Create An Instance

```luau
type CounterData = { value: number }

local Counter = {}
Counter.__index = Counter

function Counter.new(value: number)
  return setmetatable({ value = value }, Counter)
end

function Counter.increment(self: CounterData, amount: number): CounterData
  self.value += amount
  return self
end

local counter = Counter.new(1)
counter:increment(2)
assert(counter.value == 3)
```

The receiver annotation states the fields the method uses. A colon call
passes the same receiver as `Counter.increment(counter, 2)`. The table
initializer owns instance-specific state; the method table is shared.
The generated Lua has exactly the ordinary metatable model.

## Inheritance And Polymorphism

For gameplay objects, explicit composition is often clearer than a
hierarchy. Shared behavior can be copied from a prototype's method
table or delegated to an object. Preserve the original constructor
order and instance defaults when migrating a legacy superclass.

```luau
type Actor = {
  elapsed: number,
  update: (Actor, number) -> (),
}

local function makeFighter(): Actor
  return {
    elapsed = 0,
    update = function(self: Actor, dt: number)
      self.elapsed += dt * 2
    end,
  }
end

local function makeMage(): Actor
  return {
    elapsed = 0,
    update = function(self: Actor, dt: number)
      self.elapsed += dt * 3
    end,
  }
end

local actors: { Actor } = { makeFighter(), makeMage() }
for _, actor in ipairs(actors) do
  actor:update(0.5)
end
assert(actors[1].elapsed == 1 and actors[2].elapsed == 1.5)
```

Both implementations satisfy the same structural contract.
The [polymorphism feature example](../examples/features/src/polymorphism.tua)
shows a mixed update loop and explicit adapters.

### Generic Classes

A typed generic factory preserves the relation between its arguments and
its result without class-specific grammar:

```luau
type Box<T> = { value: T }

local function newBox<T>(value: T): Box<T>
  return { value = value }
end

local score = newBox(10)
local name = newBox("Mina")
```

The checker infers number and string for these distinct instances. There
is no runtime generic parameter.

## Generic Protocol Bounds

Use a structural function-valued record where a subsystem requires
specific operations. Standard intersections such as `T & Updatable`
can retain a concrete type together with its required shape when the
upstream checker can prove the relation. Do not add a cast to silence an
incompatible receiver or callback.

## Protocol Contracts

```luau
type Updatable = {
  update: (number) -> (),
  progress: () -> number,
}

local function makeClock(): Updatable
  local elapsed = 0
  return {
    update = function(dt: number)
      elapsed += dt
    end,
    progress = function()
      return elapsed
    end,
  }
end
```

An object need not inherit from any common base to meet this contract.
Method-only legacy protocols migrate to this pattern or explicit
receiver-style structural methods.

## Fields And Method Syntax

Use the same Lua function and table syntax for fields, methods and
constructors. Shared methods should not copy mutable defaults between
instances. Apply defaults at the actual construction boundary; use a
nil check when false is a valid field value.

For metatable identity checks, use ordinary `getmetatable` tests or a
named predicate. A runtime equality test does not automatically
establish a new static structural type. Standard Luau discriminants
often provide more useful branch narrowing.

## Import A Constructor And Its Instance Type

Export the type alias and runtime constructor from the source module:

```luau
export type Player = { name: string, health: number }
local function new(name: string): Player
  return { name = name, health = 100 }
end
return { new = new }
```

A consumer with an existing runtime require can name the exported type
through that binding. See [Modules And Imports](modules.md) for the
erased type-only form.

## Documentation And Navigation

The shared upstream parser and checker support ordinary function
definitions, inferred member types and navigation. Keep documentation
comments near public methods and constructor boundaries. In a game
domain, let actual ECS, Signal, Store, Save and other Tua contracts
supply callback and configuration types rather than annotating every
call site.

## Initialization Order And Generated Lua

The migration from old brace classes is a reviewed source change, not
an automatic runtime rewrite. Preserve default evaluation order,
constructor calls, virtual dispatch, and object identity. A metatable
pattern must work in stock Lua 5.1 and LuaJIT: do not depend on
Luau-only table metamethods or library APIs.
