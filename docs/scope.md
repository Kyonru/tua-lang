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
  raises one error with every message, newest first.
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

Register one cleanup per owner. An ECS world is one entry, not one per entity.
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
