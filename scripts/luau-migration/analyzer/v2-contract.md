# Revisioned Luau boundary (M2)

This is the minimal shared native boundary for opted-in projects, not the
legacy language engine or a separate editor server. The pinned Luau frontend
owns general syntax, binding and type queries; Tua's shared project model
classifies sources and resolves module identities before submitting them.
The M1 full-snapshot probe remains separately available for its experiments.

## Ownership and lifecycle

`tua-core::analysis::luau_spike::LuauSession` owns a native session and a
bounded source-version cache of upstream literal require scans. An owning host
serializes session use. It supplies a current `VfsSnapshot`, classified source
paths, canonical resolved edges, unresolved/ambiguous/confinement issues,
analysis-only definitions, strictness, enabled trusted native domains, entry
path and semantic queries. The native resolver never discovers project files,
executes game code or evaluates user type functions.

The session compares exact `VfsSourceVersion` values (including VFS lineage),
trusted analysis-interface identities and canonical edges, then sends only
changed analysis source bytes, deleted source IDs,
changed/deleted resolution edges and changed settings. A same-revision query
cannot mutate the accepted snapshot; a stale revision cannot overwrite a newer
one. A different VFS lineage requires a clean native session. An owned
`LuauAnalysis` preserves its source version stamp, diagnostics, query results,
usage and binding facts across subsequent edits. No borrowed native arena
pointer or untyped `serde_json::Value` crosses the public Rust semantic API.

The production host retains one immutable VFS snapshot for the exact current
revision, COW source-version-map identity and VFS options. The classified
resolution, generated host settings and definitions belong to that same
identity. A crate-private prepared-input token permits an empty host delta
only when that exact qualified resolution and immutable source identity are
retained; public lower-level callers still run the complete consistency
validation. A new revision or conflicting source/settings cannot publish
facts from the prior token.

The native transaction separately increments its content generation only when
a changed input snapshot has been accepted. One bounded prepared request and
preflight fact set may be reused for that exact content generation and
recovery mode. A real source projection keeps the original entry identity;
an unapplied projection can check another classified entry directly in the
same retained resolver/Frontend. Authored query coordinates are remapped only
once per actual request. The normal cancellable upstream check and all actual
domain/editor operations still run; already clean modules are not checked
again. Cancellation after input publication but before analysis cannot reuse
an older prepared generation. Reset/rebuild or rejected preflight invalidates
the retained preparation. Metrics distinguish `hostInputsReused`,
`preparedSnapshotReused`, `preparedEntryChanged`, transferred/validated and
actually checked module counts. These describe work, never substitute for
semantic evidence. LSP `tua/cacheStats.nativeLuau` reports the latest
completed session revision/status and actual metrics, or explicit busy
while a native request owns the session; it does not invoke analysis.

One cloneable `LuauCancellation` owns one native atomic cancellation token
for the request lifecycle. Cancellation does not require a polling thread per
request; a scheduling owner can cancel while the native call is in progress.
The old M1 research ABI retains its original poller. Cancellation is sticky:
a new request needs a fresh token. The sender retains its token until the
native call returns. Rust rejects a result if cancellation was delivered
before publication.

## V2 wire protocol

The trusted Rust caller serializes UTF-8 JSON into
`tua_luau_session_apply(session, input, length, cancellation)`. Its native
response is an owned NUL-terminated UTF-8 JSON buffer, released with
`tua_luau_spike_free`. Session and cancellation handles use the existing
owned allocation and release ABI; V1 and V2 requests must not share a session.

Initial snapshot or source change (example; a later delta omits unchanged
settings and collections may be empty):

```json
{
  "version": 2,
  "revision": 1,
  "baseRevision": null,
  "entry": "src/main.tua",
  "sourceChanges": {
    "src/main.tua": {"version": 42, "role": "authored", "text": "return 7\n"}
  },
  "removedSources": [],
  "edgeChanges": [],
  "definitions": "",
  "strictness": "strict",
  "moduleStrictness": {},
  "nativeDomains": [],
  "domainProjection": "",
  "queries": [{"id": "hover", "line": 0, "column": 7, "complete": false}]
}
```

