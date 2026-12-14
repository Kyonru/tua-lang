# Luau migration: frozen legacy inventory (M0.03)

Maintainer-only supplement to the [execution ledger](luau-migration-status.md).
The inventory records existing source, semantic consumers, public surface and
fixture identities; it does not claim any behavior is already migrated.
Match each baseline path, declaration/diagnostic ID or test name to a candidate
test or an explicit approved target exclusion at its owning milestone.

- Baseline: 5938117f43834a2d7b745471a11bf7281868ee33 (Tua 0.12.0).
- Host: arm64 macOS 26.6.1, rustc/Cargo 1.97.1, Python 3.14.4; registry
  Full Moon 3.0.0 (lua52, luajit, luau enabled). The formatter fork is not
  used by the probe.
- Status: **baseline inventory collected**. Candidate parity remains pending.
  Actual project check/build, runtime, performance and editor measurements
  use the separate M0 evidence in the execution ledger.

## I-00 — Reproduce and preserve

Run the migration branch's scripts/luau-migration/inventory.py and adjacent
legacy_inventory.rs from an unchanged baseline checkout. No root dependency
changes, game/pipeline execution, project writes or network access are needed.
The inventory materializes tracked text inputs directly from the pinned Git
tree into a temporary directory; generated or ignored files cannot change the
corpus.

```sh
python3 /path/to/migration/scripts/luau-migration/inventory.py \
  --repo /path/to/unchanged-baseline \
  --output /path/to/local-evidence/inventory
```

The probe selects exact release library artifacts from
`cargo build --release --locked --offline -p tua-cli --message-format=json`.
It selects registry Full Moon, not the same-named local fork, and compiles its
standalone Rust driver with rustc -O -D warnings. Its positive/negative
fixture confirms that class/protocol markers in comments and strings do not
count as declarations, annotations and type-only imports parse, LuaCATS is
read, and invalid source produces a diagnostic.

The actual local command reused the release library captured before
implementation changes, to avoid building a later candidate:

```sh
E=internal/luau-migration-evidence/m0/inventory
python3 scripts/luau-migration/inventory.py --output "$E" \
  --cargo-artifacts "$E/cargo-artifacts.jsonl"
```

Exit 0. The six corpus outputs matched byte-for-byte across independent
materializations; the final harness also passed its fixture assertions.
probe-toolchain.json preserves the full compiler invocation and local artifact
hashes. Do not reuse the cargo-artifacts option with an unverified or stale
candidate compiler. The default refuses tracked baseline differences.

Evidence root: ignored internal/luau-migration-evidence/m0/inventory/.

| Artifact | SHA-256 | Contents |
| --- | --- | --- |
| module-edges.jsonl | 0cf2be17a9137776e9a5033f41ab1ee14aac717d9b4f6770bfc3210d24ebc988 | project edge literals, type-only flags, runtime keys, spans, resolution, cycles and graph diagnostics |
| parser-facts.jsonl | 1804712a76322a447187a931872c2439a8ff7ffee8b989aba885a561b317940c | per-source parse diagnostics, constructor counts, spans and binding/reference candidates |
| parser-paths.txt | 982b69d08e190fdaeb5470e5283f22cfe923563d6366d413f16c214f8d5b4c8c | all source identities in order |
| probe-fixture.jsonl | 86d93986bfe5171e081d79a58dcc1b44b076cd5d83bc40e1e2f3c1b7eef917bd | typed syntax, LuaCATS and negative parser assertions |
| project-paths.txt | 77c7f8858765cad186a48ecc65ea790390655e8401660e187bf7fecf26cec112 | all manifest identities in order |
| runtime-manifest.json | e4af455fcf06fa06e14d8a1798656f353fc045f3cc095955ae7df572c51ba23b | 59 core bundled runtime entries, dependencies and explicit-import policy |
| static-inventory.json | 6a7841e93519017a3aa179a790c708844b1a971ed3c398c302a4121367d4a654 | all paths; projects/config, diagnostic, API, extension, consumer and test cross-references |

### Evidence precision

- Source facts use the baseline typed/plain parser, ParsedSource, TuaType,
  HirModule and scope map; dialogue has its grammar. HIR class spans and the
  original token stream anchor class headers, defaults, modifiers and protocol
  headers. Other contextual identifiers, e.g. super, are review candidates.
- Counts are occurrences in the extracted model, **not distinct authored
  syntax tokens in all cases**. Class normalization generates function
  records. Public parser annotation spans may refer to class-lowered parser
  text; original HIR class spans and lexical markers retain authored
  coordinates. Use actual source-aware provenance for automatic conversion.
- Static Rust/JavaScript inventory records declarations and reference-site
  line numbers, not a compiler call graph or dynamic dispatch proof.
- The authored-only ModuleGraph uses the actual shared resolver over tracked
  source roots and type-library inputs, without generated outputs or inferred
  exports. Its diagnostics are therefore not full check/build diagnostics.
  Dialogue contract imports are separately recorded by the dialogue parser.
- Negative inputs remain visible. Parse success is not type checking,
  formatting, emitted-Lua or runtime qualification.

## I-01 — Source corpus and projects

| Input set | Tracked | Accepted by owning baseline parser |
| --- | ---: | ---: |
| .tua, including configless fixtures | 346 | 341 |
| .tua beneath tracked manifests | 319 | 319 |
| .tua beneath examples, including configless linter | 301 | 301 |
| .lua outside vendored parser test tree | 297 | 297 |
| .lua in vendored parser test tree | 292 | 96 as ordinary Lua |
| .tdialogue | 30 | 30 |
| .luau | 0 | 0 |

All 965 tracked sources were accounted for. 88 accepted typed files use
normalized parser source. All 196 plain-Lua rejections are under the vendored
parser fixture tree, including deliberately invalid inputs and other dialects.
Eleven fixture records report an unsupported token sequence; baseline parser
recovery prints Full Moon's caught internal panic to stderr (retained in
parser-facts.stderr). No authored plain-Lua parse failure occurred.

Five typed inputs were rejected; these remain editor/fuzz negatives, not
examples to repair by weakening checks:

