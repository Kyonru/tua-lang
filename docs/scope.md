---
icon: lucide/eraser
---

# Cleanup scopes

Use `Scope` to clean up everything one part of a game started, such as a level,
a wave or a dialogue. Register each cleanup as you start something, then close
the scope once to run them all.

The runtime is bundled when referenced. Plain Lua projects can use
`require("tuascope")`.

## Register cleanup where you start something

```luau
local events = signal()
local settings = store({ volume = 1 })

local function startLevel(scope: Scope)
  local tiles = love.graphics.newImage("tiles.png")
  scope:defer(function()
    tiles:release()
  end)

  local onHit = events:on("player.hit", function(damage: number)
    print("hit", damage)
  end)
  scope:defer(function()
    events:off("player.hit", onHit)
  end)

  scope:defer(settings:watch("volume", function(volume: number)
    love.audio.setVolume(volume)
  end))
end

local level = Scope.new()
startLevel(level)

-- When the level ends:
level:close()
```

A store's `watch` and `subscribe` return the function that stops them, so you
can pass that function to `defer` directly. A cleanup may return values; the
scope ignores them.

## How closing works

- Cleanups run last added first. If you register each one right after starting
  something, the things that depend on it are cleaned up before it is.
- Each cleanup runs once. Closing a closed scope does nothing.
- A failing cleanup does not stop the others. After the last one, `close`
  raises one error with every message, newest first. An error object that
  cannot be converted to text gets a placeholder.
- Adding to a closed scope raises an error. A cleanup cannot add to the scope
  that is closing.
- `scope:isClosed()` reports whether closing has started. Use it to ignore calls
  that arrive late, such as a callback from a timer.
- Cleanups run during `close`, before it returns.

## Child scopes

`scope:child()` creates a scope that its parent closes. Close the child early to
end one part, such as a wave, while the rest keeps running. A child closed early
leaves its parent, so a long-lived parent does not hold finished children.

```luau
local level = Scope.new()
local wave = level:child()
wave:defer(function()
  print("wave over")
end)

wave:close() -- ends the wave now
level:close() -- the wave is already closed, so it does not run again
```

## Spawn with rollback

Use `parent:spawn(factory)` when several steps must succeed together. The
factory runs synchronously with a fresh child scope and returns one instance.
Return the child as part of the handle if callers need to remove it early.

| Factory outcome | What the caller receives |
| --- | --- |
| Returns a non-nil value with the child open | That value. The parent owns the child |
| Raises an error | The original error after cleanup. A cleanup failure adds its message |
| Returns nil or closes the child or parent before returning | An error after cleanup |

Register a cleanup as soon as you acquire each resource. Closing a scope
can only undo work registered with it. See [Spawn prefabs from a level](levels/prefabs.md)
for a complete example and level-wide rollback.

## Spawn a batch

Use `parent:spawnBatch(placements, create, dispose)` for objects that leave
together. A batch owns one child scope and calls the same cleanup function
for every item. For example, build an ECS entity for each marker.

```tua
local level = Scope.new()
local world = ECS.world()
local function create(id: string)
  return { id = id, entity = world:create() }
end
local batch = level:spawnBatch({ "dock", "exit" }, create, function(marker)
  world:destroy(marker.entity)
end)
assert(batch.items[1].id == "dock")
batch.life:close()
level:close()
```

Pass a dense array. Each call to `create(placement)` must return one non-nil
item. If it raises an error or returns nil, the batch disposes of the items
already returned in reverse order. The factory is responsible for any work
it starts before it returns an item. Use `spawn` for an object that needs
several cleanup steps during construction or independent removal.

Closing `batch.life` or its parent disposes of each item once, even if you
reorder or filter `batch.items`. The list retains the handles after closing.
Check `batch.life:isClosed()` before using them.

## Closing does not save

A save binding's `dispose()` does not write unsaved changes, so closing a scope
never saves the game. Call `flush()` first when the game needs a final
checkpoint:

```luau
function love.quit()
  local ok, issue = persistence:flush()
  if not ok and issue then
    print(issue.code, issue.message)
  end
  game:close()
end
```

See [save contracts](save-contracts.md) for the binding.

## What to register

Register one cleanup per owner. Clear the whole ECS world if its entities
share a lifetime. Give an independently removable entity its own cleanup.
Objects that need no cleanup, such as plain tables, register nothing.

| Helper | Cleanup to register |
| --- | --- |
| [State stores](stores.md) | The function that `subscribe` or `watch` returned |
| [Signals](signals.md) | `bus:off(name, handler)` |
| [Tween](tweening.md) | `tween:stop()` |
| [Timers](timers.md) | `handle:cancel()` for one timer, or `group:clear()` for a group the scope owns alone |
| [Resources](resources.md) | Nothing: `assets:scope(scope)` registers the view's cleanup itself |
| [Audio voices](audio/playback.md) | `voice:stop()`, or `audio:stopBus(name)` for a whole bus |
| [ECS](ecs.md) and [object pools](object-pooling.md) | `world:clear()` and `pool:clear()` |
| Dialogue players and save bindings | `:dispose()` |
| LÖVE objects | `:release()` |

## Screen visits

Each [screen](screens.md) visit owns a scope that its stack closes when the
screen leaves. `visit:defer` adds to it, and `visit:child()` returns a `Scope`
for code that takes one:

```luau
local game: Screen<> = {
  enter = function(visit: ScreenVisit)
    startLevel(visit:child())
  end,
}
```

A visit has no `close` method. Its stack decides when the visit ends.

## Plain Lua

```lua
local Scope = require("tuascope")

local scope = Scope.new()
scope:defer(function()
  print("closed")
end)
scope:close()
```

The feature tour in `examples/features/src/cleanup_scope.tua` shows a scope with
a child, a store watcher and a signal handler.
