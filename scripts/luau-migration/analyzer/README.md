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