- editors/vscode/test/fixtures/highlighting.tua: TL0001 — unexpected token, this needs to be a statement.
- fuzz/seeds/source_pipeline/nesting.tua: TL0001 — source exceeds analysis complexity limit (64 nested constructs or 128 operators per expression segment); split the expression or function.
- fuzz/seeds/source_pipeline/operators.tua: TL0001 — source exceeds analysis complexity limit (64 nested constructs or 128 operators per expression segment); split the expression or function.
- fuzz/seeds/source_pipeline/protocol_malformed_class.tua: TL1008 — invalid protocol member in `Contract`; expected `method(parameters): ReturnType` without a method body.
- fuzz/seeds/source_pipeline/protocol_nested_declaration.tua: TL1008 — unrecognized class member; expected a typed field or method declaration.

The five configless examples/linter files parse, but their lints intentionally
fail as documented in [Linter](../../docs/linter.md).

### I-01-P — Every tracked project

The stable acceptance ID is I-01-P:<manifest path>. Counts include **all
tracked source files below the manifest**, including verification scripts,
type libraries and dialogue, not only production build inputs. The graph
column counts authored static require edges, including erased type imports.
Every project still needs M6 format/check/build/runtime qualification.

| Directory containing tua.toml | Tua | Lua | Dialogue | Graph edges |
| --- | ---: | ---: | ---: | ---: |
| benchmarks/dialogue/fixture | 10 | 0 | 2 | 4 |
| benchmarks/lsp/large | 7 | 0 | 0 | 9 |
| benchmarks/lsp/medium | 4 | 1 | 0 | 6 |
| benchmarks/lsp/small | 2 | 0 | 0 | 1 |
| examples/audio-system | 2 | 2 | 0 | 2 |
| examples/authored-level | 1 | 0 | 0 | 1 |
| examples/dialogue/actions | 8 | 1 | 3 | 15 |
| examples/dialogue/audio | 4 | 3 | 1 | 3 |
| examples/dialogue/basics | 2 | 1 | 3 | 3 |
| examples/dialogue/checkpoint | 9 | 3 | 2 | 14 |
| examples/dialogue/conditions | 2 | 0 | 1 | 2 |
| examples/dialogue/context | 3 | 0 | 1 | 3 |
| examples/dialogue/durable | 7 | 3 | 1 | 9 |
| examples/dialogue/event-identity | 1 | 0 | 1 | 1 |
| examples/dialogue/events | 4 | 0 | 2 | 6 |
| examples/dialogue/expressions | 3 | 0 | 2 | 3 |
| examples/dialogue/first-conversation | 1 | 1 | 1 | 1 |
| examples/dialogue/localization | 2 | 3 | 1 | 1 |
| examples/dialogue/reveal | 3 | 0 | 2 | 4 |
| examples/dialogue/rich | 2 | 0 | 1 | 2 |
| examples/dialogue/showcase | 17 | 12 | 3 | 23 |
| examples/features | 55 | 5 | 0 | 65 |
| examples/love-full | 5 | 6 | 0 | 22 |
| examples/love-minimal | 3 | 0 | 0 | 1 |
| examples/love-save | 4 | 2 | 0 | 2 |
| examples/love-tua | 5 | 4 | 0 | 9 |
| examples/pause-input | 4 | 0 | 0 | 3 |
| examples/project-model | 2 | 1 | 0 | 2 |
| examples/scene3d | 2 | 0 | 0 | 1 |
| examples/scene3d-actors | 1 | 0 | 0 | 1 |
| examples/scene3d-animation | 1 | 0 | 0 | 1 |
| examples/scene3d-bridge | 2 | 0 | 0 | 1 |
| examples/scene3d-model | 1 | 0 | 0 | 1 |
| examples/scene3d-relay-room | 12 | 19 | 0 | 34 |
| examples/scene3d-salvage-yard | 5 | 2 | 0 | 11 |
| examples/scene3d-windward-run | 10 | 1 | 0 | 31 |
| examples/scene3d-yard | 3 | 1 | 0 | 2 |
| examples/shove | 1 | 0 | 0 | 0 |
| examples/shove-scene3d | 2 | 0 | 0 | 1 |
| examples/starfall | 7 | 0 | 0 | 5 |
| examples/tutorials/arena-game/checkpoints/01-playable-loop | 3 | 3 | 0 | 2 |
| examples/tutorials/arena-game/checkpoints/02-combat-waves | 7 | 4 | 0 | 6 |
| examples/tutorials/arena-game/checkpoints/03-enemy-decisions | 8 | 5 | 0 | 7 |
| examples/tutorials/arena-game/checkpoints/04-sound | 10 | 6 | 0 | 9 |
| examples/tutorials/arena-game/checkpoints/05-visual-feedback | 11 | 7 | 0 | 10 |
| examples/tutorials/arena-game/checkpoints/06-conversation-and-language | 13 | 11 | 1 | 12 |
| examples/tutorials/arena-game/checkpoints/07-save-progress | 16 | 13 | 1 | 14 |
| examples/tutorials/arena-game/checkpoints/08-profile-the-game | 17 | 16 | 1 | 14 |
| examples/tutorials/courtyard-3d | 7 | 0 | 0 | 8 |
| examples/tutorials/enemy-wave | 4 | 2 | 0 | 3 |
| examples/tutorials/playable-character | 2 | 2 | 0 | 1 |
| examples/unit-testing | 2 | 1 | 0 | 2 |

All 52 manifests use effective extension=tua. None sets extension=lua or
in-place output; those cases remain covered by CLI/project/fuzz fixtures and
must have a migration policy. The authored declaration files are:

- examples/dialogue/checkpoint/src/backend.d.tua
- examples/dialogue/durable/src/types.d.tua
- examples/love-tua/types.d.tua

examples/love-tua/tua.toml additionally maps LuaCATS files at lib/feel/types
from declaration prefix feel to runtime prefix lib.feel. Preserve mapped
metadata, resolution, navigation and no emission of declaration resources.

### I-01-U — Configless typed files

These 27 sources remain in the conversion/fixture inventory even though
invisible to manifest discovery:

