# Tua on Luau: migration and LÖVE compatibility plan

**Status:** proposal, not implemented. **Baseline:** `experiment/scene3d`,
`aad0d1d8` (2026-12-11). No change to the current language contract is implied.
This is a decision-gated migration, not a commitment to replace working tooling
before the alternative is qualified. The companion [execution prompt](luau-migration-prompt.md)
authorizes the complete M0–M8 sequence when invoked. Candidates and estimates
below are hypotheses, not verified dependency integrations or release promises.
See [architecture](../../docs/architecture.md), [language](../../docs/language.md),
[configuration](../../docs/configuration.md), and
[formatter](../../docs/formatter.md) for the current implementation.

## 1. Product decision

**Tua is a Luau-powered game development toolkit for standard LÖVE. Write Luau,
build Lua, run LÖVE.** Keep the Tua name, `.tua` default extension, project file,
CLI, editor experience, game runtimes, and plain Lua escape hatch. Accept `.luau`
as a peer typed source extension in a Tua project. Both use identical grammar,
semantics, target, diagnostics, and emission. Continue to consume `.lua` as
ordinary Lua without transforming it. Keep `.tdialogue` and GLSL as separate
asset languages, not variations of Luau.

### Non-negotiable contracts

- Upstream Luau is the authority for general typed-language semantics. No new
  keywords, custom class grammar, parallel generic solver, or extension-specific
  type system. Tua adds host APIs and target restrictions, not grammar.
- Preserve the `love11-luajit` target, test on unmodified LÖVE 11.5 and the
  currently supported host matrix. Emit readable Lua 5.1-compatible `.lua` for
  authored typed sources; ordinary Lua assets remain unchanged (including
  intentional LuaJIT syntax). Do not ship a Luau VM, Roblox runtime, custom LÖVE
  binary, or native analyzer dependency in a packaged game.
- Keep game helpers optional and preserve existing explicit Lua imports,
  lexical shadowing, runtime replacement and transitive inclusion rules.
- Preserve runtime behavior, module singleton identity, source maps, debugging,
  profiling, hot reload, diagnostics and editor overlay freshness. An unsupported
  construct must be diagnosed, never silently compiled into different behavior.
- Success means a supported static target contract plus runtime qualification,
  not a proof that arbitrary dynamic Lua, native modules or game logic cannot fail.
- No automatic network installation or execution of project-authored code for
  analysis, including user-defined Luau type functions. Keep API/MCP local,
  read-only, capability-gated and workspace-confined. Explicitly invoked
  CLI build, check, test, run and asset/package pipeline commands retain their
  documented execution behavior at the CLI boundary, not inside analysis.
- Syntax acceptance, type checking and target compatibility are distinct.
  `--!nocheck`, diagnostic severity configuration, inline ignores and
  `--emit-on-error` must not bypass target-invalid source or invalid generated
  output. The last option may retain its documented development use for
  ordinary type errors only when binding, lowering and target validity hold.
  Packaging must require a valid build.
- No indefinite dual language implementation. Legacy support is a bounded
  transition with an explicit retirement gate; keep the legacy branch and a
  pinned legacy migration tool/release available for rollback and conversion.
  Preparing the final local branch does not require publishing an intermediate
  preview or waiting for a future public deprecation period.

## 2. Dependency strategy and decisions to prove

