# M5 Audio native configuration and callback qualification

The runtime remains `vendor/runtime/tuaaudio.lua`; the analysis-only
`tuaaudio.contract.d.luau` records the public documented options,
methods, return packs, voice/snapshot/job/result and event contracts.
The native constructor derives cue, bus, scene, layer and effect name
sets from actual static configuration maps. Finite computed record keys
come from upstream TypeIds; a genuinely dynamic indexed map retains
its ordinary string key contract, not an invented finite name set.
`master` is included because the runtime creates it when omitted.

The actual specialized AudioSystem record carries these name TypeIds in
its ordinary checked method arguments. Optional play effects are checked
against the same effect name set. Its methods retain upstream signatures,
Source/AudioVoice handles, exact literal status return packs and nullable
snapshot reads. This relation crosses ordinary module export/import
cloning without executing Lua or re-running a separate checker.

The constructor accepts a broad gate only to preserve original input
types before the trusted shape check. The actual upstream record fields,
dictionary keys and values, optional values, nested known records and
nominal Source operands are checked with the real declared TypeIds
and upstream subtyping. Required arguments remain explicit even where
the raw unknown gate would otherwise permit nil. The native source pass
checks known parent/bus/effect references, cycles and positive integral
voice limits at original source locations, including a nonliteral local
configuration when its one actual lexical use proves ownership of its
authored initializer (no reassignment, alias, member write or escape).
It does not evaluate expressions or infer arbitrary ordinary code.

Each actual audio subscription method has a trusted contextual hook.
Literal/singleton event names use the corresponding exact payload
record, not a shared untyped payload. Computed finite event unions
derive the actual union of fields, nullable only where absent from an
alternative. The upstream checker validates the body and callback
compatibility before accepting the call; invalid names, missing
listeners, wrong explicit callback types, nonexistent members and
nullable arithmetic are rejected. Only explicit already-dynamic/error
event facts use the common optional payload contract. Ordinary
`subscribe` receives current and previous `AudioControlState` through
the generated declaration.

The normal post-check pass replaces literal and callback expectations
with the generic declaration. The bounded native restoration uses the
actual resolved call marker and the same checked contract, only once per
fresh checked module; it allocates editor expectation TypeIds without
mutating existing checked/exported types. This preserves upstream field,
method and contextual callback editor intelligence without a second solver.

## Reproduce

The first argument is the actual 11.5 generated LÖVE catalog, not a
mock replacement for LÖVE Source types or enums. The exact previous
five-stage pin is materialized offline without a new upstream patch.

```sh
D=internal/luau-migration-evidence/m1/deps
E=internal/luau-migration-evidence/m2/game-catalogs/audio/repro
python3 scripts/luau-migration/domains/audio/verify.py \
  --deps "$D" --native-libs "$D/build/luau" \
  --love-definitions internal/luau-migration-evidence/m2/game-catalogs/input/love-host.d.luau \
  --evidence "$E" --cxx clang++
```

The retained Frontend checks 13 actual authored Luau semantic fixtures: configured
names, voice/status and snapshot types, precise on/once/subscribe bodies
and expectations, 14 configuration/name/body negatives, seven invalid
constructor/listener arity/operand controls, computed static records
with and without owned literal values, nested scalar-or-record fade values and an exact invalid curve control, explicitly dynamic typed options,
a lexical shadow, and a computed beat/bar event union (nullable beat/bar,
required position/state, no unrelated voice field). Editing the imported
configuration changes the existing consumer's five precise
cue/effect/bus/scene/layer diagnostics without losing event context.
Raw results are in `report.json` and individual logs; the actual
shared Tua formatter and `fmt --check` pass all authored fixture files.

This is the native semantic slice. Actual CLI/LSP/API/MCP, emitted
stock LÖVE behavior, generated analysis catalog and Audio Workbench
source links/audition require their separate integration tests.

## Actual Audio Workbench graph

The owned graph index prefilters only changed/new source revisions for the
trusted constructor admission spelling or virtual runtime interface and
uses the admitted resolved reverse require closure for imported factory
aliases. This is a conservative checking target, not semantic admission:
only actual checked Audio constructor and asset-loader markers publish
facts. Ordinary module checks invalidate stale graph entries without
traversing the Workbench graph. An explicit graph request checks only
dirty/unseen candidate modules in the same retained Frontend, then lazily
captures clean checked AST/type graphs. Warm requests reuse owned facts.

The independent projected-source graph control checks Unicode keys, actual
aliased loaders, same-name ordinary shadows, original source links,
authored nested option text, dynamic expressions without invented values,
and a retained asset-path edit. A second graph capture on the same checked
revision performs no additional AST traversal. The production native
verifier additionally proves the resolved importer closure, explicit
runtime module, untouched unrelated entry, warm request with zero checked
or captured modules, one-source overlay and removal of a factory marker
without stale graph facts:

```sh
E=internal/luau-migration-evidence/m2/game-catalogs/audio
D=internal/luau-migration-evidence/m1/deps
python3 scripts/luau-migration/domains/audio/verify_graph.py \
  --deps "$D" --native-libs "$D/build/luau" \
  --audio-evidence "$E/repro" --evidence "$E/workbench/repro"
python3 scripts/luau-migration/domains/audio/verify_graph_native.py \
  --library internal/luau-migration-evidence/m2/native-libs/libtua_luau_spike.dylib \
  --definitions "$E/actual-project-definitions.d.luau" \
  --evidence "$E/workbench/actual-native.json"
python3 scripts/luau-migration/domains/audio/verify_graph_cli.py \
  --tua target/release/tua --evidence "$E/workbench/lsp-actual"
```

Generate the complete actual project definitions with the existing native core
`luau_project_checks_generated_catalog_with_actual_native_engine` test and
`TUA_LUAU_DEFINITIONS_EVIDENCE` set to that output path. The actual LSP
transport control verifies UTF-16 ranges for the astral character, stable
item IDs, unsaved asset-path changes and restoration on close. The shared
core DTO rejects foreign/unowned/duplicate/fabricated facts and supports
source ranges from an earlier owned local initializer. No graph result
claims to show runtime playback state.