- A fresh V2 session requires a null base revision and all settings.
- Later changes identify the exact accepted base revision and a newer
  revision. An unchanged query can reuse the accepted revision.
- Native analysis-content versions are positive and monotonic per session;
  a version cannot be reused for different text or source role. Authored
  VFS identities remain separately checked and retained in Rust, including
  original declaration sources used by an analysis-only interface. Wire
  role is `authored` or `luacats-interface`; older V2 probe requests omit
  the role and default to authored.
- An authored source change can carry `generatedDataInsertions` for marked
  generated data or qualified LuaCATS contracts. Each insertion provides a
  UTF-8 byte offset and trusted standard Luau type syntax derived by core
  from the same source version. LuaCATS alias declarations preserve the
  authored name as the checked declaration token. An insertion may include
  `copiedTypeNames` triples with the authored byte offset, insertion-relative
  byte offset and length. The boundary verifies the bytes match. Definition
  and hover queries on these LuaCATS names use the matching checked Luau type
  reference. The retained projection applies the insertions during analysis,
  and native diagnostic and editor ranges return to the original bytes.
  Stock emission uses the authored source.
- Edge deltas use `{"from":"src/main.tua","literal":"./module","to":"src/module.luau"}`.
  A null target removes an existing edge. Every retained edge endpoint must
  remain in the accepted source snapshot.
- Query IDs are unique within the request. Positions are zero-based line and
  UTF-8 byte columns, converted from Tua source positions at the boundary.
- The default full request returns the entry-wide value/type/global/iterator
  uses, import bindings and imports. An explicit editor-only request may
  select `includeUsageFacts: false` for nonempty `allowIncomplete: true`
  cursor queries: hover/completion (no operation), definition, type-definition,
  signature, document-symbols, folding-ranges, selection-range or inlay-hints.
  The native boundary rejects any other operation combination with this
  selection. It still returns actual checked query results, diagnostics and
  all qualified domain/asset/shader/loader facts. No whole entry occurrence
  traversal is needed for these operations. The response explicitly marks
  `usageFactsIncluded: false` and omits the six inventory fields; an omitted
  request flag retains the historical full response. This selection is not a
  settings delta. Rust validates both the requested shape and returned fields.
  Lowering, diagnostics, semantic tokens, code actions, static inspector and
  model/project graph requests always retain their full required facts. The
  API hover's source-binding provenance also uses the full response. LSP and
  API completion share the explicit minimal cursor path, not another engine.

The transaction validates limits and source/edge consistency before accepting
the new revision. It publishes the authored input identity independently of
solver success: syntax-invalid edits belong to the new revision even though
their status is `preflight-rejected`. A pre-publication cancellation does not
advance accepted identity. Responses identify `version`, requested
`revision`, `acceptedRevision` (null before an accepted initial snapshot),
`status`, diagnostics and queries. Checked full responses carry usage and import
facts (the narrow editor selection is explicit above), and metrics expose
transferred source/edge counts separately from
validated and solver-checked modules. Stale or conflicting transactions do not
mutate accepted input. Transport/adapter errors reset the Rust session; the
next analysis sends a full classified snapshot.

Current explicit ceilings: 4,096 sources; 1 MiB per source; 8 MiB definitions;
131,072 resolved edges; 64 queries; 32 MiB authored snapshot and separately
serialized delta; 64 MiB owned response. Bounds protect the tool rather than
silently truncating semantic results. The upstream per-module check limit and
cooperative cancellation remain active. V2 removes the M1 128-module research
ceiling; original representative performance and final native/editor gates
still apply.

## Facts for target checking and lowering

- Diagnostics carry distinct syntax, compiler, target, definition, upstream
  type or domain origin, module identity, range and severity.
- Direct literal require scans mark `typeOnly` only for erased AST type
  expression context (not a guess based on later namespace uses).
