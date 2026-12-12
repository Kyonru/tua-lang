# Luau migration: Tua-specific semantic and platform extensions

**Status:** supplemental architecture guidance and feasibility requirements,
not implemented behavior. Read alongside the
[Luau migration plan](luau-migration.md),
[execution prompt](luau-migration-prompt.md),
[game-domain parity checklist](luau-game-domain-parity.md), and
[current execution ledger](luau-migration-status.md).

## 1. Clarification of the product goal

Tua should eliminate editor friction and become a game development environment
and toolkit for stock LÖVE/LuaJIT, rather than maintain a separate
general-purpose programming language.

**Custom game-domain inference is allowed and desirable.** The goal is not
zero custom static analysis. It is to delegate ordinary language grammar,
general inference, subtyping, generics, narrowing and ordinary editor semantics
to upstream Luau, while preserving and improving Tua's game-specific knowledge.

Do not force every existing API into plain declarations or ordinary generics
if doing so reduces current inference precision, requires repetitive casts or
annotations, removes useful diagnostics, or makes editor assistance worse.
The user is comfortable with trusted Tua-specific analyzer extensions (including
specialized type construction, contextual inference, and game-domain checks)
when they preserve those advantages.

This clarification does not authorize another general-purpose type solver, a
second competing semantic authority, new custom general-language syntax, a
new game VM, or executing project Lua/Luau during analysis. Both .tua and .luau
remain standard Luau-compatible authoring inputs for the Tua environment;
compiled games continue running as ordinary Lua on unmodified LÖVE.

## 2. Verified precedents in upstream Luau and other projects

### 2.1 Roblox-specific magic functions

