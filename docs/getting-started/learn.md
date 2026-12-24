---
icon: lucide/book-open
---

# Learn Luau with Tua {#learn-tua}

Build a small LÖVE project with standard Luau. You'll describe game data with
types, call a checked module, and connect it to ordinary LÖVE callbacks.
Tua checks the source with Luau and compiles it to Lua for LÖVE.

New to Lua? Read [Lua Basics](lua-basics.md) for tables, truthiness, and colon
calls. Before starting, follow the [Quickstart](quickstart.md) to initialize a project
and open `src/main.tua` in VS Code.

## 1. Type Values And Functions

In `src/main.tua`, give the function parameter and result explicit types.
The checker infers the types of the locals from their initializers.

=== "Luau source"

    ```luau
    local score = 0
    local title = "Tiny Arena"
    local running = true

    local function addScore(amount: number): number
      score += amount
      return score
    end

    print(title, running, addScore(10))
    ```

=== "Generated Lua"

    ```lua
    local score = 0
    local title = "Tiny Arena"
    local running = true

    local function addScore(amount)
      score = score + amount
      return score
    end

    print(title, running, addScore(10))
    ```

The annotations disappear from generated Lua. The checker still uses them to
reject calls such as `addScore("ten")`, and the editor uses them for hover,
completion, signature help, and inlay hints.

!!! tip "Annotate shared boundaries"
    Add explicit types when they help describe function parameters, returns,
    module APIs, record fields, or state tables. Use `any` for deliberately
    dynamic boundaries.

## 2. Describe Game Data

Replace `src/main.tua` with the next example. Use `type` aliases to describe
table shapes; this step also introduces a literal string union, an optional
field, an inferred array, and nil narrowing:

=== "Luau source"

    ```luau
    type Direction = "left" | "right"

    type Player = {
      name: string,
      x: number,
      hp: number,
      direction: Direction,
      nickname: string?,
    }

    local player: Player = {
      name = "Mina",
      x = 80,
      hp = 100,
      direction = "right",
    }

    local inventory = { "key", "potion" }
    table.insert(inventory, "map")

    local function label(value: string | nil): string
      if value ~= nil then
        return value
      end

      return "empty"
    end

    print(label(player.nickname), inventory[1])
    ```

=== "Generated Lua"

    ```lua
    local player = {
      name = "Mina",
      x = 80,
      hp = 100,
      direction = "right",
    }

    local inventory = { "key", "potion" }
    table.insert(inventory, "map")

    local function label(value)
      if value ~= nil then
        return value
      end

      return "empty"
    end

    print(label(player.nickname), inventory[1])
    ```

The important pieces are:

- `type Player = { ... }` describes a Lua table and emits no runtime code.
- `nickname: string?` means the field may be absent.
- `string | nil` means the value may be either type.
- checking `value ~= nil` narrows the value to `string` inside that branch.
- `"left" | "right"` limits a value to those exact strings and powers value
  completion.
- `{ "key", "potion" }` is inferred as `{ string }`; array indexing and
  `ipairs(...)` retain the element type.

Table literals build ordinary Lua tables. An annotation such as `player: Player`
lets the checker validate the initializer against the declared shape.

## 3. Write A Module

Create `src/player.tua`. Keep the type private and return a normal Lua module
table:

=== "Luau source"

    ```luau
    type Player = {
      name: string,
      x: number,
      hp: number,
    }

    local function new(name: string): Player
      return {
        name = name,
        x = 80,
        hp = 100,
      }
    end

    local function move(player: Player, distance: number)
      player.x += distance
    end

    return {
      new = new,
      move = move,
    }
    ```

=== "Generated Lua"

    ```lua
    local function new(name)
      return {
        name = name,
        x = 80,
        hp = 100,
      }
    end

    local function move(player, distance)
      player.x = player.x + distance
    end

    return {
      new = new,
      move = move,
    }
    ```

Tua indexes simple returned module tables. A caller gets completion for `new`
and `move`, the `new` result keeps its `Player` fields, and definitions and
rename work across the module boundary.

Use `require("player")` for a project-root module or `require("./player")` to
resolve a sibling relative to the source file. Both load `player` in this
example. See [Modules and Imports](../luau-and-lua/modules.md) for other require paths.

## 4. Connect the module to LÖVE {#4-connect-the-module-to-love}

Replace `src/main.tua` with the module consumer and ordinary LÖVE callbacks.

