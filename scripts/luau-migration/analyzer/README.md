# M1: shared upstream analyzer feasibility

The M1 experiment proved an in-memory ownership boundary with CLI `check`
and a research-only LSP request through the same `AnalysisHost` VFS
revision. The shipping CLI and LSP use the retained V2 integration. To
reproduce the historical V1 CLI, LSP and their Rust tests, use the preserved
preview revision `36f1ae5b5ce7b810ff3345c48a6aae4bf5c6e6d7` in a separate
checkout or use its archived CLI. The direct native V1 harness remains
available for matched research controls.

## Dependencies and offline reproduction

See [pins.json](pins.json) for exact revision/digest and build options. The
Luau gitlink was read from the pinned luau-lsp Git tree, not inferred from
current release names. Both upstream projects use MIT; pinned license hashes:
Luau `LICENSE.txt` SHA-256
`1597b423ca8f9c76225b498071f03b2b3609c4960b8dc30e63b230490fc82efd`,
luau-lsp `LICENSE.md`
`5bf374ce7ab54c8d75f14e21f04932cae10708189afaec95321aed1a47701935`.
The LSP archive also includes its vendored JSON (used by the prototype), TOML,
glob, argparse and rapidyaml; upstream Luau includes its Lua notice and
isocline. Keep upstream and embedded notices for any redistribution. This
experiment does not redistribute upstream archives or binaries. A production
notices inventory/SBOM and MSVC/Linux/Intel qualification are still required.

Explicit development-only acquisition (never executed by Tua analysis):

```sh
D="$PWD/internal/luau-migration-evidence/m1/deps"
mkdir -p "$D"
python3 - <<'PY'
import json
import subprocess
from pathlib import Path

pins = json.loads(Path('scripts/luau-migration/analyzer/pins.json').read_text())
root = Path('internal/luau-migration-evidence/m1/deps')
for name in ('luau_lsp', 'luau'):
    pin = pins[name]
    subprocess.run(['curl', '--fail', '--location', '--max-time', '90',
                    '--output', str(root / pin['archive']), pin['url']], check=True)
PY
```

Prepare the native toolchain offline. Requires CMake, Ninja, C++17 and
Python 3.12+; Rust 1.97.1 was used locally. The script checks archive hashes
and existing sources. It links the same adapter for a dynamic-library
comparison and a persistent research worker. No dependency fetch in the
build script or native engine. The initial local build used CMake 4.2.1,
Ninja 1.13.2, Apple Clang 21 on macOS 26.6.1 arm64.

```sh
N="$D/native"
python3 scripts/luau-migration/analyzer/build_native.py --deps "$D" --native-out "$N" --with-probes
python3 scripts/luau-migration/analyzer/verify.py \
  --library "$N/libtua_luau_spike.dylib" \
  --worker "$N/tua-luau-worker" --output "$D/contract.json"

# Historical CLI/LSP probe. Run these commands in the pinned preview checkout.
N="$D/preview-native"
python3 scripts/luau-migration/analyzer/build_native.py --deps "$D" --native-out "$N"
TUA_LUAU_SPIKE_NATIVE="$N/static" \
  cargo build --release --locked --offline -p tua-cli --features luau-migration-spike
TUA_LUAU_SPIKE_NATIVE="$N/static" \
  cargo test --locked --offline -p tua-core --features luau-migration-spike luau_migration_probe
python3 scripts/luau-migration/analyzer/verify_core.py \
  --binary target/release/tua --output "$D/shared-contract.json"
```

The shared library suffix on Linux is `.so`. In the pinned preview, the
Cargo feature links the library supplied by `TUA_LUAU_SPIKE_NATIVE` and
`TUA_LUAU_MIGRATION_SPIKE=1` selects the historical CLI check and
`tua/luauMigrationProbe` method. That mode exposes text synchronization
and the probe. Installed use follows the retained V2 contract below. See
the [execution ledger](../../../archive/luau-migration/luau-migration-status.md) for
native platform qualification.

## Contract and results

`adapter.cpp` receives an owned bounded JSON request (version 1, up to 1 MiB,
128 sources) with canonical file IDs, revision, definitions, resolver inputs
and optional queries. It never opens project files or calls project runtime
functions. `SnapshotResolver` only reads supplied immutable strings and
explicit module edges. The core probe obtains the effective current VFS
sources and existing shared `ModulePathIndex` (including overlays) without
constructing legacy semantic facts for the research query. The explicitly selected research LSP mode synchronizes open/change/close
inputs without scheduling legacy warm-up, diagnostics or corpus work; it
advertises only text synchronization, not legacy semantic operations. It is
not a production editor mode or full diagnostic owner.

