# M1 supplemental domain/catalog feasibility

These are isolated M1-EXT-05 and M1-EXT-06 experiments, not a second Tua
checker and not a production migration. They consume the same pinned upstream
Luau analyzer as ../analyzer. Runtime files, canonical examples and the
existing Tua engine are unchanged.

## Reproduce

Pins: Luau 54a2ea00831df4c791e6cfc896a98da75d1ae126, luau-lsp v1.62.0
cfa5c378c6370f0eca852910e6fbdf8e4d8921c6, legacy Tua baseline
5938117f43834a2d7b745471a11bf7281868ee33. See the M1 dependency evidence
and M0 inventory for the actual artifacts. From the repository root:

```sh
D=internal/luau-migration-evidence/m1/deps
E=internal/luau-migration-evidence/m1/domain-catalog
python3 scripts/luau-migration/domain_catalog/verify.py \
  --deps "$D" --library "$D/adapter-build/libtua_luau_spike.dylib" \
  --toolchain internal/luau-migration-evidence/m0/inventory/probe-toolchain.json \
  --output "$E" \
  --luajit internal/luau-migration-evidence/m0/projects/luajit-runner

python3 scripts/luau-migration/domain_catalog/derived/verify.py \
  --deps "$D" --library "$D/adapter-build/libtua_luau_spike.dylib" \
  --output "$E/derived"
```

The optional LuaJIT runner is the M0 stock LÖVE framework-linked runner
(or a standalone compatible LuaJIT executable). It explicitly runs only the
inert runtime.lua test harness against the unchanged actual Feel runtime.
The analyzer never executes Lua, generated interfaces or type functions.

The first probe reuses the actual generated LÖVE JSON-free Rust catalogs,
the existing standalone GLSL uniform/include scanner and the baseline
LuaCATS parser; it checks the exact source files and artifact SHA-256s against
M0. The small shape-only include shims do not link or recreate the legacy
general type solver. The second probe uses the upstream AST and upstream
Luau type results, not the legacy Store or state machine type inference.
Both build their standalone C++ probes against the pinned AST/Common
libraries; clang warnings are denied for the authored harness with upstream
headers marked as system includes. No product dependencies, global libraries,
project assets or Git configuration are installed or altered.

Reports (report.json in each directory) retain exact commands, binary
digests, request diagnostics, type/completion results, source spans,
overlay results and timings. No evidence output is shipped in a game.

## EXT-06: catalog, LuaCATS and shader facts

The generated declarations use a small subset of the authoritative
love_api_signatures.rs and love_api_extra.rs source (LÖVE 11.5 catalog
revision 447486c14b7af6ffb610c47d9b800703b4e628f4). The immediate superclass
is derived from the actual catalog's transitive edges, not an invented
nominal hierarchy. The pinned analyzer infers Image from filename and
FileData overloads, Image's inherited Texture methods and Object method
identity, numeric dimensions as a return pack, Quad from both constructor
variants, and both Drawable and Texture+Quad draw calls. FilterMode literal
choices and metadata are derived from the catalog. Wrong enum, receiver and
overload calls are rejected by Luau. Generated origin records include the
original catalog labels/spans, documentation, parameter names and baseline
virtual-document URI.

The actual examples/games/love-tua declaration file supplies FeelCue fields and
Feel methods using existing LuaCATS annotations. The parsed @meta identity
and configured declaration/runtime prefix mapping select lib.feel; the
analysis-only module response uses the actual runtime path as module ID, with
original declaration-file field/method/type spans. No declarations are
emitted as runtime modules. Bottom-returning analysis-interface function
bodies avoid fabricating values or casts. Upstream checks amount's number
result, play's boolean, the field types of a literal cue, unknown member and
wrong value controls. Native member and empty-record field completions
contain the expected types. An edited declaration return changes the
consumer diagnostic in the next revision; the previous result is unchanged.

The actual standalone shader scanner and include expander consume immutable
asset strings. A file shader uses the real Features wave.glsl. A fixture
include supplies bool/float/vector/matrix/array declarations; the inline
shader is the feature-tour tint pattern, located by the pinned Luau AST's
long-string literal span and decoded text. The generated literal-path/code
constructor overloads specialize shader return types. Overloaded send and
sendColor signatures use real uniform names and value shapes. Upstream
checks scalar and vector/matrix inputs and rejects wrong type/name/color
controls. Native autocomplete returns the literal time suggestion for the
single-uniform shader. For the multiple-uniform shader, uniform completion
is retained as a domain data query keyed by the receiver's upstream
specialized class (type display in this fixture). Original included and
inline GLSL declaration spans are independently verified against authored
text; comments do not create uniform names. An included shader overlay
changes gain from float to bool and changes the corresponding check result.

### Optional callback contract

The pin contextually infers a direct function declaration against a
non-optional host callback property. But real love.update is optional:
the unqualified optional declaration can let function love.update(dt)
infer an incompatible dt from its body, and a typed wrong parameter can
escape assignment validation through declaration syntax. Simply claiming
the callback is always nonnil would be incorrect.

The experiment locates a lexical global love.update function declaration or
assignment in the upstream AST and uses the actual catalog parameter
contract for a **trusted analysis-only projection**. For the fixture's
canonical declaration prefix, it re-expresses the declaration as the
equivalent property assignment and inserts types only for unannotated
parameters. Authoring source stays unchanged, the host property remains
nilable, Luau performs normal body and assignment checking, and local love
shadowing receives no projection. A contradictory explicit annotation is
not overwritten; upstream rejects it. The remapped callback binding and
diagnostic anchors, and all shader/LuaCATS origin spans, are checked.