- benchmarks/inline-eval/holdout/enemies.tua
- benchmarks/inline-eval/holdout/hud.tua
- benchmarks/inline-eval/holdout/main.tua
- benchmarks/inline-eval/holdout/player.tua
- benchmarks/inline-eval/phase3-smoke/target.tua
- benchmarks/inline-eval/phase3-smoke/training-two.tua
- benchmarks/inline-eval/phase3-smoke/training.tua
- benchmarks/inline-eval/smoke/main.tua
- crates/tua-cli/src/asset_pipeline/level_loader.tua
- crates/tua-cli/src/asset_pipeline/level_path.tua
- crates/tua-cli/tests/fixtures/gameplay_regression.tua
- crates/tua-cli/tests/fixtures/rot_stream.tua
- crates/tua-core/src/inline_completion/corpus/love_patterns.tua
- editors/vscode/test/fixtures/highlighting.tua
- examples/linter/src/classes.tua
- examples/linter/src/control_flow.tua
- examples/linter/src/directives.tua
- examples/linter/src/expressions.tua
- examples/linter/src/symbols.tua
- fuzz/seeds/source_pipeline/nesting.tua
- fuzz/seeds/source_pipeline/operators.tua
- fuzz/seeds/source_pipeline/protocol_malformed_class.tua
- fuzz/seeds/source_pipeline/protocol_nested_declaration.tua
- fuzz/seeds/source_pipeline/typed.tua
- support/github-linguist/samples/Tua/features.tua
- vendor/runtime/tuaboundedqueue.contract.tua
- vendor/runtime/tuadialogue/contract.tua

## I-02 — Legacy construct counts and migration obligations

Across the 341 parsed typed files (overlapping model categories):

| ID | Construct | Count | Candidate proof |
| --- | --- | ---: | --- |
| I-02-01 | Array model nodes | 152 | Luau table types; preserve tuple distinctions |
| I-02-02 | Tuple model nodes | 12 | Table vs return packs; LuaCATS tuple compatibility |
| I-02-03 | Optional record fields | 155 | Nilable field, absence vs nil |
| I-02-04 | Optional parameters | 24 | Nilable parameter, omitted argument |
| I-02-05 | Default parameters | 11 | Explicit nil guard, evaluation timing and false |
| I-02-06 | Erased enums | 2 | Literal union without accidental runtime object |
| I-02-07 | Classes | 17 | Typed table/metatable or composition; identity |
| I-02-08 | Open classes | 5 | Preserve inheritance/dispatch |
| I-02-09 | Final classes | 12 | Preserve direct/virtual dispatch behavior |
| I-02-10 | Inherited classes | 5 | Parent init, default order, super |
| I-02-11 | Class-protocol implementations | 2 | Structural compatibility |
| I-02-12 | Class fields | 24 | Preserve per-instance state |
| I-02-13 | Initialized class fields | 14 | Legacy defaults run after init |
| I-02-14 | Class constructors | 9 | Initialization and super |
| I-02-15 | Class methods | 21 | Explicit receiver/self |
| I-02-16 | Override methods | 5 | Runtime dispatch |
| I-02-17 | Final methods | 1 | Runtime behavior without final grammar |
| I-02-18 | Protocol header | 1 | Structural Luau contract |
| I-02-19 | Generic aliases | 1 | Upstream binders |
| I-02-20 | Generic functions | 3 | Upstream inference |
| I-02-21 | Generic classes | 1 | Typed metatable type parameter |
| I-02-22 | Explicit function/alias protocol bound | 1 | Supported upstream representation |
| I-02-23 | Generic applications | 5 | Cross-module precision |
| I-02-24 | Self type nodes | 16 | Recursive/receiver types |
| I-02-25 | Readonly applications | 3 | Borrowed view; no freeze |
| I-02-26 | Normalized runtime is calls | 5 | Type/nominal identity predicates |
| I-02-27 | Static import bindings | 2 | Canonical ordinary require keys |
| I-02-28 | Static require bindings | 336 | Singleton keys; no require erasure |
| I-02-29 | Erased type imports | 29 | No introduced runtime loads/cycles |
| I-02-30 | Selected type import bindings | 36 | Shared or adapted declarations |
| I-02-31 | Type re-exports | 0 | Existing fixture coverage still required |
| I-02-32 | Ordinary type aliases | 248 | Standard Luau erased aliases |
| I-02-33 | Exported aliases | 89 | Shared module/type facts |
| I-02-34 | Local annotations | 283 | Standard Luau |
| I-02-35 | Annotated parameters | 1,349 | Standard Luau |
| I-02-36 | Annotated returns | 279 | Returns and packs |
| I-02-37 | Typed varargs | 1 | Preserve multiple returns/yields |
| I-02-38 | Function type model nodes | 151 | Callbacks, overloads, return packs |
| I-02-39 | Compound assignments | 244 | Single evaluation and grouping under LuaJIT |
| I-02-40 | Record type model nodes | 266 | Static fields and mutation |
| I-02-41 | Dictionary nodes | 20 | Runtime nil boundaries |
| I-02-42 | Union model nodes | 140 | Upstream narrowing |
| I-02-43 | Literal type nodes | 225 | Literal choices and completion |

Counts for absent constructs do not remove documented features. Re-exports,
cycles, multiple-return function type packs, ambiguous generics, class
legality and LuaCATS behavior have positive/negative tests. Migrate tests by
intent, not by the number of runnable examples containing each construct.

Parsed plain Lua contains 134 LuaCATS class, 667 field, 276 param, 208 return,
17 type, 11 alias, three generic and three meta annotations. Preserve all
recognized tags: class, field, alias, type, param, return, generic, version,
enum, meta, module, diagnostic, cast, as, overload, vararg, deprecated and
nodiscard. Known runtime metadata must not silently become any.

The separate dialogue parser accepted all 30 files: 87 sections, 115 lines,
48 choices, 31 contract imports, 24 events, ten context bindings, six actions,
five branches, five waits and five rich documents. Keep exact source spans and
typed contract integration separate from Luau grammar.

## I-03 — Authored module graph

The legacy graph inside the isolated tracked corpus contains 353 source
modules, 394 edges, 375 resolved edges and 29 erased type-only edges.
There are no cycles in this reduced graph. The 19 missing edges are 18
generated-module imports (generated.*.level or generated.*.model) and one
bundled shove require in Features. The legacy graph emits 18 TL4002
diagnostics in this **unbuilt** corpus, excluding the bundled runtime.
This is not a candidate regression or exemption from asset regeneration.

