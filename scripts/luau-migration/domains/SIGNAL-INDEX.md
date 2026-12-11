# M2 trusted Signal index foundation

This is the next implementation slice after the M1 static projection and
[acyclic nonliteral capture experiment](nonliteral/README.md). It is opt-in
through the native analyzer's `signals-index` domain mode; the original
M1 reproduction modes remain unchanged. It is not yet a declaration that
all Signal contracts, runtime emission, LSP tools, or M5 parity are complete.

## Ownership

- `signal_index.hpp` contains a session-owned `SignalIndexCache`: module
  extraction records resolved SignalBus construction sites, lexical local
  aliases, nested/exported bus records, canonical require dependencies,
  typed schema declarations, and source-backed event operations. Cached
  facts own strings and spans; parser pointers do not survive extraction.
  It does not infer ordinary expression, function, table, or module types.
- A module is rescanned when its exact authored source changes, its
  canonical require edges change, or a resolved dependency's exported
  domain value/type-namespace fingerprint changes. Unchanged module facts
  can be reused even when another module in the same graph changes.
  The shared adapter already excludes disconnected root-free graph
  components and caches an unchanged projection input.
- The projection builds ordinary Luau declarations and per-site expected
  signatures from known static explicit schemas. Correctly resolved
  emitters are checked against declarations from other modules; no dynamic
  variadic method is used as a substitute for a known contract. Conflicting
  explicit declarations receive `TL5005` domain diagnostics at the
  original event-name spans and do not silently select an arbitrary schema.
- For a statically resolved event with a nonliteral ordinary emitter
  result, the index automatically anchors analysis-only `typeof` payload
  aliases in the establishing emitter's lexical module scope and supplies
  them to the listener's expected callback signature. It does not require
  caller-provided fixture anchors, annotations on the author's callback,
  type strings parsed from checker output, or a second checker.
- `signal_consensus.hpp` registers a trusted native type reducer
  in the upstream global scope. Multiple establishing nonliteral producers
  export analysis-only record types representing their complete argument
  packs. The reducer uses ordinary upstream bidirectional subtyping to
  retain an equivalent pack; any conflicting member invalidates the entire
  inferred schema, matching the legacy ambiguous-inference contract.
  A second small native reduction selects a known member of that synthetic
  pack into the listener's expected callback signature. It never executes
  a project-authored type function. Neither synthetic tuple fields nor
  generated bus types are runtime properties.
- The native adapter receives only projected source/definitions and
  analysis-only canonical dependency edges, retains the same upstream
  Frontend across ordinary payload body edits, and filters generated
  import/occurrence/completion facts when mapping the upstream results to
  the original source. The source-backed constructor wrapper preserves
  the actual authored `signal` global/local expression, including its
  binding, rather than inventing an implicit runtime import from a
  spelling-based scan. The production host catalog owns the ordinary
  `signal` declaration (the fixture mode installs a minimal host
  constructor when no generated host definition is supplied).

This is not a second general-purpose semantic engine. Trusted Signal
relationships select the relevant upstream types and dependency order;
Luau checks the entire callback body, ordinary function inference,
assignability, narrowing, member types, and completion.

## Verify

After the integrated M2 native build, run:

```sh
python3 scripts/luau-migration/domains/verify_signal_index.py \
  --library internal/luau-migration-evidence/m2/native-libs/libtua_luau_spike.dylib \
  --out internal/luau-migration-evidence/m2/signal-index-new-run
```

The harness drives real native persistent sessions, including the
production v2 source-delta interface. It uses the existing method-produced
Signal fixture with the method's return annotation removed, not manually
specified payload types, and checks the actual unchanged
`examples/features/src/signals.tua` feature source. It includes positive
and negative upstream contextual checking, original-source spans,
dependency invalidation, multiple producers, ambiguous schemas, lexical
shadowing and reassignments, and author-facing bindings. All edited input
is in memory.