### Remaining EXT-06 work

The passing static slice is not the full LuaCATS/catalog/shader/editor gate:

- The custom definition syntax and actual catalogs need full generation,
  including compatibility overrides, every LÖVE object/member, callback,
  config type and overload. Only selected fixtures are qualified here.
  Generic table parameters use an explicit unknown-valued string/number
  indexer; unrestricted dynamic table shapes are not qualified.
- The declaration-only LuaCATS projection handles the concrete selected
  class/field, function-param, return and module metadata shapes. It is
  not a complete LuaCATS implementation or filesystem resolver. The actual
  shared resolver must choose declaration/runtime precedence and feed
  opaque source identities. Remaining annotation/generic/receiver/overload
  and dynamic module shapes must preserve existing behavior.
- Known literal shader calls work with literal overloads, but a dynamic
  string uniform name on a specialized shader can be rejected. Adding a
  broad string/unknown overload would mask known invalid literals. The
  production design needs native specialization or retained domain checking
  with binding-aware conservative fallback. Fixed-length vectors/matrices
  and total array counts are **not** proved by homogeneous Lua table types;
  the dimension-negative fixture is intentionally accepted by Luau,
  demonstrating why existing domain dimension checks must remain.
  Data overloads, aliases, computed names, native shader compilation and
  complete ShaderScan/asset-path behavior remain mandatory.
- The full source projection must honor project global replacement/feature
  flags, arbitrary valid source formatting, incomplete edits, Unicode/CRLF,
  correct cancellation and no stale results. The proof restricts its
  transformation to complete ASCII fixtures and exact AST-backed edits.
  Lexical globals alone are not proof of the final host identity.
  Upstream editor queries must map generated declaration/member identities to
  original sources; this standalone proof verifies source anchors and
  query results, not the installed editor, full navigation/rename or
  exported editor source maps. No runtime source maps are synthesized.
- An inline literal overload is acceptable for this short proof; production
  should use bounded source/type handles rather than stuffing large shader
  contents into singleton string types.

## EXT-05: Store watcher and state machine

The pinned solver's generic get/update relationships work. Initial
experiments using keyed generic K or K & keyof<S> with index<S,K> in
watcher callback parameters left those parameters unknown at the time the
body was checked. Intersected overloads for each literal key alone also
failed to contextualize the callback bodies. For state-machine constructor
options, an expected nested callback table shape alone yielded unknown or
body-inferred parameters.

The tested alternative uses a bounded analysis-only projection:

1. Query the actual upstream generic Store's inferred state members from
   the authored provider module. Names are taken from the original AST
   record; values come from upstream typed member results. No initializer
   expression types are inferred in the host. The proof deliberately
   supports only the flat concrete field types present in the fixture.
2. Generate a named specialized Store and per-key watcher overloads. The
   original provider's constructor call is projected to this specific
   function only in analysis. Upstream require resolution then sees a
   nested export and its re-export from a second mixed-extension module.
3. Query actual upstream receiver types in the consumer. Only literal
   watch calls whose receiver has that specialized Store contract receive
   a source-backed callback parameter projection, before the final upstream
   check. A score watcher gets number/current+previous and a paused
   watcher gets boolean/current+previous; both get the complete state.
   Ordinary update callback context still works without projection.
4. Extract state-machine literal initial/event/from/to/callback facts
   using the pinned AST, including a multi-source route and exact source
   spans. Generate its exact state/event unions, derived event members,
   callback contract and can(event) return pack including nullable
   destination state. Project unannotated callback parameters into analysis
   so real upstream checks (including self's event methods) see the types
   inside the callback body.
5. Verify actual body types, state-field and event-member completions,
   wrong watcher key/value/explicit type and wrong machine member/event/
   callback-self negatives. Store provider overlay score -> string and
   renamed machine event produce changed diagnostics; prior results remain
   unchanged. Local shadowed store/stateMachine functions retain normal
   Luau inference. Verify original value parameter binding span through the
   owned upstream value-use facts and original state/event literal spans.

No authored caller has to add annotations, casts or duplicate schemas.
The first two analysis phases are internal; their provisional callback
diagnostics must never be published. The standalone adapter returns display
strings as facts, but production needs stable opaque native type and source
IDs, not textual type matching or using completion as a type API. Generic
index/key inference may improve at newer upstream revisions, but the
current pin must not be silently assumed to contextualize callbacks.

The tiny multi-phase proof uses fresh analyzers and AST subprocesses; it is
not a production performance architecture. Prefer an earlier native
specialization hook or bounded incremental phase using upstream type facts
and existing domain extractors, then expose only a coherent final snapshot.
Literal watch key completion is not established by the overloaded upstream
function alone; retain field origins/name facts for the domain completion
and navigation surface. Dynamic configurations, imported/nested Store
state types beyond this flat fixture, aliases and explicit global imports,
callback variants, complete state-machine validation, sprite specialization,
actual preview and live-runtime contracts remain required later. Do not
retire their legacy implementations based on this proof.

## Verification limits

Both fixtures use the actual native analyzer library built for M1 and inert
authored sources. The tests exercise checking, types, completion, overlays,
owned binding facts and projection remapping, not the production
AnalysisHost/CLI/editor integration, complete grammar, target restrictions,
native editor/UI, full runtime behavior or release acceptance. The LuaJIT
runtime assertion only confirms the unchanged Feel module's singleton and
deterministic values. Full controller/domain runtime/native LÖVE checks,
formatting, emitted source maps, analyzer memory/cancellation under real
workloads and cross-platform packaging remain in their owning milestone
gates.
