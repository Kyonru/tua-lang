# M1 architecture decision record — conditional go

This is the evidence-backed feasibility decision, not a release or cutover decision. Read with the
[execution ledger](luau-migration-status.md), [migration plan](luau-migration.md),
[domain parity](luau-game-domain-parity.md) and [extension strategy](luau-extension-strategy.md).
The default production engine remains legacy Tua until opt-in and final
replacement qualification; this decision authorizes implementing M2–M8.

## Pins and exact upstream extension points

The development spike builds Luau `54a2ea00831df4c791e6cfc896a98da75d1ae126`
(the gitlink of luau-lsp 1.62.0 `cfa5c378c6370f0eca852910e6fbdf8e4d8921c6`),
with the new solver explicitly selected. See
[`pins.json`](../../scripts/luau-migration/analyzer/pins.json), archive digests,
license hashes, and [offline build instructions](../../scripts/luau-migration/analyzer/README.md).
No dependency upgrade is implied by the supplemental extension strategy.

The downloaded pin's `Analysis/include/Luau/Type.h` defines the internal C++
`MagicFunction` interface. Registration via `attachMagicFunction` in
`BuiltinDefinitions.cpp` associates the hook with an actual FunctionType:

- `infer`: the new solver invokes it from `FunctionCallConstraint` in
  `ConstraintSolver.cpp`, after arguments are available, allowing a native
  extension to bind the result pack. It is not a replacement for ordinary
  subtyping and does not inherently provide early lambda context.
- `refine`: runs with the same call's scope and discriminant types; useful
  when a real runtime predicate supports narrowing. Roblox's `IsA` illustrates
  this. Do not add unsound predicates to Tua just to use this hook.
- `typeCheck`: `TypeChecker2` invokes it with finalized arguments after solving.
  Return false to keep ordinary upstream checks; return true only when the
  trusted hook fully performs the specialized check. `MagicFormat` illustrates
  argument-dependent validation. ECS `add` in the research adapter invokes
  upstream `testIsSubtype` on the actual payload operand, then retains normal
  argument and arity checking.
- `handleOldSolver`: old-solver compatibility at this pin, deliberately not a
  second implementation for the new-solver experiment.

Pinned `RobloxLuauExt.cpp` registers host magic after loading definitions,
including string-dependent `MagicTypeLookup`, receiver-specific clone, nullable
class results, property checks, predicates and query descendant types. These
are upstream type/constraint results, not completion-only text. Roblox also
uses `attachTag` for editor context. Tua's `ecs_magic.hpp` independently
specializes a trusted tagged ECS handle with arena-owned payload metadata; the
actual handle has only the existing runtime properties. The tag and payload's
instantiated type parameter cross the upstream module-interface clone. Tests
exercise an alias of the actual constructor, imported and re-exported handles,
nullable get/remove/reader, invalid payloads, lexical shadow, and a genuinely
dynamic schema boundary without fabricated static precision.

`ConstraintGenerator.cpp` intentionally orders call constraints: solve the
function, propagate expected argument types using `FunctionCheckConstraint`,
solve argument constraints (including lambda bodies), then dispatch the
`FunctionCallConstraint`. Its `FunctionCheckConstraint` implementation uses
the resolved function's argument types and pushes expected types into lambda
parameters. It notes overload bidirectional inference limitations. Returning
an exact payload from late `infer` cannot alone provide early contextual
parameter types. This is confirmed by the real ECS, Signals and Store probes,
not inferred just from the interface names. The current research projection
feeds specialized expected signatures to the ordinary solver before this
stage. The [optional trusted early expected-argument hook](../../scripts/luau-migration/contextual_hook/README.md)
now passes an isolated exact-pin experiment. One guarded RTTI cross-cast of
the resolved magic object in FunctionCheckConstraint can specialize its
local expected-argument vector; the ordinary solver still contextualizes
callbacks. The existing MagicFunction and FunctionType layouts stay
unchanged. Both unmodified and patched builds passed all 4481 pinned
upstream unit cases and 29347 assertions. Actual heterogeneous ECS system
and query, Store watcher, nested re-export, negative body and key checks,
overlay dependency-only invalidation and cancellation passed without any
source projection. This supports a narrow pinned extension, not a broad
semantic fork. Production must maintain exact pin/digest checks, full
upstream regression tests on upgrades, arena ownership and consistent RTTI
toolchains on supported platforms.

