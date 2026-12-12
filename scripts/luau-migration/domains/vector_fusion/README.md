# Qualified native Vec2 fusion and stock runtime lint

Only actual checked built-in nominal Vec2 TypeIds authorize the source-backed
allocation-eliding recipes. The value of a direct constructor call is known
only when both the actual upstream callable marker and its lexical source
origin qualify: an immutable local alias initialized from the host factory,
not a same-signature replacement annotated `typeof(vec2)`. Cross-module
nominal vector values qualify without requiring a mention of `Vec2` locally.
Unknown/dynamic operands, nonliteral/zero/vector divisors, ordinary function
calls, interior comments and unqualified source shapes keep their ordinary
runtime operators. A custom authored BrineVector runtime keeps its own
metamethods; only byte-identical stock runtime source qualifies fusion.

Pure arithmetic copies actual authored operand intervals into two scalar
components without changing expression grouping. Whole-statement field/key
read plans stage each actual read once in its evaluation order and compute
intermediate numeric pairs *before* later getters can mutate them. Compound
assignment snapshots receiver/key as the existing native lowering does.
Ordinary Lua5.1/LuaJIT assignments instead retain actual bare-local target
register timing; computed/global receiver/key values are captured before RHS
side effects. The stock differential includes a getter reassigning both the
local receiver and key. Generated source remains mapped to exact original
spans. The parse-only syntax lowerer composes qualified recipes with existing
annotation/cast erasure, normalized literals, continue and compound syntax;
conflicting syntax ownership keeps the ordinary operator rather than dropping
an authored operation. The semantic frontend captures these bounded recipes
only for strict build/check lanes, not editor recovery or cursor queries.

Exact pinned isolated `verify_native.py` report SHA-256
`3bc6d190783a9cc577a912272b7460192e418e49f326bfe791951e6a19ac2f3b`:
actual TypeId qualification and real stock PUC Lua5.1, LuaJIT FFI/table mode,
LuaJIT with JIT disabled. The unmodified bundled runtime yields exactly the
same values, getter trace and assignment behavior. A separate temporary copy
of the exact bundled runtime instrumented only at its constructor records
five fewer constructor invocations across the fixture; the repository runtime
is unchanged. This is an allocation-count proof for that fixture, not a claim
about frame time or the LuaJIT optimizer.

Isolated exact syntax composition report
`ab64dfc4699e4259e1f78466e1ba265840fffb93ae1725c452eef3157bad4d76`:
real emitted syntax plans including annotation/cast, hexadecimal/binary
literal conversion, compound and continue; executed on PUC and LuaJIT.
Actual retained integrated v2 native and syntax ABI report
`30029939439f85b4a202aba09101b45a83dfb17bd7db6a69ba2293a3b98583fc`:
actual native capture, warm zero checks/captures, editor no-capture, overlay
restoration, imported actual vectors and authored syntax/annotation plans.

TL4060 uses the same actual nominal type identity. It diagnoses length on
runtime Vec2 operands, not ordinary string/array/shadow-Vec2 or erased type
expressions. Its quick fix uses the exact authored expression, grouping unary
operands where necessary and refusing comments or multiline edits. The shared
Rust policy maps the warning to TL4060 and preserves rules/severity/ignore
controls across transports. Actual native warning and quickfix report
`5a56433cc5cac8f9a97e13b4d63f4440041479126ccee5b23244f7595557c129`.

```sh
python3 scripts/luau-migration/domains/vector_fusion/verify_native.py --help
python3 scripts/luau-migration/domains/vector_fusion/verify_adapter.py \
  --library internal/luau-migration-evidence/m2/native-libs/libtua_luau_spike.dylib \
  --definitions internal/luau-migration-evidence/m5/fifth-generated-host.d.luau \
  --output internal/luau-migration-evidence/m5/vector-fusion-adapter/report.json
python3 scripts/luau-migration/domains/vector_fusion/verify_cli.py \
  --tua target/release/tua \
  --lua51 internal/luau-migration-evidence/m0/projects/deps/lua-5.1.5/src/lua \
  --luajit internal/luau-migration-evidence/m0/projects/luajit-runner \
  --out internal/luau-migration-evidence/m5/vector-fusion-cli
python3 scripts/luau-migration/domains/vector_fusion/verify_length.py \
  --library internal/luau-migration-evidence/m2/native-libs/libtua_luau_spike.dylib \
  --definitions internal/luau-migration-evidence/m5/fifth-generated-host.d.luau \
  --tua target/release/tua \
  --out internal/luau-migration-evidence/m5/vector-length-transport
```

The actual first integrated adopted CLI build/stock runtime/source-map proof
(including imported typed and annotated Lua Vec2, custom runtime override and
disguised factory) passed with report
`029bfdcd5eaee318cfde34378b8152aacb3aabe1cef9fdfc6dfd8bdfd894b600`.
After qualifying exact copied source projection ranges and explicitly
identifying the vector prelude, the final actual native proof including
contextual Signal and ECS Vec2 payloads passed
`2277d13c3d57daf27e8320e8b8a5087c1299713e4465b40bb9812488c21c8caf`.
Final native length imported nominal/overlay/code-action report
`64635b57ea09868d049ad59714d6e6f2d679bd7a4f0801687a4f6388029b22b0`.

Final actual workspace-linked CLI (debug profile) build/runtime/source-map
report `8c69640a4cc961f68b86001c1284b1763453d358905fb4d834ca70876bcd4a48`
includes heterogeneous ECS callback field fusion, one shared stock constructor
prelude even for fully elided direct factory calls, typed and annotated Lua
imports, and unchanged custom runtime behavior on PUC Lua5.1 and LuaJIT.
The actual native/CLI/LSP/API/MCP length report
`5627dccdc12239e86005d56674d392c35e3160f7ce736f94306e6ae9359488bc`
passed with shared `fmt`/`fmt --check`, exact nominal diagnostics, inline
ignore and disabled-rule controls, and nonmutating edit previews.
