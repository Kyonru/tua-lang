# Vendored Runtime Files

This directory contains third-party Lua runtime files that Tua may copy into
generated project output.

- `runtime/brinevector.lua` is the bundled BrineVector runtime used by
  `vec2(x, y)` emission. `tua build` copies it to `build/brinevector.lua` only
  when generated Lua requires it, and only when the project did not already
  provide its own `brinevector.lua`.
- `runtime/anim8.lua` is the bundled anim8 runtime used by experimental sprite
  helper emission. `tua build` copies it to `build/anim8.lua` only when generated
  Lua requires it, and only when the project did not already provide its own
  `anim8.lua`.
- `runtime/tuasprite.lua` is Tua's small, replaceable controller over anim8.
  It provides independent named playback, manual seeking, marker events, and
  registration-aware drawing. It follows the same require-driven copy and
  project-override rules.
- `runtime/tuasignal.lua`, `runtime/tuaecs.lua`, and
  `runtime/tuaobjectpool.lua` are Tua's bundled signal, ECS, and object-pool
  runtimes. They follow the same require-driven copy and project-override
  rules.
- `runtime/tuastatemachine.lua` is the lua-state-machine-compatible runtime
  used by `stateMachine({...})`. It is adapted from Kyle Conroy's MIT-licensed
  lua-state-machine implementation and retains the upstream license header.
- `runtime/tuastore.lua` is Tua's explicit typed runtime-state store used by
  `store({...})`. It has no LOVE or filesystem dependency.
- `runtime/baton.lua` is Andrew Minnich's MIT-licensed Baton v1.0.2 runtime used
  by `input({...})`. Tua adds optional button and wheel event forwarding,
  shared LÖVE callbacks and pointer tracking alongside typing, completion,
  validation and build integration.

- `runtime/tuamotion.lua` exposes named effects, analytical springs and
  constrained strands and cloth. The build selects effect, spring and shape
  runtimes from the accessed members. The underlying `tuaspring` and
  `tuaverlet` solvers are internal. Planar IK uses `runtime/tuaik.lua`
  independently. Neither helper needs LÖVE or a native physics world.
- `runtime/tuatween.lua` is rxi's MIT-licensed flux 0.1.5 (commit
  `bb330231b87eabf84fbd68322f13a6320db30a41`) with LuaDoc types and a typed
  export table added; its runtime code is otherwise unchanged. It backs the
  built-in `tween` module, which Tua types from these annotations.
- `runtime/tuacamera.lua` is Tua's MIT-licensed 2D camera behind the built-in
  `Camera` module, typed from its own annotations.
- `runtime/tualog.lua` is Tua's optional, typed `Log` helper. It prints scoped,
  level-tagged messages with a Lua call site and is copied only when referenced.
- `runtime/tuahotreload.lua` is Tua's MIT-licensed live-reload runtime, which
  `tua dev` writes beside a development build.
- `tests/` holds plain-Lua runtime tests, run by `make runtime-test`.
- `love/11.5/wrap_GraphicsShader.lua` is LÖVE 11.5's zlib-licensed shader
  wrapper, unmodified, from `src/modules/graphics/wrap_GraphicsShader.lua`.
  It is reference material for shader checking, not a runtime file, and is
  never copied into build output. `scripts/love-shader-facts/wrap.lua` loads it
  to reproduce LÖVE's stage code.

Vendored files should keep their upstream license headers intact.

- `runtime/shove/` contains Oval Tutu's MIT-licensed Shöve 1.0.7 and profiler.
  The two upstream Lua files are unmodified. The separate LuaDoc contract is used
  for type checking and editor support. Runtime files and the license ship together
  when the game references Shove. [Upstream](https://github.com/Oval-Tutu/shove)