## Platform reuse versus competing servers

Studied the pinned `src/include/Platform/LSPPlatform.hpp`,
`src/platform/LSPPlatform.cpp`, `src/include/Platform/RobloxPlatform.hpp`,
`src/platform/roblox/RobloxLuauExt.cpp` and `RobloxSourcemap.cpp`.

| Reusable precedent | Tua ownership and qualification |
| --- | --- |
| `mutateRegisteredDefinitions` before freezing, trusted typed hook registration | Core adapter registers generated definitions and trusted domain hooks within its one frontend, never in VS Code. |
| Platform virtual URI/source resolution and require suggestions | Core's revisioned project/VFS resolver is authoritative. Upstream standard platform directly recognizes only `.lua`/`.luau`, uses actual path existence and its own alias resolution; observed `.tua` Windward import failure. Reuse editor logic only with original snapshot IDs and canonical Tua edges, not competing filesystem resolution. |
| `completionCallback`, tags, sort/import suggestions, signature/hover and code-action hooks | Prefer upstream AST/types/completion/navigation facilities and reuse protocol-neutral logic. Domain suggestions, assets and source links must derive from the same typed facts; no completion-only approximation. |
| Roblox source nodes and `Frontend::prepareModuleScope` | Useful precedent for pre-check module-specific typed facts from source/domain data. Keep Tua's asset and domain indexes as authoritative. Bind native type objects to a single arena/revision and expose owned records. |
| `clearSourcemapTypes` clears frontend and its instance-type arena on source map update | Explicit lifecycle is useful, but indiscriminate full frontend reset on every domain edit is not acceptable. Tua needs per-source/domain dependency invalidation. |
| Old-solver Roblox diagnostic/autocomplete variants can use different precision | Do not adopt this behavior. New-solver Tua must expose the same precise checked types to all clients. |

A literal new `TuaPlatform` subclass would currently couple the production
adapter to luau-lsp `WorkspaceFolder`, transport/client configuration and
filesystem resolver. Do not force that class or launch luau-lsp as another
language server for the same file. Reusable upstream operations can be
qualified behind the shared adapter independently. Upstream's experimental
source-transform plugin appeared after the selected LSP release; the pinned
research code does not assume it exists or execute project plugins.

## Layered candidate and evidence

1. Upstream Luau syntax/compiler checks, general semantic analysis and IDE
   queries are the sole general-language engine. Ordinary code should not
   run through legacy type inference first.
2. Generate ordinary LÖVE/Tua signatures and host declaration families from
   their authoritative catalogs; use upstream ordinary generic, structural,
   literal, overload and metatable types wherever sufficient.
3. Trusted domain-specific `MagicFunction` hooks (or qualified earlier
   context interface), derived type construction and source-backed analysis
   projections only where needed, using the same upstream type solver. Keep
   existing domain-specific fact extraction (schema, bus, asset, configuration,
   GLSL, dialogue and catalog facts) and its source identities, not an
   independent general solver. Qualify real checks, callback bodies and IDE
   types; never require new authored casts or repetitive annotations.
4. Tua target constraints, source-backed lowering/maps, domain diagnostics,
   previews, runtime inspector, hot reload, LuaJIT/LÖVE testing/debugging,
   profiling and packaging remain game/tool integration. Games contain no
   native analysis library or Luau VM.

### Native integration alternatives

- **In-process C ABI:** actual static link to core and real CLI/LSP research
  transport on Apple silicon. Owned bounded JSON requests/results, source IDs,
  revision, explicit edges, parse preflight before any type function can run,
  native lifetime contained in the adapter. A retained Frontend can reuse
  unaffected dependencies. Native assertion/crash isolation, thread affinity,
  long-session resource bounds and cross-platform linkage are unresolved
  production obligations. No upstream pointer crosses the Rust boundary.