The upstream AST parse and discarded bytecode compile enforce syntax and
non-type compiler legality. All AST inputs (including definitions and
unreachable modules) are parsed before `Frontend` construction; an
`AstStatTypeFunction` rejects the request and malformed syntax fails closed.
Only type-function **syntax** is tested with inert bodies; the analyzer never
runs them. Runtime calls are not evaluated. `restrictGlobals` demonstrates
upstream environment control using its real global scope and type table,
analogous to pinned luau-lsp's `disabledGlobals` implementation. Direct
unsupported globals and `table` members are rejected by preflight even under
`--!nocheck`, with lexical shadowing distinguished by upstream AST identity.
Aliased library tables, computed indexing, target-authoring grammar and full
host allowlist are open target-analysis work, not covered by this narrow
proof. Ordinary incomplete input is rejected in the research preflight;
production requires safe recovery and completion without permitting type
function evaluation.

The adapter uses `Frontend`, `findTypeAtPosition`, `findBindingAtPosition`
and upstream `autocomplete`. It returns owned strings and source anchors,
not native pointers. The one `LuauSolverV2=true` flag is configured once,
before constructing a Frontend. A retained session owns the Frontend, resolver, validation cache and
projection mapping. Session destruction releases the native graph. A fresh
request can reuse cached results; changed sources dirty upstream dependencies.
Deletion and host-definition changes rebuild the bounded prototype arena.
The adapter distinguishes value references
from type namespace occurrences and returns module-scope imported module IDs.
For this proof, raw spans are zero-based upstream UTF-8 columns; Rust converts
from requested source character columns. Full LSP range/encoding adaptation,
shared typed snapshot reuse, cancellation under sustained edits, and bounded
concurrency belong to the production adapter qualification.

`fixtures/host.d.luau` is a small definition specimen, with Vec2 backed by
upstream extern-class metamethod/receiver contracts (see `docs/features/vectors.md`
and `examples/features/src/vectors.tua`), structurally defined ScenePoint,
Store<T> and two LÖVE functions. The actual core query generates the
`getDimensions` and `getTime` signature fragment from
`crates/tua-core/src/love_api_signatures.rs`. The fixture tests Vec2 arithmetic,
return packs, implicit callback state, shadowed vec2, relative and dotted
requires with one module ID, and a plain Lua returned function. This is not a
complete catalog, LuaCATS projection or ECS/Signals relationship proof. The
supplemental domain experiments qualify those separately.

`verify.py` asserted both suffixes produce identical owned query facts, same
module ID for `Stats` and `AlsoStats`, precise vector/store/pack/function
queries, shadow safety, exported-type edits with preserved earlier facts,
pre-canceled results, strict/nonstrict/nocheck and compiler legality, and
preflight rejecting type functions in all supplied inputs. Original run:
20 rounds on the three-file fixture, median ~3.44 ms in-process and ~3.75 ms
persistent worker including JSON (raw samples in `contract.json`, SHA-256
`20495baea94dd1a8df60d431868318794c436a865cc3bb041ac8224178006ec4`).
These tiny samples are directional, not the performance acceptance matrix.

`verify_core.py` launched the actual optional Tua CLI and Tua stdio LSP.
CLI and the research request returned identical diagnostic/import/value/type
usage facts and precise score member completion/hover type on the same
saved project, then fresh diagnostics after an unsaved imported type edit,
blocked an inert type-function overlay, and restored precise results without
changing the disk file. The initial binary SHA-256 was
`2d72bee5667fe305478ae872ce35dee34bec15e7c7e16ca54d7f977aec06764e`;
report SHA-256 `84a17fb6f0b70cfe342de548f95241585fad1fc3715c4ee2e5001fa2665af5c4`.
The retained-session rebuild passed the same controls with binary SHA-256
`cabf4070918c5574844a3db33b922fb52f1d732b62a041e76da9f0f835764c0a` and
report SHA-256 `5d54447b40cefafa451a70f18f24a7654812a082c19a513d6ca42ca9032b4719`.
The ledger records additional domain and performance qualification.

## Integration decision under test

The in-process C ABI eliminates subprocess startup and permits owned
snapshot facts, and this spike's static link works on the local development
host. The same analyzer in a persistent worker isolates a native crash at
small additional JSON transport cost in this micro-probe. The production
choice still depends on snapshot reuse/memory, bounded cancellation,
platform link, complete binding/type facts, target and game-domain proofs.
Do not substitute a competing Luau LSP or invoke `luau-analyze` per file in
production; upstream LSP's operations are a useful implementation reference.
No production go decision is implied by the narrow vertical slice.