Initial integrated evidence (arm64 macOS, exact M1 native Luau revision)
is under `internal/luau-migration-evidence/m2/signal-index-01/`:
library SHA-256
`880c17d011c4181c4b200c29e46717e38530f1220c4b53fe35a1d161b57abd68`,
report SHA-256
`672ae042ad7c0a204a5a13e5d883aba1ea8ebda04430409eb28be90a4c499b32`.
This initial run passed inference and cache controls, but subsequent
inspection found an inserted synthetic `require` global occurrence at a
zero-width author-facing range. That occurrence must not feed runtime
lowering. The final run filters insertion-only occurrence ranges even
when their spelling has no reserved prefix. The full expanded suite
passes in `internal/luau-migration-evidence/m2/signal-index-02/`:
library SHA-256
`ef32b22feee430b0d94c08f58087bb605967690c73cdae0d0b7853e612138456`,
report SHA-256
`038b9c1ec48313d3b85b611d78bf58ad29b8697a1f4de93fb3875b1dea59e348`.

Selected initial results:

| Input | Actual upstream checking | Domain extraction |
| --- | --- | --- |
| Cross-module method-produced payload, no return annotation | dead:boolean, amount:number, independent menu reason:string, explicit Player members; no diagnostics | Four modules scanned cold, one synthetic dependency |
| Warm identical snapshot | No new upstream checked or validated modules | No repeated projection |
| Method body changes boolean→number | dead:number, original listener boolean mismatch at authored byte span; only emitter and listener rechecked, no frontend rebuild | One emitter module scanned, three reused |
| Bridge comment edit | Same precise query results | Only bridge scanned, three reused |
| Bridge export swaps two actual bus aliases | Correct independent contracts retained | Bridge, emitter, listener scanned; bus construction module reused |
| Explicit Player listener schema, cross-file ordinary inferred table emitter | Correct numeric hp accepted, string hp rejected | Actual declaration contract constrains emitter |
| Conflicting explicit declarations | `TL5005` at both original declaration sites | No arbitrary chosen contract |
| Two actual nonliteral emitters with equivalent packs | boolean/number callback parameters | Two synthetic dependencies |
| One of those producer results changes boolean→string | Entire inferred payload pack unknown; neither producer gets a spurious explicit-schema mismatch | Only changed producer scanned, no frontend rebuild |
| Same-module inferred emitter before or after listener | Actual payload field hover/completion, no diagnostics | No synthetic module dependency |
| Current Signal feature example | Actual host method and typed callback checks pass | Original source unchanged |
| Nested literal producer with UTF-8 event name, another bus, reassigned alias and shadowed factory | Correct number callback; shadowed ordinary function returns string independently | Exactly two real buses; no fabricated conflicting event |
| Producer legitimately requires the listener declaring its explicit schema | Precise boolean payload, no diagnostics | No synthetic edge introduced |
| Genuine synthetic dependency cycle | Explicit `domain-unqualified` outcome with blocker metadata; not an invalid authored-program diagnostic or a supported fallback | Recover in later valid revision |
| v2 constructor and original require occurrences | Both authored `signal` tokens retain their exact positions; exactly one original require; no inserted zero-width occurrence facts | No inferred runtime edge from generated names or synthetic require spelling |

## Explicit remaining gates and limitations

This is a **foundation**, not full production Signal parity.

- The domain index still derives identities from constructor lexical
  source-order ordinals. Persistent binding identity across arbitrary
  construction-site insertions/removals/reordering, complex reassignment,
  imported globals, complete nested/control-flow resolution, dynamic
  aliases, and module-cycle export resolution need further qualification.
  It recognizes the ordinary lexical binding of the implicit `signal`
  factory, not an arbitrary runtime object that happens to have a method
  named `on` or `emit`.
- Static schema extraction covers supported primitive, local/imported
  structural type aliases, union/intersection and singleton relationships.
  Arbitrary upstream generic/recursive/typeof/variadic explicit types
  must retain actual precision; an unrepresentable annotated schema is
  explicitly unqualified in this new mode, not quietly ignored or widened.
