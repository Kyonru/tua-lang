# M1 architecture decision record — under qualification

This is an evidence record, not a production go decision. Read with the
[execution ledger](luau-migration-status.md), [migration plan](luau-migration.md),
[domain parity](luau-game-domain-parity.md) and [extension strategy](luau-extension-strategy.md).
The production engine remains legacy Tua while required M1/M1-EXT gates are open.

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
introducing runtime edges or treating valid cyclic game modules as unsupported. Specialized configurations in the catalog probe use trusted
syntax/catalog facts and bounded upstream type queries, not a general solver.
They need shared incremental ownership before production; no whole-project
second analysis or rescanning unrelated assets on each keystroke. The
retained native session uses exact bytes/edges to reuse parse validation and
upstream `markDirty`. The subsequent connected-domain cache uses lexical
root facts from preflight and both directions of explicit module edges;
disconnected ordinary edits do not recompute the projection, while all
sources still reach the one Frontend and undergo target checks. A relevant
changed-domain snapshot still scans its bounded connected fixture inputs. Do not label that full incremental
parity. Measure matched ordinary and domain-heavy workloads and inspect
retained resources before final architecture selection.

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

## Decision gate and next actions

This record selects no production engine mode yet. M1/EXT-01–09 must include
actual shared CLI/LSP, annotation-free heterogeneous callbacks, cross-file
bidirectional Signals, config/keyed callbacks, generated catalog and shader/
LuaCATS proof, preflight/no-execution, precise provenance and the incremental
performance/lifetime evidence. Account for real unsupported target features
with actionable non-bypassable diagnostics; do not confuse a portable syntax
slice with a valid project build. Carry all remaining required game and
installed-editor parity into M2–M8. The legacy solver remains intact until
replacement and final retirement gates pass. See the ledger for exact pending
work, including quiet performance comparisons and additional platforms.
