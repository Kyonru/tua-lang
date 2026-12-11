# M1: shared upstream analyzer feasibility

This is **not a shipping language mode**. It proves an in-memory ownership
boundary with actual CLI `check` and a research-only LSP request through the
same `AnalysisHost` VFS revision. The default build, ordinary check/build,
editor diagnostics and legacy semantics remain unchanged. The experiment
cannot build or run projects. It does not yet qualify every host or P0 domain.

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
python3 scripts/luau-migration/analyzer/build_native.py --deps "$D"
python3 scripts/luau-migration/analyzer/verify.py \
  --library "$D/adapter-build/libtua_luau_spike.dylib" \
  --worker "$D/adapter-build/tua-luau-worker" --output "$D/contract.json"

TUA_LUAU_SPIKE_NATIVE="$D/build/luau" \
  cargo build --release --locked --offline -p tua-cli --features luau-migration-spike
TUA_LUAU_SPIKE_NATIVE="$D/build/luau" \
  cargo test --locked --offline -p tua-core --features luau-migration-spike luau_migration_probe
python3 scripts/luau-migration/analyzer/verify_core.py \
  --binary target/release/tua --output "$D/shared-contract.json"
```

On Linux the shared library suffix is `.so`; this has not yet been executed
on Linux. Windows needs a qualified MSVC/CMake static-link integration before
production. `TUA_LUAU_SPIKE_NATIVE` is honored only for the optional Cargo
feature. With that feature built, `TUA_LUAU_MIGRATION_SPIKE=1` explicitly
selects this check and `tua/luauMigrationProbe` research operation. Other CLI
build/run commands are rejected in spike mode. The research method is not
advertised to the normal editor and is not a second LSP process. There is no
implicit reinterpretation in default binaries. The default engine must stay
until production gates pass.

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
upstream extern-class metamethod/receiver contracts (see `docs/vectors.md`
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

`performance/verify_projection_cache.py` asserts both ECS and Signals:
on a disconnected ordinary subtree edit, one source is validated, zero
modules checked, no projection recomputed or frontend rebuilt; the
subsequent domain edit scans only its connected component. An entry switch
sees the changed ordinary source, and adding a real import edge includes
the formerly disconnected subtree. Exact query/source identities survive.

Repro: run the offline native build with
`--adapter-out "$D/incremental-build"`, then use the new shared library
with the cache verification and all existing native/shared CLI/LSP contracts.
The report SHA is
`aeb1b0af3a574f855a0973ea0e19bddcf3ba795e29ca1bf0778d46dcf3099841`
(`m1/deps/incremental-build/projection-cache.json`).

## M2 native integration path

The M2 adapter retains the M1 fixture modes and the original digest-checked
archive/solver pins. For the native production candidate, use a **separate
CMake build and output directory**:

```sh
D=internal/luau-migration-evidence/m1/deps
N=internal/luau-migration-evidence/m2/native-libs
python3 scripts/luau-migration/analyzer/build_native.py \
  --deps "$D" --native-out "$N" \
  --native-work internal/luau-migration-evidence/m2/native-build --jobs 2
```

The preparation step verifies both source archives and their extracted regular
files, checks the exact committed early-context patch SHA-256
`734756358f2eea5f780df3c41628fe7235d040465d0b685739975dd244271c2c`, applies its
two files into the isolated build directory, and verifies the output solver
SHA-256 `67bf09bf3c4bf408c17f66b1d30b5e64c57654a3a860e27d217951ae462e25da`.
The CMake wrapper compiles only that copy in the original Luau.Analysis target
instead of the original solver translation unit. It does not rely on archive
extraction order for production native linking. The original extraction,
M1 unpatched upstream libraries, and exact M1 test binaries remain available
as controls.

All native targets use one configured C/C++ compiler, C++17, and RTTI; MSVC
uses its dynamic CRT (matching the ordinary Rust Windows MSVC target).
Set `TUA_LUAU_SPIKE_NATIVE="$N/static"`: the static adapter and Luau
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

The ordinary M1 command without `--native-out` still builds the pinned
upstream reference CLI/LSP and the current fixture adapter from the isolated
solver copy; it preserves the original upstream Analysis archive (including
for the M1 contextual hook and upstream-control reproductions). Use the
separate M2 path for production linking, rather than mixing the fixture and
production archives.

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