- Local value uses carry the exact upstream AST declaration span. Globals are
  lexical global uses, not proof of the original host value in the presence of
  global reassignment. Uses inside erased type expressions are marked
  `typeOnly`.
- Type namespace uses carry the authored prefix range and a declaration span
  only when upstream scopes establish a safe identity. An absent declaration
  span is not permission to infer a binding from spelling.
- Import bindings carry the authored local binding, statement and require-call
  ranges, literal and canonical target for the supported import shape.
- The Rust boundary validates authored usage spans and canonical source IDs.
  Diagnostic codes and explicit unqualified-domain reasons retain their
  authored locations. Query binding locations do not yet universally identify the declaration
  module; navigation requires that additional qualification.

The pure native `tua_luau_scan_requires` parses lexical require sites using
upstream AST identities, not the legacy parser or every possible pair of
project modules. Syntax-invalid scans return explicit diagnostics rather than
guessing edges. `tua_luau_parse_config` delegates .luaurc parsing to upstream,
returning normalized alias metadata, original alias case, optional explicit
mode, parse errors and unsupported settings for the host to handle. Neither
function reads disk.

## Verification

Run `verify_delta.py --library <built-dylib-or-so> --output <ignored-report>`
for direct ABI transaction tests. With pinned native static libraries prepared,
run the focused core tests under the existing native feature:

```sh
TUA_LUAU_SPIKE_NATIVE=<absolute-static-only-library-directory> \
  cargo test -p tua-core --lib --features luau-migration-spike luau_session_
```

Use the static-only directory emitted by the native build. Keeping the shared
probe library alongside static archives can cause the macOS linker to select a
dylib; the shipping tool must link the native development library statically.
Verify host linkage separately.

These tests exercise warm reuse, typed source bindings and usages, overlays,
stale/conflicting snapshots, cancellation, module rename/edge replacement,
incomplete source recovery, config metadata, UTF-8 positions, type-only usages
and invalid escaped require literals. The direct ABI script additionally
checks a 1,000-reachable-module graph, including empty unchanged delta and
one-source dependency-closure invalidation (functional, not timing evidence).

## Remaining qualification

M2's compatibility materialization sends the accepted source maps into the
single existing native analyzer; later work can consume them directly to
reduce full-map copying. This is not a second solver. Full incremental domain
facts, ordinary incomplete-source editor recovery, declaration-module
identity, complete target legality, native/CLI/LSP/API/MCP dispatch, stable
navigation and production scheduling/performance remain subject to the M2–M8
acceptance criteria. No legacy semantic authority may serve an opted-in
project in parallel or mask a missing upstream feature.

## Effective .luaurc configuration

The M2 core's `analysis::luau_project_config::effective_luau_config` consumes
only the caller's immutable map of canonical `.luaurc` paths and text. The
upstream metadata parser owns syntax and values; no config Lua is executed.
Collection and symlink rejection belong to the shared project workspace.
CLI, editor and lowering must use the same captured configuration revision.

Precedence, from lowest to highest: Tua's default analyzer check mode, inherited
parent .luaurc explicit setting, nearest explicit child setting, then the
upstream source directive (`--!strict`, `--!nonstrict`, `--!nocheck`). An
alias-only config does not reset the inherited check mode. The Tua project
language marker, runtime target, source/require/type-library roots, and target
syntax/runtime checks cannot be overridden by .luaurc or nocheck. Unsupported
settings that would change native defaults are configuration errors.

Aliases are case-insensitive with ASCII normalization, retaining authored
case and declaring config identity for tooling. A relative alias path is
anchored to the directory of its declaring config, not the requiring file.
Descendant alias declarations override the same inherited normalized name;
inherited anchored targets remain unchanged. Alias chains resolve in the
declaring layer's environment, with explicit unknown/cycle/depth errors.
Invalid local aliases do not silently reveal replaced inherited aliases.
Workspace and explicitly configured external roots are hard lexical boundaries;
relative traversal cannot leave and re-enter them. Exact host absolute alias
paths are accepted only if confined to these roots; such paths are
project-local/nonportable. An alias is a lexical base, not a runtime module
selection. The final require must resolve through the shared index to an
admitted module; no ambient filesystem discovery or package search occurs.

