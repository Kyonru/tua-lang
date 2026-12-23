# LOVE + Tua Showcase

This small bullet-hell loop keeps ordinary Lua and LOVE structure visible while
showing where Tua adds value:

- ECS owns the player's typed position, velocity, and rotation; lookup assertions make required components explicit.
- An object pool reuses typed projectiles.
- A store owns score, shot, and wave state.
- A state machine checks pause/resume transitions.
- Baton-backed input derives control and movement-pair names. Forwarded keyboard events preserve quick shots and pause taps.
- `types.d.luau` exports shared declaration-only contracts. `ecs.tua` and
  `global.tua` use standard Luau `index<typeof(require(...)), "Name">` type
  expressions; the declaration file is not emitted and the type-only
  require is erased.
- `patterns.lua` stays handwritten Lua and is copied unchanged.
- `lib/feel/init.lua` stays a vendored Lua runtime while
  `lib/feel/types/feel.lua` supplies declaration-only editor and checker types.

Build and run it from this directory with the qualified Luau-enabled Tua executable:

```bash
tua fmt --check
tua check
tua build
love build
```

Generated Lua is written to the ignored `build/` directory.