The graph records each edge's source span, literal spelling, kind, runtime
key, type-only status and resolution. M1–M3 must qualify canonical keys
across unchanged plain Lua and Luau callers, aliases, type-only side effects,
cycles, declaration libraries, imports/shadowing, roots and output aliases.

## I-04 — Semantic ownership and consumers

The source cross-reference lists 155 Rust files and 2,477 matching lines
referring to parsed/typed/HIR/scope/snapshot/lowering/domain facts. These are
starting points for per-consumer migration; every listed consumer must either
use upstream owned facts or remain exclusively structural, target-specific or
a domain query. Candidate owners, not yet verified:

| ID | Baseline owners/consumers (core unless specified) | Required migration proof |
| --- | --- | --- |
| I-04-01 | parser, classes.rs, runtime_type.rs | Upstream grammar/non-type legality; legacy syntax/rollback only after M8; preserve structural spans, LuaCATS, bounded no-execution parser. |
| I-04-02 | hir, scope, semantic.rs, semantic_index, types (model, environment, inference, assignability, format), narrowing.rs, check | Upstream identities/assignability/inference; retain only structural and domain checks; retire recursive legacy solver after parity. |
| I-04-03 | type_database, module_index, module_graph, module_link, module_path_index.rs, project_model, vfs, path_security.rs | Canonical project resolver, snapshot identity, LuaCATS interface precision, module edges and keys; no repeated export solver. |
| I-04-04 | analysis/host.rs, snapshot.rs, database.rs, recovery.rs; CLI check/build/API, LSP worker | Revision, cancellations, failures, resource and overlay lifecycle; shared Query APIs; no old solver fallback. |
| I-04-05 | analysis/editor_queries.rs, completion, hover, signature_help, inlay_hint, semantic_token, document_symbol, document_highlight, folding_range, selection_range | Upstream editor facts, tolerant edits, ranking/domain assistance, Unicode/UTF-16. |
| I-04-06 | analysis/navigation_queries.rs, definition, references, rename, workspace_symbol, call_hierarchy, usage_index.rs, ide_db, code_lens.rs, code_action | Upstream symbol/type IDs, references/call hierarchy, aliases/re-exports, edits/refactors; retain domain actions and asset renames. |
| I-04-07 | analysis/project_queries.rs, module_queries.rs, type_explanation_queries.rs | Imports/resolved paths from core, explanation from actual upstream inference. |
| I-04-08 | inline_completion, model_completion.rs, language contract and benchmark/model contexts | Deterministic and optional model sources, privacy, parse validation, scope slots and reference/negative controls. |
| I-04-09 | formatter, vendor/tua-stylua, vendor/tua-full-moon | Upstream Luau/LuaJIT formatting qualification, range/on-type/editor/config; dialogue separate. |
| I-04-10 | emit (lowering, vec2_fusion, builtin_calls, dialogue, LoweringOperation), LuaEmission | Target-only lowering, maps, helper selection, validated source operations, Lua 5.1 output parse. |
| I-04-11 | diagnostic, linter, inline_ignore, annotation_tags.rs, deprecation.rs, must_use.rs | Origins, target checks, upstream lints plus LuaJIT and domain policy; I-06. |

### I-05 — Host catalog/declaration/domain consumers

Generate definitions from these existing sources, preserving precision and
metadata. Use upstream resolved IDs for domain operations. The runtime
manifest contains the actual 59 bundled entries, file names, dependencies and
explicit import flags. Inclusion/override must match emitted code.

| ID | Family and baseline paths | Required proof in M2/M5 |
| --- | --- | --- |
| I-05-01 | lua/mod.rs, game_math.rs, runtime_type.rs, ProjectTarget | Target capability manifest, LuaJIT-specific library/numeric/FFI behavior, shadowing and docs. |
| I-05-02 | love_api.rs, love_api_extra.rs, love_api_signatures.rs, love_callback.rs, love_conf.rs; scripts/generate-love-api*.lua, love-api-overrides.lua, love-api-revision.txt | One generated LÖVE catalog, inheritance, overloads, userdata, constructors/methods, enums, callbacks, return packs and navigation. |
| I-05-03 | vector.rs, game_math.rs, emit/vec2_fusion.rs, brinevector | Vec2 operator precision, length and target math helpers, shadowing. |
| I-05-04 | builtin_module.rs, semantic_domains.rs, bundled_runtime.rs, vendor/runtime | All module globals/factories, explicit Lua imports, optional runtimes and transitive dependencies; no VM. |
| I-05-05 | asset, shader_validation, check/shader_values.rs, analysis/asset_queries.rs, shader_queries.rs, shader_unsent.rs, CLI shaders | Asset/uniform identity, GLSL/native errors, cross-file paths/rename/navigation and native shader checks. |
| I-05-06 | Scene3D/Camera/Shöve/procedural helpers, vendor/runtime/tuascene3d, scripts/scene3d_import | Typed model/animation, collider/level/camera math, glTF assets, actual native replays and presentation. |
| I-05-07 | ecs, ecs.rs, analysis/ecs_queries.rs, signal.rs, analysis/snapshot.rs, store.rs | Generic component/store/event callbacks, resolved event/bus/component identity, schemas and graph views. |
| I-05-08 | state_machine.rs, behavior_tree, object_pool.rs, sprite.rs, bounded_queue.rs, inspector.rs, Tween/Rot | Source-derived graph/preview, lifecycle/typed callbacks and opt-in runtime; live inspector remains sampled live state. |
| I-05-09 | audio.rs, input.rs, save.rs, i18n, dialogue, dialogue_asset, analysis/dialogue_* and emit/dialogue.rs | Localization/save/typed dialogue contexts/actions/events/branches/rich text, audio/input/native behavior and source identity. |
| I-05-10 | busted.rs, testing.rs; CLI testing, package, build/ownership.rs, build/cache.rs, source_map, traceback, dev, watch; extension debugger/profiler | Tests, native maps/debugger/profiler, output ownership, cache and reload coherence, packages with no analyzer/VM/declarations. |

