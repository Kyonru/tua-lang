---
icon: lucide/workflow
---

# Architecture

Tua is organized around one reusable language engine. The CLI and language
server provide different transports and lifecycles, but both read the same
project model, semantic data, diagnostics, and generated Lua from `tua-core`.

This page documents the current implementation boundaries for contributors.
For authoring, see [Luau in Tua](../luau-and-lua/language/index.md) and [Luau typing](../luau-and-lua/typing.md).

!!! warning "Keep semantics in shared analysis"
    A CLI command, LSP handler, or VS Code feature must not recreate parser,
    type, module, or domain knowledge. Add the fact or query to `tua-core`, then
    adapt its result at the edge.

## Luau architecture {#adopted-luau-architecture}

Projects default to standard Luau for both `.tua` and `.luau`.
The CLI, LSP, API and MCP share the pinned upstream Luau Frontend, a
versioned VFS, and project-aware module resolution in `tua-core`. The
workspace retains a native session across related requests and edits.
Ordinary `.lua` sources keep stock Lua semantics.

Four layers share the same project inputs.

1. **Upstream language:** Luau grammar, ordinary semantic analysis,
   recovery, actual TypeIds and editor intelligence.
2. **Host definitions:** generated stock Lua/LÖVE library declarations
   and Tua runtime contracts.
3. **Trusted domain extensions:** actual native MagicFunction inference,
   contextual callback checking and bounded source-derived projections
   where ordinary declarations cannot express the relation. These
   extensions use the same retained upstream types and graph.
4. **Game tooling:** asset and shader models, dialogue assets, previews,
   diagnostics, packaging, reload and runtime source maps.

The core classifies source and declaration roles, resolves canonical
module identities and transports source-version deltas. Generated
analysis interfaces never execute or emit dummy runtime modules.
The source-backed lowering plan uses upstream syntax and qualified
domain facts to emit ordinary Lua, preserving evaluation order and
provenance. There is no Luau VM in the game.