Config scope normally begins at the containing directory. Consistent with
the pinned upstream editor's directory-module identity, `init.tua`,
`init.luau` and `init.lua` begin at the parent's config scope, never crossing a
configured boundary. The separate shared module resolver determines @self.

The core rejects duplicate singleton configuration keys and case-insensitive
alias keys within one file (the upstream metadata map otherwise overwrites
them). A narrow lexical duplicate-key guard runs only after successful upstream
configuration parse; it does not interpret values or supply alternative
configuration semantics. Conflicting Tua-owned options, invalid paths,
unsupported settings, lexical escapes, unknown aliases and cycles have
explicit configuration diagnostics. A malformed configuration remains an error
even when parent facts are retained to support useful editing. Resource bounds
are 4,096 config files and source paths, 1 MiB per config, 8 MiB combined config
text, 1,024 aliases per layer, 65,536 materialized effective alias entries,
64 alias-chain depth, and 4,096 bytes per alias path.

Focused core verification:

```sh
TUA_LUAU_SPIKE_NATIVE=<absolute-static-only-library-directory> \
  cargo test -p tua-core --lib --features luau-migration-spike luau_project_config_
```

## Analysis-only imported interfaces

`LuauAnalysisSourceOverride` identifies the admitted native module, its
original authored path and exact VFS source version, owned generated
analysis source and a bounded list of original/generated UTF-8 byte ranges
(`LuauProjectionOrigin`). This supports LuaCATS and explicitly qualified
static interfaces for LuaJIT source contracts while preserving the actual
plain Lua runtime file. Generated interface text is never emitted or run.

The original authored stamp includes the separate declaration path when
it differs from the module ID. Native analysis-content versions are allocated
independently: regenerated interface text sends a delta even if the original
VFS source is unchanged; moving an authored origin without changing its
generated semantic text advances the VFS stamp but does not resend or
recheck the module. A same-revision mutation remains a conflict.

The shared upstream require scanner uses the exact analysis source selected
for that module. M2 imported-interface projections must not introduce require
edges; an unqualified generated dependency is rejected explicitly. Runtime
identity and plain Lua authored source stay with the shared project resolver.
The importer is checked by Luau against the real generated type contract.

Native diagnostic spans on generated interfaces map through the smallest
unique enclosing source-backed origin. Overlapping nested ranges are allowed,
but equal-size ambiguous origins do not fabricate a choice. Type syntax can
change length between the authored annotation and generated interface: map the
whole original range, never interpolate character offsets. Unmapped generated
glue errors are retained as explicit `LuauProjectionDiagnostic` with the
analysis module, original path, generated byte span, origin/code/message and
explanatory reason, not masqueraded as an authored diagnostic location.

Structural type errors can carry `related`, a bounded array of `{module,
span,message}` entries pointing to exact authored required fields. The
checker keeps the original error location and explanation. Core validates
each related module and range against the captured source revision.

M2 does not claim editor queries inside projected interface bodies; such
queries fail explicitly. Entry checking without an authored body query is
supported; its generated uses/import bindings are not published as runtime
erasure facts. The typed result distinguishes the entry role. M4 qualifies
source-backed navigation, Lua body/annotation queries and incremental
projection graph extensions. The imported native check/completion and
origin/overlay tests do not substitute for those host gates.

Upstream secondary overload information can omit its module name. The
production adapter assigns missing names only from the actual freshly checked
module's retained error list, after upstream checking; never infer the owner
from the requested entry. ExtraInformation is reported as informational
severity alongside its actual primary type error. Warm queries reuse the
retained attribution. The ABI transaction suite verifies this in an imported
dependency and repeats the same error on an unchanged request. V1 experiment
response shapes remain unchanged.

## Requested editor details (M4 slice)

