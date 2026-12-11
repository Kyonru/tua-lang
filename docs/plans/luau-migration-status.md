# Luau migration execution ledger

This is the execution record for [the plan](luau-migration.md) and
[execution prompt](luau-migration-prompt.md). Neither this ledger nor a spike
changes the supported language. An item passes only on recorded evidence;
a passed baseline is not qualification of the replacement. No cutover or
legacy deletion is authorized by a partial spike.

## Baseline and resume point

- Local `main` at `5938117f43834a2d7b745471a11bf7281868ee33`, clean staged,
  unstaged and untracked status at start (2026-12-11). Both plans already
  committed. `origin/main` was 139 commits behind. No changes to other branches
  or worktrees (`experiment/luau` at `aad0d1d8`, `experiment/scene3d` preserved).
- Git identity: Roberto Amarante <robertamarantec@gmail.com>. Use unsigned
  commits, no attribution trailers. No push/tag/publication.
- Host: macOS 26.6.1 build 25G76, arm64; Rust/Cargo 1.97.1, Node 24.15.0,
  Python 3.14.4, Lua 5.4.8, stock LÖVE 11.5, VS Code 1.142.0 arm64.
  Standalone `luajit` is not on PATH. The host's bundled Lua framework is
  LuaJIT 2.1.1700008891; baseline native harness uses that library directly.
- Baseline `Cargo.lock` SHA-256:
  `6bd6a615b789754026d33fd09aeeda8a72113323e364e9a2b173af89f92ce5dd`.
- Evidence root (ignored): `internal/luau-migration-evidence/`. In the
  tables below paths are relative to that root. Do not commit private/bulky
  logs, binaries, assets or downloaded sources. Retain them for comparison.
- **Resume:** M0 inventory and qualification in progress. M1 dependency
  feasibility work can run independently; M2 must wait for the M1 decision.
  Main still uses legacy Tua. No default/mode changes, rewritten example or
  semantic replacement has landed.

## Milestone state

| ID | Prerequisites | Status | Gate / next action |
| --- | --- | --- | --- |
| M0 | none | in progress | Freeze actual baseline artifacts, full inventory, tests and measurements |
| M1 | M0 | in progress (independent dependency experiments) | Upstream analyzer/core vertical slice, native game, mapping, formatter, type-only/no-execution proofs; evidence-backed decision |
| M2 | M1 go | pending | Project source kinds, marker, resolver, host declarations and typed facts |
| M3 | M1, M2 | pending | Target legality, lowering, maps, output ownership, formatter |
| M4 | M1, M2 | pending | All shared semantic queries, overlay/cancellation, editor and performance |
| M5 | M3, M4 | pending | Game-domain/tool and native parity |
| M6 | M2–M5 | pending | Full migration corpus, tutorials, docs, generators, rollback tooling |
| M7 | M3–M6 | pending | Preview artifacts, all supported hosts, final default and migration marker |
| M8 | M7 | pending | Retire legacy; qualify actual final HEAD/artifacts |

## M0 baseline evidence and qualification

| ID | Status | Scope, command and actual result / open action |
| --- | --- | --- |
| M0.01 | passed | `git status --porcelain=v1 --untracked-files=all`, `git rev-parse HEAD`, branch, identity, remotes, worktrees: clean requested baseline; `m0/environment.txt` |
| M0.02 | passed | `cargo build --release --locked --offline -p tua-cli` (36.94 s, exit 0). Preserved `m0/tua-baseline` (SHA-256 `fbc26f23213e28940048efe42feade70333cf25a7f28df1006f9fcb9fdabe225`), build log and CLI help |
| M0.03 | in progress | `git ls-files '*tua.toml' '*tua.json'` lists 52 manifests, `m0/projects.txt`; full tracked-source list `m0/sources.txt`. Syntax-aware construct counts, callers, fixture inventory pending |
| M0.04 | in progress | Check/build/formatter, plain Lua and native LuaJIT runtime tests, emitted Lua/maps/runtime manifests for all projects in archived baseline copies |
| M0.05 | in progress | Features, Salvage Yard, Relay Room, Windward Run gameplay/headless assertions and real native replay (seed 71; see each tracked README) |
| M0.06 | in progress | Representative 100/1000 module and game measurements, cold/warm/contended and long session; sandbox `ps` spawn EPERM (see `m0/representative-sandbox.log`), retry with host permission |
| M0.07 | pending | Legacy extension archive, activation/native editor and visible completion/hover timing; independent of protocol timings |
| M0.08 | pending | Rust and repository integration tests, offline model corpus, baseline failures and existing fuzz coverage |
| M0.09 | in progress | Release workflow and installation doc agree on Linux x64, Windows x64, macOS Intel and Apple silicon; non-publishing matrix required before M7 (see platform table) |
| M0.10 | pending | Pinned baseline rollback/migration tool (read-only inventory and retained baseline binary are not yet a qualified converter) |