The community [Luau language server](https://github.com/JohnnyMorganz/luau-lsp)
already implements host-specific inference for Roblox APIs through Luau's
native `MagicFunction` interface.

For example, these Roblox expressions depend on their specific arguments or
receiver type:

| Expression | Specialized result |
| --- | --- |
| `Instance.new("Part")` | Part |
| `game:GetService("Players")` | Players |
| `character:FindFirstChildWhichIsA("Humanoid")` | Humanoid? |
| `part:Clone()` | Same concrete receiver class as part |
| `instance:IsA("TextLabel")` | A predicate that can refine the instance type |

Relevant upstream files at the exact revisions already downloaded in M1:

- [RobloxLuauExt.cpp](https://github.com/JohnnyMorganz/luau-lsp/blob/cfa5c378c6370f0eca852910e6fbdf8e4d8921c6/src/platform/roblox/RobloxLuauExt.cpp)
- [MagicFunctions.test.cpp](https://github.com/JohnnyMorganz/luau-lsp/blob/cfa5c378c6370f0eca852910e6fbdf8e4d8921c6/tests/MagicFunctions.test.cpp)
- [Luau Type.h: MagicFunction interface](https://github.com/luau-lang/luau/blob/54a2ea00831df4c791e6cfc896a98da75d1ae126/Analysis/include/Luau/Type.h)
- [Luau BuiltinDefinitions.h: hook registration](https://github.com/luau-lang/luau/blob/54a2ea00831df4c791e6cfc896a98da75d1ae126/Analysis/include/Luau/BuiltinDefinitions.h)
- [Luau ConstraintSolver.cpp: hook invocation](https://github.com/luau-lang/luau/blob/54a2ea00831df4c791e6cfc896a98da75d1ae126/Analysis/src/ConstraintSolver.cpp)

These files were inspected in the local downloaded M1 dependencies. At those
pins, the Roblox implementation defines and attaches native magic functions
such as:

| Implementation | Responsibility |
| --- | --- |
| MagicTypeLookup | Map a string argument to a known host-specific type and report an invalid name |
| MagicInstanceIsA | Specialize a class predicate and refine the value |
| MagicInstanceClone | Preserve the concrete receiver type |
| MagicInstanceFindFirstXWhichIsA | Return a nullable class-specific result |
| MagicInstancePropertyCheck | Validate property-name arguments |
| MagicQueryDescendants | Infer narrowed results from a host-specific selector |

The Luau interface exposes new-solver `infer`, `refine`, and `typeCheck`
hooks and an old-solver compatibility path at this revision.
`attachMagicFunction` associates a trusted native extension with a
function type. This is not just a completion-list override: the upstream
solver can consume specialized result types and predicates.

The upstream API is internal C++, not a guaranteed stable plug-in ABI.
Qualify the exact selected version, solver, hook lifecycle and
registration model. Keep integrations narrow, with regression tests and
version pins rather than a permanent independent solver fork.

### 2.2 Luau's own specialized built-ins

Upstream Luau applies special analysis to built-ins such as assert, require,
select, setmetatable, string.format, string matching, table.pack and
table.clone. See the pinned
[BuiltinDefinitions.cpp](https://github.com/luau-lang/luau/blob/54a2ea00831df4c791e6cfc896a98da75d1ae126/Analysis/src/BuiltinDefinitions.cpp)
and current
[embedded definitions](https://github.com/luau-lang/luau/blob/master/Analysis/src/EmbeddedBuiltinDefinitions.cpp).

For example, a known assert call can refine a nullable value, and require
relates an import to a module result. The host-specific extension approach
follows the same principle: recognize a resolved API, supply its exact
contract to the normal analyzer, and let Luau reason about the rest of the
program.

### 2.3 Platform-specific editor integration

Luau LSP has an internal platform abstraction. Its
[LSPPlatform interface](https://github.com/JohnnyMorganz/luau-lsp/blob/cfa5c378c6370f0eca852910e6fbdf8e4d8921c6/src/include/Platform/LSPPlatform.hpp)
provides customization points for definition registration, module resolution,
virtual/real paths, completion callbacks, ranking, import suggestions,
signature help, hover, code actions and other host-specific editor behavior.
RobloxPlatform is a concrete precedent for a possible Tua host/platform.

A proposed TuaPlatform or equivalent adapter is an **option to evaluate**,
not an instruction to force a broad fork of luau-lsp or replace work already
qualified by the migration agent.

Roblox's [Rojo integration](https://github.com/JohnnyMorganz/luau-lsp#for-rojo-users-requires-v730)
also demonstrates feeding project-specific object hierarchy and module
information into language tooling. Tua has its own analogous domain facts:
module graph, ECS schemas, events, sprite animations, shader uniforms,
localization catalogs and generated assets.

Do not copy Roblox-specific limitations as Tua defaults. For example, upstream
Roblox DataModel diagnostics may intentionally use any by default while
autocomplete has more precise information. Tua's parity gate requires the
specialized types to participate in real checking and contextual inference,
not just attractive completion or hover text.

### 2.4 Lune: typed host API definitions

[Lune](https://lune-org.github.io/docs/) is a standalone Luau runtime written
in Rust. Its [editor setup](https://lune-org.github.io/docs/getting-started/3-editor-setup/)
generates host library definitions and configuration for upstream luau-lsp.

This is the preferred simpler pattern for Tua's ordinary library surfaces:
generate definitions from the authoritative LÖVE catalog and existing runtime
contracts. Use upstream generic, structural and overloaded function types where
they meet the required inference. No new engine is needed to type most
constructors, fluent methods, callbacks or ordinary generic containers.

Unlike Lune, Tua continues to compile to Lua and run on stock LÖVE/LuaJIT.
Reuse the development tooling pattern, not the runtime architecture.

### 2.5 Jecs: typed ECS APIs

[Jecs](https://github.com/Ukendio/jecs) provides typed ECS APIs in Luau. Its
[component example](https://github.com/Ukendio/jecs/blob/main/how_to/003_components.luau)
uses a generic Id<T> relationship to associate component IDs and payloads.

This is a useful representation for Tua's internal semantic contracts:
Component<Payload> can carry the inferred payload type to get, add, remove and
reader operations. It is not necessary to replace Tua's runtime, public API or
schema authoring pattern with Jecs. Qualify inference from Tua's existing
static schema constructors without forcing developers to cast or write the
same payload type twice.

Ordered heterogeneous component lists and contextual callback typing are
additional requirements, not established by a single-component generic test.

### 2.6 Analysis-only source transformation plugins

Newer luau-lsp versions have an experimental
[source transformation plugin system](https://github.com/JohnnyMorganz/luau-lsp/blob/main/src/Plugin/README.md)
with source-position remapping. The feature was introduced in
[luau-lsp 1.65.0](https://github.com/JohnnyMorganz/luau-lsp/discussions/1430).

At the time of this review, the migration agent's initial pin is **1.62.0**
(`cfa5c378c6370f0eca852910e6fbdf8e4d8921c6`) with Luau at
`54a2ea00831df4c791e6cfc896a98da75d1ae126`; do not assume the newer plugin API
exists there. Rechecking a newer pin is a candidate experiment only if
justified; do not silently change dependencies or invalidate existing evidence.

Analysis-only projections can be valuable when native hook timing does not
support a required contract, but the Tua analysis boundary prohibits running
project-authored code. Do not enable arbitrary project Lua/Luau plugins or
user-defined type-function evaluation to achieve parity. If projection is
necessary, prefer trusted Tua-owned code operating on the shared snapshot,
with exact source mappings, versioned inputs and no project code execution.
Evaluate the upstream source mapping design as a precedent; not as a
requirement to expose a user plugin system.

## 3. Recommended layered architecture

```mermaid
flowchart TD
    S[".tua / .luau source and overlays"] --> P[Shared project snapshot]
    A[Assets, configuration and modules] --> P
    P --> D[Tua domain facts]
    P --> U[Upstream Luau frontend]
    C[Generated LÖVE and Tua declarations] --> U
    D --> X[Trusted specialized type extensions]
    X --> U
    U --> Q[Shared semantic and editor queries]
    D --> Q
    Q --> E[Single Tua editor integration]
    D --> G[Game previews, diagnostics and tools]
    Q --> B[Target checks and Lua emission]
    B --> L[Stock LÖVE and LuaJIT]
```

Choose the simplest mechanism that preserves each feature:

| Level | Mechanism | Typical responsibility |
| --- | --- | --- |
| 1 | Upstream Luau | General inference, structural subtyping, narrowing, generics, packs, ordinary language diagnostics and navigation |
| 2 | Generated typed host/library declarations | Ordinary LÖVE, Scene3D, Vec2, Camera, Tween, Rot, pools and queues; generic payload and return relationships |
| 3 | Trusted domain extensions | Config-specific members, schema/payload types, ordered ECS callbacks, project-wide signals, shader/catalog/dialogue facts |
| 4 | Tua game tools and checks | Asset validation/metadata, game-domain diagnostics, previews, runtime inspector, debugger, profiler, packaging and target compatibility |

Avoid a second general checker or two competing editor diagnostic/completion
providers. Generic operations should flow through upstream Luau after the
specialized facts have been supplied. The shared analysis/core boundary must
serve CLI, LSP, API and MCP, not only VS Code.

### Mechanism selection

Prefer these paths in evidence-based order:

1. Standard Luau declarations, generics, literal types, overloads and
   built-in type operations if they preserve the existing authoring experience.
2. Native host definition registration and trusted magic inference/refinement/
   checking hooks for specific resolved Tua APIs.
3. Specialized type projection or generated declarations fed into the same
   Luau frontend before the relevant constraints are solved. Keep mapping to
   original source identities.
4. A narrowly scoped upstream extension or patch, only when the above cannot
   meet an important contract. Prefer upstream contribution where practical.
   Document the need, pin the revision, and test upgrade compatibility.

Keep Tua's existing domain fact extraction where useful. Do not wholesale
delete it, recreate all its capabilities in a fresh language-server layer, or
maintain the same general-purpose inference twice. Existing game-domain code
and tests are valuable implementation assets.

## 4. Proposed domain extensions

These names describe responsibilities, not prescribed new files or classes.
Audit existing Tua code for the simplest ownership and reuse.

| Domain | Specialization to preserve |
| --- | --- |
| ECS | Schema to payload type; single-component generics; heterogeneous query/system contextual callback types; module identity |
| Signals | Event names, declared/inferred payload packs, bidirectional listener/emitter facts, bus identity across files |
| Store | State shape, literal field-dependent watch callbacks |
| Save | Shape/schema composition, nested fields, literal unions, historical migration types and store binding |
| Sprite | Animation keys, marker and child-name contracts, specialized player/animation types |
| StateMachine | State union, generated event-call members, lifecycle callback context |
| Input | Control/pair names and selected return packs |
| BehaviorTree | Actor context through combinators, definitions and runner types |
| Audio | Cue, bus, scene, layer, effect and event identities |
| Shader | Actual GLSL-derived uniform names, dimensions and value types; inline and included sources |
| Localization | Catalog-derived keys, locale names, placeholders and precise return types |
| Dialogue | Typed context/actions/events/locals from imported schemas and authored assets |
| Readonly | Deep, erased read-only contract, preserving nested types and mutable aliases |

See the [complete parity checklist](luau-game-domain-parity.md) for every
individual feature and the related integration, tool and runtime gates.

### Example: ECS

The existing source is the contract; the following is ordinary Lua-compatible
call syntax with Luau compound assignment:

```lua
local Position = ECS.component("Position", {
  x = "number",
  y = "number",
})
local Health = ECS.component("Health", {
  hp = "number",
})
local world = ECS.world()

ECS.system(world, { Position, Health }, function(entity, position, health, dt)
  position.x += dt
  health.hp += 1
end)
```

Tua can derive the Position and Health schema facts. The result should be a
single Luau-consumable specialization for the callback's entity, position,
health, and dt parameters. Luau then performs ordinary field checking,
assignability, flow refinement, local inference and editor queries inside
the callback. Do not require redundant annotations or casts to recover types
already inferred by legacy Tua.

Use distinct Position and Health shapes to prove order; swapping two identical
record-shaped components is not a meaningful typing regression test.

## 5. Critical M1 feasibility work

The architecture decision must resolve more than return-type inference. At the
current Luau pin, the native magic infer hook participates in constraint
solving and receives the call and argument/result type packs. This does not
by itself prove that it can set expected types for every callback early enough
in constraint generation, or that dynamic derived members will be visible to
all IDE queries.

Run targeted, executable experiments through the actual shared analyzer
integration (not just a handwritten example declaration or completion-only
prototype). Reuse and extend the ongoing M1 fixtures and evidence where
available. Do not repeat completed baseline work.

- [ ] **M1-EXT-01:** Register a trusted native host magic function on a
  resolved Tua API and demonstrate a genuinely specialized return type used by
  upstream checking, hover and downstream inference. Use the exact pin's
  interfaces and solver; confirm alias/shadowing/dynamic fallbacks.
- [ ] **M1-EXT-02:** ECS component schema to payload type; get/add/remove/reader
  types, nullable narrowing, invalid fields and cross-module exported handles.
- [ ] **M1-EXT-03:** ECS heterogeneous query/system callback context. Prove
  parameter types inside the body, field completion, argument checking,
  correct order and exported/re-exported component identity. Determine whether
  native magic, generated specialized function signatures, earlier contextual
  constraints or source-backed projection is required. A late return-type hook
  alone is not success.
- [ ] **M1-EXT-04:** Bidirectional cross-module signal inference. Prove
  emitter-to-listener and declared/listener-to-emitter typing, conflicts,
  distinct buses with identical event strings, and updating payload types
  after an unsaved edit. Record whether this requires a bounded incremental
  domain fact phase before upstream contextual typing.
- [ ] **M1-EXT-05:** Configuration-derived members and key-dependent callbacks:
  at least one state machine/sprite specialization and Store watcher.
  Verify actual upstream checking and completion, not editor-added labels
  without type precision.
- [ ] **M1-EXT-06:** Shader/asset-derived signature and a LÖVE object contract,
  with invalid names/types rejected and source locations mapped correctly.
  Verify at least a representative LuaCATS or mixed Lua module interface.
- [ ] **M1-EXT-07:** Compare native hooks in the current shared core adapter,
  reuse of luau-lsp's platform extension pattern, and declaration/projection
  approaches. Choose the smallest maintainable integration that serves
  checking, emission, CLI, editor, API and MCP through the same semantic
  authority. Preserve the active agent's qualified work; do not make a
  TuaPlatform class or dependency upgrade mandatory merely because it is a
  precedent.
- [ ] **M1-EXT-08:** Prove cancellation, overlay revisions, stable source/binding
  identity, cache invalidation and bounded memory/CPU. Measure extension
  overhead on a matched ordinary Luau fixture and a domain-heavy fixture.
  Preserve snapshots and source-position mappings through transformed types.
- [ ] **M1-EXT-09:** Record the evidence-backed outcome and remaining
  implementation obligations in the existing ledger. Carry every supported
  game-domain contract into the appropriate M2–M8 acceptance gate.

Keep the original M1 target compatibility, lowering, formatter, provenance,
type-only import and native LÖVE gates intact. A promising hook is not evidence
that the overall migration is qualified.

## 6. Correctness, editor performance and ownership guardrails

- Ordinary code and non-domain edits should use upstream Luau inference without
  running an entire legacy inference pass first.
- Incrementally extract and invalidate domain facts by resolved API, source
  revision, declaration and dependency. Editing a local game expression
  should not trigger a complete ECS, signal, shader and asset rescan.
- Binding identity, not raw function spelling, identifies special APIs.
  Honor local replacements, explicit imports, feature gates and legitimate
  dynamic fallbacks.
- If a domain relationship must be discovered after ordinary inference,
  define a bounded and coherent incremental refinement/projection strategy;
  do not introduce unbounded whole-project re-analysis or competing solvers.
- Native hooks are trusted Tua development-tool code, not execution of game
  code. Do not expose raw Luau type pointers across unsupported ownership
  boundaries; keep results, lifetimes, cancellation and failure handling
  within the pinned adapter.
- If analysis-only source projections are necessary, use a single snapshot,
  validate source-backed edits and preserve original locations for diagnostics,
  hover, navigation, rename and formatting. Do not change runtime semantics
  or accidentally erase/create module loads.
- Test real checker results, inferred callback bodies, completion, signature
  help, hover, navigation and diagnostics. Completion-only improvements or
  broad any fallbacks do not meet parity.
- Compare the legacy Tua baseline, matching standalone upstream Luau
  language/editor tooling, and the Luau-backed Tua candidate. Measure cold,
  warm, post-edit, incomplete-source and contended performance plus actual
  visible editor timing and long-session memory. Retain all original
  verification budgets; upstream comparison measures additional Tua
  integration overhead rather than relaxing existing gates.
- Preserve the distinction between static project analysis and sampled live
  game state. Keep expensive game previews and asset work off the critical
  language editing path without sacrificing diagnostics or freshness.
- Document and test narrowly scoped upstream changes, if needed, to minimize
  ongoing maintenance and support a predictable dependency update process.

## 7. Decision criteria

The migration remains worthwhile if the replacement can preserve the
annotation-free game-domain experience with a small host semantic integration
on top of a single upstream engine. A special-case Tua type rule for a
specific game API is acceptable; recreating ordinary generic inference,
subtyping, module semantics, or a competing full semantic engine is not.

A go decision requires actual evidence that the hardest inference contracts
(ECS contextual callbacks and bidirectional Signals in particular) can be
integrated into normal Luau analysis. Qualify remaining features in their
planned milestones. If native hooks alone are insufficient, investigate
source-backed type projection or the smallest earlier constraint extension.
Do not declare the goal impossible based solely on failure of one mechanism,
and do not count cosmetic editor assistance as equivalent typing.

The desired result is one Luau-powered editor with Tua's game environment
intelligence, not two general-purpose language implementations.

## 8. Instruction for the ongoing migration agent

Read this document and the complete game-domain parity checklist as supplemental
acceptance requirements for the existing migration. Integrate the numbered
M1 extension tests into the current ledger/architecture decision, reusing
existing experiments. Continue on the user's currently selected migration
branch without restarting completed work.

The user explicitly welcomes trusted specialized Tua inference hooks and
domain type extensions within Luau. Preserve the current authoring API and
annotation-free experience wherever supported. Prefer upstream extension
points and generated definitions, use the smallest qualified extension
mechanism, and retain only the needed game-domain intelligence. Do not force
magic into ordinary APIs or reconstruct a general type engine.

Preserve original LÖVE/LuaJIT compatibility, all execution gates and Git
requirements: coherent tested commits using git commit --no-gpg-sign, no
co-author or attribution trailers, no history rewriting, push, tag or
publication.
