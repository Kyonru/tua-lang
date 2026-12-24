---
icon: lucide/workflow
---

# Entity Component Systems

Tua includes a small entity component system through the built-in `ECS`
module. It needs no `require`, package installation, or project configuration.
When a build uses `ECS`, Tua emits a bundled `tuaecs.lua` runtime beside the
generated Lua.

The earlier `ecs` global continues to work. `ECS` is the preferred name for
new Tua code; the lowercase configuration section remains `[ecs]`.

An ECS is useful when a game has many objects that share combinations of data
and are updated by the same loops. It replaces a deep object hierarchy with
three simple ideas:

- **Entity**: a numeric ID for one game object.
- **Component**: one kind of data, such as position, velocity, health, or a
  sprite.
- **System**: behavior applied to every entity with a required set of
  components.

Build from data outward: define component schemas, create a world, attach
values to entities, then make a query or system for the combinations a loop
needs. Keep scene control and a few long-lived objects as ordinary Tua unless
composition and population iteration make ECS clearer.

| Task | Start with… |
| --- | --- |
| Create and update a first entity | [Start with one moving entity](#start-with-one-moving-entity) |
| Read or remove optional data | [Worlds and queries](#worlds-and-queries) |
| Type components shared across modules | [Bind a component reader](#bind-a-component-reader) |
| Inspect source structure or live state | [ECS Explorer](#ecs-explorer) |

```mermaid
flowchart LR
    P1["Entity 1"] --> Pos["Position"]
    P1 --> Vel["Velocity"]
    P2["Entity 2"] --> Pos2["Position"]
    Pos --> Query["Query: Position + Velocity"]
    Vel --> Query
    Query --> Move["Movement system"]
```

A movement query visits Entity 1 because it has both required components.
Entity 2 has no Velocity, so it stays outside that query.

## Start With One Moving Entity

=== "Luau source"

    ```tua
    local Position = ECS.component("Position", { x = "number", y = "number" })
    local Velocity = ECS.component("Velocity", { x = "number", y = "number" })

    local world = ECS.world()
    local player = world:create()

    world:add(player, Position, { x = 120, y = 80 })
    world:add(player, Velocity, { x = 30, y = 0 })

    local movement = ECS.system(world, { Position, Velocity }, function(_, position, velocity, dt)
      position.x += velocity.x * dt
      position.y += velocity.y * dt
    end)

    function love.update(dt: number)
      movement:update(dt)
    end
    ```

=== "Generated Lua"

    ```lua
    local ECS = require("tuaecs")
    local Position = ECS.component("Position", { x = "number", y = "number" })
    local Velocity = ECS.component("Velocity", { x = "number", y = "number" })

    local world = ECS.world()
    local player = world:create()

    world:add(player, Position, { x = 120, y = 80 })
    world:add(player, Velocity, { x = 30, y = 0 })

    local movement = ECS.system(world, { Position, Velocity }, function(_, position, velocity, dt)
      position.x = position.x + velocity.x * dt
      position.y = position.y + velocity.y * dt
    end)

    function love.update(dt)
      movement:update(dt)
    end
    ```

The component order in `ECS.system(world, { Position, Velocity }, callback)`
is also the callback data order. The callback receives the entity ID first and
`dt` last. For a literal component list, unannotated callback parameters inherit
the component schemas, with a numeric entity ID and `dt`.

Tua completes the built-in module and its methods, shows named signatures and
short API documentation, checks static component values, and reports unknown
components in queries. These checks use the parsed program and project type
information, so declarations and calls may span lines, imported components are
resolved through their module exports, and an inferred or annotated variable
can be passed to `world:add`. Values whose type is genuinely dynamic remain
permissive.

`world:add` reports `TL5002` for a value that fails the component contract
or has an undeclared named field in an inline record. A previously constructed
table can carry additional data as long as it satisfies the component contract.

An empty literal component list in `world:query` or `ECS.system` reports
`TL5003`. An operand with an incompatible checked type reports the upstream
type diagnostic `TL1100`.

Static component schemas also flow through `world:get`, `world:add`,
and `world:remove`, so returned values expose their fields without local
annotations.

Component schema strings may name local aliases or imported types;
these references and their alias dependencies count as type uses for unused-type
and unused-import diagnostics. Go to Definition opens the authored type alias,
and Find All References includes schema labels alongside type annotations.
Unrelated strings and shadowed ECS modules do not count as type references.
Typing `ECS component` also offers a complete starter snippet.

**Feature tour.** The tour defines components, spawns entities and updates a query. Open
[`ecs.tua`](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/ecs.tua).
See the [build and run instructions](../getting-started/examples.md#examplesfeatures).

## ECS Explorer

Run **Tua: Show ECS Explorer** from VS Code to inspect the current project's
static ECS structure. The compiler-backed view lists components, systems, and
standalone or system-owned queries without reparsing source in the extension.
Selecting a component shows its schema, every resolved system access, and every
relevant query. Select a related system or query to inspect it in place, then
follow its component row back; the adjacent **Source** action opens the exact
component reference without changing the explorer selection.

With the opt-in development Runtime Inspector enabled, expand a sampled entity
and choose **Find static systems and queries** under a component. The explorer
filters to every declaration with that runtime component name, then shows the
systems and queries indexed for each one. If several declarations share a
name, it shows all of them instead of assuming which one the running entity
uses. The runtime snapshot and the static relationships remain separate.

System access is inferred conservatively from callback parameters:

- `filter` means the component participates in matching but its callback value
  is not used;
- `read` and `write` are proven references and assignments;
- `read + write` includes compound assignments such as `position.x += dx`;
- `unknown mutation` means a method was called on the component value, the
  whole mutable payload escaped to another function, or the callback body
  was not statically available. Tua cannot prove how it mutates the payload.

In a standard Luau project, module-qualified references such as
`Components.Position` carry the actual checked component source identity
through imports and re-exports. Components with an omitted or wholly
dynamic schema retain their authored name without inferring field types.
Dynamic component lists stay unresolved.

!!! note "Insights are profiling prompts"
    The Insights tab reports conservative performance observations, not
    compiler errors. It currently highlights queries wider than four
    components, allocations inside per-entity callbacks, and LOVE resource
    construction inside those callbacks. These observations are prompts to
    profile; they do not change diagnostics or builds.

## When ECS Helps

Use ECS when most of these are true:

- the game updates many bullets, particles, enemies, pickups, or effects;
- objects gain and lose capabilities while the game runs;
- several systems need different views of the same population;
- hot loops should iterate compact component collections instead of unrelated
  object fields;
- composition is clearer than adding more subclasses.

The bundled runtime stores values per component and starts each query from its
smallest component store. Common query widths use specialized loops, and wider
queries reuse one argument buffer rather than allocating one for every entity.
This can reduce irrelevant work, garbage collection, and object overhead, but
ECS is not automatically faster. Measure representative update loops and avoid
changing architecture solely for a theoretical gain.

## When Ordinary Tua Is Better

Prefer tables, modules, or classes when:

- there are only a few long-lived objects;
- one object owns complex behavior and does not share it with a population;
- the code is UI, menus, configuration, scene control, or a singleton service;
- following an entity across many systems would make the feature harder to
  understand;
- a direct function call describes the behavior more clearly.

Mixing both styles is normal. A scene can be an ordinary Tua module while its
projectiles and enemies live in an ECS world.
For enemies with decisions, see the [behavior-tree, ECS, and pool
example](behavior-trees.md#use-a-tree-with-ecs-and-object-pools).

## Worlds And Queries

`ECS.world()` owns all entities and component values:

```tua
local enemy = world:create()
world:add(enemy, Position, { x = 20, y = 40 })

local position = world:get(enemy, Position)
local isPositioned = world:has(enemy, Position)

world:remove(enemy, Position)
world:destroy(enemy)
```

Here `position` is inferred as `{ x: number, y: number } | nil` from `Position`.
Check it for `nil` before reading fields: an entity may not have that component.
`world:add` returns the non-null payload; `world:get` and `world:remove` include
`nil` in their result type.
In a standard Luau project, a schema can mix literal type labels with
computed ones. Literal labels still give their fields a checked type.
A computed field starts as `unknown` and can be narrowed with an ordinary
Luau type check. A fully dynamic schema has no inferred payload shape.

A query can be reused without defining a system:

```tua
local visible = world:query({ Position, Sprite })

visible:each(function(entity, position, sprite)
  love.graphics.draw(sprite.image, position.x, position.y)
end)

print(visible:count())
```

Reuse queries: their component-store bindings are cached, while each invocation
chooses the smallest store using current counts and reads live membership and
payloads. Creating a store or clearing the world invalidates the cache. A clear
releases obsolete bindings immediately; nested iterations keep independent
snapshots. Queries with five or more components use one argument buffer per
invocation, not per entity. Keep component definitions and the query's component
list fixed after creation.

Use `world:clear()` when leaving a scene and discarding every entity.

Query and system callbacks may update their component values, remove
components, destroy entities, or clear the world. Clearing stops the active
iteration.

Queue new entities and newly matching components until after the
callback returns: inserting keys while Lua is traversing a component table has
no portable visitation order, so a query does not promise whether those new
matches run in the same iteration. Component values cannot be `nil`; removing a
component is expressed explicitly with `world:remove`.

### Bind a component reader

For repeated indexed access to one component, bind a reader once:

```tua
local readPosition = world:reader(Position)
local position = readPosition(player)
if position then
    position.x += 1
end
```

The reader checks the component handle when it is created, then returns the
current payload or `nil` for an entity ID. Its result keeps the component's
schema, including through module exports and imports.

Like `world:get`, it
returns the actual mutable payload, not a copy; `false` is a valid payload for
components whose values are booleans. The typed function accepts an `EcsEntityId`
(number). Runtime lookup follows `get`: unknown or destroyed IDs return `nil`;
creating a reader with an invalid component raises an error.

Readers observe replacement, removal, and destruction, and remain usable after
`world:clear()` and repopulation. They do not retain the old component store.
Treat component handles as immutable definitions. Use a query's supplied values
when already iterating a matching population; a reader is for indexed lookups,
not a reason to repeat reads inside every entity callback.

### Share a component schema across modules

Export the component definition from one module and use the same handle in the
world module. The reader's payload type follows that imported handle:

```tua title="src/components.tua"
local Position = ECS.component("Position", {
  x = "number",
  y = "number",
})
return { Position = Position }
```

```tua title="src/actors.tua"
local Components = require("components")
local world = ECS.world()
local readPosition = world:reader(Components.Position)

local function xPosition(entity: number): number | nil
  local position = readPosition(entity)
  if position then
    return position.x
  end
  return nil
end

return { world = world, readPosition = readPosition, xPosition = xPosition }
```

The field schema remains available through exports and re-exports. Since lookup
can return `nil`, guard a reader or `world:get` result before reading payload
fields.

The ECS Explorer includes reader bindings in its query list as **component
readers**, with links to their component definitions. Their mutation access is
unknown because callers may modify returned payloads.

## ECS API

### Module

| Function | Behavior |
| --- | --- |
| `ECS.component(name, schema?)` | Create a component type. `name` must be a non-empty string and is used in errors and the ECS Explorer. `schema` maps field names to type names, such as `{ x = "number" }`, and gives the component's values their static type. |
| `ECS.world()` | Create an empty world. |
| `ECS.system(world, components, update)` | Create a system over `world:query(components)`. Each `system:update(dt)` calls `update(entity, value1, value2, ..., dt)` for every matching entity, with values in `components` order. |

### World

| Method | Behavior |
| --- | --- |
| `create()` | Return a new entity ID. IDs are never reused within a world, even after `clear()`. |
| `destroy(entity)` | Remove the entity and all of its components. Destroying an unknown or already destroyed entity does nothing. |
| `add(entity, component, value)` | Attach `value`, replacing any existing value of that component, and return it. Raises an error for a destroyed entity or a `nil` value. |
| `get(entity, component)` | Return the entity's value for `component`, or `nil`. |
| `reader(component)` | Validate and bind a component once; return a function taking an entity ID and returning its current payload or `nil`. |
| `has(entity, component)` | Return `true` when the entity has `component`. |
| `remove(entity, component)` | Detach the component and return the removed value, or `nil` if it wasn't attached. |
| `query(components)` | Return a reusable query over entities that have every listed component. The list must contain at least one component. |
| `clear()` | Destroy every entity and component value, stopping any query that is iterating. |

### Queries And Systems

| Member | Behavior |
| --- | --- |
| `query:each(visit)` | Call `visit(entity, value1, value2, ...)` for every matching entity. |
| `query:count()` | Return the number of matching entities. It visits every match, so cache the result if you need it several times per frame. |
| `system:update(dt)` | Run the system's callback over its query, passing `dt` last. |
| `system.enabled` | Set to `false` to make `update` do nothing, for example while the game is paused. |
| `system.query` | The system's query, for `each` or `count` outside the update. |

Iteration starts from the query's least-populated component, so a query
over `{ Position, Boss }` only visits entities that have `Boss`. Entities are
visited in no particular order. If order matters, such as for draw layering,
collect the entities first and sort them.

## Runtime Overrides

The built-in runtime is the default profile:

```toml
[ecs]
enabled = true
backend = "tua"
```

The section can be omitted because these are the defaults. Set `enabled =
false` to remove the typed semantic surface and automatic runtime injection.
Existing projects can bind a local `ECS` module explicitly; Tua preserves that
binding and does not inject the bundled runtime for the file:

```tua
local ECS = require("project_ecs")
```

The current component schema diagnostics target clear static calls. Dynamic
component construction remains permissive.

### Nullable Lookup Wrappers

A wrapper around a bound reader or `world:get` infers the component payload
plus `nil`, including early-return guards and imported component schemas.
The contract survives module exports and re-exports, so callers retain field
completion and type checking:

```tua
local readPosition = world:reader(Position)
local function visiblePosition(id: number)
  local value = readPosition(id)
  if value and value.x < 0 then return nil end
  return value
end
```

Guard a nullable result before accessing its fields. An explicit return
annotation remains useful when defining a public API.