### Frozen comparison protocol

Use this baseline binary and identical tracked fixture revisions/inputs. The
existing generator and profiles are at `scripts/generate-lsp-benchmarks.js`,
`editors/vscode/scripts/lsp-representative-profile.js`,
`scripts/profile-examples.js` and `scripts/profile-large-tables.js`. Keep raw
reports, exact invocation, source hash, median and p95, timeout/error counts
and sampled peak RSS. Run candidate and baseline on the same OS/CPU under
matched conditions, with no concurrent compilers for acceptance samples;
initial contention/discovery measurements must be labeled accordingly. For
comparative CLI and warm p95 metrics use the plan's +5% maximum regression;
repeat if noise between matched repetitions exceeds 5%. Use 5 cold rounds
and 20 warm and 20 contention rounds, background burst 32, contention delay
10 ms, per-request timeout 60 s and workspace warm timeout 120 s. For
per-project CLI/IDE use one warm-up and five samples, preserving every error.
Use existing smoke ceilings for 100-module warm p95 (250 ms), all-request
completion p95 (1500 ms), RSS (1024 MiB). For 1000 modules capture RSS against
4 GiB absolute ceiling and seek reduction from matched baseline; baseline
failure is not an exemption from candidate convergence. Run at least ten
minutes of edits (at least 114 edit cycles) and ensure bounded cache/revision
retention and fresh responses. Qualify visible editor timing on the same host
with matching UI delays independently. Native fixed-dt replay is functional
evidence, not presentation timing or a performance benchmark. Capture real
frame/presentation timings separately. Do not relax the agreed performance
threshold to pass a later candidate.

### Platforms (M0.09 / M7 / M8)

Source: `.github/workflows/release.yml`, `docs/installation.md`,
`docs/packaging.md`. No remote dispatch; stage and exercise locally or via
explicitly authorized non-publishing native test facilities.

| ID | Target | Baseline | Final candidate / open qualification |
| --- | --- | --- | --- |
| HOST.01 | `aarch64-apple-darwin`, darwin-arm64 | CLI release build passed, other gates pending | Native tool/link, VSIX/archive install, LÖVE, debugger/profile |
| HOST.02 | `x86_64-apple-darwin`, darwin-x64 | pending (Intel host unavailable here) | native runner, artifacts and native tests |
| HOST.03 | `x86_64-unknown-linux-gnu`, linux-x64 | pending (Linux host unavailable here) | native runner, artifacts and native tests |
| HOST.04 | `x86_64-pc-windows-msvc`, win32-x64 | pending (Windows host unavailable here) | native runner, artifacts and native tests |
| GAME.01 | `.love`, LÖVE 11.5 / LuaJIT | in progress | standalone archive and actual stock launch |
| GAME.02 | Windows desktop fused | pending | matching native LÖVE and actual package launch |
| GAME.03 | macOS desktop fused | pending | matching native LÖVE and actual package launch |
| GAME.04 | web standalone player | pending | compatible player and runtime qualification |
| GAME.05 | custom configured pipeline | pending | explicit invocation, failure/previous artifact preservation |

## M1 candidate evidence (not approved production dependencies)

| ID | Status | Reproducible evidence / unresolved action |
| --- | --- | --- |
| M1.01 | in progress | Direct sandbox network lookup failed DNS; explicit development-only escalation succeeded. Downloaded luau-lsp 1.62.0 commit `cfa5c378c6370f0eca852910e6fbdf8e4d8921c6`, archive SHA-256 `45109699f44aa72a7d1377704e1a4a18fb22abc4cdc394cea1cfb9d2b55c0eef`. Its tree's `luau` gitlink is `54a2ea00831df4c791e6cfc896a98da75d1ae126`, archive SHA-256 `574ce5c8cac019463d081464a2072f0d15542182b4e348ba29180a277c0438da`. Darklua 0.19.0 archive SHA-256 `7345394f4d5ea10b0fbe2bf19b32a2a138cd5efe11c6e6b400dae5fafcb07271`. `m1/deps/`; build offline and record licenses/features/build path pending |
| M1.02 | pending | Custom host definitions, extension identity, shadowing, upstream parse/compiler legality, solver strictness/modes, LuaCATS/Vec2/Scene3D/generic contracts |
| M1.03 | pending | In-memory Darklua transforms, `.tua` explicit loader, differential LuaJIT tests, comments and exact source provenance |
| M1.04 | pending | Real Features + Windward Run slice, stock LÖVE bounded run, type-only side-effect/declaration/cycle proof |
| M1.05 | pending | Compare in-process C ABI, persistent worker and upstream LSP; contract proof using actual shared core call path, including canceled/stale edits |
| M1.06 | pending | Upstream StyLua vs fork, plain Lua and typed fixture, style and idempotence |
| M1.07 | pending | No user-defined type-function evaluation, including every input/overlay/definition, non-bypassable target validity |
| M1.08 | pending | Evidence-backed go/conditional-go/no-go; mapping fallback if needed, portability and dependency licenses |