## I-06 — Exact diagnostic IDs and candidate owners

All 122 constants in crates/tua-core/src/diagnostic/mod.rs are inventoried.
Current meanings and controls are in [Diagnostics](../../docs/luahelper-code-matrix.md)
and [Linter](../../docs/linter.md). Full source references are in static-inventory.json.
The candidate owner flags below are not claims of one-to-one upstream equivalents:

- U: upstream parser/analyzer/lint, with documented intentional changes.
- T: target, tool/infrastructure, project resolver/config or LuaJIT policy;
  protect correctness-critical conditions against severity/ignore bypass.
- D: preserved game-domain contract.
- L: legacy-specific grammar/rule; replace with migration/target rejection
  or runtime-equivalent behavior and retire only at qualification.
- Combined flags require both aspects.

| Exact ID | Constant | Candidate owner | Referencing Rust files |
| --- | --- | --- | ---: |
| TL0001 | SYNTAX_PARSE | U/T | 8 |
| TL0002 | SYNTAX_COMPOUND_ASSIGNMENT | U/T | 4 |
| TL0003 | SYNTAX_DOC_ANNOTATION | T | 4 |
| TL0004 | SYNTAX_UNSUPPORTED_DIALECT | U/T/L | 4 |
| TL1001 | TYPE_UNKNOWN_NAME | U | 7 |
| TL1002 | TYPE_DUPLICATE_ALIAS | U/L | 3 |
| TL1003 | TYPE_MISMATCH | U/D | 23 |
| TL1004 | TYPE_ARGUMENT_COUNT | U/D | 7 |
| TL1005 | TYPE_IMPOSSIBLE_COMPARISON | U | 3 |
| TL1006 | TYPE_DOC_CONFLICT | T | 2 |
| TL1007 | TYPE_UNSUPPORTED_RUNTIME_CHECK | T/L | 7 |
| TL1008 | TYPE_CLASS | L | 9 |
| TL1009 | TYPE_IMPORT_COLLISION | U/T | 4 |
| TL1010 | TYPE_IMPORT_CYCLE | U/T | 2 |
| TL1011 | TYPE_UNSAFE_UNION_OPERATION | U | 3 |
| TL1012 | TYPE_UNKNOWN_MODULE_EXPORT | U/T | 2 |
| TL1013 | TYPE_UNPARSED_MODULE | T | 2 |
| TL1014 | TYPE_GENERIC_ALIAS_RECURSION | U/T | 0 |
| TL1015 | TYPE_GENERIC_INFERENCE | U/T | 3 |
| TL1016 | TYPE_UNKNOWN_CLOSED_FIELD | D | 2 |
| TL2001 | LOWERING_COMPOUND_ASSIGNMENT | T | 1 |
| TL2002 | EMIT_IO | T | 4 |
| TL2003 | EMIT_OUTPUT_COLLISION | T | 1 |
| TL2004 | ASSET_MISSING | D | 4 |
| TL2005 | ASSET_UNSUPPORTED_EXTENSION | D | 2 |
| TL2006 | ASSET_WRONG_KIND | D | 2 |
| TL2007 | LOWERING_OPERATION | T | 1 |
| TL2008 | ASSET_PATH_CASE | D | 3 |
| TL2009 | ASSET_UNUSED | D | 2 |
| TL2010 | EMIT_UNSUPPORTED_SYNTAX | T | 2 |
| TL2011 | ASSET_PIPELINE | D | 1 |
| TL2012 | AUDIO_ANALYSIS | D | 0 |
| TL2013 | ASSET_SHADER_UNIFORM | D | 3 |
| TL2014 | ASSET_SHADER_UNREAD_UNIFORM | D | 2 |
| TL2015 | ASSET_SHADER_VALUE | D | 3 |
| TL2016 | ASSET_SHADER_COMPILE | D | 4 |
| TL2017 | ASSET_SHADER_ENTRY_POINT | D | 3 |
| TL2018 | ASSET_SHADER_UNSENT_UNIFORM | D | 2 |
| TL2019 | ASSET_SHADER_RUNTIME_PATH | D | 2 |
| TL3001 | CONFIG_PARSE | T | 6 |
| TL3002 | CONFIG_IO | T | 3 |
| TL4001 | LINT_DUPLICATE_TABLE_KEY | U | 3 |
| TL4002 | LINT_MISSING_REQUIRE | T | 11 |
| TL4003 | LINT_SELF_ASSIGNMENT | U | 3 |
| TL4004 | LINT_UNDEFINED_VARIABLE | U/T | 4 |
| TL4005 | LINT_UNUSED_LOCAL | U | 5 |
| TL4006 | LINT_UNUSED_PARAMETER | U | 2 |
| TL4007 | LINT_USE_BEFORE_DEFINITION | U/T | 2 |
| TL4008 | LINT_DUPLICATE_PARAMETER | U/L | 0 |
| TL4010 | LINT_BAD_REQUIRE | T | 8 |
| TL4011 | LINT_IMPOSSIBLE_BOOLEAN | U | 2 |
| TL4012 | LINT_DUPLICATE_IF_CONDITION | U | 2 |
| TL4013 | LINT_DUPLICATE_BINARY_OPERAND | U | 2 |
| TL4014 | LINT_FLOAT_EQUALITY | T | 2 |
| TL4015 | LINT_CONST_ASSIGNMENT | U/T | 2 |
| TL4018 | LINT_DOT_METHOD_CALL | U/D | 4 |
| TL4019 | LINT_DUPLICATE_REQUIRE_CANDIDATE | T | 3 |
| TL4020 | LINT_REQUIRE_CYCLE | T | 3 |
| TL4025 | LINT_INLINE_IGNORE_INVALID | T | 4 |
| TL4026 | LINT_INLINE_IGNORE_UNUSED | T | 6 |
| TL4027 | LINT_ASSIGNMENT_ARITY | U | 2 |
| TL4028 | LINT_LOCAL_DECLARATION_ARITY | U | 2 |
| TL4029 | LINT_UNUSED_ASSIGNMENT | U | 2 |
| TL4030 | LINT_BINARY_OPERATOR_TYPE | U | 2 |
| TL4031 | LINT_UNCALLED_LOCAL_FUNCTION | U | 2 |
| TL4032 | LINT_JIT_TYPE_DRIFT | T | 2 |
| TL4033 | LINT_JIT_TABLE_SHAPE_DRIFT | T | 3 |
| TL4034 | LINT_JIT_HOT_LOOP_DYNAMIC_KEY | T | 2 |
| TL4035 | LINT_LOCAL_SHADOW | U/T | 3 |
| TL4036 | LINT_SAME_LINE_STATEMENT | T | 3 |
| TL4037 | LINT_MULTI_LINE_STATEMENT | T | 4 |
| TL4038 | LINT_BUILTIN_GLOBAL_WRITE | U/T | 2 |
| TL4039 | LINT_PLACEHOLDER_READ | U | 2 |
| TL4040 | LINT_UNREACHABLE_CODE | U | 2 |
| TL4041 | LINT_UNKNOWN_RUNTIME_TYPE | T | 2 |
| TL4042 | LINT_FOR_RANGE | U | 2 |
| TL4043 | LINT_DUPLICATE_LOCAL | U | 2 |
| TL4044 | LINT_FORMAT_STRING | U/T | 2 |
| TL4045 | LINT_UNINITIALIZED_LOCAL | U | 3 |
| TL4046 | LINT_DUPLICATE_FUNCTION | U | 2 |
| TL4047 | LINT_TABLE_OPERATION | U | 2 |
| TL4048 | LINT_MISLEADING_AND_OR | U | 5 |
| TL4049 | LINT_COMMENT_DIRECTIVE | T | 2 |
| TL4050 | LINT_INTEGER_PRECISION | T | 2 |
| TL4051 | LINT_COMPARISON_PRECEDENCE | U | 2 |
| TL4052 | LINT_GLOBAL_USED_AS_LOCAL | U | 2 |
| TL4053 | LINT_IMPLICIT_RETURN | U | 2 |
| TL4054 | LINT_UNUSED_IMPORT | U/T | 2 |
| TL4055 | LINT_UNUSED_FUNCTION | U | 4 |
| TL4056 | LINT_DEPRECATED_API | U/T/D | 3 |
| TL4057 | LINT_CLASS_PARENT_CONSTRUCTOR | L | 2 |
| TL4058 | LINT_CLASS_VIRTUAL_CALL_IN_INIT | L | 2 |
| TL4059 | LINT_CLASS_REDUNDANT_INHERITED_FIELD | L | 2 |
| TL4060 | LINT_VECTOR_LENGTH | D | 3 |
| TL4061 | LINT_NEWLINE_CALL | U | 5 |
| TL4062 | LINT_NEWFIELD_CALL | U | 5 |
| TL4063 | LINT_UNSCOPED_GLOBAL_WRITE | T | 2 |
| TL4064 | LINT_CONSTANT_IDENTITY | U | 2 |
| TL4065 | LINT_IDENTICAL_BRANCHES | U | 2 |
| TL4066 | LINT_EMPTY_BLOCK | U | 2 |
| TL4067 | LINT_SINGLE_ITERATION_LOOP | U | 2 |
| TL4068 | LINT_MUST_USE_RESULT | U/T/D | 3 |
| TL4069 | LINT_CANONICAL_MODULE_SPELLING | T | 4 |
| TL4070 | LINT_HIGH_CYCLOMATIC_COMPLEXITY | T | 2 |
| TL4071 | LINT_DIVIDE_BY_ZERO | U/T | 2 |
| TL4072 | LINT_ALMOST_SWAPPED | U/T | 2 |
| TL4073 | LINT_MIXED_TABLE | U/T | 2 |
| TL4074 | LINT_UNKNOWN_RECORD_FIELD | U/T | 2 |
| TL4075 | LINT_UNUSED_TYPE | U | 3 |
| TL4076 | LINT_LOVE_CALLBACK_ORDER | D | 2 |
| TL4077 | LINT_CLASS_DEFAULT_AFTER_INIT | L | 2 |
| TL5002 | DOMAIN_ECS_COMPONENT_VALUE | D | 3 |
| TL5003 | DOMAIN_ECS_QUERY | D | 3 |
| TL5004 | DOMAIN_SPRITE | D | 3 |
| TL5005 | DOMAIN_SIGNAL_SCHEMA | D | 3 |
| TL5006 | DOMAIN_LOVE_CALLBACK | D | 4 |
| TL5007 | DOMAIN_OBJECT_POOL_LIFECYCLE | D | 2 |
| TL5008 | DOMAIN_INPUT_CONFIG | D | 2 |
| TL5009 | DOMAIN_AUDIO_CONFIG | D | 2 |
| TL5010 | DOMAIN_I18N | D | 4 |
| TL5011 | DOMAIN_SAVE | D | 2 |
| TL5012 | DOMAIN_DIALOGUE | D | 9 |