- General nonliteral capture currently requires a module-scope lexical
  emitter. It rejects nested nonliteral producers and unqualified trailing
  multiple-result/variadic packs rather than pretending that `typeof`
  of one expression describes the full Lua argument pack. Nested known
  literal/explicit-schema sites use exact declarations without a synthetic
  dependency. A real production implementation must preserve the existing
  general game-domain examples; this boundary is a remaining M5 gate.
- The synthetic cross-file type dependency is analysis-only and must be
  acyclic for this mechanism. An explicit or consistent static literal
  event contract needs no synthetic edge and therefore does not introduce
  a new cycle. Genuine nonliteral domain SCCs need a bounded contract graph
  strategy, possibly consuming the separately qualified early native
  expected-argument extension. The explicit unqualified response is a
  migration blocker, **not** acceptable shipping behavior for previously
  valid cyclic authoring. Do not retire legacy Signal semantics on the
  basis of this test.
- The legacy contract deliberately has no precise inferred schema when
  establishing payload packs disagree; those are not conflicting explicit
  declarations. The native reduction preserves this distinction. Multiple
  producer type equivalence and legacy ambiguous inference are covered for
  the tested fixed arity; actual domain graph presentation/query facts,
  event-name completions, navigation, rename, source links, pattern
  operations, and dynamic event-name behavior remain M4/M5 obligations.
- The source index caches extraction/dependency facts per module, but
  reassembles the bounded projected source/definition snapshot after a
  changed input. Much larger connected projects, finer event-only
  invalidation, cancellation, incomplete-source recovery, generated
  diagnostic deduplication/presentation, long-session memory, and actual
  visible editor responsiveness still need production qualification.
  The retained native checker does not reanalyze every module twice.
- Analysis-only dependencies must never enter authored/runtime requires.
  The v2 occurrence/import regression is essential but does not replace
  the actual Lua lowering/runtime and CLI/LSP/API/MCP integration gates.
  The existing game-domain feature/editor infrastructure remains until
  replacement parity is demonstrated.

## M5 checked contract integration

The source-backed ordinary static and acyclic projections above remain
authoritative for shapes they already qualify. Nested emitters, actual
multiple-result/variadic argument packs, reverse authored dependencies, and
unannotated variadic callbacks now use the retained native contract path
in `signal_contract.hpp` after the
[isolated exact-pinned proof](SIGNAL-CONTRACT-SPIKE.md).

- Actual resolved generated bus method identities and checked upstream
  TypePacks establish contracts. Captures are cloned into closed owned
  arenas; comparison uses upstream mutual subtyping. No generated
  require edge is needed for this path.
- Trusted upstream expected-arguments hooks provide finite parameter
  types, including fixed parameters from a variadic pack. The existing
  module-scope private pack/type binding extension supplies exact
  context before constraint generation for authored ellipses and
  optional/intersection callback forms. The generated annotations are
  analysis-only source edits, never emitted, and unmapped generated
  occurrences are filtered.
- Exact payload context determines `on`/`once` handler results,
  `listeners()` element types, and `off`/`declare` callback checks.
  Known explicit static schemas retain precedence; exact representable
  explicit schemas also contextualize an unannotated vararg callback.
- Contract changes dirty only connected consumers. The event dependency
  graph accounts for actual authored require reachability and same-module
  influence; stale cyclic contracts are reset before rechecking an
  affected overlay. Known seeds may establish a cycle internally; only
  complete mutually consistent contracts qualify. Unresolved cycles
  return an explicit unqualified status with no provisional editor facts.
  Contradictory inferred schemas retain the documented legacy unknown
  boundary. Upstream normalization exhaustion is not mislabeled as a
  contradictory schema.
- Warm queries reuse the retained contracts without repeating graph
  comparison or checking modules. An unrelated disconnected edit cannot
  trigger a type check of the event closure. All actual checked module
  IDs, including bounded convergence rechecks, are measured in the
  native metrics. Cancelled/failed Frontends discard their associated
  owned contract arenas.

The final integrated native verifier passed on arm64 macOS:
- Dylib SHA-256
  `ff0db0bdf0b4262b60c4240786a501eb7f867909a2ea6c2b7b0115592d338cad`.
