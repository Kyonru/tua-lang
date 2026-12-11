# Qualified game-math helpers

The existing authoritative GameMathHelper catalog generates ordinary Luau
signatures, including optional decimal places for round and numeric array
RGB/RGBA returns. The actual host math and love.math properties are augmented
only with the ten existing Tua helpers; the measured stock capability manifest
is unchanged. Marked upstream Property provenance survives aliases and
imported namespace tables. Shadowed tables, erased typeof values, standalone
member writes and unrelated stock functions do not authorize preludes. A
checked transfer into a narrower structural interface that exposes a readable
helper explicitly guarantees that member's runtime presence even if the view
loses the host property metadata—only those exposed members are qualified.

The retained native cache captures exact source-linked member/transfer facts
for no-query checked entry requests. Cursor requests use the ordinary upstream
signatures without capturing an emitter plan. Warm unchanged input does no
new checks or capture; edited modules invalidate their facts. The shared
emitter reuses the original guarded `math.name = math.name or ...` runtime
initializer per used member; no unrelated helper is injected. Arbitrary
computed string indexing into a sealed host table is not a newly permissive
semantic boundary.

- Exact pinned isolated proof SHA-256
  `781001711e69bbedde9de82c27a1fc5640ff74ba290943b15e7545a8c9b48a6e`:
  annotation-free/structural local aliases, imported namespace, optional
  decimal round and array returns, six real negative signatures, shadows,
  erased type use, actual source spans, and no unused unrelated helper.
- Actual retained v2 adapter report
  `ab614c3f2f7c07fa790e0b72c61bfeb646ca707d1164a5c9d25e95a192514e3c`:
  editor signature, warm no-check/capture and overlay invalidation.
- Actual adopted CLI `fmt`, `fmt --check`, `check`, `build`, exact emitted
  guarded definitions/no unused helpers, imported aliases and actual execution
  on PUC Lua5.1, stock LuaJIT and stock LÖVE, including existing field override:
  `4fe43fc8ead8289d308323cc2ab0419f2a80f539ff72b2868183fa82efeec484`.

```sh
python3 scripts/luau-migration/domains/game_math/verify_native.py --help
python3 scripts/luau-migration/domains/game_math/verify_adapter.py \
  --library internal/luau-migration-evidence/m2/native-libs/libtua_luau_spike.dylib \
  --definitions internal/luau-migration-evidence/m5/fifth-generated-host.d.luau \
  --output internal/luau-migration-evidence/m5/game-math-adapter/report.json
python3 scripts/luau-migration/domains/game_math/verify_cli.py \
  --tua target/release/tua \
  --lua51 internal/luau-migration-evidence/m0/projects/deps/lua-5.1.5/src/lua \
  --luajit internal/luau-migration-evidence/m0/projects/luajit-runner \
  --love /Applications/love.app/Contents/MacOS/love \
  --out internal/luau-migration-evidence/m5/game-math-runtime
```