TL4008 is the compatibility-only duplicate-parameter ID (actual duplicates
emit TL4043). TL1016 concerns AudioSnapshot closed top-level fields, not a
universal record rule. Preserve those distinctions.

### I-06-C — Config, inline and editor diagnostics

The generated schema has 66 settings. The full records/types/defaults are
in the static inventory. Legacy diagnostics fields:

- diagnostics.rules, diagnostics.duplicate_keys, diagnostics.missing_requires
- diagnostics.self_assignments, diagnostics.doc_annotations, diagnostics.undefined_variables
- diagnostics.unused_locals, diagnostics.unused_parameters, diagnostics.use_before_definition
- diagnostics.duplicate_parameters, diagnostics.bad_requires, diagnostics.impossible_boolean_expressions
- diagnostics.duplicate_if_conditions, diagnostics.duplicate_binary_operands, diagnostics.float_equality
- diagnostics.const_assignments, diagnostics.assignment_arity, diagnostics.local_declaration_arity
- diagnostics.unused_assignments, diagnostics.binary_operator_type_mismatches, diagnostics.uncalled_local_functions
- diagnostics.max_cyclomatic_complexity, diagnostics.divide_by_zero, diagnostics.almost_swapped
- diagnostics.mixed_tables, diagnostics.unknown_record_fields, diagnostics.love_callback_order
- diagnostics.inline_ignores, diagnostics.inline_ignore_scopes, diagnostics.inline_ignore_max_per_file
- diagnostics.globals, diagnostics.severity