- Report SHA-256
  `b031d073ce27533b3a7d2e5202a5ae3bd68161d2752b732b032804200f43f664`
  in `internal/luau-migration-evidence/m5/signal-index-production-final/`.
- Original M2 controls plus actual nested/reverse producer, uniform and
  heterogeneous varargs, explicit schema varargs, subscription result,
  removal/declaration context, exact negative diagnostics, UTF-8
  same-line source mapping, seeded SCC removal/restore, v2 authored
  facts and warm/isolated invalidation passed.

An actual adopted project also passed the shared CLI, runtime, and API
boundary (`verify_signal_cli.py`, ignored evidence
`internal/luau-migration-evidence/m5/signal-cli-01/`): `fmt`,
`fmt --check`, `check`, `build --no-cache`, emitted Lua 5.1 runtime
`Ada<TAB>12`, no analysis-only names in emitted Lua, real cross-module
hover and field completion, unsaved producer overlay diagnostics,
restoration and unchanged authored disk bytes. Executable SHA-256
`f3739757daca04d814e85c28b2ae06260df65c300642dcdb3517f71a19cf22f0`.

At this intermediate checkpoint, the open/unresolved payload graphs and
source-linked event-name navigation/rename/Signal Graph presentation
required independent qualification (the later sections record the verified
editor route). Existing domain
tooling must not be retired based only on these type-contract tests.

The cross-module editor-reference qualification exposed a seeded **imported
Actor table** SCC failure: before incoming event context was established,
the listener body independently inferred a provisional structural
`payload.hp` type and the nested producer incorrectly captured it as an
establishing contract. A source-local bounded listener interval index now
withholds a nonliteral nested producer's pack until its actual captured
incoming contexts exist; independent explicit/literal payload seeds remain
available. No authored AST pointer is retained. The integrated verifier
passed the imported Actor seed, exact field context/completion, dependency
edit, seed removal (unqualified, no provisional facts), restoration and
warm zero-check controls. Exact native artifact SHA-256
`a292bc86947d6964ae70be817432f2baa8211b03fa420ebb396f328540acc4b8`;
full Signal verifier report SHA-256
`c5f009a5dd5e087aaead23cdc9f83e6bb8518c47368afff8134a52c24fdc2421`
(`m5/signal-index-actor-final/`). The independent actual reverse reference
fixture also recovered all five authored `hp` spans, including the
cyclic callback use, and performed zero warm checks.

### Closed explicit schemas from actual upstream callback annotations

Static definitions remain the cheap path for representable literal and
annotated schemas. Fully annotated callback signatures that depend on an
imported generic application, function type, or explicit variadic tail now
establish their actual checked upstream `FunctionType::argTypes` in the same
retained contract owner. Hidden upstream variadic acceptance tails are not
mistaken for authored payloads. Partially annotated callbacks do not create
an explicit schema, and their unannotated parameters receive the existing
emitter context. Actual resolved tagged methods (including the real declare
intersection) are required before capture. Explicit schemas take precedence
over emitted payloads. The actual emitter's trusted early-context hook
supplies the exact expected payload types, including an unannotated lambda
passed as an emitted value; the corresponding native type check verifies the
whole actual payload pack and upstream parameter extents, not a completion
approximation. Omitted optional parameters have the ordinary nil semantics.
Contradictory explicit schemas report TL5005 on each authored event name,
without choosing an arbitrary schema. All cloned pack ownership, bounded
convergence, cancellation, and dirty propagation rules above remain shared.