## Domain-connected projection cache

The preflight AST visitor now records lexical global roots for the selected
ECS or Signals projection. The projection cache includes complete connected
components of the explicit module graph containing these roots (both require
directions matter for producer/listener facts), plus the entry for source
mapping. Disconnected ordinary files remain in the same Frontend snapshot,
but their edits cannot invalidate domain projection. Authored source
validation, reserved-name checks, and target preflight still apply to all
sources. This is conservative: a shared dependency can join multiple domain
roots, and any edit inside the selected component still recomputes its
projection. Production needs per-domain identity/dependency invalidation.

The retained production boundary carries the shared core's admitted raw
output-only Lua module identities separately from typed sources and
generated files. It checks syntax, compiler legality and the prohibition
on authored type-function execution regardless of reachability. Only an
explicit stock runtime-capability diagnostic for an output utility that
is disconnected from the entry is non-blocking. Exact direct/transitive
edges or selecting that utility as the entry make the same cached fact
blocking. Paths occupied by bundled runtime replacements are never
eligible: those can be selected by implicit helper use without a literal
require. This policy does not validate dynamic runtime dependencies or
change which outputs Tua owns.

`performance/verify_projection_cache.py` asserts both ECS and Signals:
on a disconnected ordinary subtree edit, one source is validated, zero
modules checked, no projection recomputed or frontend rebuilt; the
subsequent domain edit scans only its connected component. An entry switch
sees the changed ordinary source, and adding a real import edge includes
the formerly disconnected subtree. Exact query/source identities survive.

The original projection-cache replay used the M1 build with
`--adapter-out "$D/incremental-build"`. The archived build is described in
[the migration archive](../../../archive/luau-migration/README.md).
The report SHA is
`aeb1b0af3a574f855a0973ea0e19bddcf3ba795e29ca1bf0778d46dcf3099841`
(`m1/deps/incremental-build/projection-cache.json`).

## Pinned native integration

The M1 experiments above remain as feasibility controls. Tua uses the pinned
integration below for checking both Luau suffixes, portable emission, and
shared editor, API and MCP queries. The migration ledger tracks retirement
and exact host qualification.

For a new development machine, prepare the exact archives with
`prepare_deps.py --deps PATH --fetch`; without `--fetch` the command only
verifies existing archives. The native build verifies source bytes and
applies the recorded narrow upstream patches. The resulting static-only
library directory is passed to Cargo with `TUA_LUAU_SPIKE_NATIVE`. Core,
LSP and CLI builds all link the pinned frontend.

The production build also applies the pinned generic-for arity correction
in `upstream-54a2ea0-single-binding-iteration.patch`. The existing solver V2
checker must count the arguments passed to the iterator independently of
the results a loop binds. The correction removes the erroneous comparison
while preserving checks for missing iterator arguments and result types.
`luau_iteration.rs` exercises a single binding over `ipairs` and `pairs`,
numeric inference, a missing iterator state, and emitted Lua on a stock
interpreter. Unmodified upstream sources remain available for comparison.

The pinned checker also applies `upstream-54a2ea0-assignment-packs.patch`.
After checking the written expressions, it checks the remaining assignment
destinations against the final call or vararg's resolved type pack. It
reports errors at their destination expressions and uses Luau's existing
subtype and assignment checks. Preparation verifies the patch against the
already prepared generic-for checker.

The production build applies `upstream-54a2ea0-literal-index-recovery.patch`
after assignment checking. The final checker preserves the operands and
source range of Luau's missing-key diagnostic for a literal `index` into a
sealed record. It carries Luau's error type through other uses of the failed
expression. Consumers of a declaration re-export see the recovered type and
the original diagnostic stays on the source that caused it. The preparation
verifies both the checker and the built-in type function sources.

The production build applies `upstream-54a2ea0-structural-diagnostic-fields.patch`
after literal index recovery. It retains the top-level named fields from
Luau's existing subtype reasoning on each mismatch. The analyzer combines
those fields with checked property locations, including each authored
requirement of an intersection. This preserves the upstream diagnostic
text and adds related source locations without another subtype check.
Preparation verifies the exact checker and error header. The native build
tracks the prepared header as an ABI dependency of the analysis objects.

The production build applies `upstream-54a2ea0-contextual-record-callbacks.patch`
to the pinned constraint generator after the readonly preparation. A concrete
sealed record can pass the signature of a named function field into the
authored callback before Luau checks its body. For type-only imports, a literal
`typeof(require(...))` can use the checked provider's sealed return record or
its named readable field. Builtin `index` can reduce a literal property whose
checked type is a record early enough to supply the same context. The original
call, structural checks and type functions remain active for their ordinary
constraints.