An ordinary hover/completion query still has only `id`, `line`, `column`,
and `complete`. Optional `operation` selects one additional operation on
the same retained upstream module, with no editor-detail work on other
queries:

- `definition` and `type-definition` return
  `details: {"kind": ..., "locations": [...], "omittedTargets": [...]}`.
  A location has `module` and an exact `span` in upstream UTF-8 byte
  coordinates. A direct literal require deliberately targets the module's
  file entry with `moduleEntry: true` and zero range; a symbol location
  must be nonempty. Declaration identities come from upstream bindings,
  type aliases, property metadata and the already resolved static module
  edge, never filesystem resolution. Generated domain spans qualify only
  in unchanged copied intervals. The Rust owner maps LuaCATS spans through
  their unique source-backed origins and rejects foreign module identities;
  a virtual/generated declaration without an authored origin is explicitly
  omitted, not fabricated at the importer.
- `signature` returns
  `details: {"kind":"signature","signatures":[...],
  "activeSignature": number?, "activeParameter": number?}`.
  Each signature has a real upstream type label, parameter labels and
  optional active parameter. Original callable type alternatives retain
  declared parameter names and generic/variadic packs. An inferred call
  shape is not appended as a fake overload. Selection uses the checked
  overload identity when available or the pinned Luau-LSP prefix-pack
  upstream subtype operation in a bounded scratch arena. When the parser
  recovers a missing argument after a comma, compatible alternatives with
  that parameter slot take precedence. Optional `authoredParameterTags`
  carries up to 64 real `---@param` comment lines from the checked function
  declaration, with at most 4096 bytes including line breaks. Core matches
  descriptions to checked parameter names. Colon/metamethod receivers and
  the exact trusted Signal-index selector receiver are hidden in a scratch
  display copy. Checked Signal emit signatures can use names agreed on by
  the event's establishing inline callbacks, including unannotated
  listeners. Disagreement leaves the checked payload type visible by itself.

The adapter bounds detail operations to 512 locations/omissions, 256
visited type nodes, 64 signatures, 128 parameters, and 8192 bytes per
display label. Incomplete overload matching uses the existing upstream
cancellation token, a 50ms local deadline and bounded unifier limits;
the all-source preflight still rejects authored type functions before
any trusted type operations. Returned detail kinds must match the exact
requested operation and all active indices and authored source spans are
validated at the Rust boundary. Ordinary queries omit `details`; failed,
cancelled or stale requests cannot publish editor facts.

This slice does not establish references, rename, symbols, builtin virtual
navigation, or LuaCATS body-query parity. Missing generated provenance remains
explicit. Reproduce the actual native checks with
`verify_editor_intelligence.py --library <prepared-shared-library> --output <report>`
and the feature-enabled LSP `adopted_luau` protocol tests.

The lexical reference/rename detail operations use the same checked
`UsageFacts` as target erasure. `references` requires an explicit boolean
`includeDeclaration`; `rename` requires a bounded `newName`; other
operations reject these options. Upstream local binding identity, not
identifier spelling, selects value uses. Imported type namespace prefixes
use the existing upstream scope-qualified binding fact. Generated
contract-only occurrences are not authored references or edits.

- `references`: `locations` plus explicit `omittedTargets`. An
  incomplete/ambiguous reference set is not returned as a complete LSP
  Location array.
- `prepare-rename`: exact `target` location and `placeholder`, or an
  explicit `omission`.
- `rename`: `edits: [{location, newText}]` and `oldName`, or an
  explicit omission with no edits. The pinned lexer validates the
  replacement identifier. Valid source syntax and a conservative AST
  collision/capture check (including unused locals, arguments, loop
  variables, globals and type namespace prefixes) are prerequisites.

The Rust owner verifies every replacement's original text and requested
new name, rejects generated-interface edits, duplicate/overlapping spans
and out-of-snapshot identities, and never applies an edit. The LSP
coordinator separately discards results after source-version or
dependency-revision changes. The lexical slice does not yet claim
cross-module exported type/property references, general globals, or
generic type-parameter rename. Reproduce with
`verify_editor_references.py` against the prepared native library.