## Acceptance traceability

All rows below are **pending** for the migration. Baselines and exact test
names are inventoried in M0 and will be linked per row as the implementation
slices land. A row's ID is stable; it is not a claim that the new language
already supports it. Each subsequent ledger update must record command,
actual result, evidence hash/path and candidate revision for any changed row.

| ID | Milestone/prerequisites | Public contract / expected result |
| --- | --- | --- |
| PROJ.01 | M2 | One source classification; `.tua` and `.luau` same grammar/semantics/output/maps/runtime deps/editor |
| PROJ.02 | M2, M7 | Durable explicit marker, legacy/configless/stdin/API/editor adoption, no heuristic switching |
| PROJ.03 | M2 | Custom extensions, plain `.lua` passthrough and typed `.lua` migration; `.tdialogue` and GLSL separate |
| PROJ.04 | M2 | Output collision preflight: typed/plain, generated/helpers/maps/assets, case aliases/symlinks/roots/init/main/conf |
| PROJ.05 | M2, M3 | In-place owned outputs, unchanged files, stale/deleted/renamed files, failure/no overwritten authored files |
| PROJ.06 | M2 | Relative/dotted/alias resolution, confined roots, actual package.loaded keys, same singleton/cycle, plain Lua unchanged |
| PROJ.07 | M2 | Shadowed/dynamic/native/optional require, mixed callers and known key conflicts |
| PROJ.08 | M2, M4 | Plain Lua and LuaCATS known type precision, declaration mappings and source navigation |
| PROJ.09 | M2 | Definition-only sources, duplicate/conflicting definitions, no packaged runtime placeholder |
| PROJ.10 | M2, M6 | Generated source migration, source licenses and cache contracts |
| PROJ.11 | M2 | `.luaurc` and strictness precedence (`--!strict`, `--!nonstrict`, `--!nocheck`) |
| PROJ.12 | M2, M4 | VS Code scoped `.luau` association, original paths, multi-root target isolation |
| SEM.01 | M1, M2 | Single upstream authority, parser and compiler checks, resolved binding/value/type usages |
| SEM.02 | M2, M4 | Immutable source IDs/revisions, exact overlay-aware module resolution and typed facts |
| SEM.03 | M4 | Bounded arenas/retain/concurrency, cancellation, owned results, exception/worker failure explicit, no legacy fallback |
| SEM.04 | M4 | Revision/catalog/dependency/cache invalidation, no stale results, long-session bounds |
| SEM.05 | M2, M4 | Diagnostic origins, IDs, severity/ignores, check vs lint, deny warnings, quick fixes |
| SEM.06 | M1, M2 | User-defined type function prohibition before evaluation across source/definitions/overlays/all requests |
| SEM.07 | M2, M4 | No filesystem/process/network/project runtime callbacks, API/MCP confinement/capability privacy |
| SEM.08 | M1, M2 | Generated target definitions (LÖVE object types, callback/overload/return packs, Vec2/Scene3D/operators, ECS/store/signals/generics), one catalog |
| TARGET.01 | M3 | Type aliases/exported types/casts/generics/packs erased; no invented runtime load |
| TARGET.02 | M3 | Runtime export syntax support only if qualified |
| TARGET.03 | M3 | Compound assignment receiver/key, grouping, if expressions false/nil branches, interpolation, continue, Luau numeric literals |
| TARGET.04 | M3 | Floor division negative/zero/metamethod or explicit rejection |
| TARGET.05 | M3 | Const/conditional/new syntax legality, scope/capture/order, qualification or explicit rejection |
| TARGET.06 | M3 | Type-level versus runtime typeof, Luau-specific metamethods |
| TARGET.07 | M3 | Generalized iteration/__iter restriction versus pairs/ipairs/triples |
| TARGET.08 | M3 | Luau-only table/math/string globals/members, aliases/shadowing/dynamic access, qualified helpers or reject |
| TARGET.09 | M3 | table.create qualification or reject, allocation not promised |
| TARGET.10 | M3 | table.freeze/isfrozen/native vectors/buffer/native attributes explicitly rejected unless equivalent |
| TARGET.11 | M3 | utf8/bit32/table.unpack/string.pack availability host probes; LuaJIT bit preserved |
| TARGET.12 | M3 | LuaJIT FFI/native modules/debug/io/os/package host-dependent definitions |
| TARGET.13 | M3 | Roblox and out-of-pin features unsupported with actionable diagnostics |
| TARGET.14 | M3 | Target/syntax/output errors cannot be bypassed via nocheck/ignores/severity/emit-on-error/package |
| TARGET.15 | M3 | Coroutine/varargs/multi-return/numeric/table order/coercion/length/error/limits portable differential semantics |
| EMIT.01 | M3 | Explicit lowering rules, validated source-range host operations and helper hygiene, no independent resolver |
| EMIT.02 | M3 | Lua 5.1 validation, LuaJIT compilation/execution, plain Lua byte-for-byte passthrough |
| EMIT.03 | M3 | Source maps both formats, exact anchors (expanded control flow, nested expressions, CRLF/Unicode, generated vs source) |
| EMIT.04 | M3, M5 | LuaCATS optional annotations, comments/readability, debugger/profiler origins |
| EMIT.05 | M3 | Atomic file writes/build ownership, collisions, successful cache/manifest only after validated output |
| EMIT.06 | M3, M5 | Coherent build/watch/hot reload, stale artifacts and deletion, runtime keys, used/transitive/unused helpers |
| FMT.01 | M1, M3 | Upstream comparison, two spaces/100 cols/double-preferred, statement/table/block/comment style, config and idempotence |
| FMT.02 | M3 | CLI/stdin/range/on-type/editor, AST and incomplete input, typed extension equality, plain Lua/LuaJIT and dialogue separately |
| IDE.01 | M4 | Completion and resolve, hover, signature help |
| IDE.02 | M4 | Definition/type definition, references, rename, highlights |
| IDE.03 | M4 | Document/workspace symbols, inlays, semantic tokens |
| IDE.04 | M4 | Code actions, folding/selection ranges, call hierarchy, links, code lens |
| IDE.05 | M4 | Overlay edits, type changes, config/generated asset/cross-root changes, delete/rename, incomplete edits |
| IDE.06 | M4, M5 | Asset/shader/callback/member/domain completion, exact source declaration navigation and static preview |
| IDE.07 | M4 | One server/diagnostic owner, UTF-8/UTF-16 original URI/range, cancellation/overlay revision |
| IDE.08 | M4 | Deterministic/model completion, opt-in, shared facts/API/MCP, no hidden solver |
| IDE.09 | M4, M7 | Health/config/version mismatch, offline, missing/wrong analyzer, restart recovery |
| DOM.01 | M5 | LÖVE globals/objects/config, graphics/audio/input/physics/thread/channel/filesystem callbacks and assets |
| DOM.02 | M5 | Shader uniforms/GLSL/native shader validation, asset generation/pipeline/importer/glTF |
| DOM.03 | M5 | Scene3D/Vec2/game math, correct operators, render/collider/presentation and pacing |
| DOM.04 | M5 | ECS, signals, stores, state machines and behavior trees |
| DOM.05 | M5 | Tween, camera, pools, sprites, Shöve, Rot, bounded queues |
| DOM.06 | M5 | Audio, dialogue, localization, input and save, typed tests |
| DOM.07 | M5 | Static versus live inspector, correct source spans and runtime samples |
| DOM.08 | M5 | Debugger breakpoints/steps/tracebacks, profiler source stack heatmap and presentation timing |
| DOM.09 | M5 | Hot reload, optional explicit imports, lexical shadowing, runtime replacement/inclusion |
| MIG.01 | M6 | Postfix arrays/tuples, optional fields/parameters |
| MIG.02 | M6 | Erased enums, class fields/defaults/constructors/implicit self identity/init order |
| MIG.03 | M6 | Inheritance/super/override/final/protocols/Self/generic bounds, preserved dispatch |
| MIG.04 | M6 | Default args nil vs false, evaluation timing, runtime is checks |
| MIG.05 | M1, M6 | Static imports, erased type imports/re-exports/declarations/side effects/cycles/type-only autoimport |
| MIG.06 | M6 | Custom annotations/LuaDoc, domain comments, typed tests and dialogue expression source spans |
| MIG.07 | M6, M7 | Read-only construct report, reviewable edits, unchanged source on failure, pinned independent converter and rollback |
| MIG.08 | M6 | Every tracked project manifest incl all tutorial checkpoints, benchmarks, generated producers; check/build/fmt/runtime per project |
| MIG.09 | M6 | Native and headless replay of all games, preserve seeds/art/licenses; Windward cards/course/Challenge slots, Relay and Salvage checks/replay |
| DOC.01 | M6 | Language/type/class/module/Lua/config/format/CLI/LSP/debug/package/install/troubleshooting docs, examples/tutorials/README and schema |
| DOC.02 | M6 | ROADMAP, AGENTS/skills, extension grammar/snippets/metadata, migration and release notes |
| DOC.03 | M6 | `docs/llms.txt`, generated root, model cards/references, embedded API/MCP, reference and negative controls; optional actual model comparison separate |
| TEST.01 | M3–M8 | Language conformance, differential lowering, target negative cases/overrides, exact mappings |
| TEST.02 | M2–M8 | Project model, mixed interop, precedence, cache/ownership, extension equivalence, runtime inclusion |
| TEST.03 | M3–M8 | Formatter, LuaCATS, plain Lua/typed/dialogue behavior and range/idempotence |
| TEST.04 | M4–M8 | Shared CLI/LSP/API/MCP semantic regression, freshness, cancellation, bounded inputs, no execution/privacy |
| TEST.05 | M5–M8 | Game runtime/native replay, packaging native launch, actual editor/debugger/profiler/inspector/shader tests |
| TEST.06 | M4–M8 | Frozen representative/real-game performance, memory/long session and actual visible editor latency |
| TEST.07 | M6–M8 | Fuzz bounded campaigns, retained test intent, all Rust tests, fmt/clippy/diff, docs/JSON/drift/model/extension checks |
| TEST.08 | M7, M8 | `make verify`, `make ci-check`, staged VSIX/archive integrity and installed real-server tests, every platform in HOST/GAME table |
| REL.01 | M7 | Exact dependency revision/license/features/digests/acquisition, lock/offline build, notices/SBOM and reproducible bundles |
| REL.02 | M7 | Local opt-in preview, final default marker for templates, explicit migration/adoption and recovery, breaking changes |
| REL.03 | M8 | Remove obsolete normalization, class/enum grammar, solver/inference, duplicate queries; no legacy fallback |
| REL.04 | M8 | Delete old lowering/formatter forks only after parity; retain source-backed maps, structural parsing and domains justified by evidence |
| REL.05 | M8 | Re-run M7 on actual final HEAD and staged artifacts; unchanged stock LÖVE game without analyzer/VM |