The production build applies `upstream-54a2ea0-union-result-cache.patch` to
the pinned subtyping source after the readonly preparation. Upstream cached a
match against an optional or union type even when the matching arm bound a
generic for that call. A second call of the same generic function with the same
argument then skipped the binding, and accepted arguments of the wrong type.
The result now stays out of the cache, as it already does for tables, functions
and intersections.

The production build applies `upstream-54a2ea0-dataflow-observer.patch`
to expose Luau's existing dirty-module dataflow graph to a trusted
read-only observer. Tua uses it to report a first read that can still
reach an implicitly nil declaration, including reads before a later
assignment. The analyzer keeps only lint results and releases the graph
with the upstream check. The patch preparation verifies its exact
Frontend sources and output. The standalone M1 control keeps the
original Frontend API.

The production build also applies `upstream-54a2ea0-checked-import-interface.patch`.
During editor recovery, consumers use the module interface recovered by
Luau. If a dirty provider's public types contain a recovery error or its
return value cannot be recovered, the checker can read the last checked
module interface for value and type imports. The provider keeps its
current syntax tree and diagnostics. The consumer retains ownership of
each interface it uses, and navigation verifies locations against the
current source. Strict project checking and emission use the current
snapshot. Preparation verifies both patches in order, and the Analysis
target depends on the prepared ABI headers for incremental builds.

The native build applies `upstream-54a2ea0-table-type-recovery.patch` to the
pinned parser. On a new line, a following `type` or `export type` declaration
ends recovery for a record whose closing brace is missing. The parser keeps
the original syntax diagnostic and parses the following alias as an ordinary
statement. Valid contextual field names such as `type: string` and
`export: number` still parse normally. The linked recovery suite exercises
typed completion for both following declaration forms and retains the
syntax error for the incomplete record.

The native build applies `upstream-54a2ea0-sequence-literal-context.patch`
to the pinned table-type utility. A numeric table literal can select a
unique array alternative when every record alternative requires a named
field. Luau's existing contextual inference and element checks use that
alternative, including for recursive configuration sequences. The
workspace tests cover completion, the completed sequence, and rejection
of an incompatible element field. The build verifies the input, patch,
and prepared source digests.

The embedded solver enables `LuauUnifier2HandleMismatchedPacks`, matching
the pinned upstream analyzer's default. This preserves the types in a
generic return pack when concrete calls supply a fixed prefix and a
heterogeneous tail. The adopted editor tests cover that result across
module boundaries and through stock Lua's `assert`.

The production build applies `upstream-54a2ea0-generic-alias-definition-origin.patch`
to the verified contextual solver. Instantiating an imported generic
table preserves the declaration module that owns its property ranges.
Local instantiation and type substitution retain their existing behavior.
Definition and reference queries use the resulting upstream metadata.

For a local non-publishing preview, `scripts/package_release.py archive
--native-deps PATH ...` includes the pinned notices, target-filtered compiled
CycloneDX SBOM, lockfile, and native patch digests. Stage the same notices
with `scripts/native_distribution.py` and the MPL formatter sources with
`scripts/formatter_sources.py` in the corresponding platform VSIX.
`scripts/smoke_release.py` compares identical native notice and
binary bytes and checks an actual mixed-suffix standard project in each
extracted artifact. The manual non-publishing qualification workflow
preserves the four development host targets; unexecuted hosts remain open.

## M2 native integration path

The native adapter retains the original digest-checked archive and solver
pins. For qualification with the shared adapter and worker, use a **separate
CMake build and output directory**:

```sh
D=internal/luau-migration-evidence/m1/deps
N=internal/luau-migration-evidence/m2/native-libs
python3 scripts/luau-migration/analyzer/build_native.py \
  --deps "$D" --native-out "$N" \
  --native-work internal/luau-migration-evidence/m2/native-build --jobs 2 --with-probes
```

The default `--native-out` build writes the static archives needed by Cargo.
Set `TUA_LUAU_NATIVE_DIR` to its `static` subdirectory when building Tua.