The isolated exact-header proof passed seven groups (ignored
`m5/signal-explicit-proof/report.json`, SHA-256
`879e0f35f3957c2e6e65dbf93d373a307d94765ce237012adb69e58d52598494`).
The full actual v2 `verify_signal_index.py` then passed with artifact
`effbdafa1dd39ee67169074ed0937a60a8de7fd2a98791af8c308ecd7950e36a`,
report `14e9c32273b447f6ac0fdbeb3a8932add31f3f0905601dbdd3605a4fce341913`.
The new reproducible controls cover a separate schema module sharing a bus
with a listener and emitter, an imported `Box<number>` alias and function
payload, listener field completion, contextual emission of an unannotated
function, dependency type overlay/restore, warm and disconnected zero-check
reuse, optional function values, authored variable tails, partial annotation,
explicit schema without a producer, and exact negative pack/arity/conflict
source diagnostics. No synthetic require or private occurrence escapes the
owned v2 boundary. Open/unresolved/polymorphic payload graphs still cannot
qualify as a precise closed pack; intentionally dynamic contracts remain a
separate documented boundary, not a silent replacement.

### Retained event-name editor facts and source-linked Signal Graph

`signal_editor.hpp` consumes the same bounded domain index and checked
upstream module graphs. No authored AST pointer or general language type
engine is retained by the presentation cache. A dirty module's existing
`customModuleCheck` captures only its indexed native Signal sites, actual
resolved tagged method or source-mapped selector identity, and display
labels from the real upstream TypeIds. A private projected argument type is
expanded by the upstream stringifier for display, not interpreted as a type
string. Event byte strings keep a lossless identity distinct from the
human-readable UTF-8 label; authored receiver, method, literal interior,
call and insertion spans are all original byte coordinates. An incomplete
upstream string error AST is a completion slot on its checked bus, never an
invented event name. A normal unrelated request publishes no graph facts.

A positional event query checks only its actual related bus/name modules
when a complete source-linked result is needed. Explicit `signal-graph`
queries may lazily visit dirty event-bearing modules in the **same** retained
Frontend, with the existing bounded editor convergence deadline; warm graph
queries check zero modules. Checked payload labels are never served from a
dirty upstream module. Static/inferred and explicit-captured conflict state
comes from the existing projection/contract owners, not a string comparison.
Ordinary pattern operations stay outside the exact event-name graph.

The common Rust `LuauSignalCatalog` validates all module IDs against the
classified authored snapshot, converts exact UTF-8 byte ranges to scalar
coordinates, and provides the existing Signal Graph shape, hover, ranked
name completion, definitions, references, source-preserving rename and
highlight facts. Rename distinguishes same-name events on separate buses,
preserves authored string delimiters, and rejects invalid replacements. The
LSP, local API and MCP positional routes use those same owned facts; the API
confines source-linked information to its selected workspace. A graph query
in an all-adopted LSP workspace does not construct a legacy semantic
snapshot. Mixed workspaces merge the legacy-only graph with their distinct
adopted native graphs. No new runtime code, imports or shader validation is
introduced by graph inspection.

The integrated native verifier:

```sh
python3 scripts/luau-migration/domains/verify_signal_editor.py \\
  --library internal/luau-migration-evidence/m2/native-libs/libtua_luau_spike.dylib \\
  --output internal/luau-migration-evidence/m5/signal-editor-new-report.json
```

Passed on exact dylib SHA-256
`636556f2e58194322d8e1eadaf6e91c2813d17f595812c1142bfd28ca1840b33`,
report `e16c5045be59f47512920d7205533cc56d4f48e22bcd80b43cefbd2d98584c34`.
The actual v2 controls include ordinary request isolation, exact positional
scope, lazy disconnected graph indexing, distinct bus identities,
nonliteral record payload edit/restore, warm zero checks, explicit captured
generic/function payloads, heterogeneous tail packs, conflict diagnostics,
UTF-8 event names and incomplete string recovery. Standard Luau string-call
shorthand is now source-projected exactly; a generated selector's arity
diagnostic maps to the authored method token rather than a zero-width
inserted callee. Full pre-existing Signal regression passed on this same
artifact (report
`67509018d0708cd7b2661b0f3f2e47acb14fdf94e5944a771f373ec1c1f8a4ad`).

