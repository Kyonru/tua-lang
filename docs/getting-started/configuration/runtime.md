---
icon: lucide/gamepad-2
---

# Runtime and game settings

Configure LuaJIT guidance and the optional ECS, Store, Object Pool and Input helpers.

[← Configuration overview](index.md)

## LuaJIT Guidance {#luajit-guidance}

LuaJIT guidance is opt-in and diagnostic-only. It encourages stable local and
table shapes for LOVE projects that care about desktop LuaJIT behavior, but it
does not rewrite code, add runtime checks, or change emitted Lua.

```toml
[jit]
enabled = true
variable_type_drift = true
table_shape_drift = true
hot_loop_hints = true
```

`enabled`
: Enables the LuaJIT guidance pass. The default is `false`.

`variable_type_drift`
: Retained for LuaJIT-guidance configuration compatibility. Incompatible
inferred-local reassignment is checked independently of JIT settings. Luau
reports it as `TL1100` in either typed suffix.

`table_shape_drift`
: Reports clear table-shape drift such as adding late fields to a known table
constructor or changing a known field from one concrete type to another.

`hot_loop_hints`
: Reports dynamic table-key writes inside loops when Tua can see the pattern.
These are hints for reviewing hot code paths, not proof that a loop is slow.

## ECS Domain Support {#ecs-domain-support}

ECS support and the bundled Tua runtime are enabled by default. The section can
be omitted:

```toml
[ecs]
enabled = true
backend = "tua"
```

`enabled`
: Enables the built-in `ECS` module, first-class ECS analysis, ECS diagnostics,
and automatic bundled runtime emission. The default is `true`; set it to
`false` to opt out.

`backend`
: Names the runtime profile. The default `tua` profile emits the bundled
`tuaecs.lua` runtime only when a source file uses the built-in `ECS` module.

When enabled, Tua recognizes:

- `ECS.world(): EcsWorld`;
- `ECS.component(name, schema): EcsComponent`;
- `ECS.system(world, components, update): EcsSystem`;
- world methods such as `world:create()`, `world:add(...)`, and
  `world:query(...)`.

For static component declarations, the schema is retained in the component's
semantic type. `world:get`, `world:add`, and `world:remove` therefore return the
matching payload shape, even when the component is imported from another Tua
module. Dynamic component construction continues to return `any`.

The initial diagnostics cover clear, static patterns:

- mismatched or missing fields in one-line `world:add(entity, Component, { ... })`
  calls;
- unknown components in one-line `ECS.system(world, { ... }, ...)` or
  `world:query({ ... })` calls;
- empty component query lists.

Dynamic ECS construction remains permissive.

An explicit binding such as `local ECS = require("project_ecs")` overrides the
built-in runtime for that file. See [Entity Component Systems](../../features/ecs.md) for the
runtime model and guidance on when ECS is appropriate.

## State Store Support {#state-store-support}

`store({...})` is available without configuration. A source file that uses it
emits a `require("tuastore")`, and the build copies the bundled runtime only
when required. There is no global store setting: state ownership, persistence,
save formats, and migrations belong to each explicit store and project. See
[State Stores](../../features/stores.md) for the API and LOVE filesystem adapter pattern.

## Object Pool Support {#object-pool-support}

`objectPool({...})` is available without configuration. A source file that
uses it emits a `require("tuaobjectpool")`, and the build copies the bundled
LuaJIT-compatible runtime only when required. The compiler models lifecycle
methods and preserves an annotated factory return type through `acquire()`.

There is no pool-wide project setting. Pool size and lifecycle belong at each
call site through `initial`, `prewarm`, `reset`, and `dispose`. See
[Object Pooling](../../features/object-pooling.md) for the full API and performance guidance.

## Input Support {#input-support}

`input({...})` is available without configuration. A source file that uses it
emits `require("baton").new`, and the build copies the bundled MIT-licensed
`baton.lua` only when required. A project-provided `src/baton.lua` is copied
instead and is not overwritten.

There is no global input setting. Controls, pairs, joystick selection,
deadzones, and player ownership belong to each `input` call. See
[Input](../../features/input.md) for the full Baton-backed API.