The preparation step verifies both source archives and their extracted regular
files. It materializes the independently qualified M1 early-context patch in
`context-base` (patch SHA-256
`734756358f2eea5f780df3c41628fe7235d040465d0b685739975dd244271c2c`;
solver SHA-256 `67bf09bf3c4bf408c17f66b1d30b5e64c57654a3a860e27d217951ae462e25da`).
The M5 trusted ordered-argument extension is a second exact patch over that
input (patch SHA-256
`8f02639a2f8335a5003f1d42f896f2c96df82eea41afc0eb1802fe0db528ddb6`;
final solver SHA-256
`f1d4ebbb98a21719b7ce5d312906b3db79ef5d68d1da77ebfed53fcd5e4fe834`;
ordered header SHA-256
`2b7f48bbd3fb4a1b55ce3e1d78d811a12a7ce24bde0e7ab90afb01685185868a`).
The retained-context and contextual-assignment stages are independently
verified by their exact materializers. The final optional host function
declaration extension (see [LÖVE callbacks](../domains/love-callbacks/README.md))
reuses the trusted assignment marker in the existing upstream
`PushFunctionTypeConstraint`. It changes no unmarked optional property.
Its exact patch SHA-256 is
`9b66219182b8ffd4e0c0337eb0b1e24297b7b6204f5b82d5f4ee5ec10ac3a18f`,
final solver SHA-256
`5c2b74a17786741c173ea476fdce8a57c6d3a89d3263d45f4891484ec0a798ff`.
The full upstream suite relinked with that solver passed all 4,481 cases
and 29,347 assertions.

A separate late generic-bound fix is pinned against the unchanged upstream
`Analysis/src/Unifier2.cpp` (original SHA-256
`2c4daf2695580ee26f79072b7255fbd266bc8a187418f5a6b2b70ffe0ff08698`;
patch SHA-256 `98ecd291a3cf8da15de992ff4bec26cd86206c00dfcbfbd7dd0cdfaf6434fc90`;
prepared SHA-256 `04599452bc73f7ca10dcecd94c72109a91e02f7110c55bfe3fbc8de3a71667a4`).
The pinned DCR unifier normally defers a blocked subtype comparison. In
ordinary generic calls, however, `instantiate2` can run before the deferred
comparison contributes bounds, replacing a nested late type with
`unknown`. This affects both local built-in type functions and standard
erased aliases such as `index<typeof(require("./types")), "Meteor">`
when passed through arrays, generic record fields, and `pairs`/`ipairs`.
The narrow fix retains the actual unresolved upstream TypeId on the existing
fresh generic substitution's bound and still submits the usual deferred
comparison. It does not change source, execute requires, add casts,
specialize names, introduce another solver or add a type-graph traversal.
The same 88 upstream test objects relinked with the declaration solver and
Unifier2 replacement passed all 4,481 cases and 29,347 assertions. The
actual native regression `verify_late_generic_bounds.py` tests 12 positive
alias variants, their precision negatives, recursive aliases, actual returned
field vs same-name export mismatch, generic result packs and retained overlay
invalidation. A separate generic higher-order map field-return callback
limitation reproduces for plain aliases on the unmodified pin as well as
late aliases; it is not a capability claim of this patch. The trusted ECS,
Store, Signal and other domain callback acceptance tests remain separate.

The final `context` directory contains the verified headers, solver and
independently prepared Unifier2 source; identical input does not rewrite
output timestamps. CMake verifies the exact final files and compiles only
those two replacement translation units in the original Luau.Analysis target.
It does not rely on archive extraction order for production native linking.
The original extraction, M1 unpatched upstream libraries, independently
reproducible early-context patch and exact M1 test binaries remain available
as controls.

See [ObjectPool ordered contextual inference](../domains/object_pool/README.md)
for actual factory-derived callback evidence and exact upstream baseline versus
patched unit suite. Both variants passed all 4,481 cases and 29,347 assertions.
No general solver flag or dependency revision changes were necessary.

All native targets use one configured C/C++ compiler, C++17, and RTTI; MSVC
uses its dynamic CRT (matching the ordinary Rust Windows MSVC target).
Set `TUA_LUAU_NATIVE_DIR="$N/static"`: the static adapter and Luau
archives occupy a static-only subdirectory, distinct from the shared adapter
and test worker. This prevents Apple's linker from choosing a colocated
shared library despite a static Cargo link request. CMake/Ninja supports macOS/Linux and the Windows MSVC
developer toolchain; qualification on each host is recorded separately.
Windows produces `.lib` archives and `.dll` shared adapter (with a distinct
import-lib name); the Rust linking boundary must select its platform's
corresponding names. No dependency fetch or implicit network access occurs,
including for Windows. The pinned luau-lsp archive is used only for its
vendored JSON header in this path; no standalone language server is built or
run.

The archived M1 build produced the upstream reference CLI and LSP and a
fixture adapter from an isolated solver copy. Use its original revision to
replay those controls.

### Native domains and owned host types