The cross-module reference slice qualifies exported and local type aliases
by upstream scope/declaration module+span identity, and named/literal-key
properties by checked upstream property-location metadata (including
contextual table constructors). Same-name but distinct structural properties
and generic parameter shadows are not references. A quoted bracket edit
requires the exact unescaped interior spelling; computed keys or ambiguous
receiver/property identities explicitly block a complete reference/rename
result.

An explicit reference/rename query can lazily check the reverse closure of
the resolved declaration module (bounded to 256 modules, with a local
additional-check deadline). The same retained Frontend and Signal contract
lifecycle check only dirty/missing dependents, restore freshly checked
domain metadata and converge the bounded requested set before publishing.
Ordinary hover/completion/diagnostics do not check reverse dependents.
Metrics retain the actual checker work list and Signal producer/module
metadata; warm reference queries check no modules. No second resolver or
general language pass is involved. Generated interfaces without exact
authored identifier spans remain non-renamable; missing or ambiguous
reference completeness is explicit.

Reproduce the targeted reverse-check, distinct alias/property identity,
contextual constructor, exact bracket edit, dirty dependent computed-key
rejection and warm reuse controls with
`verify_editor_cross_references.py --library <prepared-shared-library> --output <report>`.

Document structure uses dedicated requests over the same checked upstream
source module: `document-symbols` returns nested named AST declarations,
`folding-ranges` returns multiline structural/comment/region spans,
`selection-range` returns exact inner-to-outer AST ancestry, and
`inlay-hints` returns actual inferred local/loop/callback/return types and
qualified call parameter names. An inlay query may supply an authored UTF-8
`range: {start, end}`; other operations reject that option. Generated
domain-only nodes are not outline symbols or hint labels. Structural spans
may enclose generated interior edits only when both boundaries and actual
source content are authored. All ranges and hierarchies are validated
against the exact authored VFS snapshot before LSP conversion.

The existing bounded lexical require scan also owns `symbols`,
`symbolsStatus` (`checked` or `unqualified`) and optional
`symbolsMessage`. These AST-only outlines are retained by source version
and shared through immutable vectors, with a 16 MiB aggregate retained
symbol budget. A structural limit does not reject require discovery or
semantic checking. Workspace symbol search consumes this same cache and
shared project module inventory, not a checker pass or legacy index for
adopted modules; qualified LuaCATS interfaces expose only actual authored
contract origins. Results are fuzzy-ranked and source-backed, bounded to
8192 matches with an explicit request error on exceeding that limit.
Independent legacy workspace roots retain their existing index.

Reproduce checked/source-scan outline agreement, exact selection,
range-limited inlay hints, domain-projected contextual callback hints and
warm zero-module-check reuse with
`verify_editor_document.py --library <prepared-shared-library> --output <report>`.

The `semantic-tokens` detail operation returns sorted, disjoint authored
single-line `tokens: [{span, kind, modifiers}]` (bounded to 65,536).
An optional authored UTF-8 range limits the result. Token kind and modifier
facts use pinned upstream AST name locations, lexical identities, checked
function/property types and host bindings, not source spelling heuristics;
synthetic optional/array type tokens are omitted. A trusted Signal selector
carries its exact original method token provenance, so a checked generated
call can restore authored method coloring without exposing generated names.
Dense coordinate conversion uses indexed UTF-8 lines and copied projection
intervals. The LSP full/delta/range encoding uses the shared UTF-16
serializer and bounded prior full-result cache; edits retain the previous
data only as a delta base, never as a semantic response to a new revision.

`document-highlights` uses the same local/import namespace, upstream type
alias and property declaration identity as navigation, plus actual AST
assignment/declaration occurrences for read/write classification. It does
not check reverse importers. Unknown or ambiguous identities are not
guessed from names; qualified failures are explicit. Reproduce exact
source spans, synthetic-token filtering, property modifications/reads,
Signal method provenance, range limits and warm reuse with
`verify_editor_semantic.py --library <prepared-shared-library> --output <report>`.

