---
icon: lucide/package
---

# Object Pooling

Tua includes a small object pool through the built-in `objectPool` helper. It
needs no `require`, package installation, or configuration. When a build uses
the helper, Tua emits `require("tuaobjectpool")` and writes the bundled runtime
beside the generated Lua.

An object pool creates a group of reusable objects ahead of time or on demand.
Instead of allocating and abandoning a new table for every bullet, particle,
damage number, or temporary effect, the game acquires an object, uses it, and
releases it for later reuse.

The useful lifecycle is **acquire → initialize for this use → hand off to the
active owner → release exactly once**. The pool provides reusable storage and
reset hooks; the game decides when an object becomes inactive and which system
owns its release.

| Task | Start with… |
| --- | --- |
| Create a typed pool | [Create a typed pool](#create-a-typed-pool) |
| Reset and dispose values | [Lifecycle API](#lifecycle-api) |
| Decide whether pooling is appropriate | [When pooling helps](#when-pooling-helps) |
| Use a pool with ECS | [Pooling and ECS](#pooling-and-ecs) |

```mermaid
flowchart LR
    Free["Available object"] --> Acquire["Acquire"]
    Acquire --> Init["Initialize for this use"]
    Init --> Active["Game owns active object"]
    Active --> Release["Release once"]
    Release --> Free
```

## Create A Typed Pool

=== "Luau source"

    ```tua
    type Bullet = {
      x: number,
      y: number,
      active: boolean,
    }

    local bullets = objectPool({
      create = function(): Bullet
        return { x = 0, y = 0, active = false }
      end,
      reset = function(bullet: Bullet)
        bullet.x = 0
        bullet.y = 0
        bullet.active = false
      end,
      initial = 128,
    })

    local bullet = bullets:acquire()
    bullet.x = 120
    bullet.y = 80
    bullet.active = true

    bullets:release(bullet)
    ```

=== "Generated Lua"

    ```lua
    local __tua_object_pool = require("tuaobjectpool")
    local bullets = __tua_object_pool({
      create = function()
        return { x = 0, y = 0, active = false }
      end,
      reset = function(bullet)
        bullet.x = 0
        bullet.y = 0
        bullet.active = false
      end,
      initial = 128,
    })

    local bullet = bullets:acquire()
    bullet.x = 120
    bullet.y = 80
    bullet.active = true

    bullets:release(bullet)
    ```

For a particle, set fields for the new spawn after `acquire()` and release the
same value when its owner retires it:

```tua
type Particle = {
  x: number,
  y: number,
  age: number,
}

local particles = objectPool({
  create = function(): Particle
    return { x = 0, y = 0, age = 0 }
  end,
  reset = function(particle: Particle)
    particle.x = 0
    particle.y = 0
    particle.age = 0
  end,
})

local function spawnParticle(x: number, y: number)
  local particle = particles:acquire()
  particle.x = x
  particle.y = y
  return particle
end

local function retireParticle(particle: Particle)
  particles:release(particle)
end
```

Call `retireParticle` when the particle expires. If an ECS component owns it,
release it during component removal or scene cleanup.

!!! tip "Let the factory establish the item type"
    The standard Luau project checker infers the factory's actual return shape.
    Completion, hover, checking, signatures, and inlay hints carry that type
    through `bullets:acquire()`. You do not have to repeat a return annotation
    or the callback parameter annotations. An explicit `Bullet` return
    annotation is useful when you want a named shared contract.

The factory return type supplies the `reset` and `dispose` parameter types,
even when those fields appear before `create` in the options table.
Incompatible explicit hook types are reported. A dynamically typed factory
keeps its explicit dynamic boundary.

The `reset` hook runs before a released object becomes available again. Keep it
small and deterministic. If resetting fails, the object remains active instead
of entering the available stack in a partially reset state.

**Feature tour.** The tour acquires and releases typed bullets. Open
[`object_pool.tua`](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/object_pool.tua).
See the [build and run instructions](../getting-started/examples.md#examplesfeatures).

## Lifecycle API

Pools expose a deliberately small API:

| Method | Behavior |
| --- | --- |
| `acquire()` | Reuse the most recently released object or call `create`. |
| `release(object)` | Reset and return an active object; return `false` for a foreign or duplicate release. |
| `prewarm(count)` | Ensure at least `count` objects are immediately available. |
| `owns(object)` | Report whether the pool created an object. |
| `activeCount()` | Count objects currently checked out. |
| `availableCount()` | Count objects ready for reuse. |
| `capacity()` | Count all objects owned by the pool. |
| `clear()` | Call the optional `dispose` hook for every object and empty the pool. |

`initial` is equivalent to prewarming immediately after construction. Use a
`dispose` hook when pooled values own resources that need explicit cleanup:

```tua
local effects = objectPool({
  create = function(): Effect
    return makeEffect()
  end,
  reset = function(effect: Effect)
    effect:stop()
  end,
  dispose = function(effect: Effect)
    effect:releaseResources()
  end,
})
```

Calling `clear()` also disposes objects that are currently active. Do it only
when the owning scene or game state is being torn down.

Reset should remove state from the previous use, not initialize the next one.
For a projectile, clear position, velocity and visibility in `reset`; assign
its spawn position and velocity after `acquire()`. This makes the new-use
initialization visible at the call site.

## When Pooling Helps

Consider a pool when all of these are true:

- the same kind of short-lived object is created and discarded frequently;
- allocation or garbage-collection time is visible in a representative
  profile;
- every object has a clear acquire/release owner;
- resetting an object is cheaper and simpler than creating it;
- retaining the pool's peak capacity is acceptable.

Bullets, particles, collision contacts, floating text, and temporary effects
are common candidates. Prewarming can also move predictable allocation work
out of a gameplay frame.

Pooling is not automatically faster. It retains memory, adds lifecycle state,
and can hide ownership mistakes. Ordinary tables are usually clearer for
infrequent allocations, long-lived objects, configuration, scenes, and UI.
Measure the real game before and after introducing a pool.

The bundled pool keeps an explicit free-stack count and one identity-state map,
so a warmed `acquire`/`release` pair creates no garbage and does not rely on
Lua's table-length search. This only becomes important at thousands of pool
operations per frame; object construction and reset cost usually dominate.

## Pooling And ECS

ECS and pooling solve different problems:

- ECS organizes data and iterates populations by component composition.
- Object pooling reuses expensive or high-churn values.

!!! warning "Do not duplicate active ownership"
    Do not use a pool as a second list of active entities. Let ECS queries own
    population iteration and use a pool only for values whose allocation cost
    is measurable, such as complex component payloads or external LOVE objects.
    The built-in ECS clears destroyed entities from component storage, but
    allocates numeric entity IDs monotonically rather than recycling them.
    Pool payloads only when their measured allocation cost justifies it; entity
    IDs themselves do not need an object pool.

The [behavior-tree and ECS example](behavior-trees.md#use-a-tree-with-ecs-and-object-pools)
uses a pool for short-lived effect payloads while ECS owns the active enemies
and effects.

The pool tracks object identity, active state, and ownership. Duplicate and
foreign releases return `false`, making lifecycle mistakes observable without
silently corrupting the available stack.

## Editor Assistance

The language server keeps object-pool facts in the shared semantic snapshot:

- completion, hover, signature help, inlay hints, definition, and semantic
  highlighting understand `objectPool` and its lifecycle methods;
- nested option fields and callback parameters have precise hover, and
  definition on fixed fields such as `create` or `initial` opens the generated
  `ObjectPoolOptions` schema;
- a quick fix can wrap repeated zero-argument constructor calls such as
  `Bullet.new()` in a new `objectPool({...})` declaration and rewrite the
  selected call to `bulletPool:acquire()`;
- `TL5007` warns when a directly acquired same-file local, such as
  `local bullet = bullets:acquire()`, has no later same-file
  release, clear, or recognized collection cleanup;
- `Tua: Show Object Pool Explorer` opens a compiler-backed view of pool
  declarations, `acquire`, `release`, `clear`, and `prewarm` calls, and
  lifecycle warnings.

The lifecycle warning is conservative. It examines visible same-file
acquisitions and releases, using the actual checked pool methods and lexical
value binding identities. In a standard Luau project an immutable local alias
and an extracted lifecycle method can be associated with the same pool; a
foreign or shadowed pool does not count as its release. Dynamic identity
changes, ownership crossing module boundaries, and arbitrary control flow are
not proofs of cleanup.

Tua also recognizes a same-file array owner. Use `table.insert(active, item)`
in the same block as the acquisition. In a reverse loop over that array,
read `active[index]` and put the pool release immediately before
`table.remove(active, index)` on the same branch. A record field such as
`state.items` can serve as the array. A full reset can release each item in an
`ipairs(state.items)` loop and immediately replace that field with `{}`.
Both cleanup forms must use the original pool. Unmatched collection writes or
removals keep the warning visible.

For a typed ECS `world:add`, Tua can recognize a same-file system dedicated to
the receiving component on the same world. Destroy the callback's entity and
release its component value to the original pool immediately afterward on the
same branch. Tua links those operations using the actual bindings. The Explorer
shows authored operations and any remaining ownership warnings.

For another ownership transfer, keep the release in the new owner's cleanup
path. After verifying that cleanup, you can mark the specific acquisition
with an exact-code suppression:

```tua
-- Effect matches the x/y fields produced by the effects pool.
local Effect = ECS.component("Effect", { x = "number", y = "number" })
-- A system over { Effect } later calls effects:release(effect).
-- tua-ignore-next-line TL5007
local particle = effects:acquire()
world:add(entity, Effect, particle)
```

Use this only when the transfer and cleanup are real; other acquisitions
without a visible release still warn. The suppression affects the editor and
`tua check`, but does not release the object at runtime.