M2 v2 requests carry a complete initial generated host definition string,
`nativeDomains` (e.g. `["ecs","store"]`), a selected domain projection mode,
default strictness and per-module strictness settings; later revision
transactions carry only changed source/edge/settings parts. The native
adapter never discovers project files, executes checked Lua, or runs user
type functions.

The explicit native-domain list selects trusted hooks attached to the
resolved generated host graph. The adapter never appends another declaration
for those domains. It expects ordinary host definitions matching the
resolved declaration relationships:

- ECS: `EcsWorld` exported alias; world methods `get/add/remove/reader/query`;
  `ECS` table with `component/world/system`, optional legacy `ecs` alias.
  The constructor returns the actual world type graph. The hooks attach to
  both alias and resolved constructor return graphs.
- Store: exported generic `Store<S>` alias, `store<S>` constructor returning
  it, a getter returning the actual state, and `watch`. The hook attaches to
  the alias and constructor return graph.

See `ecs_magic.hpp`/`store_magic.hpp` for the fixture declaration shapes.
Both hooks coexist with ordinary generated LÖVE/Tua definitions in **one
upstream Frontend**, and only derive domain-specific contextual argument
expectations from actual upstream TypeIds. Shared analysis does not require a
source projection for these native static relationships. The Signal index
can coexist as the separate source-aware cross-module fact projection
(`domainProjection: "signals-index"`) with its ordinary signal definition
provided by the host. The old `ecs-context`, `signals-context`,
`native-ecs` and `native-context` M1 controls remain available; fixture
native definitions are appended only if no explicit domain list was given
and the corresponding declarations do not already exist.

The owned parse-only `tua_luau_scan_requires` C ABI returns lexical direct
literal require sites with actual upstream AST spans (no guessed target).
It reports syntax errors without recovering fake edges, rejects invalid
decoded paths explicitly, and delegates resolution/workspace confinement
to the host. `tua_luau_parse_config` delegates .luaurc parsing and alias
normalization to the pinned upstream Config parser. Missing languageMode is
reported as null (not an implicit mode override), original alias case is
retained, and nondefault settings not supported by the M2 wire are flagged
rather than silently ignored. Per-module strictness is supplied by the host
in the revisioned snapshot, while authored Luau directives still override
the ordinary upstream mode.

M2 owned source facts include literal import-candidate statement, binding,
require, and target identities, lexical globals, actual local uses, and
qualified type-namespace uses with a local import binding only where the
upstream scope relationship is unambiguous. Uses inside type-only typeof
expressions are marked separately. These facts do not themselves authorize
unsafe import erasure or runtime injection in M3.

```sh
python3 scripts/luau-migration/analyzer/verify_native_m2.py \
  --library "$N/libtua_luau_spike.dylib" \
  --output internal/luau-migration-evidence/m2/native-contract.json
python3 scripts/luau-migration/analyzer/verify_delta.py \
  --library "$N/libtua_luau_spike.dylib" \
  --output internal/luau-migration-evidence/m2/delta-contract.json
```

Use the matching shared-library extension on other hosts. These controls do
not constitute complete domain, target, editor, performance, or platform
qualification; the migration ledger tracks the remaining gates.

### Exact M2 native candidate run (macOS arm64)

The separate CMake build and two incremental adapter rebuilds were executed
offline using AppleClang 21.0.0.21000101, C++17, RTTI, Release and two jobs.
The generated Ninja graph includes exactly one ConstraintSolver compilation
from the isolated patched source, and the linked Analysis archive contains
exactly one ConstraintSolver object. The original upstream source/archive
validation passed again on each rebuild. The worker's dynamic dependencies
are only the host C++ and System runtime libraries (no Tua/Luau shared
runtime). The early-context solver remains the exact M1 patch whose modified
and unmodified upstream unit suites both passed all 4,481 tests.

Final artifact identities (SHA-256):

| Artifact | SHA-256 |
|---|---|
| Shared test adapter | `267202903dbf4704dfa852450d04170b4003441dae681ca28f84a549a7c3397b` |
| Static adapter | `541aaad6af6cedcd1d90017c42a9dbe69b63b500d5c862905284e79581ad5f90` |
| Static Luau.Analysis | `7a75bc8205f5764f239f2e80c78b14c497113114951d80df5c4b57884c31132c` |
| Test worker | `438880e93343266cfcfbcc039d4edcd2a76b695d69b685da11bd755a655a5a7b` |

Build logs and owned report files remain under the ignored
`internal/luau-migration-evidence/m2/` directory. Final controls all passed:

| Report | SHA-256 |
|---|---|
| `native-contract-final.json` | `14a2706dd8a1f81dcfc2289a70f4f4b67c0f1908cabde3c0db15f28779b59521` |
| `magic-contract-final.json` | `ee4a2881b2b9e4ca5093246aff2ad4a0819c87341239182e337ae49fc9ff9756` |
| `m1-native-regression-final.json` | `3f17b000f867183a2d4664c8577aee5df4452a0c234e3600f38b81b0855e3228` |
| `delta-contract-final.json` | `dd60d92e8a69f36981c1f3615a63facafdec5713f16b87f610a58e09c002cbdf` |
| `m1-domain-regression-final/native-domain-report.json` | `6a747f3f5f73ce0ada92164a0552c2ca767a33fcc955e0f895433f4952fc1e06` |
| `m1-projection-cache-regression-final.json` | `53b4192318cf9bb157b95abcaf508add34a898b4f56c91e13185be54e2fbc5b6` |

The integrated ECS/Store test confirms actual contextual callback checking
with distinct component shapes, cross-module state identity, aliases,
shadowing, exact member completion, negative type checks and overlay
invalidation when both native domains and ordinary host declarations are
present. The legacy native-context mode does not append duplicate
declarations. No user annotation or cast establishes those callback types.
M2 transaction and scanner controls additionally exercise alias-only config
inheritance, per-module check mode, lexical require resolution facts, invalid
UTF-8 require diagnostics, type-only typeof occurrences and exported type
namespace identity across an interface at a canonical Lua module ID.

For ECS add payloads, upstream's final ExpectedTypeVisitor runs after magic
typeCheck and otherwise overwrites argument expectations from the original,
unspecialized declaration. Instead of broadening the upstream patch or
inventing editor labels, the adapter restores the exact TypeId used by the
actual payload subtype test to upstream's expected-type map. This is done
once per newly checked module after Frontend returns: a quick original-call
type map test skips modules without resolved add magic, and an occurrence
visitor ensures only those resolved calls receive their own actual payload.
No new types are allocated in frozen arenas, no source is transformed, and
no module is type-checked twice. The retained graph owns the expected type,
so warm queries do not repeat this step. In the lower-case ecs fixture,
partial `{ x = 1, }` still produces the actual missing-label diagnostic and
upstream autocomplete offers precisely the missing `label: string` field
(not already present x). First-session metric
`restoredNativeExpectations: {"main.tua":1}`, warm metric `{}`, identical
completion results, and disabled-domain negative checks passed.

These controls are **not** complete M2–M8 acceptance: the full generated
catalog, host/CLI/LSP/API/MCP project integration, incomplete-editor buffers,
Store key-name completion/navigation, complex dynamic/nil-first return
contracts, all other game-domain APIs and stock target/runtime verification,
and Linux/Windows build/run qualification retain their ledger gates.

### M2 generic LÖVE catalog types and ordered clear overload

Two catalog types explicitly describe a generic Lua table or function, not an
invented indexer or callback signature. At the pinned revision the native
upstream primitive `BuiltinTypes::tableType` and `functionType` already
exist, but neither is exposed directly by that revision's standard type
annotation names. A read/write `{ [string | number]: unknown }` substitute
incorrectly rejects inferred/re-exported numeric arrays in invariant
indexer checks; an empty structural `{}` substitute also accepts non-table
values. Neither is an acceptable fallback.

When the host explicitly selects `nativeDomains: ["love"]` (alongside any
other enabled domains), the adapter registers the actual primitive TypeIds as
the generated host aliases `TuaLoveCatalogTable` and
`TuaLoveCatalogFunction` before loading definitions. The generator references
those names instead of defining competing structural stand-ins. The ordinary
upstream checker accepts ordinary inferred and re-exported color arrays and
concrete functions, and rejects non-table or non-function operands. Legacy
fixture environments that explicitly supply their own aliases without the
native love domain are unchanged.

The catalog's multiple-Canvas `love.graphics.clear` variant is the one
declared variadic-middle signature: one or more color tables, then at most
two optional stencil/depth flags. Its own parameter documentation includes
numeric stencil/depth values, not just booleans. Stock LÖVE 11.5 confirmed
the actual table variant accepts two trailing number values and optional
nil flags. The ordinary generated type is the superset
`(color: TuaLoveCatalogTable, ...(TuaLoveCatalogTable | boolean | number | nil)) -> ()`.
No other overload was changed by this native rule.