`implementation` returns `locations` and `omittedTargets` using the same
authored location format as references. For a callable field declared in a
structural record, it checks the bounded reverse require closure and finds
literal fields with the same checked contextual property identity and an
authored function value. Same-named fields in unrelated records are excluded.
Concrete function selections reuse the checked call hierarchy origins.

The static call hierarchy operations use actual upstream
`FunctionDefinition` module/definition location identities and selected
call overload facts. `call-hierarchy-prepare` returns authored function
items; `call-hierarchy-incoming` and `call-hierarchy-outgoing` return the
revalidated `selected` item plus `calls: [{item,fromRanges}]` (or an
explicit omission). Named initializer functions and table-field callbacks
use their real AST owner selection, even when upstream original-name
metadata is zero-width. Anonymous authored callbacks select their actual
`function` keyword. Dynamic/unqualified calls and generated/host/interface
functions are not guessed static call edges. Incoming explicitly reuses the
bounded reverse dependency check machinery; prepare/outgoing do not check
importers. The LSP retains the original native item identity and revision,
rejects stale follow-up items, and converts exact authored call-site ranges.

Document links consume the shared resolved native require facts and module
inventory. Only the authored literal's delimiters are removed from the
link range (escaping/long-bracket spelling remains intact); type-only sites
navigate to the actual analysis declaration and runtime sites to the
authored runtime source. Shadowed or replaced loaders are not fabricated
links. The indexed source-line/copied-interval view also serves document
structure, preserving exact existing facts while avoiding repeated full
source scans.

Reproduce the call hierarchy, lazy reverse checks, exact initializer/method
selections, overlay changes and projected Signal callback proof with
`verify_editor_call_hierarchy.py --library <prepared-shared-library> --output <report>`.

The `code-actions` query uses actual upstream entry lint warnings and
typed property-case diagnostic candidates, returning bounded owned edit
proposals with their qualifying diagnostic identity and category. Unused
local/function prefix fixes use one AST binding-use/capture index. Removal
of a declaration is limited to a proven pure initializer/closure; removing
an unused import binding retains the exact runtime require expression in
its original position. Unknown/ambiguous type-namespace binding uses block
removal. Actual upstream property correction candidates use exact authored
member ranges; no message-text guess is a fix. Incomplete syntax returns an
explicit no-edit omission.

Missing record methods can produce a `structural-method-stubs` quick fix
inside an authored table initializer. The analyzer uses the checked record
and intersection field types, preserves present fields and declaration
documentation, and leaves incompatible requirements for the author to
resolve. The generated methods throw a placeholder error and preserve the
document's indentation and line endings. The edit qualifies for explicit
quick-fix requests.

The core owner validates the edit/diagnostic relation, applies the same
effective diagnostic/inline-ignore policy as checking, then composes
disjoint source actions. Fix-all is limited to qualified unused-name prefix
fixes; organize/remove-unused-imports remove proven unused bindings while
preserving require calls, comments and runtime order. Sorting ordinary
runtime requires is deliberately not offered because their effects/order
are not generally interchangeable. The LSP returns only these validated
same-document edits from the current revision. Additional legacy syntax
refactors and domain-specific assists remain separate parity work.

Reproduce the positive, capture/side-effect, disabled-policy, warm and
updated-diagnostic controls with
`verify_editor_code_actions.py --library <prepared-shared-library> --output <report>`.

Reproduce exact retained preparation and cursor-response shape parity with
`verify_prepared_snapshot.py --library <prepared-shared-library> --output <report>`
and `verify_minimal_cursor.py --library <prepared-shared-library> --output <report>`.
The deterministic standalone `verify_delta_generation.cpp` exercises
cancellation exactly after publication and before the analysis callable,
using the pinned JSON headers. Actual performance remains the matched
production protocol and visible-editor gates under `../performance/`.