Severity levels are allow/hint/info/warning/error. Unknown exact diagnostic
codes/levels are config errors. Inline directives:

- -- tua-ignore-line TLxxxx
- -- tua-ignore-next-line TLxxxx
- -- tua-ignore-file TLxxxx (header only)

Enabled scopes and max-per-file limits are configurable; unused/invalid
ignores have dedicated diagnostics. LuaCATS @diagnostic metadata is not Tua's
suppression mechanism. Legacy Luau --!nolint warns TL4049. Migrated
strict/nonstrict/nocheck must follow upstream without disabling target validity.
Current apply_inline_ignores and apply_severity_policy need ownership/origin
separation for correctness-critical failures. Preserve CLI lint vs check vs
deny-warnings vs emit-on-error, LSP fast/full, API/MCP and editor quick fixes
with exact-code migration mapping.

## I-07 — Public CLI, API, MCP and editor surfaces

Each exact command/method/tool is a parity key. Current public help/docs own
their behavior; these are complete baseline registries, not a new contract.

**CLI (16)** — init, actions, check, fmt, lint, test, build, package,
traceback, watch, dev, dialogue-extract, shader-tools, lsp, api, mcp
(plus help, version/JSON and command-specific options).
CLI owns orchestration and filesystem/process output, not semantics.

**JSON-RPC API (14 dispatch methods)** — refresh, setOverlay, clearOverlay,
projectSummary, languageContract, diagnostics, semanticFacts, moduleGraph,
references, assetMetadata, completionContext, validateCompletion,
formatPreview, codeActions; initialize/capability negotiation and shutdown.

**MCP (12 tools)** — initialize, tools/list, tools/call and:

- tua_project_summary
- tua_language_contract
- tua_refresh
- tua_diagnostics
- tua_semantic_facts
- tua_module_graph
- tua_references
- tua_asset_metadata
- tua_completion_context
- tua_validate_completion
- tua_format_preview
- tua_code_actions

Both retain local read-only analysis, bounded path-confined inputs/overlays,
source capabilities and revision freshness. No source capability or tool
negotiation authorizes project code execution.

**LSP (52 registry requests and ten notifications)** — cancellation/framing
and lifecycle handling outside the registry must also be preserved:

- initialize (Initialize)
- shutdown (Shutdown)
- textDocument/hover (Hover)
- textDocument/completion (Completion)
- completionItem/resolve (CompletionResolve)
- textDocument/signatureHelp (SignatureHelp)
- textDocument/definition (Definition)
- textDocument/typeDefinition (TypeDefinition)
- textDocument/implementation (Implementation)
- textDocument/diagnostic (Diagnostic)
- tua/builtinDocument (BuiltinDocument)
- tua/projectLayout (ProjectLayout)
- tua/cacheStats (CacheStats)
- tua/health (Health)
- tua/resetCompletionStats (ResetCompletionStats)
- tua/localInlineCompletion (LocalInlineCompletion)
- textDocument/inlineCompletion (StandardInlineCompletion)
- tua/inlineCompletionContext (InlineCompletionContext)
- tua/validateInlineCompletion (ValidateInlineCompletion)
- tua/inspect (Inspect)
- tua/dialoguePreview (DialoguePreview)
- tua/explainType (ExplainType)
- tua/assetInventory (AssetInventory)
- tua/localizationCatalog (LocalizationCatalog)
- tua/moduleGraph (ModuleGraph)
- tua/ecsGraph (EcsGraph)
- tua/objectPoolGraph (ObjectPoolGraph)
- tua/audioGraph (AudioGraph)
- tua/signalGraph (SignalGraph)
- textDocument/prepareCallHierarchy (PrepareCallHierarchy)
- callHierarchy/incomingCalls (IncomingCalls)
- callHierarchy/outgoingCalls (OutgoingCalls)
- textDocument/documentLink (DocumentLink)
- textDocument/documentHighlight (DocumentHighlight)
- textDocument/documentSymbol (DocumentSymbol)
- textDocument/selectionRange (SelectionRange)
- textDocument/foldingRange (FoldingRange)
- textDocument/codeAction (CodeAction)
- textDocument/codeLens (CodeLens)
- codeLens/resolve (CodeLensResolve)
- textDocument/formatting (Formatting)
- textDocument/rangeFormatting (RangeFormatting)
- textDocument/onTypeFormatting (OnTypeFormatting)
- textDocument/references (References)
- textDocument/prepareRename (PrepareRename)
- textDocument/rename (Rename)
- textDocument/inlayHint (InlayHint)
- textDocument/semanticTokens/full (SemanticTokensFull)
- textDocument/semanticTokens/full/delta (SemanticTokensDelta)
- textDocument/semanticTokens/range (SemanticTokensRange)
- workspace/symbol (WorkspaceSymbol)
- workspace/willRenameFiles (WillRenameFiles)
- initialized (Initialized)
- exit (Exit)
- textDocument/didOpen (DidOpen)
- textDocument/didChange (DidChange)
- textDocument/didSave (DidSave)
- textDocument/didClose (DidClose)
- workspace/didChangeWatchedFiles (DidChangeWatchedFiles)
- workspace/didChangeWorkspaceFolders (DidChangeWorkspaceFolders)
- workspace/didChangeConfiguration (DidChangeConfiguration)
- tua/setTrace (SetTrace)

Core query owners are listed in I-04 (standard/editor/navigation/project/
module/type explanation), I-05 (domain queries) and formatter. Retain one
revisioned diagnostic owner for editor queries, views, stats/health, formatting
and inline completion. Do not launch a competing independent Luau LSP.

VS Code currently registers .tua (language tua), tua.toml (TOML),
love-glsl (custom), and .tdialogue (tdialogue); ordinary Lua uses client
associations. The extension contributes **129 commands** (editor/setup/tasks,
status, graph/inspector/profiler/test UI, debugger and package).
The static inventory preserves full contributes, activationEvents and engines;
compare each contributed ID at M4/M7, not just activation success.
No .luau registration exists in the baseline; support it in active Tua projects
without globally claiming other users' files.