| Layer | Candidate | Decision |
| --- | --- | --- |
| Syntax and type analysis | [Luau](https://github.com/luau-lang/luau) | Pin an exact upstream revision, use its compiler diagnostics and analysis |
| IDE language features | [luau-lsp](https://github.com/JohnnyMorganz/luau-lsp) | Evaluate reuse of its implementation, not a second independent semantic authority |
| Syntax lowering | [Darklua](https://github.com/seaofvoices/darklua) | Evaluate the Rust library in memory before writing new lowering |
| Lossless syntax | [Full Moon](https://github.com/Kampfkarren/full-moon) | Retain initially for source spans, structural domain analysis and output validation |
| Formatting | [StyLua](https://github.com/JohnnyMorganz/StyLua) | Use upstream library if it passes existing style, correctness and stability gates |
| Target runtime | LuaJIT / LÖVE | Unchanged |
| Game facts and build | Tua | Retain core ownership and existing CLI/LSP boundaries |

Initial dependency candidates, not a new lockfile: Darklua 0.19.0 (library name
`darklua_core`), StyLua 2.6.0 (`stylua_lib`), Full Moon 3.0.0 (already used by
Tua). Pin a Luau revision compatible with the selected luau-lsp revision; record
its feature flags, ABI, supported grammar and licenses. Verify dependency
resolution rather than assuming these versions interoperate. Record upstream
commit, release/tag, source digest, enabled features, toolchain requirements,
license, acquisition path and reproducibility procedure in a dependency
manifest. Audit development-tool redistribution (including StyLua's MPL-2.0
and any modified sources) separately from game-runtime notices. Verify
`cargo build --release --locked`, platform linking, and offline rebuild with
a prepared dependency cache. No downloads during normal installation or
analysis; dependency acquisition during development is explicit and authorized.
Darklua has a [documented in-memory API](https://docs.rs/darklua/0.19.0/darklua_core/) and
configurable transformations. Its generator options and provenance limitations
are described [here](https://darklua.com/docs/generators/). The Luau LSP
[client guide](https://github.com/JohnnyMorganz/luau-lsp/blob/main/editors/README.md)
documents custom global definitions and warns their syntax is unstable. This
requires pinned versions and generator tests, not handwritten definitions
assumed valid forever. Luau's [compatibility matrix](https://luau.org/compatibility/)
and [C API](https://luau.org/api/) explain why adopting its VM is out of scope.

### Architectural spike: choose one analyzer integration

Preferred production design: a small native C++ adapter over pinned upstream
Luau analysis and reusable luau-lsp facilities, exposed to Rust through a
versioned, narrow, owned-data boundary. Compare an in-process C ABI and a
bundled persistent worker process. For a spike only, use upstream `luau-lsp`
standard platform and `luau-analyze` to establish feasibility quickly. Do not
ship a CLI that simply shells out to `luau-analyze` per file or a VS Code
extension that starts a competing independent LSP for the same document.

| Option | Benefit | Risk / decision gate |
| --- | --- | --- |
| Native adapter in-process | Shared snapshot inputs, no IPC serialization | C++ build/link on all platforms, cancellation, memory ownership and crash isolation |
| Persistent local worker | Isolation, restart and bounded work, reusable resolver/frontend | IPC cost, version synchronization, release bundle and process lifecycle |
| Proxy upstream luau-lsp | Fast first editor prototype | Does not expose all typed identities and facts needed by build, MCP or previews; virtual URI and resolver issues |

Choose the simplest option that proves: custom host definitions, `.tua` and
`.luau` identities, mixed Lua module interfaces, overlay-aware resolution,
diagnostics, type queries, completion/hover/navigation, and reliable cancellation.
Include the upstream compiler/parser's non-type semantic checks (for example,
invalid const assignment, break/continue scope and declaration legality)
before erasing syntax. Check that built-in library signatures, globals and
type functions are controllable before the frontend sees project source.
If upstream APIs do not support the target environment without a large semantic
fork, stop and reassess. Prefer upstream contributions to permanent forks.
An LSP-only prototype is not evidence that shared core analysis is replaced.

The production adapter must expose a minimal vertical slice before M2/M3 use
it: parse/validate, resolve a module against the snapshot, query a binding and
its type, return diagnostics and distinguish value vs type usage. Establish a
contract test for these facts; build/IDE/domain consumers then extend that
contract in M4 rather than growing provisional independent resolvers. The
proof must include the actual shared core call path, not merely comparing
CLI output to an unrelated LSP running against disk.

### Analysis-time execution boundary

Luau supports [user-defined type functions](https://luau.org/types/type-functions/)
evaluated during analysis in a compile-time interpreter. This is not equivalent
to erasing all type syntax and is incompatible with Tua's existing non-executing
analysis contract. Initially disallow user-defined type functions through the
pinned upstream feature controls and/or a syntax-backed preflight that runs
before any analyzer can evaluate them. Apply to every discovered source,
overlay, declaration file, generated interface and transitively reachable
module, including malformed edits and requests other than check/build.
Built-in type operations can remain supported if they do not run user code.
Analysis-time evaluation is not enabled merely by linking a Luau VM for
upstream development tooling. Verify the restriction, bounded analysis,
cancellation and no host callbacks to filesystem/process/network/runtime
libraries with inert fixtures. If the restriction cannot be enforced in the
chosen integration, it is an M1 blocker. Generated games never need this VM.

## 3. Target architecture

```mermaid
flowchart TD
  Input[Project config, source, overlays, asset catalog] --> Host[AnalysisHost and snapshot]
  Host --> Sem[Luau semantic adapter]
  Host --> Syntax[Source-backed syntax facts]
  Catalog[Generated LÖVE and Tua definitions] --> Sem
  Sem --> Facts[Shared typed facts and domain queries]
  Syntax --> Facts
  Facts --> Check[Target diagnostics and resolved dependencies]
  Facts --> IDE[CLI API, LSP, MCP queries]
  Check --> Transform[Source-backed host transformations]
  Transform --> Dark[Qualified lowering backend]
  Dark --> Map[LuaEmission and composed provenance]
  Map --> Validate[Lua 5.1 validation]
  Validate --> Build[CLI output and assets]
  Build --> Love[Stock LÖVE / LuaJIT]
  Host --> Format[Upstream StyLua]
```

### Ownership by existing repository boundary

| Location | Work |
| --- | --- |
| `crates/tua-core/src/analysis`, `vfs`, `project_model`, `module_graph`, `module_path_index.rs` | One revisioned project snapshot, source classification, canonical resolver and adapter inputs; retain immutable public snapshot APIs |
| `parser`, `hir`, `scope`, `semantic*`, `types`, `check`, `type_database`, `narrowing.rs`, `classes` | Inventory consumers; replace general inference, binding and type checking with upstream facts; retain structural syntax and domain facts only where needed |
| `love_api*.rs`, `love_callback.rs`, `love_conf.rs`, `builtin_module.rs`, `bundled_runtime.rs` | Generate target definitions and runtime manifest; preserve API ownership, documentation and opt-in helper selection |
| `asset`, `shader_validation`, `ecs`, `behavior_tree`, `dialogue`, `signal.rs`, `store.rs`, `state_machine.rs`, `sprite.rs`, `inspector.rs` | Adapt to upstream resolved identities, spans and types; never infer an independent general-purpose type |
| `emit`, `emit/lowering`, `LuaEmission` | Host transforms, Darklua adapter, mapping composition, final validation; remove old syntax lowering only after parity |
| `formatter`, `vendor/tua-stylua`, `vendor/tua-full-moon` | Upstream formatting evaluation; remove forks only when their remaining consumers and regression contracts are migrated |
| `tua-cli/src/build`, `check`, `source`, `source_map`, `traceback`, `watch`, `package`, `testing`, `api.rs` | Orchestrate core results, preserve output atomicity, commands, maps and filesystem boundaries |
| `tua-lsp/src/server` | Transport, version checks, synchronization, cancellation and query adaptation, not independent analysis |
| `editors/vscode` | Language registration, scoped activation, command routing, standard IDE plus Tua views; single diagnostic owner |
| `config/schema.json`, docs, examples, model cards | Generate config and API contracts from sources; migrate tutorials and test fixtures; release compatibility |

Keep `AnalysisHost` and `AnalysisSnapshot` as the public project interfaces.
An internal semantic adapter should receive immutable source IDs, revision,
canonical module paths, overlays, target declarations and resolver inputs.
Return owned diagnostic spans, opaque stable symbol IDs (or revision-scoped IDs
with stable source anchors), type displays/handles, declaration/reference
locations, call and member facts, and query results. Do not expose C++ pointers,
upstream AST lifetimes or Rust FFI details to LSP, CLI or game domains. Explicitly
represent unavailable/unknown facts; do not fall back to the old Tua solver on
an individual Luau query. All clients consume the same revision and target
configuration; stale/cancelled results cannot publish. Cache per-file and
dependency surfaces by input revision, analyzer/version and catalog identity;
measure actual invalidation, do not assume upstream caching solves it.
Track the lifecycle of native arenas/snapshots and cap concurrent and retained
revisions; do not mix a new resolver with an old native type graph. Keep native
ownership, destruction, thread affinity, error/exception conversion and
cancellation within a narrow adapter. Exceptions must not unwind across an
FFI boundary. If using a worker, validate the protocol version and bounded
message sizes, bind replies to request and snapshot, distinguish timeout/crash
from source diagnostics and make restart/replay deterministic. It must not
have a second filesystem resolver or expose host/runtime execution facilities. Include
engine revision, semantic options, codegen/formatter profile, declaration and
runtime manifest hashes in persistent cache keys where relevant. Invalidate
build/watch caches on language-mode changes, adapter/dependency upgrades,
generated definitions and asset changes; never reuse previous legacy results
as Luau results. Preserve build ownership and stale-result protections.

## 4. Source files, configuration and module model

- Use a durable project language marker: `language = "luau"` is the proposed
  selector and migration stamp. Engine selection is project-wide, not per
  extension or per request. During the dual-engine experiment, absent marker
  means legacy Tua; `language = "luau"` opts in explicitly. Do not use source
  heuristics to decide mode: syntax accepted by both can have different
  inference or runtime behavior. New project templates created after cutover
  write the marker automatically. Converted projects set it only after
  migration is verified. After legacy retirement, remove the legacy engine
  and mode, but retain the marker: implicit/explicit legacy configs receive
  a clear migration-required diagnostic and no automatic reinterpretation of
  their typed sources. Allow users to explicitly adopt Luau after verification.
  For configless typed inputs, explicitly selecting a Luau operation is an
  adoption decision: e.g. an explicit .luau path to a Tua CLI command, or an
  explicit Luau input option for a loose .tua file. Never assume that a loose
  .tua file with no mode is migrated. Apply the same policy to stdin, editor
  snippets and API/MCP; mode overrides must not silently switch a configured
  legacy project. Ordinary Lua-only projects/formatting do not require the
  migration marker.
- Audit the existing `extension` setting and editor glob associations. Support
  custom typed extensions only through the same Luau frontend and unambiguous
  classification, or provide a documented migration. Projects formerly
  compiling typed `.lua` must migrate those specific sources to a typed
  extension at cutover. Preserve ordinary `.lua` as passthrough in Luau mode;
  reject configuration that classifies an ordinary .lua as a typed input
  rather than silently erasing annotations or reclassifying existing Lua.
- `.tua` and `.luau` share typed-source discovery, tests, asset scanning, watch,
  formatter, diagnostics, API/MCP, output maps and editor features. Keep
  `main = "main.tua"` default; allow explicit `main.luau`. Normalize extensions
  centrally, including configured roots, exclusions, generated sources and tests.
  Regression-test equivalent source under either extension in otherwise
  identical project fixtures: same Lua code, diagnostic kinds/ranges, inferred
  types, runtime dependency set, formatting and behavior (allow original
  source names/URIs and provenance metadata to differ).
- Map each typed source to its corresponding `.lua` relative to its configured
  root. Detect output collisions among `.tua`, `.luau`, plain `.lua`, generated
  modules, helper modules, map sidecars and asset outputs before emitting.
  Include case-folding/path aliases, symlinks, multiple roots, `init` modules,
  mirrored `main` output plus the existing root `main.lua` alias and `conf`
  entrypoints. Report conflicting source paths. No last-writer-wins precedence.
  Preserve intentional existing helper overrides. In-place builds need special
  care: recognized, unchanged owned outputs are not new authored inputs;
  unowned or modified output files must not be overwritten or cleaned up.
  Preserve ownership/manifest/digest behavior and exclude generated output from
  source discovery where required. Test clean, incremental and failed builds,
  same-directory output, file renames and classification changes.
- Define static require resolution in one project-model service. Support portable
  Luau relative imports (`require("./player")`, parent paths only within allowed
  roots) and existing LÖVE dotted module names (`require("systems.player")`)
  if they can be resolved unambiguously. Explicitly preserve the current
  traversal/confinement policy; parent-relative paths are a target design
  decision, not permission to search outside configured roots. Canonicalize
  statically resolved typed requires to the existing Lua runtime key so a
  known module is not loaded twice. Resolve aliases through the project, not
  ambient filesystem paths. Module identity includes the actual Lua
  `package.loaded` key, not merely a normalized filename. Test init modules,
  cycles, case, shadowed `require`, dynamic require, optional dependencies and
  native modules. Plain Lua is not rewritten: qualify identity across mixed
  callers using their existing keys. If incompatible spellings are statically
  known, diagnose the conflict and suggest a consistent key; do not install
  a global require hook or claim singleton guarantees for arbitrary dynamic
  names. Runtime `package.path`, LÖVE virtual filesystem and thread-local
  module caches must be accounted for.
- Ordinary Lua module import strings and files remain untouched. Use upstream
  analysis for the Lua-compatible subset where possible, with original source
  identity, and source-backed interface projections for LuaJIT-only syntax and
  LuaCATS metadata. Preserve the documented declaration subset, known returned
  records/functions, constructor/receiver types, overloads, callback signatures,
  navigation, hover and ordinary Lua lint/editor behavior. Preserve
  `type_libraries` declaration/runtime prefix mappings. Do not feed arbitrary
  LuaJIT syntax to the Luau parser as though it were typed source or implement
  general type solving in a stub generator. Unknown dynamic shapes are explicit
  `any`/unknown according to policy, with no fabricated exports; dropping known
  baseline facts to `any` solely to pass is a regression. Test both directions
  of Lua/typed interop, including Lua calling typed modules and emitted LuaCATS.
- `.d.luau` and other explicitly configured definition-only resources are
  analysis inputs and never packaged. Audit existing `.d.tua` declarations,
  type re-exports and custom-prefix LuaCATS libraries. Establish declaration
  syntax, module identity/visibility and precedence with the selected analyzer,
  not filename assumptions. Duplicate/conflicting definitions get diagnostics.
  A runtime reference to an analysis-only module must be rejected or resolved
  to an actual runtime module. Declaration-only files and host definitions
  must not be emitted as placeholder executable files just to satisfy require.
- Asset generators and other tools that currently generate `.tua` or
  `.d.tua` require an explicit migration: update the generator and regenerate
  from original inputs, retaining its output/license/cache contracts. Do not
  hand-edit generated files or let an obsolete generator reintroduce legacy
  syntax after a successful conversion.
- `.luaurc` support: resolve alias and check-mode configuration through the
  shared module model. Honor supported upstream settings within configured
  roots; Tua's project target, language marker and workspace restrictions
  cannot be overridden by a .luaurc. Define explicit precedence for each
  overlapping setting, report ambiguous/unsupported conflicting settings,
  and use the same effective configuration for CLI, editor and lowering. Source `--!strict`, `--!nonstrict`, `--!nocheck` are upstream
  semantics, but target validity and output validation cannot be disabled by
  `--!nocheck`. Use upstream binding facts or an appropriate syntax-backed
  preflight for target checks even when ordinary inference is disabled. If a
  target-critical fact is missing, fail closed on that construct, not on all
  ordinary dynamic Lua. Select the documented default after measuring migration
  noise; recommend strict for new templates while allowing gradual existing
  projects.
- In VS Code register `.tua` as Tua with Luau-compatible grammar. Provide `.luau`
  support scoped to an active Tua project (explicit workspace association or
  selector if VS Code cannot express the scope automatically). Do not globally
  claim `.luau` or disable a user's other extension. Document conflict resolution
  and multi-root behavior. URI mappings, file renames and edits always return
  original paths, never virtual analyzer filenames.

## 5. Runtime and host definition contract

The standard Luau type environment is not the LuaJIT environment. Build a
versioned target manifest recording each global/member, type signature, runtime
availability, feature flag, origin, docs and inclusion policy. Generate Luau
definitions from existing catalogs and helper contracts, including LÖVE objects,
methods, inheritance, overloads, constants, callbacks and return packs; Vec2 and
Scene3D annotation types; game modules; supported Lua standard functions; and
third-party definitions. Keep one catalog source of truth. Add generator drift
checks and compare actual runtime interfaces on supported hosts. Determine how
upstream builtins can be replaced or restricted in the integration spike; if
unavailable, target diagnostics must catch incompatible uses by resolved
identity, including aliases. Do not pretend declaration files automatically
remove upstream builtin types. Model globals as host definitions, not new syntax.
Test difficult existing APIs early: Lua userdata/inheritance and method
overloads, multiple return values, metatable operators on Vec2, generic stores
and ECS/component inference, callback registration and configuration-gated
globals. Map each contract to upstream-supported declaration constructs,
including per-module docs/source navigation, and prove it at a usage site.
If precision requires unsupported upstream facilities, record the actual
limitation and find a supported representation; do not silently weaken an
entire catalog to any or add Tua-specific typing rules.

### Compatibility classification

| Capability | Initial policy | Required qualification |
| --- | --- | --- |
| Type aliases (including exported types), casts, generics, type packs | Erase | Both analyzer and emitted syntax pass; no new runtime imports for erased types |
| Runtime export syntax (if present at the chosen Luau pin) | Unsupported unless qualified | Distinguish value exports from erased type exports; module identity, data mutability and require semantics |
| Compound assignments, if expressions, interpolation, continue, number literals | Darklua | Evaluation order, single evaluation, false/nil branches, loops and escapes |
| Floor division | Conditional support | Negative values, zero, metamethod semantics; reject cases without equivalent behavior |
| `const`, conditional bindings and newer Luau syntax | Support only qualified forms at the pinned revision | Upstream legality checks, scope/capture, assignment restrictions and evaluation order; lowering must preserve behavior |
| User-defined type functions | Unsupported under the non-executing analysis contract | Reject before any semantic evaluation, including generated/overlay modules; see analysis-time execution boundary |
| Runtime `typeof` and Luau-specific metamethods | Conditional or unsupported | Distinguish erased type-level `typeof` from runtime invocation; qualify host object/type behavior |
| Generalized iteration and `__iter` | Initially require explicit `pairs`/`ipairs` or standard iterator triples | Only enable later if order, metamethod and mutation behavior are qualified |
| Luau-only library calls (`table.find`, `table.clone`, `table.clear`, `math.clamp`, `math.round`, `string.split`) | Initially reject unless existing equivalent or qualified helper | Test errors, holes, metatables, identity, floating point, shadowing and aliases |
| `table.create` | Conditional helper, document allocation distinction | Logical results, bounds and defaults; do not promise equivalent allocation |
| `table.freeze`/`isfrozen`, native vectors, `buffer`, native code attributes | Initially unsupported; no no-op substitutes | Explicit semantics and target implementation before enabling |
| `utf8`, `bit32`, `table.unpack`, `string.pack` | Availability per target, not blanket yes/no | Host probe and compatibility tests; preserve LuaJIT `bit` separately |
| LuaJIT FFI, native modules, debug, io, os, package | Preserve where host exposes them | Host-specific definitions and platform restrictions; conservative dynamic types |
| Roblox objects/services, Roblox require mode | Unsupported | Actionable target diagnostic; no fake Roblox globals |
| Luau features added after pinned revision | Not guaranteed | Parser/analyzer/Darklua/StyLua matrix, explicit support decision |

A manifest entry is classified as native, lowered, helper-backed, analysis-only,
unsupported, or target-dependent. Keep representative supported and rejected
fixtures in the repository, including which conditions make support possible. Pin the exact
authoring grammar and distinguish upstream language errors from limitations of
the LuaJIT target or tool dependencies. At cutover, every feature family of the
pinned language and every advertised host API must have a final classification;
provisional conditional/unsupported rows must become qualified support with
fixtures or documented, diagnosed exclusions. New upstream versions repeat this
matrix before adoption. Neither a successful upstream analysis nor successful
Lua 5.1 parsing alone establishes equivalent runtime behavior.

Keep helpers local or in a dedicated bundled runtime module where feasible;
do not mutate the user's global `table`, `math`, or `string` as a default strategy.
For aliases or computed access that cannot be resolved, either provide a real
compatible environment or reject/document the unsupported dynamic pattern.
Do not claim static certainty for dynamic code. Define resolved uses broadly
enough to include taking functions as values, first-class aliases, colon calls,
table indexing, and assignment to a global, not just direct call sites. Keep
helper injection hygienic and opt-in, with explicit runtime imports/shadowing
and disabled domains honored.

### Diagnostic policy and public rule migration

Maintain separate syntax/front-end, analyzer type, target, Tua lint/domain and
tool/infrastructure diagnostic origins. Upstream Luau type/lint differences
are expected; catalog every existing documented TL rule, inline ignore,
configuration switch, severity mapping and public diagnostic consumer. Retain
domain, Lua/LuaJIT and target rules; map equivalent upstream lint/type rules
or document intentional retirement and migration. Deduplicate equivalent
diagnostics by identity/range rather than suppressing whole classes of errors.
Preserve CLI check versus lint semantics, exit codes, --deny-warnings, error
locations and quick-fix applicability. Target-invalid output and tool failures
are never severity-downgraded into a successful production build. Validate
legacy ignore syntax and config warnings in both CLI and editor, including
unknown/mismatched IDs and intentional upstream changes. Do not reimplement
legacy type semantics solely to preserve an old diagnostic code.

### Runtime parity

Runtime tests should cover coroutine yields, metamethod dispatch,
varargs/multiple returns, deterministic random seeds, sparse tables and
LuaJIT numerical behavior. Qualify differences that survive erasure, not just
new syntax: mixed table-constructor evaluation order, table length/metamethods,
arithmetic and string coercion, multi-return adjustment, tail calls,
numeric limits, error behavior and local/upvalue/register limits after
temporary generation. Tua deliberately targets Lua 5.1/LuaJIT runtime
semantics where the runtimes differ; document those differences. Only compare
against native Luau as an oracle for the declared portable subset; compare
ordinary Lua behavior and existing games against their legacy Lua outputs
under the same host. Runtime tests should not require different VMs to
produce identical non-contractual random sequences or stack text. Test LÖVE callbacks,
thread/channel use, filesystem and save paths, asset constructors, graphics,
audio, physics and shaders under the actual host. Preserve existing API
replacement rules (explicit local imports and lexical shadowing).

## 6. Compiler and source provenance

Evaluate Darklua through its Rust API using only immutable input strings and
in-memory resources. It is a general transformation tool, not a complete
LuaJIT target emulator. Start with this proposed rule list; ordering must be
tested rather than assumed ([rules reference](https://darklua.com/docs/rules-reference/)):

```json
{
  "generator": "retain_lines",
  "rules": [
    "remove_types",
    "remove_attribute",
    "remove_compound_assignment",
    "remove_continue",
    "remove_floor_division",
    "remove_if_expression",
    "remove_interpolated_string",
    "convert_luau_number"
  ]
}
```

The candidate rule profile is not the compatibility manifest; only run a
transformation after the relevant semantic/target check passes (including
numeric floor division vs overloads and meaningful attributes). Add rules for
newer qualified syntax, such as const lowering, only after testing support.
Use an explicit rule configuration from the pinned library; Darklua's
[default rules](https://darklua.com/docs/config/) are not a safe assumed
production transpile profile. Its [loader selection](https://darklua.com/docs/content-loaders/)
is extension-based: explicitly select the Luau parser for both typed
extensions or use in-memory virtual .luau inputs mapped to original IDs.
Test that a .tua file is transformed rather than silently copied, and that
plain Lua assets never enter this transform path. Do not remove
runtime-significant attributes without first checking target support. No
minification, comment stripping, dead code removal, unsafe optimization,
bundling or require rewriting by default. Preserve per-module output and comments. Tua's
resolver owns require rewriting; use Darklua's rule only if it can consume the
same canonical decisions. Do not allow Darklua to discover files independently
of the project model. Validate transformed typed files using full Lua 5.1
parsing; run LuaJIT compilation and execution tests separately. Existing plain
Lua assets are copied, not forced through a Luau parser.

Proposed lowering sequence: (1) exact snapshot input and valid analysis;
(2) target validation and resolved runtime use graph; (3) source-backed host
operations for helper imports, asset conveniences and canonical require keys;
(4) Darklua transformations; (5) optional output styling if provenance survives;
(6) compose provenance into existing `LuaEmission`; (7) final Lua validation;
(8) CLI publishes validated output and maps using the existing atomic file
writes and ownership manifest; preflight collisions/target validation across
the output inventory before committing a new successful build. Do not advertise
a project-wide filesystem transaction unless implemented and tested. Invalid
or failed builds must not publish a successful manifest/cache, overwrite user
assets or launch a partial game; document what happens to last-known-good
outputs. Hot reload accepts only a coherent successful result. Host operations
must not conflict with Darklua transformations on the same syntax; compose
origins when successive stages intentionally transform the same region. Reuse existing
`LoweringOperation` validation or replace it with a demonstrably equivalent
source-range mechanism. Keep generated prelude/runtime origin distinct from
user code.

### Hard gate: source maps and readability

Darklua's `retain_lines` attempts line retention; it does not establish exact
source maps for expanded constructs. The readable generator discards comments
and line retention. Evaluate mapped transformations with token/AST origin data,
including generated statements, deleted types and relocated declarations.
Compose mappings across host transforms, Darklua and any formatting pass. Never
infer origins by searching generated text for matching helper names or guessing
line offsets. If the library cannot expose reliable mappings, propose a narrow
upstream mapping contribution; otherwise keep Tua's proven source-backed emitter
for the Luau target until evidence supports replacement. This is a permitted
fallback for syntax lowering, not permission to maintain another type checker.

Tests: preserve the precision of the current `LuaLineProvenance`, Tua
`*.lua.map.json` and standard v3 `*.lua.map` contracts. Assert exact known source
anchors and ranges where the consumer supplies that precision; a Lua runtime
line-only frame cannot uniquely identify every expression on a multi-statement
line. Prefer explicit generated/unmapped regions to invented origins.
Qualify runtime errors, compiler diagnostics, stack frames, breakpoint
binding/hit, stepping where supported, multiline calls, generated helper
frames, repeated statements, comments, Unicode/CRLF, `continue` and nested
expressions. Preserve optional emitted LuaCATS annotations (`[emit]` behavior)
through a separate typed-facts projection, not by reconstructing source types
from erased code. Qualify profiler stack attribution, presentation time and
heatmap; validate source maps independently of a line-retention generator.

## 7. Formatter and parser consolidation

Prefer upstream StyLua in-process with explicit `Luau` syntax for both typed
extensions and `LuaJIT` for plain Lua. If upstream cannot meet a required
formatting contract, qualify and document the smallest retained adapter/patch;
do not silently change defaults or require two semantic formatters. Preserve Tua's existing two-space,
100-column, double-preferred defaults and supported config precedence. Audit the
fork beyond grammar: one statement per line, multi-action blocks, table fields,
comment behavior, blank lines, final newline, incomplete syntax, range/on-type
formatting and the `.tdialogue` path. Upstream
[StyLua options](https://github.com/JohnnyMorganz/StyLua) are not a guarantee of
all custom layout policies. Compare existing fixture output and AST equivalence;
separate intended style changes from behavior or source-map changes. If a policy
cannot be configured, decide whether to relax it, upstream it, or retain a
minimal adapter without inventing an editor-only formatter.

Keep `full_moon` for lossless syntax and Lua 5.1 validation while migration is
ongoing. It may also be a transitive dependency of StyLua and Darklua; inspect
`cargo tree -d` and feature unification. Upstream Luau is authoritative for
accepted syntax and types; if Full Moon or StyLua lags the pinned grammar,
report adapter limitations explicitly, not a contradictory semantic verdict.
Defer removing direct Full Moon use until all syntax/domain/provenance consumers
have a better replacement. Delete `vendor/tua-stylua` and `vendor/tua-full-moon`
only after legacy retention, dialogue formatting, release license notices and
regression tests no longer require them.

## 8. Language migration inventory and conversion

The existing parser deliberately rejects some Luau constructs, while accepting
Tua-only constructs. Turning on the Luau grammar is insufficient: migration
must preserve both authoring contracts and emitted behavior.

| Legacy construct or contract | Migration | Automation policy |
| --- | --- | --- |
| Postfix arrays T[] and tuple annotations | Luau table types and type packs | Syntax-aware conversion, distinguish returns from table values |
| Optional fields and parameters | Nilable field/argument types | Preserve absent vs nil runtime behavior; verify call arity |
| Erased enum declarations | Literal union or typed constant table as appropriate | Inspect value usage; never introduce runtime enum objects accidentally |
| Classes, constructors, fields, implicit self | Typed table/metatable modules or composition | Assisted migration; preserve per-instance defaults, identity and initialization order |
| Inheritance, super, override, final | Explicit metatable or composition design | Manual review; preserve dispatch and constructor chaining |
| Protocols, Self and custom generic bounds | Structural Luau types and supported generic forms | Validate constraints and recursive definitions with analyzer |
| Default arguments | Explicit function-body default handling | Preserve nil-versus-false handling and evaluation timing |
| Runtime is checks | Native type/typeof tests or explicit domain guard functions | Preserve runtime predicate, not just checker refinement |
| Static runtime imports | Standard Luau require and canonical module paths | Preserve execution order, singleton keys and dynamic require behavior |
| Type-only imports, declaration modules, type re-exports | Qualified Luau type-only mechanism if supported, exported type references or explicitly shared declarations | Never introduce execution, missing runtime files or cycles; see type-only migration gate |
| Built-in helpers and assets | Host definitions, ordinary calls | Retain behavior, lexical scope and optional runtime inclusion |
| Custom annotations and LuaDoc | Standard Luau types or declaration interfaces; Tua domain metadata remains comments | Classify each tag, retain documentation and domain meaning |
| Typed test DSL and dialogue actions | Luau source in typed tests and expressions | Preserve harness, separate dialogue grammar and source spans |

### Type-only migration gate

Current Tua `import type` is erased and may point to a declaration-only
`.d.tua` module or a module with runtime side effects. Standard Luau exported
types are commonly referenced through a local require binding (see
[Luau syntax](https://luau.org/syntax/)); a runtime `local M = require(...)`
does not become erasable merely because M is referenced only in type syntax.
Do not assume a no-runtime-load import facility exists at the pinned revision.
In M1 qualify an upstream-supported type-only mechanism, if available, or a
declaration interface/shared type arrangement that preserves runtime absence
without custom grammar. Reuse an existing runtime import only when its
execution and scoping are already equivalent. Where needed, explicitly move
shared type declarations or redesign module boundaries in reviewable migration
patches. Do not erase ordinary require statements based on value-use analysis
or emit stub modules solely to hide broken runtime imports. Test type re-exports,
declaration-only files, modules with top-level side effects, mutually recursive
types and runtime import order, as well as type-only auto-import code actions.
This gate is critical to the imported Scene3D examples, which use import type
extensively.

First build an inventory by parsing legacy projects with the existing compiler;
list construct counts, module edges, warnings and exact source locations.
Suggested tooling is a new explicit migration report command or standalone
migration utility, not an implicit rewrite during build or format. Start with
a read-only report, then produce reviewable patches for mechanical conversions.
Require a clean destination or explicit output directory for applied changes.
Preserve comments, file names, assets and config; rename nothing solely to use
the .luau extension. Flag ambiguous syntax for manual review and leave original
files unchanged on failure. Syntax-only automated edits require before/after
runtime or semantic regression fixtures. Do not put a new full type inference
engine in the migration utility. Make the delivered converter usable after M8:
either preserve a separate migration artifact at an explicitly pinned legacy
revision with documented invocation, or ship a standalone syntax-only
converter. It must not link the legacy semantic solver into the normal Tua
binary or require a published future preview to work.

### Example conversion (illustrative, not an implemented API change)

```lua
-- player.tua: standard Luau
export type Player = {
  x: number,
  y: number,
  speed: number,
}

local Player = {}

function Player.new(x: number, y: number): Player
  return { x = x, y = y, speed = 200 }
end

function Player.update(player: Player, dt: number)
  player.x += player.speed * dt
end

return Player
```

The emitted player.lua keeps the module and functions, erases all types and
lowers the compound assignment. Both source extensions yield the same output.
Existing dynamic Lua modules remain require-compatible.

## 9. Editor, tooling and API parity

Create a per-feature checklist; every row is either passed, explicitly
redesigned with migration notes, or a cutover blocker.

| Surface | Acceptance evidence |
| --- | --- |
| Standard IDE | Completion, signature, hover, definition/type definition, references, rename, symbols, tokens, inlay hints, highlights, call hierarchy, folding and code actions use upstream facts; unsupported operations explicitly approved if previously supported; new unsupported features documented |
| Unsaved edits | Imported type edits, incomplete input, file rename/delete, config change, generated assets and cross-root changes refresh coherent snapshots |
| Game IDE | Asset path and shader uniform completion, LÖVE callback signatures, Scene3D/Vec2 members, ECS, signal, store, state, behavior and audio views identify exact source declarations |
| Static vs live | Static preview facts reflect source revisions; live inspector reflects sampled runtime state, with no conflation |
| Formatting | CLI/stdin/range/on-type/editor parity; idempotence, comments, source semantics, configured style and typed/plain source separation |
| Build, watch and hot reload | Rebuild on dependencies and config changes; no partial output after invalid source; deletion cleans only owned artifacts; same module identity and source maps |
| Debugging/profiling | Real host breakpoint and traceback navigation, presentation timing, stack heatmap and inspector events retain source identity |
| Testing and packaging | Typed tests, plain Lua tests, generated assets, standalone .love, native platform packaging and reproducible manifests |
| External API/MCP | Same diagnostics, completions and domain queries as CLI/LSP for same snapshot; bounded, local, read-only, source capabilities unchanged |
| Completion intelligence | Deterministic and model-assisted completion adapt to standard Luau; no hidden legacy solver; keep current opt-in policy until requalified |
| Config and health | Shared schema, version reporting, missing/wrong analyzer error, restart recovery, multi-root target isolation and offline operation |
| Diagnostics and lints | Existing rule ledger, severity/ignore migration, target failures cannot be silenced, same check/lint/build/LSP/API policy |
| Mixed plain Lua | Existing LuaCATS and LuaJIT-only source navigation, typed exports in both directions, literal/unknown require boundaries remain useful |

Avoid two diagnostic streams in VS Code. A single Tua server should route
language requests through the shared adapter and domain requests through core.
If Luau LSP remains a process internally, synchronize versions and workspace
roots, demultiplex requests, cancel stale work, normalize positions and merge
diagnostics once. Define capability negotiation and unsupported request
behavior. Test UTF-8 byte to LSP UTF-16 positions and CRLF, including generated
definitions, virtual documents and edits targeting real authored files.

## 10. Work breakdown and sequencing

All milestone estimates below are rough engineering-effort ranges for a
single developer with existing project knowledge; they are not deadlines.
Re-estimate after the spike. Several workstreams overlap, so ranges should
not be added as a calendar promise.

| Milestone | Planning range | Dependency | Gate |
| --- | --- | --- | --- |
| M0 Baseline and inventory | 2–4 days | None | Frozen reference artifacts |
| M1 Dependency/target spike | 1–2 weeks | M0 | Stock LÖVE game runs, analyzer and provenance feasible |
| M2 Project model, host definitions and minimal production semantic adapter | 1–3 weeks | M1 | Shared module/target contract and binding/type facts for M3 |
| M3 Lowering and formatter | 1–3 weeks | M1, M2 vertical slice | Runtime and map parity |
| M4 Semantic adapter completion and IDE | 3–6 weeks | M1, M2; can overlap M3 | Shared semantic query parity |
| M5 Game domain/tool integration | 2–5 weeks | M3, M4 | All domain contracts and native workflows |
| M6 Examples, tutorials and migration | 2–4 weeks | M2–M5 | Full migrated game/test corpus |
| M7 Release candidate and default switch | 1–3 weeks | M3–M6 | All release gates |
| M8 Legacy removal and final requalification | After M7 gates | M7 | No legacy consumers; final artifact passes all gates |

A production migration is likely a multi-month project, not a weekend rewrite.
The first decision should be made after M1, not after months of sunk work.
M7 and M8 are local engineering milestones, not externally published releases.
The milestone order is an integration dependency graph, not a serialization
requirement for independent code/tests. Treat the table and ledger as work
planning; maintain one buildable, reviewable branch at each commit.
The finished branch must be cutover-ready with the old implementation retired
and a usable recovery/migration path. A future public rollout schedule remains
a release decision, not a reason to leave dual engines on the final branch.

### Execution and closure ledger

When implementing, create a tracked, resumable ledger alongside this plan
(for example, `docs/plans/luau-migration-status.md`). Do not rely only on ignored
logs that another worktree or session cannot see. Include a stable ID for every
milestone task, supported public surface, compatibility manifest entry,
migration construct, risk and required gate. Record baseline and candidate
commits, owning code/test paths, dependencies, status, commands, result,
host/version, evidence artifact (with hashes for external files), and open
action. Store bulky or private evidence under internal/ or target/ and keep
redacted reproducibility summaries in the tracked ledger.

Use states pending, in progress, passed, blocked, and not applicable (with
reason and scope). A ledger entry can be marked passed only against defined
acceptance criteria and reproducible evidence, not because code was written.
A prior valid baseline behavior or test remains traceable after removal.
Report baseline failures separately from candidate regressions and from
unavailable environments. Failed or unavailable tests are blocked or pending, never
passed. A supported capability may not be reclassified out of scope solely
to avoid a regression. Intentional target exclusions must be grounded in
runtime semantics, have named diagnostics, negative fixtures and docs; any
material loss of an existing supported feature needs user approval before
changing the acceptance contract. Migrate old fixtures by their behavioral
intent: maintain representative positive/negative coverage, do not blindly
convert every intentionally invalid string. A legacy-specific behavior with
no equivalent in standard Luau requires explicit migration/rejection evidence.

Update the ledger with each verified slice, including stage exit decisions.
Each commit should be buildable and tested. At M0 establish a test/host
matrix and distinguish gates executable now from gates requiring another
host. Keep independent work moving while an external gate is unavailable;
do not imply a passed feature or final release if required evidence is
missing. If M1 cannot satisfy a hard contract after reasonable alternatives,
stop only the dependent cutover, preserve legacy functionality, record a
reproducible no-go and identify the specific necessary decision.

### M0 — Establish an immutable baseline

- Work directly on local `main` as requested, recording its exact starting
  commit and status. Preserve the existing scene3d and experiment branches and
  their worktrees. Isolate baseline and spike fixtures in temporary copies or
  a separate comparison checkout without switching the primary implementation
  branch or importing unrelated work.
- Build and retain the legacy CLI/extension artifacts and corresponding source
  SHA, dependency lock, host/OS/LÖVE/LuaJIT versions, configuration and seeds.
- Inventory old parser/type/formatter/emitter dependencies and their callers.
  Count language constructs and public APIs across all examples (enumerate
  tracked project manifests, not only Makefile's curated build-examples target);
  map each diagnostic family and semantic query to upstream, target or domain
  ownership. Include generated source producers, test/harness fixtures, VS Code
  language registrations and extension-specific filters, fuzzing and benchmark
  scripts, build cache and declaration libraries. Confirm coverage for
  LuaCATS plain Lua and real external game workloads already qualified by Tua.
- Freeze the actual supported development platform set from release.yml and
  install docs. The baseline workflow packages Linux x64, Windows x64, macOS
  x64 and macOS arm64; verify the current list rather than assuming only the
  local host. Record runtime/game-package targets separately. Prepare a
  non-publishing CI path for each required platform before native integration.
- Collect emitted Lua, source map and runtime inclusion manifests for Features
  and the three Scene3D games; run existing gameplay assertions and replay.
- Record cold/warm completion, hover, diagnostics and memory on representative
  100/1000-module workloads and real games. Record native UI latency separately.
- Record known baseline failures rather than silently requiring impossible
  zero-regression comparisons against a broken baseline. Failure triage must
  attribute the same failure to a pinned baseline or an environmental limit;
  no blanket exemption. Preserve an unchanged baseline binary and migration
  inputs so later improvements can be compared on identical prompts/seeds.
  Run bounded deterministic tests; record unavailable native hosts as
  outstanding qualification, not as successful baseline or migration tests.

Deliverable: baseline evidence and traceability ledger (local evidence under
internal/ or target/, shareable fixtures committed normally). No behavioral
changes.

### M1 — Feasibility spike and go/no-go

1. Pin candidate dependency revisions; prove offline/reproducible build
   installation and licenses on one platform, plan CI portability.
2. Use upstream Luau analysis in standard platform mode with a small generated
   LÖVE/Scene3D/Vec2 declaration fixture. Test .tua and .luau module paths,
   import aliases, scope/shadowing, autocomplete, hover and an unsaved edit
   changing an exported type. Establish whether builtin types can be restricted
   and user-defined type functions prevented before analysis. Include strict,
   nonstrict and nocheck, LuaCATS interop, Vec2 metamethods and a typed callback
   or generic store/ECS case where type accuracy matters.
3. Try Darklua's in-memory API against a small standard-Luau fixture using
   compound assignment, continue, types, interpolation and conditionals.
   Verify Lua 5.1 parse, LuaJIT run and runtime evaluation order. Inspect actual
   provenance, comments, and generator behavior. Check explicit loader/rule
   selection for .tua as well as .luau, and reject a feature not handled by
   the selected grammar/lowering intersection.
4. Convert a small slice of Features and a Windward Run module/entrypoint in
   isolated copies. Build it with standard Lua output and run a stock LÖVE
   window with a deterministic success assertion and bounded exit. Exercise a
   legacy type-only import of a declaration-only module and one with runtime
   side effects; demonstrate no introduced load or cycle.
5. Compare native adapter options and upstream LSP reuse. Prove a common
   analysis result consumed by CLI and editor, including canceled/stale edits.
6. Compare upstream StyLua against legacy plain Lua and converted source
   fixtures. Identify non-syntax differences in vendored forks.
7. Document exact blockers, dependency footprints, proposed permanent interfaces,
   source-map strategy and measured spike timing. Check that the proposed
   native integration has a reproducible build on the available development
   host and a credible packaging/build path on every supported OS. Exercise
   additional hosts where authorized; missing cross-platform qualification
   remains a mandatory M7/M8 gate, not evidence of success. Commit a small
   reproducible vertical-slice fixture, not just a transient shell demo.

**Go** only if the host target can be accurately modeled, no dual type solver
is required, correct Lua output and source mapping are feasible, and the
integration cost appears materially lower than maintenance of legacy Tua.
**Conditional go** if Darklua itself fails provenance or a few transformations
but the semantic migration succeeds; use the existing emitter selectively and
track replacement separately. A conditional go still requires passing core
semantic/target gates and a demonstrated provenance-preserving fallback.
**No-go** if upstream analyzer reuse requires permanent broad semantic forks,
stock LÖVE compatibility cannot be preserved, the no-execution boundary
cannot be enforced, or core consumers must still recreate generic inference.
An unavailable required local experiment is blocked, not a failed architecture
or an automatic conditional go. Record the specific prerequisite and proceed
only with independent work until the gate can be decided.

### M2 — Project model and generated declarations

- Implement one classification and resolution service shared by all surfaces.
- Add opt-in language marker, schema generation and collision checks,
  legacy/configless/adoption behavior, and source-kind tests.
- Implement the minimal production semantic adapter from the M1 decision:
  shared upstream validation, resolver, binding identities and type facts.
  Make them available to M3's target checks and emission before beginning
  feature-complete M4. No temporary custom semantic engine.
- Generate host definitions and target capability manifest from current
  catalogs; add snapshot-aware declaration libraries for plain Lua interop.
- Establish analyzer module identity mapping, configured strictness and
  workspace confinement. Test mixed project, generated modules, renames,
  aliases, overlay and dependency invalidation.
- Add target diagnostics distinct from upstream analyzer errors. Deduplicate
  and preserve origin/range/severity through LSP, CLI and API.

Exit: identical typed extensions, no ambiguous output, no false assumption of
LuaJIT runtime availability; check/build/IDE use same project facts.

### M3 — Typed lowering, source maps and formatting

- Implement the in-memory Darklua adapter and selected rule profile (or
  evidence-backed emitter fallback), source-backed host transforms and maps.
- Add compatibility diagnostics and any specifically qualified opt-in helpers.
- Preserve output tree/layout, dependency manifests and plain Lua passthrough.
- Wire the qualified upstream formatter or documented narrow adapter for
  migrated projects while maintaining legacy mode during transition. Audit
  Lua/tdialogue formatting; qualify range edits.
- Add conformance fixtures with expected behavior and mapping assertions;
  check deterministic output, unsupported syntax, native runtime and outputs
  after failure/deletion.

Exit: typed outputs parse as Lua 5.1, run on LuaJIT, no unqualified semantics
silently lowered; existing maps and comments meet agreed parity.

### M4 — Shared semantic adapter and language intelligence

- Complete the chosen native/worker backend introduced in M2 with versioned
  data contract, bounded input sizes/work, error handling and
  lifetime/cancellation rules.
- Adapt AnalysisHost and snapshot queries; migrate diagnostics first, then
  completion/hover/signatures, navigation/rename/references and symbols/hints.
- Preserve project revision and dependency invalidation, cache and overlay
  recovery behavior. Do not publish a response derived from a different snapshot.
- Add tests for native crashes or protocol failure, missing definitions,
  unsupported grammar, Unicode positions and multiple workspace roots.
- Verify CLI, editor, API and MCP read the same analysis facts; make semantic
  backend failure explicit rather than silently retrying legacy inference.
  Qualify existing LuaCATS and plain Lua IDE contracts, diagnostics and lint
  policy. Port benchmark generators, fuzz targets and integration fixtures
  to the new language mode while retaining their original failure/freshness
  and semantic coverage.

Exit: general semantics delegated to one upstream authority, feature parity
ledger complete for this slice, representative and native UI tests qualified.

### M5 — Preserve Tua game features

- Migrate domain fact extraction in dependency order: LÖVE API/asset/shaders;
  vector/Scene3D and built-in runtime use; ECS/events/stores/state/behavior;
  dialogue/audio/localization/save/testing; inspection and profiling.
- Verify every domain's static preview spans, live inspector events, module
  inclusion and replacement rules. Use resolved symbol identity for aliases
  and lexical shadowing; reject misleading domain facts on unknown types.
- Keep runtime Lua libraries unchanged unless a separately justified bug fix
  or explicitly qualified compatibility helper requires edits.
- Exercise importer asset pipeline, LÖVE native shader validation, hot reload,
  debugger and profiler, including stack sample heatmap and frame presentation.
- Qualify packaging on supported platform artifacts and ensure analyzer, type
  declarations and source files do not accidentally enter runtime packages.

Exit: all game tooling works against Luau-authored source and plain Lua
runtime; no draw/update behavior or scene assets lost.

### M6 — Migrate projects, docs and model tooling

Migrate in increasing complexity, with per-project format/check/build/runtime
and replay gates, not a repository-wide blind substitution. Track every
maintained project discovered at M0, including typed tests, generated source
producers, declaration libraries and tutorial checkpoints. The list below
illustrates priority coverage; the curated Makefile target alone is not
complete coverage.

| Project | Primary proof |
| --- | --- |
| love-minimal, love-full, love-tua | Lifecycle, plain Lua interop, graphics/audio/input, ordinary libraries |
| Features and project-model | Broad host APIs, declarations, Vec2 completion, module resolution, asset checks |
| Salvage Yard | Scene3D annotations, collider/render agreement, presentation and pacing |
| Relay Room | Procedural layout, imported art, vision/stealth, module boundaries, deterministic gameplay |
| Windward Run | glTF assets, fixed-step simulation, jetpack, moving platforms, procedural course and upgrades |
| Courtyard and arena tutorial checkpoints | Learnability, exact APIs, class conversion, generated asset workflow and standalone progression |
| Other examples and runtime tests | Full supported domain coverage, no remaining hidden source-language dependency |

Read focused feature pages and runnable examples before changing API calls.
Preserve assets, licenses, seeded gameplay and expected behavior. Run plain Lua
test harnesses against freshly emitted code. For Windward Run retain the existing
card coverage, seed/course reachability and Challenge slot reuse assertions.
For Relay Room and Salvage Yard retain check.lua and replay.lua coverage. Native
visual replay must cover actual graphics and frame pacing; headless assertions
are not a substitute.

Update docs/language.md to explain the Luau target contract and link upstream
language docs. Rewrite typing/classes/modules/formatting/Lua interop guides,
CLI/config/installation/troubleshooting pages, tutorials and example snippets.
Update README, package/extension metadata, generator outputs, configuration
schema, snippets, language grammar assets, repository guidance and skills
(using tua-skill-maintainer), ROADMAP.md and changelog as implementation
milestones change the actual product. Audit top-level and generated documents,
not just language.md. Update docs/llms.txt then run make generate-llms; align
embedded API/MCP contracts, offline cards and reference tasks in
benchmarks/llm-language/cards/. Gate the offline corpus and behavior/negative
controls. When an installed/authorized model is available, measure matched
task success against the frozen baseline, including forbidden runtime
constructs; otherwise report that model performance remains unmeasured.
An optional model benchmark is not a substitute for mandatory offline
contract tests. Maintain migration guide and legacy version instructions,
with real examples of converted classes, modules and types.

Exit: every shipped project, documented code sample and model contract is
consistent with the new target; migration report lists unresolved user patterns.

### M7 — Release and switch the default

- Prepare a testable opt-in preview artifact during the transition, with
  versioned backend and explicit language selection. No public posting or
  remote workflow dispatch is required. Keep old projects on the old engine
  until intentionally migrated during that stage.
- Run the full acceptance matrix and CI packaging for supported development
  platforms; use pinned dependency bundles, no post-install network fetch,
  license/notice inventory, checksum/SBOM and native artifact tests. If the
  adapter requires a bundled worker/shared libraries or definition resources,
  update standalone archives, VSIX staging, CLI discovery and health checks
  together (including scripts/package_release.py and release.yml). Keep
  package paths relative to the installed tool, validate versions, fail
  explicitly on missing assets, and execute tests against staged artifacts
  without a development checkout or separately installed analyzer. Qualify
  native library dependencies and portable installation on each host.
- Prepare a tracked breaking-change migration guide and supported compatibility matrix
  with explicit unsupported syntax/runtime capabilities. Explain .tua/.luau
  equivalence and plain Lua interoperability.
- After local/authorized preview qualification and complete gates, switch the
  new-project templates to emit the Luau marker. Never silently reinterpret
  implicit legacy projects. Test the legacy config refusal/adoption path,
  standalone input policy, diagnostic messaging and reproducible conversion
  with the pinned legacy tool. Prepare appropriate breaking-change version
  and migration notes; no future public feedback window is a prerequisite
  for preparing the local code and artifacts. Document how to obtain/use the
  last legacy release or build the recorded migration revision.
- Rollback before retirement: switch project selector back using its preserved
  original source/config and prior tool version. Do not claim converted source
  can be automatically downgraded. No push/tag/publish implied by this plan.

### M8 — Delete legacy language infrastructure

After M7 is qualified and the final branch's migration/recovery path no longer
depends on the legacy engine, remove it by ownership slice: parser normalization,
custom class and enum grammar, custom type solver/generic/narrowing paths, redundant language
queries, old syntax lowering (except qualified retained target operations),
unnecessary formatter forks, legacy mode (not the language marker) and obsolete
fixtures. Retain structural syntax facts, runtime validation, domain queries,
source maps and runtime libraries, plus any explicit, evidence-backed minimal
formatter or lowering dependency. Move migration tooling relying on a legacy
parser to its pinned independent delivery path. Check dependency graph,
feature flags, release contents and binary sizes after removal. Keep the
legacy revision/artifact and migration guide, not a second permanent language.
Deletion must follow a measured parity gate, never count deleted lines as
evidence of success.

Re-run M7's complete affected matrix using the actual final HEAD and final
packaged artifacts after M8. Ensure no legacy fallback path can be selected,
including project defaults, API, tests, watch, editor startup and packaged
binary. Search generated docs/catalogs and source producers for accidental
legacy output. Prepare final documentation, changelog and release artifacts
from that same revision. No completion claim based on a pre-deletion pass.

## 11. Verification strategy and measurable gates

Every implementation PR runs focused fixtures and the owning crate tests,
then affected integration gates (see repository verification skill). Proposed
new targets, not current Makefile commands: luau-conformance, luau-target-check,
luau-migration-check and luau-native-parity. Wire these into CI only after their
contracts and fixtures are stable.

| Test layer | Required coverage |
| --- | --- |
| Language conformance | Upstream accepted grammar subset, strictness directives, generic inference, type packs, narrowing, aliases, invalid/incomplete input; distinguish target rejection from language rejection |
| Differential lowering | Run portable snippets under upstream Luau and emitted Lua under Lua 5.1/LuaJIT; compare returned values, side effects and evaluation counts, not just text |
| Target restrictions | Unsupported globals/members, aliases, shadowing, type-only imports and cycles, generalized iteration, attributes, user-defined type functions, dynamic limitations; no bypass through nocheck, ignores or emit-on-error; no leftover Luau syntax |
| Module/project | Mixed extensions, output collisions, require identity/cycles, overlays, generated definitions and regeneration, legacy/adoption markers, LuaCATS interfaces, cache invalidation, in-place builds, config/exclusion/root boundaries, watch and stale outputs |
| Provenance | Exact source anchors for known frames, nested transformed statements, generated preludes, Unicode/CRLF, debugger and profiler; no false attribution to arbitrary source lines |
| Runtime inclusion | Zero unused helper imports/files, correct referenced/transitive helper set, explicit replacement and lexical scope, plain Lua runtime files byte-identical where unchanged |
| Formatter | Idempotence, syntax/AST equivalence, config precedence, CLI vs LSP, source extension and range boundary, legacy and dialogue during transition |
| Game behavior | Existing runtime tests and deterministic seeded example replay; actual LÖVE startup/update/draw/shutdown, graphics/audio/input/shaders/assets and package launch |
| Tool security/privacy | Confined resolver, safe native lifetimes, bounded IPC/input, no project code execution from analysis, local API/MCP capability contract, failure and cancellation handling |
| Release | Build/link on all supported host platforms, staged extension activation, version consistency, notices, artifact checksums, offline install and native LÖVE package run; repeat on final HEAD after retirement |

### Existing commands to reuse

- cargo test -p tua-core; cargo test -p tua-lsp; cargo test -p tua-cli --lib;
  cargo test -p tua-cli --test cli; cargo clippy --workspace --all-targets -- -D warnings.
- make lsp-features-smoke editor-regression-smoke; make representative-benchmark-smoke;
  make profile-representative; make profile-examples; make profile-large-tables.
- make check-example EXAMPLE=examples/scene3d-windward-run and equivalent
  build-example/check-example for each project; run tua fmt and tua fmt --check
  at affected project roots; separately gate authored Lua formatting.
- make runtime-test LUA=luajit (also supported plain Lua 5.1);
  make lua-syntax; make love-test (build-only); actual
  TUA_LOVE_BIN=/path/to/love make love-runtime-test and per-game replay.
- make love-debugger-e2e; existing editors/vscode/scripts/love-profiler-e2e.js
  harness; make extension-real-server-test on installed VS Code;
  extension screenshot capture where release-facing UI changes.
- make generate-config-schema config-schema-drift-check when schema changes;
  make generate-llms llms-drift-check llm-language-eval-test when language
  contract changes; make docs-build json-check diff-check for docs.
- make verify and make ci-check before the release; add actual host-dependent
  checks separately. make extension-package and archive integrity/hash checks
  for staged editor distribution. Adapt the existing fuzz workflow's
  source_pipeline, project_config and protocol_and_paths targets and run
  bounded regression campaigns for touched parsing/adapter paths; do not treat
  compilation of a fuzz target alone as a run. CI headless success does not
  imply native visual/editor/runtime qualification.
- Run the newly built candidate binary for project checks/formatting, not a
  globally installed legacy tool. Validate cached and uncached builds and
  staged package artifacts separately. Store exact executable hashes or
  revision/version provenance in the ledger.

### Acceptance metrics

Freeze exact workload versions, hardware, warm-up policy, seeds and legacy
baseline at M0. Report medians and p95, raw samples, peak RSS, cold and warm
separately, including an identical editor-host test. Proposed targets are
relative to that baseline, not claimed current measurements:

- Correctness: 100% required regression fixtures and existing example
  assertions pass, or explicitly approved changes with replacement tests.
  Maintain a trace from each M0 behavior/negative fixture to its migrated test,
  approved retirement, or unresolved blocker; new test counts alone are not
  parity. Validate documented public surfaces and generated artifacts.
- Diagnostics: no loss of required supported type/domain/target errors and no
  new known false positives for accepted code; intentional upstream differences
  recorded per fixture. Use the upstream grammar/type semantics for general
  language correctness; do not recreate legacy inference just to reproduce an
  incidental diagnostic. Preserve documented game and interoperability checks,
  and explain the migration of intentionally changed general-language rules.
- Mapping: 100% expected source anchors for deterministic map fixtures;
  real breakpoint, traceback and profiler frame checks pass.
- Runtime: same deterministic observable game results; no extra VM; no
  accidental dependencies or helper code; compare frame-time distributions
  under same scene/host/driver and investigate meaningful regression.
- CLI and IDE: target no more than 5% regression on stable warm p95 and
  representative build/check medians; predefine noise bounds, sample counts
  and explicit exceptions before measurement. Aim for measurable improvement
  in cold large-module analysis/RSS and track 10-minute edit/reload sessions
  (at least the legacy workload's edit count) without unbounded retained
  revisions or stale query results. Predeclare a memory and latency budget,
  comparison method and pass/fail thresholds at M0; use workload-matched
  converted sources and the same host, distinguish native UI paint from server
  duration, and report timeouts/failures as such. Any materially weaker
  threshold needs explicit justification and acceptance before cutover.
- Developer cost: quantify removed custom general-language ownership, fork
  patches, dependency update burden, native release complexity and remaining
  target-specific lowering. Do not require a particular LOC reduction at the
  expense of correct behavior.
- AI: require the offline model contract and reference/negative-control tests
  to pass. For actual authorized model runs, report compile pass rate, runtime
  task pass rate and negative-control failures on matched task sets; do not
  advertise better AI generation without measured evidence.

## 12. Risks, mitigations and rollback triggers

| Risk | Severity | Mitigation / trigger |
| --- | --- | --- |
| Upstream Luau assumes native stdlib or module resolution | Critical | M1 custom definition/resolver proof; stop if enforcing actual target needs broad semantic fork |
| Darklua mapping/comments insufficient | Critical | Source provenance spike; upstream origin support or retain Tua emitter, never fake mappings |
| Native C++ build and release complexity exceeds benefit | High | Test bundled worker vs ABI, full platform CI early, pinned revisions and offline artifacts |
| Full Moon/Darklua/StyLua grammar lag | High | Pin compatible versions, grammar fixture matrix, release only intersection; contribute fixes upstream |
| Two type engines remain in product indefinitely | Critical | Project-only transition, one authority per mode, M8 retirement gate and owner ledger |
| Mixed Lua and Luau imports duplicate runtime identity | Critical | Shared canonical resolver, collisions and singleton/cycle regression fixtures |
| Type-only imports acquire runtime loads or cycles | Critical | M1 side-effect and declaration-only fixtures; preserve standard type use without invented require erasure |
| User-defined type functions execute during analysis | Critical | Disable/preflight before every analysis path; test overlays and declaration discovery |
| Implicit legacy files reinterpreted as Luau | Critical | Durable explicit project marker and tested migration-required path; no heuristic mode selection |
| Old generators/caches reintroduce legacy syntax | High | Migrate producers; mode/input/dependency fingerprints and ownership regression gates |
| Existing LuaCATS/ordinary Lua precision lost | High | M0 parity ledger, source-backed declaration projection; prohibit blanket any fallback |
| Luau constructs subtly change LuaJIT behavior | Critical | Differential semantics, conservative unsupported policy, actual native replay |
| Editor features regress under native adapter | High | Overlay/cancellation tests and real UI replay, keep legacy available until parity |
| Migration loses class dispatch or default semantics | High | Report-only conversion first, manual review, behavioral tests |
| Formatting fork contains non-language fixes | Medium | Inventory patches and compare upstream; retain only necessary narrowly scoped changes |
| Host API catalog duplication/drift | High | Generate declaration and capability artifacts from current source, test runtime availability |
| Packaging or platform regressions | High | Separate dev/runtime artifact manifests, staged installation and package launch |
| Dependency license/update burden | Medium | License review, notices, lockfile/SBOM, dependency version policy |
| Larger scope delays game features | High | Timebox M1, prioritize one game and one backend first, keep existing release line usable |

Rollback triggers for any release candidate: source or metadata corruption,
wrong runtime imports, broken stock LÖVE execution, unverifiable mapping,
unexpected runtime API availability, incompatible platform builds or persistent
editor staleness. Do not switch defaults while a critical trigger is unresolved.

## 13. First implementation sprint checklist

This is the first unit of the full migration, not a stopping point. Keep it
separate from new game/runtime features.

- [ ] Record main/HEAD/status and baseline evidence; isolate comparison fixtures.
- [ ] Confirm dependency pins and supported host matrix; write an architecture
  decision record comparing analyzer integration options.
- [ ] Add an isolated standard-Luau fixture and generated minimal LÖVE host
  definitions; test both extensions and an overlay.
- [ ] Produce Lua through the Darklua Rust library; parse and execute it under
  LuaJIT, run on stock LÖVE, record mapping and comments.
- [ ] Exercise a single Windward Run or Features module slice and prove mixed
  require identity, type-only import absence and legacy migration marker.
  Prove user-defined type functions cannot execute during analysis. No changes
  to the canonical example yet.
- [ ] Compare upstream StyLua output and idempotence on the same fixture.
- [ ] Write exact evidence, unresolved compatibility table, measured costs and
  go/no-go decision. Update ROADMAP.md only if the migration is accepted as
  a pending project priority.

When executing the companion prompt, continue M2–M8 in gated slices without
separate routine approval after a qualified M1 go/conditional-go. Escalate
only a concrete no-go, material change to the agreed supported product or
required external authorization; independent authorized work should continue.
The desired result is a smaller language-maintenance surface and a better
LÖVE development experience, not simply a new dependency stack.
