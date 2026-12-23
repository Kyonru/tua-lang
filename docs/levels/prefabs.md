---
icon: lucide/boxes
---

# Spawn prefabs from a level

A **prefab** is a factory you can call many times. A crate needs its own
collider. A drone needs its own health. Both can share artwork with other
instances. In Tua, write the factory in a typed game module and use a
[scope](../scope.md) to own the things it creates.

## Try Night Shift

![One courier holds the west gate open while the second waits in the depot](../assets/examples/night-shift.png)

From [examples/framework/prefabs](https://github.com/Kyonru/tua-lang/tree/main/examples/framework/prefabs),
run `tua build` and then `love build`. Walk onto a yellow plate with **WASD**
or the **arrow keys**. Press **Space** to switch couriers and walk through
the gate. Hold **Tab** to watch the same room through a second camera.
Press **R** to reload the room.

## Write a factory

Start with a crate that has one collider. The function below runs without
graphics. Its option type supplies editor completion. The read-only parameter
accepts a saved settings table, and `[string]: nil` flags misspelled options.

```tua
type Options = {
  id: string,
  x: number,
  y: number,
  size: number?,
  [string]: nil,
}

local settings: CollisionOptions<string, string> = { layers = { "crate" } }
local space = Collision.new(settings)
local level = Scope.new()

local function spawn(at: Readonly<Options>)
  return level:spawn(function(life: Scope)
    local size = at.size or 32
    local body = space:add({
      layer = "crate",
      owner = at.id,
      x = at.x,
      y = at.y,
      width = size,
      height = size,
    })
    life:defer(function()
      space:remove(body)
    end)
    return { life = life, body = body }
  end)
end

local small = spawn({ id = "left", x = 0, y = 0, size = 16 })
local regular = spawn({ id = "right", x = 48, y = 0 })
small.life:close()
assert(space:contains(regular.body) and regular.body.width == 32)
level:close()
assert(space:inspect().colliders == 0)
space:close()
```

Register cleanup immediately after each acquisition. If a later step fails,
`spawn` closes the child before propagating the error. To cancel inside the
factory, close the child and return. The caller receives an error. Use
`pcall` at the boundary where your game can recover. For a room that must
load as a unit, wrap the whole load in another `spawn`, as
[depot.tua](https://github.com/Kyonru/tua-lang/blob/main/examples/framework/prefabs/src/depot.tua)
does. The workshop builds the replacement before closing the previous room.

## Choose an individual or shared lifetime

Use an individual crate for a breakable box. Use a batch for scenery that
leaves with the room. The workshop’s [fixtures module](https://github.com/Kyonru/tua-lang/blob/main/examples/framework/prefabs/src/fixtures.tua)
accepts the same placement data for either.

```tua
local fixtures = require("fixtures")
local level = Scope.new()
local space = fixtures.world()
local stencil = love.graphics.newFont(11)
local box = fixtures.crate(level, space, { id = "box", x = 40, y = 80 }, stencil)
local row = fixtures.crates(level, space, {
  { id = "left", x = 100, y = 80 },
  { id = "right", x = 132, y = 80 },
}, stencil)
box.life:close()
assert(space:contains(row.items[1].body))
row.life:close()
level:close()
space:close()
stencil:release()
```

The batch uses [`scope:spawnBatch`](../scope.md#spawn-a-batch) to register
one cleanup for the group. If the third placement fails, the first two
colliders are removed. Use `spawn` for objects that acquire multiple resources
and need to register each one during construction.

## Connect authored objects

The [level importer](../level-authoring.md#place-entities-and-draw-routes-in-ldtk)
can bake both settings and links. The workshop uses these rules under
`ldtk.entities.prefabs` in [depot.json](https://github.com/Kyonru/tua-lang/blob/main/examples/framework/prefabs/maps/depot.json).

```json
{
  "Gate": { "prefab": "door" },
  "Switch": { "prefab": "plate", "refs": ["Door"] },
  "Drone": { "prefab": "enemy", "numbers": ["Health", "Speed"] }
}
```

1. In LDtk, add a single **EntityRef** field called **Door** to the switch.
   Pick a gate in the same Entities layer. Give each switch its own gate.
2. Run `tua build`. The importer checks that the selected target is a mapped
   entity in that layer, level and world. A missing or null link fails the bake.
3. Create doors first and store them by `placement.id`. For each plate, read
   `assert(placement.refs).Door` and look up that ID. This works even when
   the switch appears before the gate in the file. The game checks that
   the destination actually is a door.
4. Use `placement.x` and `placement.z` as the 2D center. The workshop converts
   these centers to top-left coordinates for [collision](../collision/kinematic.md).

Moving an LDtk instance preserves its ID. Save that ID for persistent state.
An ECS entity ID or pooled table lasts only for the live instance.

## Decide who owns each part

| Part | Owner | When it ends |
| --- | --- | --- |
| Crate label font | Room [asset view](../resources.md) | The last view releases it |
| Crate collider | Individual or batch scope | Remove the crate, close the batch or unload the room |
| Plate occupants | One plate | Count distinct owners each tick, even when one has several colliders |
| Plate → gate [signal](../signals.md) | Level wiring | Removing either end disconnects it. Removing the plate requests that the gate close |
| Drone pose and health | [ECS](../ecs.md) components | Destroy the entity before returning its stats to the [pool](../object-pooling.md) |

Only the first arrival and final departure change a plate's state. A gate
waits for the doorway to clear before closing. Both
cameras draw the result of the same simulation tick. Inert crates have no
update callback.

## Spawn an ECS enemy

Use this snippet in the workshop with its [enemy module](https://github.com/Kyonru/tua-lang/blob/main/examples/framework/prefabs/src/enemy.tua).

```tua
local Enemy = require("enemy")
local level = Scope.new()
local world = ECS.world()
local patrol = Enemy.patrol(world)
local settings = {
  id = "scout",
  x = 100,
  y = 200,
  health = 50,
}
local drone = Enemy.spawn(level, world, settings)
patrol:update(1 / 120)
drone.hit(10)
level:close()
```

The factory defaults to 40 health and speed 24. It reads overrides and
initializes new component values without changing the defaults. One shared
system updates the world. If several rooms share a world, call `patrol:update(dt)`
once per simulation tick and `room.step()` once for each room. The handle
checks its scope before applying damage,
so a late hit cannot damage a new drone that reused the same stats table.

The
[workshop benchmark](https://github.com/Kyonru/tua-lang/blob/main/examples/framework/prefabs/tests/benchmark.lua)
compares handwritten cleanup, individual scopes and a shared batch.