The final combined archive also fixes two actual integration regressions:
a root-free `signals-index` request has no projected bytes and now keeps its
ordinary authored positions unchanged (including incomplete recovery); a
nonliteral cross-module producer without a proven one-value authored return
uses the existing retained checked-pack contract rather than inserting a
synthetic require of a returnless game script. The source index only chooses
the acyclic synthetic dependency when the complete upstream AST has a final
top-level return and every non-function return is exactly one non-tail
expression. The real generated full host catalog control requalified
BehaviorTree, ObjectPool, Save, StateMachine, Input and ShaderScan ordinary
non-Signal positional queries, with exact types and no domain diagnostics.

Captured signatures use the exact closed upstream payload, real call ancestry
and active argument position, including typed variadic tails, rather than
the ordinary dynamic host signature. Private synthetic projection type
labels in upstream signature/hover/completion output are displayed using the
actual upstream TypeId. Graph display of an inferred table's synthetic
variable name expands the actual type when upstream identifies the name as
invalid for source use. Insertion annotations are separately qualified by
upstream exhaustive type rendering and a bounded upstream type-syntax parse:
unexpressible recursive/private/truncated shapes do not receive a guessed
annotation. The adopted VS Code graph creates annotation-free typed
listeners, duplicate-safe parameter names and real `...` parameters;
explicit declarations use only the exact source-portable type and lossless
event literal, and unavailable type forms disable the action. Legacy graph
source insertion behavior is unchanged.

Final native dylib SHA-256
`cc4ec93915c615a243d016265a5990bcaabe98eeab7b92167babdb479f9adb1c`;
strict expanded graph, ordinary-domain, public/captured signature and
portable-insertion report
`cd08d539c7a5356dc2a23c776629c57046dba3fe4a2bc02d3e6f174b083bb210`;
full historical Signal index report
`42eb8e1d28856f2baabdfea6bd20624b402c3225e5a996b61e9bd38894772e6e`.
The ordinary-domain control uses the actual generated host catalog
(139400 bytes, SHA-256
`fce45d2765f1b32078a2f67abebeacde1c87d9a976307e1ec7800086f81a7897`),
passed to `verify_signal_editor.py --definitions`.

```sh
python3 scripts/luau-migration/domains/verify_signal_editor_cli.py \\
  --tua target/release/tua \\
  --out internal/luau-migration-evidence/m5/signal-editor-transport-new
```

The actual adopted release executable
`b566050da24b72c26cd4f5ea86e9b5d38dab69be835e061e662a395bde81429e`
passed `fmt`, `fmt --check`, `check` of the five-file project (returnless
producer retained), real LSP event hover and exact UTF-16
navigation/references/rename, same-name distinct bus identity, complete
source-linked graph, producer overlay payload edit and clear restoration,
incomplete event name completion, and API/MCP hover, references and
completion. Authored disk source remains unchanged after overlays and
rename preview. Ignored transport evidence hashes:

| File | SHA-256 |
|---|---|
| LSP | `8bf467aaee52aee3f9b8ee79d167bf4ecd50a4ff98a231f89e12eb7ec18feb54` |
| API JSONL | `c848746a79623208dcdff84467f0db6a8d8853ddaaf37d43ef7e0c61a9742014` |
| MCP JSONL | `eb2cb87613af4c8dcc4c7b85802cd57d092307038264f2c744fb9e418812f449` |

VS Code mocked activation smoke passed legacy and adopted graph source
insertion, including duplicate names, true varargs, exact structural type
and refusing unexpressible declaration insertion. All 254 extension JS
syntax checks and 13 preview refresh/sidebar unit tests passed. These are
protocol and mocked-client checks, not installed editor visible-latency
qualification. Ordinary upstream diagnostics now replace only exact internal projected
alias tokens with their actual checked public type, preserving the
upstream reason and source span. Same-module and imported TypeMismatch
controls passed the complete native Signal editor verifier against archive
`132d3e7ad29e6b7f22c0941dbb3dbca06cab2d7ced51e88533db6fb5a53a4707`
(report SHA-256 `6945eb27eec85521b4a1107bae5923d781aed3898445d7b77702a71a74654d55`).
No claim of complete installed editor or migration retirement is inferred
from these results.