## I-08 — Source-kind filters and generated source

Static source scan found 8,706 matching extension-site lines in 389 source,
harness and metadata files. These candidates include fixtures and literal
strings, not all operational filters. Review each actual classifier/producer.

| ID | Baseline source-kind consumer/producer | Closure |
| --- | --- | --- |
| I-08-01 | ProjectWorkspace::source_kind_for_path, module_extensions, VFS source kind, ProjectConfig defaults, init_project | Shared classification, .tua/.luau, declarations, custom extensions and configless adoption, .lua passthrough. |
| I-08-02 | CLI source/mod.rs (SourceKind::for_path, discover_project_files, load_type_libraries, discover_lua_files); check/build/watch/dev/formatter/testing/API | Shared test/asset/declaration/source filters and ownership. |
| I-08-03 | LSP server analysis/config/configuration/handlers/protocol/URI; VS Code selectors, workspace discovery, watches, grammar/snippets/language config, debugger mapping/testing | Scoped editor activation, original positions/paths, freshness and diagnostics. |
| I-08-04 | CLI asset_pipeline/level.rs, level_path.tua, level_loader.tua -> level.tua and metadata | Migrate generator templates, regenerate inputs, cache fingerprints and authored placement. |
| I-08-05 | CLI asset_pipeline.rs audio-analysis facade -> catalog.tua, catalog_data.lua, audio-index.json | Regenerate Luau facade, unchanged runtime data, versioned cache/license. |
| I-08-06 | asset_pipeline/pgm.rs -> map.lua; scripts/scene3d_import/import_model.py + glTF/OBJ/FBX -> model.lua and textures | Leave ordinary Lua output alone; retain typed interface, metadata, asset cache and native parity. |
| I-08-07 | emit/dialogue.rs, dialogue_asset, localization extraction/runtime Unicode generator | Separate grammar with typed declarations/actions and generated Lua/source maps. |
| I-08-08 | CLI new project/action templates, scripts/generate-lsp-benchmarks.js (.tua/.d.tua), profile-large-tables.js, model/inline/test source producers, extension scaffolds | Marker and standard syntax, matching benchmark inputs, negative controls. |
| I-08-09 | config/schema.json, scripts/generate-config-schema.js, docs/llms.txt -> root llms.txt, generate-annotation-guide.js/LÖVE generators/editor metadata | Drift gates; no obsolete syntax in prompts, docs, snippets, declarations or models. |

## I-09 — Test/fixture inventory and candidate coverage

Static report contains 3,141 Rust #[test] function declarations (core 2,262;
CLI 347; LSP 532) across 192 files; 774 public Rust function declarations; all
3,551 tracked paths and 1,694 fixture/test/card path candidates, including
binary fixture assets and vendor tests. The full file-to-test-name lists,
Makefile recipes, tracked workflows and model contract paths are retained in
static-inventory.json. This is a static declaration inventory, not
cargo-test --list output, macro-expanded property test count or actual
test success. M0.08 records separately executed baseline gates.

| ID | Test/harness group | Required continuation |
| --- | --- | --- |
| I-09-01 | Core parser/classes/types/check/emit/formatter and vendored Full Moon/StyLua fixtures | Preserve semantic, runtime and syntax positive/negative coverage, class/default/override/enum/import behavior, source-backed provenance, malformed edits and property inputs. |
| I-09-02 | Core analysis tests, module/project/VFS, scope, semantic and navigation fixture groups | Overlay freshness, dependency invalidation, roots, LuaCATS, declarations and standard queries. |
| I-09-03 | CLI integration and build/cache/ownership, source maps, traceback, watch, asset_pipeline and package tests | E.g. build_manifest_cannot_delete_outside_output_root, declaration_modules_are_checked_but_never_emitted, declaration_modules_reject_runtime_statements, in_place_declarations_preserve_handwritten_lua, build_can_transpile_tua_in_place_without_copying_assets, build_emit_on_error_writes_parseable_files_and_exits_nonzero, asset_pipeline_caches_typed_generated_modules_and_invalidates_by_content, builtin_audio_analysis_generates_typed_cached_catalog, watch_rechecks_importers_after_declaration_library_changes, traceback_remaps_generated_lua_locations_from_source_maps. |
| I-09-04 | LSP server/tests, protocol/transport/URI/scheduler and editors/vscode/scripts/lsp-*.js | Shared facts, stale/canceled work, Unicode, bounded requests and native visible editor. |
| I-09-05 | I-01 projects, native/headless check.lua/replay.lua, vendor/tests, scripts/qualify-arena-tutorials.py, scripts/love_replay.py, extension debugger/profiler/inspector harnesses | Preserve game behavior, graphics/audio/physics/shaders, mapped frames, seed/course/asset assertions under stock LÖVE/LuaJIT and packages. |
| I-09-06 | fuzz/fuzz_targets/source_pipeline.rs, project_config.rs, protocol_and_paths.rs; seed/corpus trees, .github/workflows/fuzz.yml | Port by intent with bounded actual campaigns, no project code execution. |
| I-09-07 | benchmarks/lsp/small, medium, large, scripts/generate-lsp-benchmarks.js, profile-examples.js, profile-large-tables.js, native/protocol/editor profiles and long-session harnesses | Freeze workloads, medians/p95/RSS, cold/warm/contended/freshness, long-session and visible UI measurements. |
| I-09-08 | benchmarks/inline-eval smoke/heldout/external pins/phase gates, core inline completion corpus; benchmarks/llm-language/cards, scripts/llm-language-eval.js and tests | Preserve deterministic and model reference/negative controls and embedded API/MCP contract, mandatory offline gates; actual model performance only if measured. |
| I-09-09 | Workflows ci/fuzz/performance/release/vscode-extension/github-pages; scripts/package_release.py, smoke_release.py, VSIX/CLI manifests | Native Linux x64, Windows x64, macOS Intel/Apple silicon artifacts, non-publishing checks, offline installation and final post-retirement packaging. |

M0 inventory is not a go decision for M1. Upstream integration, target
legality, native UI/runtime performance, dependency/release artifacts,
converter and retirement remain gated in the execution ledger.