=== "Luau source"

    ```luau
    local Players = require("player")
    local player = Players.new("Mina")

    function love.update(dt: number)
      Players.move(player, 120 * dt)
    end

    function love.draw()
      love.graphics.print(player.name, player.x, 80)
    end
    ```

=== "Generated Lua"

    ```lua
    local Players = require("player")
    local player = Players.new("Mina")

    function love.update(dt)
      Players.move(player, 120 * dt)
    end

    function love.draw()
      love.graphics.print(player.name, player.x, 80)
    end
    ```

The built-in LOVE catalog knows callback parameters and LOVE object methods.
It supplies completion, hover, signatures, and callback diagnostics without a
project-local LOVE definition file.

Use `love.load` for one-time setup, `love.update(dt)` for simulation, and
`love.draw` for rendering. `dt` is elapsed time in seconds, so multiplying speed
by `dt` makes movement independent of the frame rate. Load reusable images,
fonts, and sounds during setup rather than recreating them every draw call.

LOVE object methods normally use Lua's colon syntax, such as
`image:setFilter("nearest")`, because `:` passes the receiver as `self`. Tua
warns when a known LOVE method is called with an incorrect dot form.

Run **Tua: Run LOVE Project** from the command palette. The extension builds
the project, launches LOVE, and streams runtime output into the focused task
terminal. Use **Tua: Stop LOVE Project** when you are done.

## 5. Use Objects And Shared Methods When They Fit

Ordinary Lua tables and shared prototype methods remain available.
A structural receiver type describes the data required by a method:

```luau
type CounterData = { value: number, history: { number } }
local Counter = {}
Counter.__index = Counter

function Counter.new()
  local data: CounterData = { value = 0, history = {} }
  return setmetatable(data, Counter)
end

function Counter.add(self: CounterData, amount: number)
  self.value += amount
  table.insert(self.history, self.value)
end

local counter = Counter.new()
counter:add(10)
print(counter.value)
```

The constructor allocates each instance's own history. Methods are shared,
and `counter:add(10)` passes the counter as the receiver.
Use [structural contracts and composition](../luau-and-lua/classes.md) for unrelated objects
that need the same update behavior.

## 6. Check, Build, And Inspect

VS Code reports syntax and type diagnostics while you edit. These commands are
the useful daily loop:

- **Tua: Explain Type / Why Is This Any?** shows where a selected type came
  from or where information became dynamic.
- **Tua: Open Generated Lua Beside Tua** saves and rebuilds the active source,
  then opens its freshly emitted Lua beside it.
- **Tua: Select Inlay Hint Mode** controls inferred type and parameter hints.
- **Tua: Run LOVE Project** builds and runs the configured LOVE output.
- **Tua: Debug LOVE Project** builds and launches source-mapped Lua debugging,
  so breakpoints and stack frames return to the original `.tua` or `.luau` source. See
  [Debugging](../tooling/debugging/index.md) for setup and launch guidance.
- **Tua: Focus Output** opens language-server, build, and runtime logs.

With the standalone CLI installed, the equivalent terminal commands are:

```bash
tua check
tua build
tua watch
```

`check` reports diagnostics, `build` writes `.lua` files under the configured
output directory, and `watch` rebuilds after source, asset, or configuration
changes. Treat the output directory as generated code; edit files under `src/`.

## Next Steps

- [Language](../luau-and-lua/language/index.md) is the syntax reference.
- [Modules And Imports](../luau-and-lua/modules.md) explains runtime APIs versus type exports.
- [Classes](../luau-and-lua/classes.md) covers imported instances, inheritance, and initialization.
- [Comments And Documentation](../luau-and-lua/comments.md) explains API documentation and annotations.
- [Typing In Tua](../luau-and-lua/typing.md) covers inference, type forms, narrowing, shared
  types, and declaration-only `.d.tua` modules in one focused guide.
- [Lua Interop](../luau-and-lua/lua-interop/index.md) covers `.lua` modules and LuaDoc annotations.
- [Configuration](configuration/index.md) documents project paths, diagnostics,
  formatting, LuaJIT guidance, and editor settings.
- [Sprites And Animation](../features/sprites.md), [Vectors And Game Math](../features/vectors.md),
  [Signals](../features/signals.md), [Input](../features/input.md), [State Stores](../features/stores.md),
  [State Machines](../features/state-machines.md), [Entity Component Systems](../features/ecs.md),
  [Object Pooling](../features/object-pooling.md), and [Audio Systems](../features/audio/index.md) cover
  optional game-focused runtime domains.
- [Examples](examples.md) lists runnable feature and LOVE projects.
