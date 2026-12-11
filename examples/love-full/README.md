# love-full

Full LOVE example adapted from:

https://github.com/Kyonru/creating-games-with-love-demo/tree/main/game

This example intentionally mixes standard-Luau Tua and plain Lua:

- `src/*.tua` contains converted typed modules.
- `game/*.lua` contains plain Lua modules kept as interop dependencies, with source-backed LuaCATS contracts for their public functions.
- `game/assets/` contains the runtime assets used by both module kinds.

The example enables `diagnostics.undefined_variables` and declares the
intentional runtime globals `screen_width` and `screen_height` in `tua.toml` so
stale local names are caught before the generated game runs.

The typed modules share captured screen dimensions through the Screen module,
which also preserves the original runtime globals for the plain Lua modules.
Game-state records initialize their required fields before callbacks run. Each
`load()` resets the round; resources created there remain optional and are guarded
before use in `update()` or `draw()`.

Build the converted modules into the runnable LOVE root:

```sh
tua build
love game
```

In VS Code, **Tua: Debug LOVE Project** builds this output, starts LOVE through
Second Local Lua Debugger, and maps `.tua` breakpoints and stack frames back
from the generated Lua. No debugger bootstrap is kept in project source.

The generated files are emitted into `game/` and ignored by git. For automated
runtime validation, set `TUA_LOVE_FULL_SMOKE=1`; the game starts, uses stubbed
audio, loads core modules, runs one update tick, and exits.