A normal edit rechecks only dirty modules and their actual dependent
closure. Explicit project graph requests have bounded, incremental
candidate qualification and cancellation. Executable authored type
functions and analysis-time execution of project code remain disallowed.
See the [migration status in the repository](https://github.com/Kyonru/tua-lang/blob/main/docs/plans/luau-migration-status.md) for the qualified
revisions. The original extension and patch evidence is retained in
`archive/luau-migration/` in the source repository.

## At A Glance

```mermaid
flowchart LR
  Editor[VS Code] --> Extension[editors/vscode]
  Extension -->|starts tua lsp| CLI[tua executable]
  CLI --> LSP[tua-lsp]
  CLI --> Core[tua-core]
  LSP --> Core
  Core --> Lua[Lua emission and provenance]
  CLI --> Output[Lua files and assets]
```

The implementation follows four rules:

1. **One semantic authority.** Parsing, types, module resolution, diagnostics,
   and editor facts live in `tua-core`.
2. **Revisioned queries.** Mutable project inputs belong to `AnalysisHost`;
   requests pin a VFS revision and use a retained Luau session.
3. **Side effects stay at the edges.** The CLI owns disk output and watch
   events. The LSP owns JSON-RPC and protocol conversion. The extension owns
   VS Code integration.
4. **Dynamic Lua stays conservative.** Static analysis reports what source and
   configured catalogs establish. It does not execute project code or invent
   identities for dynamic values.

Shader compilation follows the same boundary: `tua-core` owns the request
protocol and diagnostics, the CLI supplies a bounded LÖVE process adapter, and
the LSP owns idle scheduling and stale-result rejection. The executable injects
the adapter through `run_stdio_with_shader_validator`; core analysis never
starts a process. Headless fallback headers are generated from the vendored
LÖVE 11.5 wrapper by `scripts/generate-shader-headers.py`; core wraps stages and
maps user diagnostics, while CLI owns bounded glslang processes. Header failures
remain tool failures instead of being attributed to user source.

Editor shader overlays reuse the shared asset inventory.
Uniform metadata lives in the asset index as immutable shared models, reused
by the checker and editor queries. Disk refreshes compare shader content and
reuse unchanged models. Synchronized overlays replace the model for the
changed source version.

Completion, hover, and definition do not read shader files.
Models retain GLSL types, array bounds, original declaration spans, entrypoints,
and read status. Shader-local resolution uses the shared lexical resolver.

## Repository Boundaries

| Path | Owns | Does not own |
| --- | --- | --- |
| `crates/tua-core` | VFS, project and module resolution, retained native analysis, diagnostics, structural Lua facts, game-domain queries, lowering, and Lua emission | Filesystem watching, JSON-RPC, terminal presentation, or editor UI |
| `crates/tua-cli` | Arguments, command orchestration, project discovery, builds, output files, asset copying, watch mode, source maps, traceback mapping, and terminal diagnostics | Independent language or editor semantics |
| `crates/tua-lsp` | Stdio transport, scheduling, cancellation, document synchronization, settings, capability advertising, URI and position conversion, and LSP request routing | Parsing or inferring source in handlers |
| `editors/vscode` | Language registration, grammar, settings, tasks, extension activation, server discovery, custom views, packaging, and extension tests | Type inference or project analysis in TypeScript |

The Rust dependency direction is intentionally small:

```mermaid
flowchart TD
  CLI[tua-cli] --> Core[tua-core]
  CLI --> LSP[tua-lsp]
  LSP --> Core
```

`tua-core` must remain usable without an editor or command-line process. This
keeps semantic tests fast and lets future integrations reuse the same engine.

## Core Analysis Model

```mermaid
flowchart TD
  Project[Project configuration and module roots] --> Host[AnalysisHost]
  Inputs[Disk files and editor overlays] --> VFS[Versioned virtual filesystem]
  VFS --> Host
  Host --> Session[Retained Luau project session]
  Host --> Stock[Stock Lua structural facts]
  Session --> Frontend[Pinned upstream Frontend]
  Definitions[Generated host definitions and trusted domain rules] --> Frontend
  Frontend --> Queries[Diagnostics and editor facts]
  Stock --> Queries
  Frontend --> Lowering[Target lowering and source provenance]
```

### Inputs and identity

`ProjectModel` interprets source and output roots, declaration libraries,
module names, assets, ignored paths, and file associations. The VFS resolves
each document to one visible source. An open overlay takes precedence over
the disk copy until the document closes.

Each path's visible source and kind have a monotonic VFS version. Clones
share the lineage's version allocator, and a captured VFS snapshot pins its
observed versions. An identical update keeps the version. New visible text or
a changed source kind receives a new one. Normalized paths identify modules,
assets, and authored source locations.

Require resolution uses the ordered workspace module map, source and output
roles, and current overlays. Module-path completion uses the indexed
inventory, which refreshes when its roots, separator, or file paths change.
Configured roots are indexed recursively. A configless workspace indexes
direct siblings at its root and around opened or watched files. Closing an
unsaved-only file removes it from the VFS and module inventory.

Declaration libraries provide checked module interfaces without entering
runtime source roots, output or asset copying. LuaCATS `---@meta` declarations
and paired interfaces use the same canonical module identities as authored
`require(...)` calls.

### Analysis and queries

`AnalysisHost` owns mutable inputs and the revision. It sends changes from
the pinned VFS view to the retained native session. Upstream Luau owns the
typed AST, dependency invalidation, syntax recovery, type checking, and
ordinary editor queries. Core maps results back to authored files and
preserves Tua's diagnostic and target-compatibility policies.

For stock LuaJIT syntax outside the upstream grammar, Core derives structural
facts such as source ranges, lexical names, and LuaCATS annotations from the
authored Lua text. These facts are versioned by document. The typed caller's
interface comes from its checked module or declaration.

Generated LÖVE and Tua definitions provide library contracts. Trusted native
hooks can supply contextual callback types or specialize checking using
bounded authored facts. Domain queries reuse those checked identities and
attach information such as component fields, signal events, save schemas,
asset paths, shader uniforms, and preview locations.

Use the shared query boundary for hover, signatures, completion, inlay
hints, semantic tokens, symbols, links, navigation, references, rename, call
hierarchy, code actions, graphs and inspectors. Build and watch use the same
module identities and lowering rules. For incomplete source, fix recovery
at the owning query or in the retained frontend so every transport benefits.

## Editor Request Flow

```mermaid
sequenceDiagram
  participant E as Editor
  participant L as tua-lsp
  participant H as AnalysisHost
  participant S as Retained Luau project session

  E->>L: didOpen / didChange
  L->>H: update document overlay
  H-->>L: new revision
  E->>L: completion / hover / definition
  L->>H: query at the captured revision
  H->>S: apply VFS delta and run upstream query
  S-->>H: checked facts and authored ranges
  H-->>L: core result
  L-->>E: LSP result
```

Interactive requests and debounced background work share the core analysis
surface. The server attaches document versions and analysis revisions to
results and discards stale work. Cancellation is propagated to supported
native operations and checked before publication.

LSP handlers convert URI, position and settings into core inputs, call the
query for that request, and return the result in protocol form.

The server classifies request and notification method strings once through its
typed protocol registry before dispatch. Handlers match those request kinds;
they do not maintain independent string-based routing or domain semantics.

If a handler starts parsing text, resolving a module, or constructing a type,
the behavior belongs lower in the stack.

## Build And Watch Flow

```mermaid
flowchart LR
  Config[Project config] --> Discover[CLI source discovery]
  Discover --> Host[AnalysisHost]
  Host --> Check[Core diagnostics]
  Check --> Emit[Core lowering and LuaEmission]
  Emit --> Write[CLI output and source maps]
  Assets[Asset roots] --> Copy[CLI asset copy]
  Copy --> Write
```

The build path is split by responsibility:

1. The CLI loads configuration, discovers project files, and updates one
   `AnalysisHost`.
2. Core analysis checks the same sources and dependencies used by editor
   features.
3. Core lowering returns `LuaEmission`: generated Lua plus source provenance.
4. The CLI writes Lua, helper runtimes that are actually required, assets, Tua
   provenance maps, and standard debugger-compatible source maps.
5. Runtime traceback mapping consumes compiler provenance instead of guessing
   line offsets from generated text.

Before this full pipeline, the CLI can reuse a persistent successful-build
record after running asset pipelines and validating content fingerprints for the
compiler, configuration, project tree, declaration libraries, and output tree.
The record replays diagnostics but contains no serialized compiler semantics.
Only matching pre/post-build snapshots are published; a cache failure falls back
to the ordinary pipeline. Changed-input builds still create a fresh analysis host.
See [build caching](../tooling/cli.md#build) for limits and `--no-cache`.

The VS Code LOVE debug command consumes those build artifacts rather than
adding debugger semantics to the compiler or language server. It launches an
external Lua debug adapter against generated Lua and lets the adapter resolve
Tua breakpoints and stack frames through the standard maps.

Watch mode keeps a long-lived host while project configuration remains stable.
File events update the VFS, invalidate affected importers, and rebuild from the
new VFS revision. The CLI owns the watcher and output suppression. Core
owns semantic invalidation.

## Semantic Ownership

Use this map when deciding where a change belongs:

| Concern | Primary modules |
| --- | --- |
| Standard Luau syntax, types, ordinary lint and editor facts | Pinned upstream Frontend and its bridge in `analysis` |
| Host declarations and contextual game inference | Generated definitions, trusted native hooks, and source-derived domain facts |
| Stock LuaJIT structure and LuaCATS interfaces | Stock Lua parser and the shared declaration projection |
| Diagnostic policy, source ranges and inline ignores | `analysis`, `diagnostic`, `inline_ignore` |
| Canonical source layout | `formatter` |
| Roots, files, module paths, imports, and project identity | `project_model`, `vfs`, and shared module resolution |
| Lowering, helper selection, generated Lua, and provenance | `emit` |
| Asset indexes, domain graphs and static previews | Shared game and asset queries in Core |

## Architecture Invariants

These are review requirements, not future goals:

- Core IDE queries do not read files directly from disk.
- LSP handlers and extension code do not duplicate semantic analysis.
- Diagnostics use the shared diagnostic model and stable Tua codes.
- Related reads use one pinned VFS revision.
- Opening or closing an overlay preserves semantic facts when the effective
  source version is unchanged; overlay ownership still updates in the VFS.
- Invalid-source support uses shared recovery rather than one-off parsers.
- Cross-file features use normalized project identities and indexes.
- Dynamic project code is never executed to answer an editor query.
- Generated output remains portable Lua 5.1-compatible code with source
  provenance.
- Optional helper runtimes are emitted only when lowering requires them.

The explicitly started `tua api --stdio` session exposes read-only retained
Luau queries over newline-delimited JSON-RPC. `tua mcp --stdio` maps fourteen
tools onto the same session. See [External API And MCP](../tooling/external-api-bridge.md).

Model completion follows the same ownership boundary. Core constructs bounded,
fingerprinted FIM context and validates candidates in an ephemeral cloned
analysis host. Core also classifies local versus function-body completion and
owns the corresponding candidate limits. LSP only converts protocol positions
and versions. The VS Code extension owns loopback Ollama transport and
ghost-text lifecycle, so ordinary compiler completion remains deterministic and
model-independent.

Deterministic inline completion uses a separate host-level query. Core owns
eligibility, source-only statement snippets, current-file recall, ranking, and
parse-only validation. The Phase 1 query reads the current VFS document and may
reuse an exact cached stock Lua parse. The speculative request performs
syntax validation without starting a project check.

The LSP supplies configuration, a fixed deadline, and a
cancellation flag, converts protocol ranges, and schedules requests as
non-interactive newest-wins work on a single speculative worker. That lane
keeps at most one queued request per document and replaces it in place, so
cancelled keystroke bursts cannot grow an unbounded queue or occupy the menu
completion workers.

The coordinator prepares an owned source query without
parsing, then gives the worker a bounded priority window for returning it. An
already-completed workspace warm-up may wait for that window, but edits,
cancellation, menu completion, and ordinary completed requests do not.

Opt-in project retrieval for Luau projects uses required-module identities
from the retained native resolver. The corpus worker indexes original source
lines and refreshes only the changed files. The optional statistical source
also captures lexical spans from the pinned Luau parser on that worker.
These spans keep local names private to the active buffer. An edit can reuse
known lexical spans within the unchanged prefix while the worker catches up.
Files with incomplete syntax can supply active-buffer spans, and only
completely parsed sources train the model. Neither source runs a type check
on the speculative request path.

VS Code
owns the single debounced inline provider and tries deterministic results before
the optional Ollama path. After its 65 ms debounce, the provider bounds the
local request to 250 ms with a linked cancellation token; timeout is a transient
abstention rather than an Ollama fallback trigger.

Disabled or malformed local requests never enter the speculative queue, and a
panic in candidate generation is contained to that request so the worker can
serve the next keystroke.

The internal Phase 2 exact-retrieval experiment uses an immutable
host-owned corpus. Background workers
receive owned source/version inputs and a caller-supplied loaded project model,
then return immutable per-file tables. The coordinator adopts each table only
while its effective VFS version and eligibility generation still match.

A merged base plus a small overlay of replacements and tombstones lets edits
become stale immediately without mutating shared state; request-time queries
read only that corpus, the active VFS source, and effective VFS versions.

Module targets are resolved and declared LÖVE callbacks are collected during
background construction, never by loading a model or reading disk on the
request path. Callback generation remains deferred pending evaluation; the
collected declarations are foundation for later cross-file duplicate
suppression.

The LSP keeps this source disabled unless its internal experimental source flag
is explicitly enabled; the extension does not contribute that setting.
`didChange` only advances the VFS version and moves a per-file deadline; after
300 ms of idle time, the background lane builds at most 16 files per batch.

Base remerges use the same prepare/build/adopt boundary: construction stays on
the worker, while the coordinator accepts the result only if the corpus
identity, VFS lineage, generation, and every input version are still current.
Corpus queue, adoption, memory, cancellation, and remerge counters are
available through `tua/cacheStats` and `tua/health`.

The bounded request path uses the currently tuned policy only after semantic
and current-file sources abstain: comma, operator, and other contexts, at least
six non-whitespace prefix characters, and at least two supporting matches from
a directly required module. Unrelated project, same-directory, and
bundled-corpus evidence are not used. This integration has not passed held-out,
external, or aggregate phase gates and is not a public completion capability.

The Phase 3 statistical experiment reuses the same immutable corpus and
background build/adopt lifecycle rather than creating another index or worker.
It adds bounded token-count tables for Tua files when the statistical source is
explicitly enabled. When project exact retrieval is disabled, statistical-only
builds omit its original-line tables entirely; the corpus then retains token
counts and provenance only.

Query-side identifier slots use upstream Luau's authored byte spans.
The corpus may retain source for small active typed documents to compare
the common prefix after an edit. Identifiers in the changed suffix use
conservative slots so suggestions preserve the author's private local names.

Each generated token
needs evidence from at least two distinct files at the context order that chose
it, and decoding is bounded by file, byte, candidate, beam, token, deadline,
and cancellation limits before entering the same suffix and parse-delta
validator as exact sources. The extension exposes this source as an explicit
default-off experiment because tuning evidence is too sparse for quality
approval.

The custom and standard inline-completion protocols are adapters over this one
core path. `tua/localInlineCompletion` carries Tua source metadata for the VS
Code extension's local counters; `textDocument/inlineCompletion` returns the
portable LSP shape. Both are routed through the same speculative newest-wins
queue. During initialization, the Tua VS Code extension declares its combined
provider and the server omits `inlineCompletionProvider` for that client;
standalone clients still receive the standard capability.

Developer menu-state replay follows the same boundary. When two explicit
environment variables configure a local capture and deterministic inline
completion is enabled, the extension records normalized edited-document hashes,
dataset-relative paths, UTF-16 positions, document versions, edit delays, menu
state, and the selected completion text/range when present. The relative path
exposes part of the dataset layout, and selected text can retain source-derived
identifiers or literals, so the JSONL is potentially sensitive local evaluation
data even though it omits the document body and absolute URI.

The extension
normalizes CRLF to LF before hashing, matching the evaluator's canonical
scenario text. Core generates the evaluator's
known-truth scenario documents and applies a record only when its hash and
position match one exactly. This allows real unsaved edits without storing the
document body while preventing menu state from being applied to a different
document. No production request path
reads a capture file, and no capture is uploaded.

## Change Workflows

### Add Or Change Language Behavior

1. Verify the behavior against the pinned upstream language.
2. For host rules, update the generated contract or the bounded domain extension
   that owns the behavior. Cover inferred callback parameters and rejected edits.
3. For stock runtime compatibility, update lowering and source provenance at
   their shared boundary. Check emitted behavior under the applicable Lua host.
4. Exercise the shared query through the affected CLI and editor workflows.
   Update the focused language or feature guide and its runnable examples.

### Add An IDE Or LSP Feature

1. Define a protocol-neutral result type and query in `tua-core`.
2. Reuse semantic files, project indexes, and shared resolvers.
3. Add focused core tests for valid, incomplete, and cross-file source.
4. Add a thin `tua-lsp` conversion and handler with protocol tests.
5. Change `editors/vscode` only when VS Code needs custom UI or configuration.

### Add A Domain Inspector

1. Extract a compact summary while analyzing each file.
2. Reuse checked module identities and versioned domain summaries.
3. Expose structured graph data through a core query.
4. Route a custom LSP request only if standard LSP cannot represent it.
5. Keep rendering and interaction in the extension.

### Change Build Or Watch Behavior

Put language lowering and provenance in `tua-core`. Put source discovery,
filesystem events, generated-file writes, asset copying, and terminal reporting
in `tua-cli`. Test invalidation with an existing host rather than rebuilding a
new analysis world for every event.

## Verification

Test at the layer that owns the behavior, then run the integration boundary it
affects:

| Change | Focused verification |
| --- | --- |
| Parser, types, diagnostics, IDE facts, or emission | `cargo test -p tua-core` |
| LSP routing, freshness, protocol conversion, or scheduling | `cargo test -p tua-lsp` |
| CLI commands, builds, source maps, or watch mode | `cargo test -p tua-cli` |
| Real editor and closed-file behavior | `make editor-regression-smoke` |
| Documentation structure and examples | `make docs-build` |
| Main repository checks | `make verify` |

The feature-project LSP smoke check uses an optimized server for its completion
latency budget. Debug-build timings are not comparable to the shipped binary;
the workspace and editor-regression unit tests still run in the debug profile.

Use the smallest focused test while iterating. Before merging a cross-layer
change, include the relevant integration test and run `make diff-check`.

### Asset converter qualification

Run `python3 scripts/check-scene3d-models.py --tua target/release/tua --fbx-dependencies /path/to/node_modules` from the framework checkout to check the pinned converter. The qualification fixtures contain their own package manifest and lockfile. The check compares packaged triangles, normals, UVs and texture bytes, exercises a texture-only rebuild, then checks the same weighted hand and hinge positions in GLB and FBX.

## Non-Goals

- Tua does not run user code to improve static analysis.
- Tua does not make the VS Code extension a second language engine.
- Tua does not require an LSP process to compile a project.
- Tua does not optimize architecture around giant-workspace machinery before
  measurements justify the complexity.
- Tua does not hide generated output behind an opaque runtime; emitted Lua is a
  readable, debuggable build artifact.

## Related Guides

- [Language](../luau-and-lua/language/index.md)
- [Typing In Tua](../luau-and-lua/typing.md)
- [Configuration](../getting-started/configuration/index.md)
- [Lua Interoperability](../luau-and-lua/lua-interop/index.md)
- [Diagnostics](../tooling/luahelper-code-matrix.md)
- [External API Bridge](../tooling/external-api-bridge.md)

### Authored-source formatting

`tua-core::formatter` owns configuration, source validation and edit boundaries
for CLI and LSP formatting. Typed files use StyLua's standard Luau layout
and the pinned Luau parser to verify input and edited syntax. The formatter
also checks strings, interpolated chunks and comments. Stock Lua and Dialogue
use their respective formatting paths. See `vendor/FORMATTER.md` for the
pinned formatter dependencies.