### Risk closure

Track these independently: each is open until the linked rows are qualified.
They are potential risks, not observed failures.

| ID | Risk | Closure rows |
| --- | --- | --- |
| R.01 | Incorrect builtin/module environment | M1.02, SEM.08, PROJ.06, TARGET.08–13 |
| R.02 | Missing reliable provenance/comments | M1.03, EMIT.03–04 |
| R.03 | Native build/packaging/license complexity | M1.01, M1.08, HOST.01–04, REL.01 |
| R.04 | Parser/lowering/formatter grammar lag | M1.03, M1.06, FMT.01–02, TEST.01 |
| R.05 | Two permanent semantic authorities | SEM.01–04, REL.03–04 |
| R.06 | Mixed require duplicate identity | PROJ.06–07, EMIT.06 |
| R.07 | Type-only dependency side effects/cycles | M1.04, MIG.05 |
| R.08 | Analysis execution of user type functions | M1.07, SEM.06–07 |
| R.09 | Implicit legacy reinterpretation | PROJ.02, REL.02 |
| R.10 | Stale generators/caches/ownership | PROJ.04–05, PROJ.10, EMIT.05–06 |
| R.11 | LuaCATS precision loss | PROJ.08, EMIT.04 |
| R.12 | Subtle LuaJIT behavior differences | TARGET.01–15, TEST.01, MIG.09 |
| R.13 | Editor staleness or responsiveness | IDE.01–09, TEST.06 |
| R.14 | Class/default migration regressions | MIG.02–04, MIG.07–09 |
| R.15 | Non-grammar formatting regressions | M1.06, FMT.01–02, REL.04 |
| R.16 | Duplicate catalog/drift | SEM.08, DOC.03, TEST.07 |
| R.17 | Package leaks or unsupported platforms | HOST.01–04, GAME.01–05, REL.01/05 |
| R.18 | Scope/schedule vs real qualification | M1.08 (bounded spike, no artificial go), M7/M8 gates |

## Commit and evidence log

- Initial ledger slice: record baseline, open gates, dependency candidates,
  and acceptance IDs. No production changes. Commit is identified by its
  `M0` subject; record actual hash after commit.
