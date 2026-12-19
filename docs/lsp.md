---
icon: lucide/server
---

# Language Server

Tua's language server provides compiler-backed Luau editing for `.tua` and
`.luau` files. The VS Code language mode is labeled **Tua** for both suffixes.
Diagnostics, completion, hover, navigation, refactors, formatting, and
static project inspectors read the same semantic analysis used by `tua check` and `tua build`.
The optional [live Runtime Inspector](debugging.md#live-runtime-inspector) uses a
separate development-only connection to the running game; it is not an LSP query.
Opted-in stores can show [causal traces](debugging.md#causal-traces-in-the-runtime-inspector)
grouped by root and parent with suppression reasons and stat provenance.

!!! tip "Use the VS Code extension"
    The recommended setup is the [Tua VS Code extension](installation.md).
    Published packages include the matching server binary and start it
    automatically, so a separate CLI installation is not required.

The standalone server runs over standard input and output:

```bash
tua lsp
```

`tua lsp --stdio` is also accepted for editor-client compatibility. The server
speaks JSON-RPC/LSP on stdout, so clients must not treat it as an interactive
terminal command.

Editor request bursts wait in a bounded queue when worker slots are occupied.
Interactive requests retain priority over background refreshes; cancelled or
outdated queued requests are discarded before analysis starts. Capacity errors
can still occur at the overall limit of 256 outstanding client requests.
The coordinator checks newly arrived input between queued-job dispatches so
background refreshes do not fill worker slots in one uninterrupted batch.

!!! info "Everything runs locally"
    The server and extension send no source code or completion-learning data
    off your machine. Completion is computed locally, and the
    model-integration setting does not enable any network-backed provider.
    Model-based inline completion is opt-in and uses a model running on your
    own machine through [Ollama](#local-ollama-inline-completion).

Dialogue scripts also support [flow-target navigation](dialogue/editor.md#navigate-conversation-flow):
complete local labels, follow targets, find references and rename file-local flow
without executing project code. Rename validates the whole script and preserves prose.
Header `@entry label` declarations participate in these queries and suppress false
unreachable-section warnings for host-started sections. Reachability is conservative:
context-dependent routes stay possible. Cross-file text-ID refactors include
configured catalogs and recognized typed localization calls, with unsaved conflict
checks. Workspace `.lua` buffers are synchronized as dependency overlays, including
catalogs and imported modules, without registering Tua completion/formatting providers
for Lua. This keeps dirty dependencies authoritative until close; see [dialogue refactoring](dialogue/editor.md#rename-a-text-identity).

## Find A Feature

| Goal | Feature |
| --- | --- |
| Understand a type or `any` result | Hover, inlay hints, and **Tua: Explain Type / Why Is This Any?** |
| Complete Luau, LÖVE APIs, modules, or assets | Contextual completion, snippets, and completion resolve |
| Move through a project | Definition, type definition, implementation, references, symbols, call hierarchy, and module explorer |
| Change code safely | Rename, quick fixes, source actions, and file-rename import updates |
| Inspect a LOVE project | Asset, Signal, Module, ECS, Object Pool, and Sprite tools |
| Inspect generated output | **Tua: Open Generated Lua Beside Tua** and source-map navigation |
| Diagnose server problems | Tua output, language status, server health, traces, and debug information |

Value and type alias rename conservatively refuse replacement names found in
affected files, including free names that a new local could capture. Generic
type and type-pack rename checks the owning function, function type or type
alias. LuaCATS generic rename checks the authored function contract.

## Everyday Editing

Opening a standalone `.tua` or `.luau` file enables checked hover, completion,
diagnostics, and formatting. New untitled Tua buffers also use single-file
Luau analysis. Use `tua.toml` to configure shared module resolution and
runtime settings across a project.

### Diagnostics And Incomplete Code

The server publishes parser, type, project, lint, asset, LOVE, and domain
diagnostics with stable `TLxxxx` codes. The editor and `tua check` use the
same diagnostic rules for syntactically complete project snapshots. See
[Diagnostic Codes](luahelper-code-matrix.md) for code definitions and
[Configuration](configuration.md#diagnostics) for project settings.

Upstream type errors use `TL1100` and retain the upstream explanation and
authored source range.

Standard lint rules are published by default. Set `diagnostics.rules = false`
(or use the `tua.diagnostics.rules` override) to disable them.
Undefined-variable `TL4004` diagnostics are errors in Tua sources, so editors
show misspelled or undeclared names as red file problems. They remain warnings
in plain Lua sources, where runtime-provided globals are common; projects can
declare accepted globals through `diagnostics.globals`.
Formatting differences are not diagnostics; editor formatting and
`tua fmt --check` use the separate formatter.

While typing, Tua publishes current-file diagnostics first, then project-aware
results after a short debounce. It defers import-dependent type mismatches to
the project pass to avoid showing stale errors. Saving requests a project
refresh immediately.

Analysis runs in background workers where needed. Results from older document
versions are cancelled or discarded; inlay hints have a separate worker lane.

Qualified Tua domain diagnostics retain actual authored component, schema,
asset and configuration locations.

Open documents retain their last valid semantic facts while syntax is
temporarily incomplete. Completion uses the current cursor context with those
facts on both manually invoked and trigger-character requests, while hover and
inlay hints remain useful until valid project analysis is available again.
A callback whose only statement is an unfinished member access retains its
parameter scope. Known event record fields and inferred loop variables use
their semantic types in hover as well as completion.

An incomplete provider still shows current parser diagnostics. Consumers
see changes to its public types that Luau can recover. If the edit breaks
the public interface, consumers keep its last checked types until Luau can
check the interface again. Definition targets use verified current source
ranges.

Parse-independent Lua, LOVE, keyword, snippet, and module-path candidates stay
available even when no valid semantic snapshot exists yet. Ordinary type
errors do not reduce completion availability.

Member completion follows typed indexed receivers such as `items[index].` and
`State.allBullets[b].`, including incomplete edits and unsaved imported types.
Nested indexes retain their element types; dynamic `any` receivers do not
invent members.

Member completion, hover, and signature help follow typed call results such as
`makeLabel():draw(...)` and LOVE constructor chains, including incomplete calls.
A no-result method such as `Text:set(...)` ends the chain: it does not
return a Text receiver. Standard Luau inferred method and generic result
types carry through actual module imports. The core maps native editor
locations to current authored source spans; generated library definitions
retain their actual declaration identity where available.

Exact-code inline suppressions use the same syntax as `tua check` and are
enabled by default:

```tua
-- tua-ignore-file TL4048

-- tua-ignore-next-line TL4018
player.setFilter("nearest")

local legacy: number = "soon" -- tua-ignore-line TL1100
```

The file form must be the first nonblank line. Empty directives and broad
category suppressions are invalid. Projects can disable source suppressions
with `[diagnostics].inline_ignores = false` in `tua.toml` or
`tua.diagnostics.inlineIgnores` in VS Code. Invalid codes and suppressions that
match no diagnostic still produce warnings. A suppression hides a diagnostic;
it does not change inference or generated Lua.

For diagnostics with a suppressible exact code, the editor offers
`Suppress TLxxxx for this line` and `Suppress TLxxxx for this file` quick
fixes. The line action uses a same-line comment when possible and preserves an
existing trailing comment by inserting a next-line directive instead. The file
action extends an existing header directive when present. These actions follow
the project's enabled scopes and are absent when inline ignores are disabled.

The LSP boundary uses UTF-16 positions, including edits and navigation after
non-BMP characters such as emoji. Tua's graph and inspector navigation use the
same encoding; core compiler source columns are converted at the server boundary.

### Completion, Hover, And Signature Help

Completion combines syntax context with local and project semantics. It covers:

- locals, parameters, functions, fields, aliases, arrays, and module
  exports;
- exported project types, with qualified erased type-only import edits and
  unknown-type import quick fixes;
- Lua builtins and supported LuaDoc tags, types, and generated annotations;
- literal `require(...)` paths, module members, and auto-import candidates;
- LOVE globals, object methods, enums, callbacks, and asset paths;
- expected-type table constructors, including union discriminators, recursive
  array/table members, and contextually typed callbacks from configured
  declaration libraries;
- table configuration for sprites, state machines, stores, ECS, object pools,
  Signals, and other Tua helpers;
- statement snippets for `if`/`then`/`end`, loops, `repeat`/`until`, `do`/`end`,
  functions and common game-helper workflows.

In an adopted `.tua` or `.luau` file, completion and quick fixes can qualify
an exported type with an in-scope namespace such as `Types.Player`. They
reuse the existing `require`. For a separate declaration module, selecting an
exported project type in a type annotation can insert an erased alias such as
`type Player = index<typeof(require("./types")), "Player">`. The checked
module must export the type and the corresponding contract field. The alias
and its `require` are erased when Tua emits Lua.

Value completion can also qualify an exported function or field as
`Factory.makePlayer` when that module is already required. The edit uses
the current source binding and its checked type. For a project module
that the file has yet to require, completion can insert a standard
`local Factory = require("./factory")` and qualify the value. New imports
use the project's require paths and follow the existing top-level require
declarations.

For comment placement, supported annotation effects, and the **document function**
completion, see [Comments And Documentation](comments.md).

Normal `require(...)` and non-relative static-import path completion use the
same ordered workspace require roots as module resolution. Child-relative
imports continue to complete from the current file's directory. In a multi-root
workspace, module resolution uses the importing file's project roots rather
than another project's same-name module. Explicitly invoked identifier
completion includes the same project auto-import candidates as other triggers.

Function and method items can insert argument placeholders when the client
advertises snippet support. Clients without that capability receive plain
callable names and no template-only snippets. Known literal choices become
snippet choices, and LOVE object methods prefer colon-call syntax. Completion resolve adds documentation, signatures, source context, and
LOVE wiki links when available.

Optional and defaulted parameters are marked with `?` in native hover/signature
labels; a required parameter accepting `nil` remains required. Member candidates
that require quoted bracket access are omitted after a dot or colon.
After a colon, completion lists callable members; use a dot to access data
fields.

Type auto-imports are offered only in type positions. They reuse existing
named imports and namespaces, recognize equivalent specifiers for the same
module, and include aliases exposed through type re-exports.

Configured declaration-only libraries are indexed during workspace reindexing
and refreshed for file changes reported by the editor.
Their `---@meta` modules can describe the runtime module returned by a different
`require(...)` prefix, without copying the declarations into a build or
fetching packages from the editor. See
[Declaration-Only Type Libraries](configuration.md#declaration-only-type-libraries).

Hover reports inferred or declared types, documentation, module context, asset
metadata, and LOVE documentation. Short types stay inline, while complex tables,
unions, callbacks, tuples, and dictionaries use width-aware multiline formatting.
For an indexed assignment, hover reports the collection, index, and assigned
value independently; the assignment operator itself is not presented as a
comparison expression.

Hover on an imported member can show the declaration's module and authored
documentation. For LuaCATS exports, hover includes the function's prose and
inline parameter and return descriptions. The same query sees unsaved changes
to the Lua module that supplies the interface.

Nested fields and callback parameters inside built-in helper configurations such
as `spriteSheet({...})`, `stateMachine({...})`, and `objectPool({...})` use their
expected schema instead of collapsing to the enclosing call's result type.

Signature help appears after `(` and `,`, re-evaluates at `)`, and supports
overloads, optional parameters, typed varargs, multiple returns, callback aliases,
and parameter documentation. Empty call slots select a zero-argument overload
when available; typing an argument selects an overload with room for that
argument without removing the other alternatives.

Signature help shows the checked argument and return types for a resolved
generic call once the supplied arguments are complete. The declaration supplies
parameter names and optional slots. This also works for Lua modules with
LuaCATS generic annotations. Calls that exceed the editor's type graph limit
keep the generic declaration visible.

Static `stateMachine({...})` calls share one derived model across completion,
hover, signature help, checking, inlay hints, inspection, and the experimental
source-linked graph preview. See
[State Machines](state-machines.md) for the generated event and callback
surface.

Static `store({...})` calls likewise share one inferred state model across
completion, hover, signature help, checking, and module exports. Keyed `watch`
signatures are derived from that model. See [State Stores](stores.md).

Literal `Save.contract` schemas infer the snapshot shape for completion,
hover, signature help, and checking, including imported contracts. `select`
callbacks in a store binding complete the store's state fields. Invalid
literal slots, versions, root schemas, duplicate record fields, and missing
defaults receive static diagnostics; disk failures remain runtime issues. See
[Typed Save Contracts](save-contracts.md).

Static `input({...})` calls derive Baton control and pair names once for
completion, hover, signature help, checking, inlay hints, and module exports.
Source strings complete LOVE keys, scancodes, gamepad axes, buttons, and hat
directions. See [Input](input.md).

!!! info "Experimental completion stays local"
    **Tua: Toggle Experimental Completions** controls contextual sequence
    ranking and compiler-generated multi-token suggestions for the workspace.
    Both are off by default.

    **Tua: Toggle Deterministic Inline Completions** controls source-only ghost
    text for the workspace. It is also off by default and does not enable
    Ollama.

    **Tua: Toggle Local Ollama Completions** separately opts into model-backed
    inline ghost text. The extension sends a bounded prefix, suffix, language
    contract, and visible type facts directly to a configured loopback Ollama
    server, then asks Tua to validate the candidate in a cloned analysis host.
    Normal completion-menu results never go through Ollama.

### Deterministic Local Inline Completion

Run **Tua: Toggle Deterministic Inline Completions**, or set
`tua.completion.inline.enabled` to `true`, to try deterministic ghost text
without a model. The command changes only that workspace gate. The feature is
experimental and off by default. The public extension configuration has three
independently configurable sources:

- `tua.completion.inline.sources.semantic` reuses unique, source-only statement
  snippets after at least three prefix characters;
- `tua.completion.inline.sources.currentFile` recalls conservative
  continuations from other lines in the active file while preserving their
  original spelling and layout;
- `tua.completion.inline.sources.statistical` opts into the experimental,
  Tua-only project statistical fallback. It remains off by default and runs
  only after deterministic sources abstain.

Current-file recall excludes the line being edited, requires a meaningful
prefix, and stops at the end of the line. A continuation supported by only one
other line is shortened to its first token; longer common prefixes require at
least two supporting lines. Recall is currently suppressed in assignment and
member-access contexts, where the tuning data was substantially less precise.
Semantic statement snippets may contain their normal block body, but the
pattern-recall source is single-line.

The server returns at most one suggestion and abstains when the cursor, suffix,
document size, parse state, deadline, or cancellation state makes the result
unsafe. Suggestions are version-bound, so edits and newer requests discard
stale work. When the completion menu is open, ghost text appears only if it
extends the selected item.

Local sources run before Ollama and never send code over the network. A local
timeout or cancellation returns no suggestion instead of starting model work.
The language status reports `Local`, `Ollama`, `Local + Ollama`, or `off`.
Source-specific returned and accepted counters contain no completion text and
do not affect ranking.

Standalone clients can use the standard LSP 3.18
`textDocument/inlineCompletion` request. The VS Code extension combines local
and Ollama suggestions through one provider to avoid duplicate ghost text.

### Local Ollama Inline Completion

Install Ollama separately, then pull the default model:

```bash
ollama pull qwen2.5-coder:1.5b-base
```

Run **Tua: Test and Warm Ollama Model** to preload it. Enable the feature with
**Tua: Toggle Local Ollama Completions** after reviewing the source-sharing
consent message. Tua never installs or pulls a model.

The first release accepts unauthenticated `http://` endpoints only on
`localhost`, `127.0.0.0/8`, or IPv6 loopback. It keeps one Ollama request in
flight and cancels it on edits, cursor movement, configuration changes,
provider cancellation, or a newer request. Requests are skipped in comments,
strings, multi-cursor sessions, and while a normal completion item is selected;
the deterministic backend may still extend that selected item.

These expected
cancellations and document-version races are counted locally but do not produce
warnings. Completion status distinguishes Tua language-server availability
from Ollama transport, missing-model, and timeout failures.

Tua classifies each request as a local or function completion. Local expression
and statement candidates remain bounded to eight lines and 1 KiB. Inside an
unfinished function or method, Ollama may complete the remaining body and its
closing `end` with up to 64 lines and 8 KiB. The default generation
ceiling is 256 tokens, with a 5-second timeout; the function lane can use up to
512 configured tokens.

Tua removes FIM/end tokens and duplicated suffix text, then rejects Markdown,
empty output, stale fingerprints, obvious foreign-language constructs such as
TypeScript/JavaScript function syntax, and every newly introduced error.
Standalone `.luau` files use the same candidate validation against the current
buffer and its `.luaurc` settings. Editing either invalidates pending candidates.

The model prompt is itself valid commented Tua source. It teaches that ordinary
Lua/LuaJIT is the base, prefers inferred locals over redundant annotations,
includes native LOVE 11.x guidance, and carries a bounded inventory of the
standard Luau type, function, module, interop, and Tua game-helper features.
Cursor-specific expected types and visible bindings appear before that
inventory. Existing unrelated diagnostics and gradual `any` are preserved. The
live document and analysis host are never mutated.

The extension stores only source-free Ollama counters: request/cancellation/
timeout/empty/rejection counts, suggestions returned and accepted, and
accepted character totals. They appear alongside the deterministic counters in
copied debug information and are cleared by **Tua: Reset Completion Learning
Stats**.

The feature remains experimental and disabled by default.

### Navigation And Symbols

Tua supports definition, type definition, implementation, references, prepare
rename, rename, document highlights, document symbols, workspace symbols,
document links, call hierarchy, and reference code lenses.

In standard Luau, generic types and type packs navigate to their own
declarations. References and rename keep nested declarations with the same
name independent.

Definition and references follow global functions introduced by a static
runtime `require`, including transitive imports. A use must resolve to a
unique reachable declaration through unconditional loaders. Local
shadows retain their own references.

Cross-file navigation uses the project module graph for `.tua`, `.luau` and
indexed `.lua` modules. Known aliases, exported types, members, LuaDoc symbols,
LOVE builtins, and static asset strings navigate to their source or generated
stub. Dynamic dispatch through `any`, runtime-built tables, or unresolved
modules returns no speculative location.

Go to Definition on a type annotation follows its alias to the authored
declaration, including namespaced types reached through re-exports. Go to
Type Definition follows an annotated local to that type. On a primitive
member such as `player.hp`, it can open the field that declares the type.

In standard Luau projects, Go to Implementation follows a checked function
value to its authored body, including local aliases, methods, and module
re-exports. Calls through a function parameter or a reassigned value can have
several runtime targets and return no speculative locations.

Built-in helper configuration fields navigate to generated virtual schema
documents. Names derived from static source retain their source identity:
`store` watcher keys navigate to the initial state field, sprite animation
members navigate to the named animation entry, and state-machine event methods
and callback keys navigate to the event or state string that created them.
Fields read from a local `store:get()` result navigate to that store's initial
state key when the store is constructed in the same file.

Standard Luau structural types, prototype methods, ordinary functions, loop
bindings and imported exports use upstream declaration
identities for navigation, references, and rename. Resolved named table-shape
fields are renameable when the underlying declaration identity is known.
Find All References includes the authored table keys that expose a checked
function value. Renaming an imported member updates its export key and callers.
Renaming the local function updates its declaration and lexical uses.
Diagnostics and generated-Lua source maps refer to original typed source.

Renaming a source or asset file can update unambiguous static `require(...)`
and LÖVE asset paths through LSP file-operation edits.

Completion also follows unsaved incomplete member accesses. Types and edits
come from the same retained upstream analysis as ordinary diagnostics; Tua's
domain rules add source-derived members, not a separate editor type system.

### Inlay Hints And Highlighting

The server supplies inferred type hints and parameter-name hints. Use
**Tua: Select Inlay Hint Mode** to choose:

- **Full** for all server hints;
- **Compact** for VS Code-truncated hints;
- **Types Only** or **Parameters Only**;
- **Off** for Tua files.

The extension combines immediate TextMate highlighting with compiler semantic
tokens. Semantic tokens distinguish types, classes, enums, functions, methods,
parameters, variables, properties, namespaces, events, labels, and annotations,
including declaration, readonly, deprecated, modification, and default-library
modifiers. Standard Luau structural aliases receive type highlighting,
checked colon calls receive method highlighting, and direct `require` paths
receive namespace highlighting. When a stock Lua module has a LuaCATS
interface or a separate declaration file, its editor highlighting uses the
authored Lua comments and lexical bindings.

Resolved `---@deprecated` declarations and uses receive the deprecated modifier.
Required-module completion items use the standard LSP deprecated tag, and hover
shows any replacement guidance carried by the annotation.

Full-document, range, and delta token requests use the same classification.
Lossy semantic highlighting keeps useful categories during temporary syntax
errors. The active theme controls colors; use **Developer: Inspect Editor Tokens
and Scopes** to inspect the token at the cursor.

Themes that render variables and properties identically can override only Tua
properties:

```json
"editor.semanticTokenColorCustomizations": {
  "rules": {
    "property:tua": "#4EC9B0"
  }
}
```

### Formatting

For **Format Document**, format-on-save setup, and layout options, see
[Formatter](formatter.md).

The server provides full-document, range, and on-type formatting. Invalid
documents are not reformatted. Range formatting keeps edits inside the selected
range, while on-type formatting limits edits to stable local changes after
newlines and common closing syntax.

Project defaults come from `tua.toml`:

```toml
[format]
indent_width = 2
line_width = 100
quote_style = "auto-double"
final_newline = true
```

VS Code can override them with `tua.format.indentWidth`,
`tua.format.lineWidth`, `tua.format.quoteStyle`, and
`tua.format.finalNewline`. A `null` editor value inherits the project setting.

### Refactors And Code Actions

Quick fixes and source actions include:

- fixing safe diagnostics in the current file, including isolated
  self-assignments to local variables;
- suppressing one exact diagnostic code for its line or for the file; these
  explicit actions are excluded from safe fix-all;
- manually renaming a duplicate table key when the intended replacement is
  known; this intent-dependent edit is excluded from safe fix-all;
- removing unused local values and function declarations when their complete
  source range is compiler-proven;
- sorting adjacent, compiler-resolved static imports and removing unused
  import bindings;
- changing known LOVE object calls from `.` to `:`;
- rewriting checked LOVE image, static audio, and streaming audio calls to
  the `image`, `sound`, and `music` helpers in typed source;
- generating missing core LOVE callbacks in their runtime order;
- generating missing record methods when a checked structural contract
  identifies their signatures and the target table. Each generated method
  throws a placeholder error until you implement it;
- adding inferred local annotations;
- extracting expressions to locals or parameterized local functions;
- inlining stable local bindings;
- generating named table types from stable local tables;
- wrapping repeated zero-argument constructors in an `objectPool` helper.

Tua only offers a transformation when the compiler can establish a safe source
range and identity. Dynamic cases remain unchanged.

Import source actions are explicit edits. Removing an unused binding leaves
its `require` at the same location so the module still initializes. Organize
Imports sorts eligible groups around those calls. Sorting can change the
initialization order within a group. Dynamic and shadowed calls separate groups.

On stock Lua targets, an unconditional literal `require` can supply a global
function to the calling module. When the checker can establish one provider and
an initialization order, hover shows the checked signature and documentation
and go to definition opens the provider's source.

### Editing `tua.toml`

The VS Code client sends `tua.toml` documents to the same server. Configuration
files receive section and key completion, enum and default-value completion,
hover documentation, diagnostics, and unknown-key quick fixes. They are handled
as project configuration rather than parsed as Tua source.

See [Configuration](configuration.md) for every option and its default.

## LOVE And Project Tools

### LOVE Authoring

The built-in LOVE catalog provides API completion, hover, signatures,
overloads, object return types, enum values, and callback declaration snippets.
LOVE API hover shows the catalog documentation and a wiki link. Go to
definition opens a generated API stub with the same description and a direct
wiki link. VS Code also bundles the LÖVE 11.5 single-page reference; run
**Tua: Open LÖVE API Reference (Offline)** from the Command Palette to read it
without a network connection.

Callbacks are checked against their known signatures while still allowing
unused trailing Lua parameters to be omitted. Close callback-name typos can
offer a rename fix.

Known object methods prefer `:`. Calling one with `.` reports `TL4018` because
the receiver would not be passed as `self`:

=== "Problem"

    ```tua
    local player = image "assets/player.png"
    player.setFilter("nearest")
    ```

=== "Fix"

    ```tua
    local player = image "assets/player.png"
    player:setFilter("nearest")
    ```

Assigning `t.window = nil` or the literal `t.window = false` in `love.conf(t)`
is supported for applications that create their window later. The checker
accepts `false` only as that literal assignment; a boolean variable is not a
valid replacement. The initial window table supports field reads and completion,
including after changing its options. Disabling/replacing it, calling unknown
code or mutating through an alias ends that initial guarantee; guard `t.window`
before subsequent reads. The writable contract stays nullable plus the explicit
literal-false case.

`love.conf(t)` completion includes known window and module fields plus literal
choices such as fullscreen modes.

### Assets And Sprites

Static asset paths in Tua helpers and supported native LOVE constructors receive
completion, validation, hover metadata, definition, references, and rename.
Path completion works inside an existing string and can match a partial path
from any directory component, such as `stone_f` for
`assets/tiles/stone_floor.png`. For files under the configured source root,
suggestions use paths relative to that root rather than a `src/` prefix.
Files in the configured build output directory are excluded.

Diagnostics cover missing files, unsupported formats, incompatible loader
types, and filesystem casing mismatches. Image metadata such as PNG dimensions
is shown when it can be read cheaply.

The **Tua Assets** explorer groups indexed files by kind and provides preview,
open, references, rename, and reveal actions. Unused-asset `TL2009` hints are
conservative because dynamically loaded files remain valid.

`spriteSheet({...})` receives nested configuration completion and shared
validation for image paths, grid geometry, frame ranges, durations, and loop
callbacks. Static sheets also complete exact runtime animation, marker, and
child names. The inspector carries ordered multi-row ranges, nonuniform frame
durations, registration origins, trim/source metadata, markers, and child
descriptors from the same compiler model. Set `tua.preview.enabled` to use the experimental
**Tua: Preview Sprite Animations** webview.

Run **Tua: Preview State Machine** to inspect declared states and routes;
see [State Machines](state-machines.md#preview-the-graph) for controls and
runtime overlays. Sprite sheets and state machines also link to previews
from hover.

Asset-path hovers open the resolved asset or reveal it in the Explorer. Images
and audio use VS Code's viewers; fonts open a Tua sample with editable text,
common sizes, and glyphs. Reopen a font to refresh it after editing. The sample
uses the editor renderer, so check final appearance in LÖVE.

These links appear only on recognized asset paths. The Assets view reports
inventory refresh progress and errors.

### Project Explorers

The extension renders project facts returned by compiler-backed requests. It
does not parse Tua or resolve modules and assets independently.

| Tool | Shows |
| --- | --- |
| **Tua Assets** | Assets grouped by kind, metadata, static references, and conservative unused hints |
| **Tua: Show Signal Graph** | Typed events, buses, payloads, listeners, emitters, conflicts, and source navigation |
| **Tua: Show Module Dependency Graph** | Luau and Lua modules, imports, missing or duplicate resolutions, cycles, reverse dependencies, exports, and inclusion paths |
| **Tua: Show ECS Explorer** | Components, schemas, systems, queries, access patterns, and non-diagnostic performance insights |
| **Tua: Show Object Pool Explorer** | Pool declarations, inferred item types, lifecycle calls, and conservative unreleased-acquire insights |
| **Tua: Show Audio Workbench** | Source-linked cues and music scenes, authored settings, asset status, isolated audition, and transition checks |
| **Tua: Preview Sprite Animations** | Resolved sprite frames, timing, loop behavior, and the synchronized source configuration |
| **Tua: Preview State Machine** | Initial state, statically derived states, source-linked event routes, wildcard transitions, and cycles |

The sprite preview refreshes from the synchronized, unsaved source while
visible and catches up when reopened.

The signal, module, ECS, and object-pool views retain their filters and selected
mode when refreshed. ECS and object-pool views reset those choices when opened
for a different source file.

In standard Luau projects the Signal Graph's inserted listeners use the
existing contextual event types without redundant parameter annotations.
Its declaration action is offered only for an exact source-portable checked
payload, including a real typed variadic tail when present.

Module, ECS, object-pool, audio, and asset inventory requests run on the background
lane so completion and document edits remain responsive. Signal, sprite, and
state-machine inspection still use synchronized compiler snapshots rather than
extension-side source scans.

See [Entity Component Systems](ecs.md) and
[Object Pooling](object-pooling.md) and [Audio Systems](audio.md) for the corresponding runtime APIs.

### Generated Lua And Running LOVE

**Tua: Open Generated Lua Beside Tua** saves the active source, runs
`tua build` with the extension's selected Tua executable from the nearest
project root, and opens or reloads the emitted file beside it. The command uses
the nearest `tua.toml` source, output, and `main` settings. A failed build does
not open stale output, and an already-open generated file with unsaved manual
edits must be saved or discarded before rebuilding.

**Tua: Jump Between Tua and Generated Lua** uses the emitted
`*.lua.map.json` sidecar to move between source and output lines. Current source
maps provide line provenance, so target columns begin at column zero.

**Tua: Run LOVE Project** builds and launches LOVE from the output directory in
a focused, cancellable VS Code task. `print(...)`, stdout, stderr, and mapped
runtime traceback locations appear in its dedicated terminal. **Tua: Stop LOVE
Project** terminates the active run, and **Tua: Restart LOVE Project** replaces
it. The editor title shows Run while idle and Stop while the game is active.
The **Tua Game Console** also captures game output. Starting the **Debug** run
configuration opens VS Code's Debug Console for the debugger session; see
[Debugging](debugging.md).
The `tua` output channel remains reserved for extension and language-server
messages. Configure a non-standard LOVE executable with `tua.love.command`.

**Tua: Run LOVE Project With Hot Reload** runs [`tua dev`](hot-reload.md) in
a task: the game reloads changed modules each time you save. **Tua: Package
Game...** asks for a `.love`, Windows, macOS, web, or configured custom build and runs
[`tua package`](packaging.md). Platform builds use the runtime in
`tua.love.windowsRuntime`, `tua.love.macosApp`, or `tua.love.webPlayer`;
when that is empty, the command asks for it and can remember the choice.

**Tua: Debug LOVE Project** provides source-mapped LOVE debugging through an
external Lua adapter. See [Debugging](debugging.md) for setup, runtime behavior,
and launch guidance.

## VS Code Commands

**Tua: Run Unit Tests** runs the native Busted-backed test command in a task
terminal. Save source first; see [Testing Tua](testing.md) for backend setup.
Right-click inside a saved Tua function and choose **Tua: Create Unit Test for
Function** to create or open its pending spec under the configured test source
directory.

The type explanation reports the selected expression and its checked type from
the current upstream snapshot. It includes the expected type, resolved binding,
and authored navigation targets when Luau supplies those facts.

The module graph distinguishes value and type exports, external host/runtime
modules, missing and ambiguous dependencies, cycles, and partial/dynamic
export coverage. Export links point to the actual authored declaration
(including a provider behind a re-export). An export without a proven source
location remains visible but has no fabricated navigation target.

Open the command palette and type **Tua**. The most useful commands are:

| Command | Purpose |
| --- | --- |
| **Tua: Initialize Tua Project** | Create the minimum `tua.toml` and source layout without overwriting existing files |
| **Tua: Explain Type / Why Is This Any?** | Inspect the checked expression type, contextual expected type and resolved declaration, then review available quick fixes |
| **Tua: Select Inlay Hint Mode** | Choose full, compact, filtered, or disabled hints |
| **Tua: Open Generated Lua Beside Tua** | Rebuild and inspect emitted Lua for the active source |
| **Tua: Jump Between Tua and Generated Lua** | Navigate through the generated source map |
| **Tua: Run LOVE Project** / **Stop LOVE Project** / **Restart LOVE Project** | Build, stop, or restart LOVE in a focused VS Code task terminal |
| **Tua: Run LOVE Project With Hot Reload** | Run the game and reload code changes while it plays |
| **Tua: Package Game...** | Choose the project and target platform, build a `.love` or fused Windows/macOS package, then reveal its output |
| **Tua: Debug LOVE Project** | Build and debug generated Lua with breakpoints mapped to Tua |
| **Tua: Workspace Symbols by Module** | Browse compiler symbols grouped by module |
| **Tua: Why Is This Module Included?** | Show the active module's shortest root-to-module path |
| **Tua: Organize Imports** / **Sort Imports** / **Remove Unused Imports** | Apply compiler-backed source actions |
| **Tua: Fix All Safe Diagnostics** | Apply safe fixes in the active file |
| **Tua: Toggle Experimental Completions** | Toggle the two top-level experimental completion lanes |
| **Tua: Focus Output** | Open server, build, and runtime logs |
| **Tua: Show Language Server Health** | Inspect revisions, queues, cache rates, warming, stale results, and request latency |
| **Tua: Restart Language Server** | Restart the current bundled or selected server |
| **Tua: Select Server** | Choose the bundled server, a local executable, or a configured path |
| **Tua: Copy Debug Info** / **Report Issue** | Collect version and workspace context for a bug report |

Context menus and explorer views add symbol, hover, asset, and graph-specific
actions when applicable.

## Settings

Project behavior belongs in `tua.toml`; editor-specific behavior belongs in VS
Code settings. Nullable language settings override the project only when they
contain a value.

| Setting | Purpose |
| --- | --- |
| `tua.server.path` | Select the `tua` executable used by the extension |
| `tua.love.command` | Select the LOVE executable used by run tasks |
| `tua.love.windowsRuntime` | Extracted LOVE for Windows folder used for fused Windows packages |
| `tua.love.macosApp` | `love.app` used for fused macOS packages |
| `tua.love.webPlayer` | LÖVE 11.5 standalone player folder used for web packages |
| `tua.trace.server` | Show `off`, `messages`, or `verbose` protocol traces |
| `tua.log.verbosity` | Show `off`, `error`, `info`, `debug`, or `trace` server logs |
| `tua.format.*` | Override formatter settings from `tua.toml` |
| `tua.diagnostics.*` | Override individual diagnostic, inline-ignore, and accepted-global settings |
| `tua.jit.enabled` | Enable conservative LuaJIT shape guidance; disabled by default |
| `tua.ecs.enabled` | Enable or disable built-in ECS analysis; enabled by default |
| `tua.completion.sequenceRanking.*` | Configure experimental contextual completion ranking |
| `tua.completion.multiToken.*` | Configure experimental validated multi-token suggestions |
| `tua.completion.inline.*` | Configure experimental deterministic inline completion and its local sources |
| `tua.fileAssociations` | Index additional glob patterns as stock Lua or typed Luau source |
| `tua.ignoredPaths` | Exclude matching paths from indexing and diagnostics |
| `tua.requirePathSeparator` | Suggest module paths with `.` or `/` separators |
| `tua.preview.enabled` | Enable experimental visual previews; disabled by default |

Trace and log settings update without a restart when supported. Changing the
server path restarts the client with the selected executable.

## Other LSP Clients

Point an LSP client at `tua lsp` and use the workspace containing `tua.toml` as
the root. A client should send incremental document synchronization, workspace
folder changes, configuration changes, and watched-file events for `.tua`,
indexed `.lua`, assets, and `tua.toml` when supported.

### Standard Protocol Surface

| Area | Supported requests |
| --- | --- |
| Synchronization | Open, incremental change, save with text, and close |
| Diagnostics | Push diagnostics and pull diagnostics when the client advertises support |
| Writing | Completion with resolve, hover, and signature help |
| Navigation | Definition, type definition, implementation, references, document highlight, links, symbols, workspace symbols, and call hierarchy |
| Editing | Prepare rename, rename, quick fixes, source actions, code lenses, selection ranges, and folding ranges |
| Presentation | Inlay hints and full, range, and delta semantic tokens |
| Formatting | Full-document, range, and on-type formatting |
| Workspace | Workspace folders, watched files, and will-rename file edits |

Folding ranges include multiline functions, `if`/loop/`do` blocks, table
constructors, multiline type aliases, and adjacent comment blocks.
Semantic tokens for Luau derive from the upstream parser and checked bindings.
Type declarations and function calls are highlighted according to their
syntactic and semantic roles.

### Tua Extension Requests

The bundled VS Code extension also uses version-matched Tua requests:

| Method | Result |
| --- | --- |
| `tua/explainType` | Source-linked type inference explanation |
| `tua/dialoguePreview` | Static authored dialogue sections, text and routes with UTF-16 source ranges |
| `tua/inspect` | Structured document inspector data, including sprite sheets, static state machines, and static behavior trees |
| `tua/assetInventory` | Project assets, metadata, references, and hints |
| `tua/signalGraph` | Typed SignalBus project graph |
| `tua/moduleGraph` | Module dependency and export graph |
| `tua/ecsGraph` | ECS components, systems, queries, and insights |
| `tua/objectPoolGraph` | Object-pool declarations and lifecycle facts |
| `tua/audioGraph` | Static audio declarations with stable item IDs, ranges, source kinds, authored properties, and cue/scene/layer relationships; dynamic expressions stay unknown |
| `tua/builtinDocument` | Generated Lua and LOVE builtin stub source |
| `tua/cacheStats` | Analysis cache, workspace-warming, and experimental pattern-corpus counters |
| `tua/health` | Server revision, queues, cache, pattern-corpus, stale-result, and latency health |
| `tua/resetCompletionStats` | Clear local adaptive completion statistics |
| `tua/localInlineCompletion` | Return a version-bound deterministic inline-completion candidate from enabled local sources |

Rich `.tdialogue` selections also support standard `textDocument/codeAction`
requests with kind `refactor.rewrite.dialogueText` (or its `refactor` parents).
The compiler supplies source edits for emphasis and common named styles, only
within one prose field and without splitting placeholders, escapes or markup.
Plain scripts require explicit `@text rich` opt-in immediately after `@dialogue 1`.
The extension presents these edits through **Tua: Format Dialogue Text** and
persistent [title-bar icon toggles](dialogue/editor.md#format-rich-text-with-the-toolbar).
A `Remove …` action identifies a mark covering exactly the selected content,
including nested styles with the same content boundaries.

**Tua: Preview Dialogue** opens a source-linked conversation reader for the active `.tdialogue`
file. It uses the experimental `tua.preview.enabled` setting. Text and outgoing
choice, fallback, wait, branch and action routes come from the compiler. Follow
destination buttons to navigate sections; source and line-number links open
the authored location, reusing existing source tabs and keeping the preview in
a separate editor group. Speaker bubbles keep consistent sides and accents. Back,
the visited-section trail and Restart from section support inspecting branches. Conditions
can be tested with explicit mock JSON; named placeholders produce preview text with
compiler-owned rich runs. Authored
literal character names and expression portraits are included. The host loads only
bounded local raster portraits from the owning source directory, with optional
`tua.dialogue.preview.portraits` mappings for game IDs. No game handler executes.
Edits and workspace `.tdialogue` file changes refresh the visible view, while hidden
views catch up on reveal. Deletion clears clean-source previews and invalidates
navigation; recreation refreshes them. Dirty buffers remain authoritative until
closed or saved. Closed documents reopen before requesting analysis; obsolete
requests cannot restore cleared content. At the protocol level, a disk deletion
keeps an open document's text, diagnostics and version tracking until `didClose`;
further edits and recreation do not require a second `didOpen`. This also applies
to Luau and Lua buffers. Invalid
syntax clears the previous outline and points to Problems. Large views show at most
200 sections, 100 lines per section and 200 routes per section with an explicit notice.
Use **Apply mock context** to test each condition independently with explicit
`context` and `locals` JSON records. **Use authored view** clears evaluation. These
probes do not simulate conversation traversal. **Test conditions** is collapsed by
default and distinguishes unapplied drafts from applied JSON. **Read** and **Flow**
share section selection; the map highlights incoming/outgoing routes and retains
keyboard zoom and pan controls. It draws up to 40 sections and 80 routes; missing,
ambiguous and undisplayed destinations are omitted with a notice. View choice and
zoom survive same-file refresh. Reader history retains 100 visits, shows the latest
eight, and resets when section labels/order change. No additional parsing or
reachability analysis runs in the extension. Following a route changes only preview
navigation; it does not mutate context or execute the game.

`tua/dialoguePreview` accepts `{ "textDocument": { "uri": "file:///..." } }` and
returns `analysisRevision`, `documentVersion`, and `preview` (null when unavailable
or syntactically invalid). `preview.sections` carries authored text, speaker IDs,
action names and wait durations, optional `character` literal metadata and `rich`
presentation runs (`text`, semantic `marks`, optional timing `annotation`);
choice fields also expose `rich` and `richReason`. Absent rich metadata means plain
fallback. `preview.routes` carries section/line/choice
indices, route kinds, targets and their ranges. These are authored possibilities,
not reachability or observed execution. Semantic project diagnostics remain separate.
An optional `mockContext` parameter contains **JSON text**, not a JSON object.
Omitting it leaves `preview.mock` null. Valid input returns `preview.mock.conditions`
with section/line/choice indices, kind (`branch`, `visibility`, `availability`), a
boolean `value` or `error` message, and source range. Results are independent and
never prune routes. `preview.mock.truncated` indicates the 4,096-condition cap.
Invalid mock input returns `mockError` and null mock results while preserving the
static outline.
`preview.mock.text` contains `texts` (section/line/choice indices, `kind` of `line`,
`choice` or `reason`, substituted `value` or `error`, optional `rich` runs, and source
range), an optional
`bindingError` for argument/binding resolution, and `truncated`. Authored section
text is never overwritten. The core formats up to 4,096 fields, 64 KiB per field,
and 1 MiB combined output. Rich runs use the shared parser and literal argument
substitution without localization
or game presentation effects; numbers use deterministic preview spelling. Older
compilers without mock text support show an update message rather than implied
success. Older responses without rich runs or character metadata retain plain
text and speaker identifiers.

See [mock input limits](dialogue/editor.md#preview-the-authored-conversation).


`tua/inspect` accepts an optional `kind` (`spriteSheet`, `stateMachine`, or
`behaviorTree`). With a position and `fallbackToAll: true`, it returns all
items of that kind when the position matches none and sets `fallbackApplied` in
the response. This lets previews keep cursor targeting with one request.

`tua/assetInventory` accepts `diagnosticsOnly: true` for hidden Assets views.
The response keeps unused-asset diagnostics current and returns an empty
`assets` list; opening the view requests the full inventory.

`tua/setTrace` updates runtime trace configuration. These requests are an
extension integration surface rather than a general stable external API; keep
custom clients matched to the server version. For versioned, read-only tooling
outside the editor protocol, use the shipped stdio JSON-RPC API or MCP adapter
documented in [External API And MCP](external-api-bridge.md).

## Troubleshooting

Start with the [Troubleshooting guide](troubleshooting.md) for missing or slow
suggestions, formatting, module resolution, and runtime problems. The steps
below focus on language-server setup.

1. Open the folder containing `tua.toml`, then confirm the file's language mode
   is **Tua**.
2. Check the Tua language status item for server state, path, version, and
   workspace.
3. Run **Tua: Focus Output** for startup, build, protocol, and runtime messages.
4. Run **Tua: Explain Type / Why Is This Any?** when completion disappears
   because a value became dynamic.
5. Run **Tua: Show Language Server Health** when requests feel stale or slow.
   Its summary identifies failed workspace analysis, a queued snapshot, or the
   highest sampled request p95. These are server measurements; they do not
   include the time for VS Code to paint a suggestion menu. Reload the view
   after a completion or hover request to inspect fresh samples.
6. Use **Tua: Restart Language Server** after changing a development binary.
7. Use **Tua: Select Server** or set `tua.server.path` if the bundled binary is
   unavailable or a local build is required.
8. Use **Tua: Copy Debug Info** before filing an issue.

Set `tua.trace.server` to `messages` or `verbose` for protocol traces and
`tua.log.verbosity` to `debug` or `trace` for server diagnostics. Avoid leaving
verbose tracing enabled during normal use because the output is intentionally
high volume.

If generated Lua cannot be opened, inspect **Tua: Focus Output** for build
diagnostics. If sprite preview is unavailable, enable `tua.preview.enabled`;
ordinary sprite diagnostics and completion do not depend on the preview
setting.

### Shader Graph

Use **Tua: Open Shader Graph** on resolved shader paths or open a GLSL file with
the Shader Graph editor. The graph and text views share a single VS Code
document. Edit values on cards or in the **Inspector**, or drag an output to
a matching input. The Inspector shows the selected source range by line,
validator messages and typed draft ports.
Cards, sockets and wires use the [value colors](shaders.md#connect-typed-sockets)
for the type reported by the graph. A component of a vector uses the scalar color.
[Find in Graph](shaders.md#find-a-node-in-the-graph) uses the current
projection, draft cards and the snapshot's source ranges. Each split has
its own search and camera. Shader Graph reads display labels and descriptions
from optional layout metadata and includes them in the local search index. Pending text edits invalidate the results before
a fresh snapshot arrives.
The editor [traces connections](shaders.md#trace-a-connection) using the wires
shown in the current view, including drafts and connected Code Previews.
Stepping through them and framing a branch with **F** use the current
canvas projection. **I** isolates the traced branch in one split and counts
hidden connections and diagnostics. These actions leave GLSL and layout unchanged.
The extension arranges selected cards using the displayed edges and card sizes.
It saves offsets in the optional layout without requesting a shader edit.
Frames store the label, padding and unique member keys in that layout. A
missing or ambiguous member hides the frame without hiding any cards.
A bend decorates a projected wire. The source, channel, receiving card and
input must still match. The server always receives the original operand ID.
Named reroutes use the same lookup. Navigation follows the current output
and uses. A label in layout metadata never establishes a connection.
Drag an output to empty canvas to search for a compatible node and connect
its chosen input. The shared draft leaves the document unchanged until you
connect the branch to a shader expression. For drafts with saved details,
the planner returns each operation’s ranges in the proposed replacement.
The extension matches those ranges to the resulting snapshot and keeps the
label and description in graph layout. The server receives no note text.

Drag a named **Shader Parameter** or a palette operation onto an input socket
or its label. Matching outputs connect directly. If several channels match,
choose one. A drop on a GLSL input uses the same version-checked edit as
wiring a card. Draft and Code Preview inputs keep the shader unchanged.
Palette and connection searches share local synonyms. Completing a query
with **Tab** makes no edit request. The palette uses the current snapshot's parameter sockets, function ports
and extern or uniform declarations. It follows the focused function and
refreshes on unsaved changes. [Try a parameter connection](shaders.md#use-the-parameters-declared-in-your-shader).
The language server analyzes the unsaved buffer, resolves shared scalar
constants, matches built-in calls to named ports, and connects uniform reads
to unshadowed declarations. It supplies parameter labels for simple functions
and reports typed sockets for unambiguous GLSL expressions. A socket can
include `flow`, a pair containing the producer node index and output channel
(`out`, `x`, `y`, `z`, `r`, `g`, `b`, `a` or `rgb`). These links let the editor follow
unchanged local reads and stage inputs. The target remains the original expression
in the current snapshot. A recognized LÖVE global can carry a socket
`love` pair with its operation and output IDs, for example
`["screenSize", "width"]` for `love_ScreenSize.x`. Clients can request
the operation catalog once with `includeOperations`. The response includes
`examples` keyed by operation or preset ID. Each has an `expression`, a
`units` note and an optional `result` string. Read port types and stage
from the matching catalog entry. The server can identify a typed built-in
call or arithmetic expression with `socket.operation`. A numeric vector port
with `components` accepts that many space-separated float literals in the
draft's `values`. The server validates the count and each literal before
emitting a constructor. An exact catalog
helper has a `function.operation` ID. The compact graph uses its catalog
title and port labels, even when a preset uses the same name. Edit the GLSL
body and it becomes a regular helper. [UV transforms](shaders.md#uv-transforms),
[pixel effects](shaders.md#pixel-effects) and [Fake 3D](shaders.md#fake-3d-sprites)
bind the effect's image and coordinates by position. Sprite samplers pass
the image as an explicit argument in GLSL. Stacked Sprite Sample exposes
Atlas as a separate Image input in the palette.
[Complex and Quaternion](shaders.md#complex-numbers) math and
[seeded random values](shaders.md#seeded-random-values) work in both
shader stages. Symmetry operations use the pixel stage. Tiling Symmetry
exposes local UV, cell index and cell position on the same call.
[Noise, Pattern and Halftone](shaders.md#screen-print-example) are pixel
operations. Truchet Tiles uses a vec2 return and two float outputs for
Index and Mask. FBM Noise reuses Gradient Noise and Simple Noise. Halftone
Color reuses Halftone Mono. Recognition checks each dependency, including
its body and the spelling used at the call site.
[Pixel Perfect and SDF shapes and samplers](shaders.md#eclipse-example)
use pixel-stage coordinates or derivatives. Both SDF Boolean operations
also work in the vertex stage. One call produces Union as its return
value, followed by Intersect and Diff A-B as float outputs.

Multiple results use the return value and typed `out` arguments. A result
with `storage` points to its local declarator in this snapshot. Compact
view folds standalone storage into the matching socket. Syntax keeps it visible. Its `love` metadata
describes the GLSL symbol, compatibility alias and type. For operations
that can be inserted on a wire, `wireInput` names the port that receives
the existing expression. A single-input helper can advertise a matching
`wireType`. The `insertWire` action takes the receiving node ID and an
operation ID or `call:<name>` in `text`. It checks the current document
version, type and scope and proposes one patch for that branch.
The editor [previews the receiving input](shaders.md#insert-a-node-on-a-wire)
from the displayed wire. Holding Alt or Option while moving a canvas card
keeps the existing connections and skips the insertion request.
A socket with `moveInput` identifies the operand index to leave behind
when moving an authored operation. The `moveWire` action takes the
operation ID in `from` and receiving operand ID in `node`. Core checks
both sites in the same block and returns one patch. A `chain` with
`insert: true` uses the receiving operand for the root’s open `wireInput`
and retains its remaining settings and links.
For standard LÖVE stage guards, typed functions and sockets keep their
original syntax indices, including the enclosing preprocessor nodes.

The snapshot's `varyings` list groups names and candidate types with
`declarations`, vertex `writes`, pixel `reads` and `unresolved` references.
Each entry in those arrays indexes `nodes` in this snapshot only. `engine`
identifies LÖVE values and `conditional` flags preprocessor-dependent sites.
When `route` is present, `expression` carries the exact RHS text of the
single direct vertex assignment. A direct write of an offered position
component, such as `pos.xy`, routes to the position parameter and that
component's `channel`.

For shaders with both stages, `stageLink` provides vertex `sources` and
pixel `inputs` (snapshot node indices) or a refusal `reason`. Supported types
are `float`, `vec2`, `vec3` and `vec4` with explicit channels (`x`, `y`, `z`,
`r`, `g`, `b`, `a`, `xy`, `rgb`). Each source includes its `expression`,
`ty`, `channel` and optional producer `node` index. Match both endpoints in
the same snapshot. A varying's optional `route` pairs the producer index and
channel for a traceable direct write. Keep explicit nodes when the route or a
visible endpoint is missing. To preview, send `tua/shaderGraphEdit` with
`action: "passVarying"`, the offered expression as `from`, the destination
node ID as `node` and a fresh varying `name`. To rename, change producer,
replace one read, reuse an equivalent varying or remove an unused varying,
send `action: "manageVarying"` with a typed `varying` payload (`rename`,
`changeProducer`, `replaceRead`, `reuse`, or `remove`). `replaceRead` accepts
only a float literal, a vector constructor, or a visible name with an optional
swizzle whose type equals the varying's type. For pixel-only
shaders (unguarded or single `#ifdef PIXEL`), the snapshot sets
`canAddVertex: true` and `action: "addVertexStage"` previews inserting a
standard `position()` entry. The server checks every choice again and returns
one patch with `stageChanges` containing `declaration`, `assignment`,
`before` and `after`. Apply only after confirmation on the same document
version.

A catalog entry’s `replacements` lists operation IDs with a complete
positional input mapping and the same output IDs and types. Pass one in
`operation` with action `replaceOperation` and the original `node`. Core
rechecks the typed operation in the proposed snapshot before returning
a single token patch with `preserveSlots`.
The `swappable` flag on an operation describes compatible draft inputs.
For authored expressions use `socket.swappable`, which additionally checks
the operands for side effects. Send `swapInputs` with the operation’s `node`.
For `transferConsumers`, `node` is the original producer. Supply a `transfer`
object with its `output`, the new producer `from`, its `channel` and an
`inputs` array of 1–64 unique destination node IDs. The server checks
the existing reads and verifies the new bindings after the combined edit.
Errors identify the selected input by one-based index.
On a blank document, `startFragment` proposes a pass-through pixel stage.
A single-result draft in a `chain` can request a local with `resultName`.
The planner emits the declaration before the consumer and shares it across
whole-value and component wires. An initializer socket's `local` is the node
index of its declared name. Send `renameResult` on the initializer node with
the new identifier in `text`. Core verifies the declaration and all reads
before returning one edit. Ambiguous bindings and unsafe names are refused.
For a connected Code Preview, `tua/shaderGraph` accepts a `previewChain`
with a root output and its upstream draft nodes. It returns the document
version and GLSL `text` without an edit. Connecting the preview onward
uses the original source node and output in the regular edit request.
For rendered previews, `tua/shaderGraph` accepts `probe`, optionally with
`nodes` (node IDs to instrument; all previewable pixel values otherwise).
It returns the document version, `language` (`glsl1` or `glsl3`), and
LÖVE 11.5 GLES `pixel` and `vertex` units ready for WebGL. A pixel-only
shader gets LÖVE's default vertex stage. Each entry in `selectors` names a
node ID, the `index` to send as the `tuaProbe` uniform, its `type`, and
whether it sits in a `branch` or a `loop`. `tuaProbeChannel` (0 for all,
1–4 for one component), `tuaProbeSigned` and `tuaProbeRange` (orange above
1, blue below 0) change the painting without recompiling, and
`tuaProbe = -1` draws the unmodified shader unless one of them is set. `inputs`
lists the externs and uniforms a game sends, and `refusals` explains
requested values that cannot be previewed. In a shader without a vertex
stage, requested values inside helper functions get selectors with a
`helper` node ID: they are captured at a call and shown by every `effect()`
return. `sites` numbers each call from `effect()` to a helper; set
`tuaProbeSite` to one of them, or -1 for the first call per pixel. The optional
`tune` list names up to eight float literal nodes to read from uniforms while
a user edits them. Each entry in `literals` gives the `node`, the uniform
`name` and the authored `value`; set every listed uniform before drawing.
Literals that GLSL needs as constants, and those outside pixel-only code, are
omitted from `literals` and stay unchanged. The probe never edits the
document and keeps the source's line numbers.

To seed preview inputs, `tua/shaderGraph` with `sends: true` lists each
`Shader:send` or `Shader:sendColor` to this shader in game modules that load
it: the uniform `name`, its `value` when the argument is a plain number,
boolean or table of up to four numbers (otherwise `null`), whether it is a
`color` send, and the `site` as `file:line`. Values are read from the
source text, never evaluated, and the request only runs when asked.
Snapshot `controls` identify literal components and binding uses by node
index. The [Controls panel](shaders.md#edit-values-and-expose-parameters)
groups runtime inputs, local defaults and textures. **Show uses** follows
resolved GLSL references to their exact source ranges, including separate
reads on the same line. The panel sends one literal edit at a time. It
checks the next snapshot against the expected source before sending a
queued component edit. For a binding
preview, `consumers` requests possible native Shader sends in up to 32
statically resolved loader modules. Dynamic or indirect consumers can be
missing. The `parameter` edit action checks literal types and binding safety
on the current version before proposing a change. Helper signatures include
port names, types, roles and explicit control defaults. The `subgraph` action
proposes extraction, instance creation, interface updates, custom definitions
and dependency cloning. Both extraction commands return `extractedRanges`,
mapping original node IDs to syntax kinds and UTF-16 ranges in the replacement.
VS Code uses these ranges to carry labels and descriptions into the helper
after the matching document snapshot arrives. For Detach, `detachedNodes`
pairs node indices in the original and proposed snapshots for each copied
helper and the caller. Tua checks the syntax tree structure after renaming
before returning these pairs. Interface and linked instance edits return
`mappedNodes` pairs in the same format. They omit added or removed control markers,
removed input qualifiers and newly inserted statements. For local or extern
renames and scalar or control value edits, `preserveSlots: true` indicates
that projected node indices stay the same. VS Code transfers notes only on
a complete snapshot matching the applied edit. Labels and descriptions stay in the layout.
Interface edits preserve arguments when a port
becomes a control. The optional `replaceInputs` list identifies zero-based
input indices whose literal arguments should take the new default.
The server checks the candidate graph again before returning
one versioned patch. Result handles resolve to existing GLSL locals. A versioned
`tua/shaderGraph` request with `fragment` set to a list of node IDs returns
portable typed operations, internal links and external inputs for copying.
VS Code adds saved custom labels and descriptions from the layout or drafts.
It validates these fields before adding any pasted cards to the graph.
A stage parameter stays in the shader. Its consumer can reference the
declaration ID and output channel through a proven local alias. VS Code stores
the stage and parameter slot in the clipboard and rebinds only a unique match.
The server proposes
versioned patches for typed draft chains, named output channels, explicit
bridges, disconnection, removing a selection, connecting a scalar draft to a float
literal, clearing the shader, palette insertion, subgraph extraction,
whole-shader presets, and wrapping one texture sample. With
`includeOperations`, the snapshot includes `templates`. Each template supplies
a typed draft operation, helper, stage and standalone source. Send its operation
ID as `preset` with `replacePreset`, `wrapPreset` or `insertStage`. The server recomputes
the patch from that recipe at the requested document version.
`resetPreset` changes literal tokens and the noise binding on one resolved
call. `presetImage` takes a texture port and a declaration ID in `from`.
The server checks the signature, original helper body, type and scope. VS Code applies each
patch to the open GLSL document. Cut, Delete and authored wire removal preview
the replacement first. A change to the selection or document invalidates the preview. See [the Shader Graph walkthrough](shaders.md#edit-a-shader-in-shader-graph).

### Shader uniform editing

For a local loaded with `shader "path.glsl"` or
`love.graphics.newShader("path.glsl")`, the first string argument of `:send`
and `:sendColor` offers uniform names with GLSL types and array lengths.
Unread uniforms rank last; `sendColor` prioritizes `vec3` and `vec4`.
Partial names and literal prefixes such as `"ripple" .. i` are supported.

Hover a name to see its declaration, shader location, expected Lua value, and
unread status. Pattern names list matching declarations. Go to Definition
opens the GLSL declaration; names declared in both stages offer both locations.
These features work in Luau and Lua without running LÖVE, and follow saved shader
changes and synchronized unsaved shader buffers. Unknown receivers and
macro-generated declarations stay unchecked. Proven uniform value mismatches report `TL2015`; see
[shader value checks](language.md).

For an optional uniform that may be optimized out on a target, use
`ShaderScan.safe_send(shader, name, ...)`. It checks `hasUniform` at runtime,
skips the send when absent, and warns once for that shader/name pair. Required
uniforms should use `:send` to retain static diagnostics and editor support.

### Shader compilation diagnostics

In trusted workspaces, shader validation uses LÖVE with a headless
`glslangValidator` fallback in `auto` mode. Set `[shaders].validate` to `love`
or `glslang` to choose explicitly.

Validation starts after 500 ms of idle time and does not block completion or
hover. Unchanged inputs and validator identities are cached; replacing a
validator invalidates its results on the next run. Stale results are discarded.

`TL2016` appears on shader lines and loader calls. For compiler errors on
shader code, `data.shader` carries the producing validator, stage (when
known), target, normalized message and original compiler line in `raw`.
Open documents include `documentVersion`. This lets Shader Graph distinguish
a repeated error on a newer overlay from an expired result. Loader summaries
do not duplicate compiler lines. Open shader buffers are
validated before saving; saving, closing, changing references, or changing
`[shaders]` configuration refreshes the results. Missing LÖVE or validator
failures are reported in the language-server log. See [CLI shader checks](cli.md#shader-compilation-checks)
for discovery, limits, targets, and platform requirements.

Other LSP clients must send `initializationOptions.workspaceTrusted = true` to
permit external validation, and synchronize shader text documents to validate
unsaved buffers. The VS Code extension supplies trust and shader synchronization
without claiming GLSL formatting or completion. Restricted Mode never starts
the validator.

### Optional shader editor setup

Open **Tua: Set Up Tua** and choose **Shader support (optional)** to associate
workspace shader files with **LÖVE Shader**. This keeps GLSL Lint from checking
LÖVE sources without their engine headers. The optional Shader languages
extension provides full GLSL highlighting. Restore removes only associations
owned by setup and preserves subsequent manual edits. Nothing is installed or
reconfigured automatically. Validation prefers LÖVE, then glslang.

The setup step’s **Check Shader Validators** button reports LÖVE’s version and
tests a built-in shader with each installed backend. It runs only on request in
a trusted workspace. **Select glslangValidator** saves a machine-scoped
`tua.shaders.glslangPath`; Restore Shader Associations also restores this
selection when it has not been changed manually. Changing this path or
`tua.love.command` restarts the server. LÖVE stays preferred.

## Dialogue scripts

The updated extension registers `.tdialogue` with its own syntax highlighting.
Shared character references support completion, hover, definition navigation and
unsaved overlays through the same project analysis as Tua modules. See
[Dialogue](dialogue/characters-and-audio.md#share-characters-between-scripts) for the import syntax.
Script formatting and cross-language rename are not implemented.