- **Persistent worker:** same C++ implementation and owned-data protocol in
  research process, supports isolated failure and deterministic restart. The
  microbench initially compared fresh in-process analysis to same worker;
  new retained-session matched comparison is in progress. Production IPC must
  bound messages *before* allocation and honor cancellation/revisions; the
  research line reader is not a shipment protocol. A worker would be supplied
  by the CLI/transport boundary, not spawn project code from core.
- **Upstream LSP proxy:** actual standalone standard-server Windward hover,
  completion and unsaved imported-type update verified with virtual Luau
  paths. It does not expose all type identities/core facts for build, MCP,
  previews and target checks. Do not ship this as a second authority. Use the
  upstream internal facilities and platform patterns instead of two servers.

Conditional source-backed domain projections are tested inside the adapter on
actual ECS and Signals programs. They are not transformations of saved source
or runtime code. The [nonliteral Signal experiment](../../scripts/luau-migration/domains/nonliteral/README.md)
adds source-anchored analysis-only `typeof` exports at emitter sites and
synthetic type-only dependencies for listener expectations; an ordinary
method-body edit is inferred once by upstream and dirties only the emitter
and dependent listener. The exact prototype tests both directions and a
cycle rejection. It needs trusted resolution/site indexing, multiple
establishing emitters and strongly connected domain-graph handling without
introducing runtime edges or treating valid cyclic game modules as unsupported.
Specialized configurations in the catalog probe use trusted
syntax/catalog facts and bounded upstream type queries, not a general solver.
They need shared incremental ownership before production; no whole-project
second analysis or rescanning unrelated assets on each keystroke. The
retained native session uses exact bytes/edges to reuse parse validation and
upstream `markDirty`. The subsequent connected-domain cache uses lexical
root facts from preflight and both directions of explicit module edges;
disconnected ordinary edits do not recompute the projection, while all
sources still reach the one Frontend and undergo target checks. A relevant
changed-domain snapshot still scans its bounded connected fixture inputs.
Do not label that full incremental parity. Matched native ordinary and
domain-heavy workloads and the 120-cycle ten-minute resource soak are
recorded in the ledger and performance harness.

## Negative architecture evidence

The selected and a newer upstream Luau release (0.749 at
`5d0e79e61d11ac01888802afabf2476d4e18a0f4`) deliberately infer the first
`return nil` in certain wrappers as nil-only, rejecting a later nullable
return. This affects the existing annotation-free ECS reader wrapper pattern.
The frozen legacy checker actually preserves the payload's field precision.
An isolated general nil-first return-inference change passed that reduced
fixture but failed 2 of 5626 upstream unit cases, including an unrelated
callback regression; the unmodified pinned alternative passes all 5626. Do
not ship this general solver modification or silently reclassify the legacy
case as unsupported. A narrow domain-specific projection of the known reader
payload and exact guard/return source facts passes the real upstream wrapper
and preserves ordinary non-domain semantics; qualify the complete supported
domain wrapper contract later. This supports the user's preference for
trusted domain extensions without a broad upstream semantic fork.

The prior lowering experiments independently found Darklua's multi-elseif
order defect and missing reliable provenance; a small existing source-backed
emitter operation passed known source anchors and stock LuaJIT execution.
Upstream StyLua drops some authored comments and rejects LuaJIT hex fractions.
These are evidence to retain justified narrow formatter/lowering support,
not a reason to remove domain intelligence or use an alternative general
language engine.

## Decision: conditional go for production implementation

The representative M1 and supplemental M1-EXT experiments demonstrate the
required architectural feasibility: one upstream general solver can model
the target library, supply real contextual game-domain type facts, expose
owned shared CLI/editor facts, and operate incrementally with cancellation.
All nine extension proofs are recorded in the ledger. They are bounded
feasibility controls, not substitutes for the production parity rows.

**Conditional go** is appropriate under the migration plan specifically
because Darklua fails exact provenance and at least one runtime-evaluation
order case. The conversion/stock LÖVE proof and source-backed emitter
fallback are real. Implement source-backed lowering for those forms and
qualify each additional form and both map consumers before enabling build
for Luau projects. The retained formatter also needs the demonstrated
comment and LuaJIT numeric compatibility cases; do not replace it blindly.

### Selected first production integration