The exact resolved function variant (one table head, expected variadic
union and empty result) receives the trusted native `ClearColors` magic
object. Actual aliases/re-exports retain that identity; shadowed authored
functions and nonmatching host declarations receive no special rule. For a
monomorphic original function Luau invokes its native `typeCheck`. The
pinned TypeChecker2 does **not** dispatch magic on members of an overloaded
intersection. For those actual selected calls, the adapter applies the same
rule once per freshly checked module, using actual upstream AST call and
operand TypeIds/packs. Only modules whose original call map contains the
attached native identity are visited. The rule uses the pinned upstream
normalizer for unions, intersections and refined types, preserves ordinary
overload checking, and adds the finite ordering/count relation. It also
rejects noncontract operand categories (the pin can otherwise accept a
single incorrect string/function variadic suffix). Expanded final
multi-return packs and typed variadic color packs are checked as Lua
argument packs; statically unbounded flag packs are not treated as a
bounded suffix. Cached module diagnostics survive warm queries and disappear
on a correcting overlay, without another analysis pass.

No fabricated completion or display type, raw call spelling, new general
solver patch, project code execution, any-typed fallback signature, or
second type engine is involved. The rule does not invent a static active
Canvas count, range-check runtime numeric values beyond the catalog's type
surface, or constrain the ordinary non-table overloads. One explicit
dynamic any suffix is accepted by the ordinary upstream overload at this
pin; longer any-containing packs can conservatively fail upstream overload
resolution before the relation is invoked. The control records those
genuine dynamic-boundary diagnostics rather than introducing an unsafe
universal any overload or claiming arbitrary dynamic sequences are proven.

The owned require scanner also marks actual direct requires inside erased
`typeof` expressions with `typeOnly: true`, while ordinary local requires
remain runtime sites. This source fact is not authorization to erase
require statements.

Reproduce the native control:

```sh
N=internal/luau-migration-evidence/m2/native-libs
python3 scripts/luau-migration/analyzer/verify_love_clear.py \
  --library "$N/libtua_luau_spike.dylib" \
  --out internal/luau-migration-evidence/m2/love-clear-new
```

The optional `--love /absolute/path/to/love` performs an actual graphical
load/quit test with two tiny Canvas targets. It executes only the inert
documented-positive runtime fixture, which quits immediately and is
time-bounded. Malformed native calls are checked statically, not executed.

Recorded final CMake rebuild, same exact pins, macOS arm64:

| Artifact | SHA-256 |
|---|---|
| Shared adapter | `87e977e1cd025473330cbe22bbf6909f35f92e90c5eae5cd8cbd930b3a4f514a` |
| Static adapter | `49abe955108177d4b4c511787e5478cd2eb467928b826116e433e9638d5a35fd` |
| Static Analysis (unchanged) | `7a75bc8205f5764f239f2e80c78b14c497113114951d80df5c4b57884c31132c` |
| Worker | `9672ee1f4832d48e80d5171cfe20d0c4c70585943a19dca8296c1c67ee6264ad` |

Final native and regression controls (all passed, evidence under ignored
`internal/luau-migration-evidence/m2/`):

| Report | SHA-256 |
|---|---|
| `love-clear-final/report.json` | `479b1e7534104534d18f626d7ab1f702eb27004b321fcf241d3743e188999df4` |
| `native-contract-love.json` | `329cd1dbe1edac0ab3f031e70746c954e57f2c135d988cce7a5e993ac6e1e83a` |
| `delta-contract-love.json` | `dd60d92e8a69f36981c1f3615a63facafdec5713f16b87f610a58e09c002cbdf` |
| `magic-contract-love.json` | `ee4a2881b2b9e4ca5093246aff2ad4a0819c87341239182e337ae49fc9ff9756` |
| `m1-native-regression-love.json` | `e7f3b3979c6d669add5ef34b7cd249de4257cecceb85d85408a01364111c1c5f` |
| `m1-domain-regression-love/native-domain-report.json` | `1c5a590bf794dd80003fb13e5e45ccec7b47ae788263ab52882edbb2e300f6c0` |
| `m1-projection-cache-love.json` | `7b65e77a2a1d407d27d16688738c24fbbc9e604ececefb054d9e39339fba10c1` |

The independently linked identical native rule plus graphical stock-host
control passed all eight documented valid clear calls (one/two color
tables, bool/nil/numeric flags): `love-clear-candidate/report-stock/report.json`
SHA-256 `8135c1feab3aa906b4d8bde8d500f13e8f1721f0d982fed38136ac8825145a30`,
`stock-love.log` SHA-256
`6f88d4083d37375ab1b2d54a49fde341278f1bc78a5a05016a6f89ead92bab98`.
Full native build log: `native-rebuild-love.log`.
