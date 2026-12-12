# Native Sprite constructor and static inspection qualification

The existing runtime `anim8.lua` and `tuasprite.lua` contracts remain stock
Lua/LÖVE compatible and replaceable. The checked `spriteSheet` source call
supplies one configuration and its *authored* animation/child order to the
small bundled constructor. No authored callback or project code is
executed by analysis.

## Trusted analysis

The actual generated `spriteSheet` binding has a trusted native Magic
attached to its upstream FunctionType. The declaration uses an `unknown`
argument gate because the pinned ordinary dictionary subtype check cannot
accept every source-owned finite configuration. This is not a dynamic
fallback: the constructor requires qualified ownership/order, checks all
actual upstream record members against the generated SpriteSheetConfig
leaf types (including required/unknown fields and nested child initial
names), and restores the actual configuration expectation/signature.
Ordinary argument count and callback body types remain upstream.

The finite named record and selector types are allocated in the same
upstream module arena. Exact animation collections contain real
SpriteAnimation TypeIds with their source key locations; player marker
callbacks receive the real specialized player, exact marker/animation name
union and frame number. The existing ordered-argument extension supplies
onLoop's actual SpriteAnimation and numeric loops context before the
nested callback body is inferred. Children select their actual checked
sheet's player return type, including imported sheets. Broad public
SpritePlayer/SpriteSheet aliases are safe existential views; exact names
are never widened merely to make the broad annotation assignable.

Parenthesized, table-sugar and immutable locally aliased constructor
calls retain their actual argument/call spans and distinct source config
span. A uniquely owned local config or nested named map can supply its
literal declaration without guessing order. Escaping constructor values,
unqualified computed/reused tables, wrong arity (even with nocheck) and
ambiguous names fail the explicit runtime qualification. Erased typeof
calls and unrelated shadowed functions are not runtime sites. The
constructor is intentionally not an arbitrary higher-order runtime
factory, matching the source-static authoring contract.

## Reproducible offline proofs

Use the exact downloaded Luau source, pinned LSP JSON headers and native
patched context/static archives (paths below are the ignored local
execution evidence layout). The C++ harness accepts only bounded inert
fixtures, rejects user-defined type functions and maintains one retained
Frontend across edits.

```sh
python3 scripts/luau-migration/domains/sprites/verify_native.py \\
  --luau internal/luau-migration-evidence/m1/deps/luau-54a2ea00831df4c791e6cfc896a98da75d1ae126 \\
  --luau-lsp internal/luau-migration-evidence/m1/deps/luau-lsp-cfa5c378c6370f0eca852910e6fbdf8e4d8921c6 \\
  --native-libs internal/luau-migration-evidence/m2/native-libs/static \\
  --context internal/luau-migration-evidence/m2/native-build/context/Analysis/include \\
  --definitions internal/luau-migration-evidence/m5/fifth-generated-host.d.luau \\
  --append-contract \\
  --output internal/luau-migration-evidence/m5/sprite-preview-native
python3 scripts/luau-migration/domains/sprites/verify_adapter.py \\
  --library internal/luau-migration-evidence/m2/native-libs/libtua_luau_spike.dylib \\
  --definitions internal/luau-migration-evidence/m5/fifth-generated-host.d.luau \\
  --append-contract \\
  --output internal/luau-migration-evidence/m5/sprite-preview-adapter-optional/report.json
```

The pre-Sprite generated host snapshot is concatenated with the actual
bundled declaration for this isolated proof. Use a current full generated
catalog without `--append-contract` instead.

- Initial pure checker/order/context/ownership report SHA-256
  `8e630c6f6b81c2ee343aac97668b17e5e339744cac76f9d1ed16d00745096f3d`.
- Initial actual production v2 adapter report
  `ba7d96c98740fdf449518c44089e3bba8e52ae1b7ab437a99ef5fa73478656b9`.
- Extended preview capture and actual source ownership report
  `4e13aa54d22f631acbd4cb8608c60d42e11f5212d4a64ec56b79e2990bfcce49`.
- Actual retained native adapter preview, imported literal navigation
  and image facts report
  `2409139fb44f852276e90daa681544783bc17a097a51c07a3ce06746987432f1`,
  reproduced on dylib
  `f281a9af8028233bd1d1374a1502499828d544412d393f4b327c735249ad22eb`.
  Cold checks only the required entry and imported child; warm zero module
  checks and exact restoration after an imported child overlay.

The native static preview captures only the actual checked Sprite
constructor's literal/source-owned values and ranges, bounded in size and
depth. Ordinary computed expressions remain opaque; the model never
evaluates source. The core domain projection uses the same owned fact for
geometry, atlas diagnostics, asset metadata, frame duration values and the
existing inspector protocol. Actual image references join the shared
asset index; literal selector navigation joins checked receiver identity
and constructor source key, not a name spelling. CLI/LSP/API transport
and installed editor qualification are recorded separately after their
real tests; these native reports alone are not installed editor parity.

The final integrated native adapter proof (including exact nested local
configuration, actual selector identity, optional current player.animation
and mutable finite player.animations) is
`daeb58541bfb5e4961e94f73bb16b1969cb71a4bbf20669333952f30944647a5`.
A formerly failing nested local named onLoop method fixture checks with no
diagnostics; report
`fd732d682bee739b680d678e0ee055d6a91d1be7d9d8a5e99f47c9b5d5d399ad`.
The actual integrated release CLI, LSP, API and MCP transport proof is
reproducible with:

```sh
python3 scripts/luau-migration/domains/sprites/verify_preview_cli.py \
  --tua target/release/tua \
  --out internal/luau-migration-evidence/m5/sprite-preview-transport-final
```

Report SHA-256 `2d231a9cd7bcf030f8d5613f0da73893fabef8c97f7e6a887f46bd8b57a843af`.
It checks geometry diagnostics, image metadata, atlas bounds, nested source
ownership, literal completion/navigation, API/MCP and actual source overlay
freshness, using the adopted project route. Separately declared callbacks
that precede an independently bound configuration are not claimed to gain
retroactive contextual body inference from a later constructor.