- Promote the retained native C++ Frontend and owned versioned Rust boundary
  into `tua-core`. Prefer in-process static linkage for the first production
  slice: it already works through the actual Tua CLI and editor and avoids
  duplicate transport/runtime processes. Keep the persistent worker
  experiment as a qualified alternative if native isolation or measured
  scheduling/packaging requires it, not as a second authority or fallback.
  Snapshot IDs, revisions, cancellation and results remain core owned;
  use incremental deltas and source-version caches, retire research request
  ceilings and per-request thread creation only with bounded replacements.
- Keep the current pinned upstream revisions. Use ordinary generated
  declarations and upstream type rules where sufficient. Add the qualified
  optional early-context native interface for trusted ECS/Store and other
  applicable domains, preserving unmodified ordinary constraints. Integrate
  it with an exact source and patch digest, one isolated patched translation
  unit, consistent RTTI toolchain, normal upstream suite regression tests,
  and no dynamic user extension code. Prefer upstream support when available;
  no broad solver fork or unqualified revision upgrade.
- Use a single authoritative domain index in core, keyed by resolved
  operation/binding, source version, producer and consumer dependencies.
  Native types and source-backed projections stay in the same Luau session.
  The nonliteral Signal capture shows ordinary payload typing can stay in
  upstream; for acyclic known relations, prefer analysis-only type exports
  and type dependencies with exact original provenance. For multiple emitters
  and cyclic graphs, build bounded strongly connected domain components and
  qualify native context/targeted incremental fact refinement without a
  whole-project second solver pass, adding no runtime edges. Valid existing
  cycles must not be rejected merely because the prototype rejects synthetic
  cycles. Likewise retain domain-specific shader dimension, Save, config,
  asset and other facts even where ordinary declarations cannot express them.
- A durable project language marker selects the engine once for a project;
  unmarked legacy projects are not implicitly reinterpreted. Both typed
  suffixes use the same upstream grammar in opted-in mode. Generated
  definitions and projections are analysis-only. M2 establishes shared
  source classification, canonical resolver and runtime identity, target
  capability catalog, no-execution preflight, typed binding/usage facts.
  M3 consumes those facts for output and validates portable Lua, not a
  temporary independent general-purpose resolver.
- Use the upstream AST/query/autocomplete routines and qualified protocol-
  neutral portions of luau-lsp; neither an additional language server nor
  a second frontend for the same file is the production design. Preserve
  one core query/diagnostic owner for CLI, LSP, API and MCP. Keep Tua domain
  previews, original source navigation, completion, assets and live
  game-tool integration distinct from static semantic analysis.

### Build, portability and remaining release obligations

The native library belongs to the development tool only, never generated
Lua, games or packages. Mac arm64 builds and local tests are actual
qualification. CMake/Ninja can compile the exact upstream source archives
and the small adapter as static C++17 libraries; POSIX links the platform
C++ runtime. The Windows x64 path must use CMake's MSVC toolchain with
consistent CRT/RTTI and static `.lib` outputs, explicitly link Rust's
MSVC target, and run the same ABI/target, upstream suite and standalone
archive/VSIX tests. The Intel macOS and Linux x64 paths similarly build
native rather than cross-linking unverified binaries. Use the manual
non-publishing platform matrix in M7/M8; these platform builds are not
claimed passed. Do not fetch sources implicitly from core or execute
project code when building or performing analysis; prepare and verify
pinned dependencies explicitly. Keep dependency license notices in the
development artifacts.

The final source, target, editor, installed-host and game-domain gates
remain exactly as in the plans. The M1 target checks are non-bypassable for
tested unsupported globals/table calls and user type functions, including
nocheck; full alias/computed/target feature legality and output validation
are M2/M3 obligations. Full incremental per-domain invalidation, completion
navigation, ordinary incomplete recovery, cross-module cyclic Signal
contracts, complete generated catalogs and every GP row remain mandatory
before cutover. The original M0/TEST performance, actual editor widgets,
runtime and platform budgets stay in force. Keep the legacy semantic
infrastructure until replacement precision and behavior are demonstrated;
retire it only in M8 and never use it to type the same opted-in project.
