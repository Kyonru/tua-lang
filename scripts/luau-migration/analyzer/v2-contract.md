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

The session compares exact `VfsSourceVersion` values (including VFS lineage)
and canonical edges, then sends only changed source bytes, deleted source IDs,
changed/deleted resolution edges and changed settings. A same-revision query
cannot mutate the accepted snapshot; a stale revision cannot overwrite a newer
one. A different VFS lineage requires a clean native session. An owned
`LuauAnalysis` preserves its source version stamp, diagnostics, query results,
usage and binding facts across subsequent edits. No borrowed native arena
pointer or untyped `serde_json::Value` crosses the public Rust semantic API.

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
    "src/main.tua": {"version": 42, "text": "return 7\n"}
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
- Source versions are positive and monotonic per module; a version cannot
  be reused for different text. The VFS lineage is checked in Rust.
- Edge deltas use `{"from":"src/main.tua","literal":"./module","to":"src/module.luau"}`.
  A null target removes an existing edge. Every retained edge endpoint must
  remain in the accepted source snapshot.
- Query IDs are unique within the request. Positions are zero-based line and
  UTF-8 byte columns, converted from Tua source positions at the boundary.

The transaction validates limits and source/edge consistency before accepting
the new revision. It publishes the authored input identity independently of
solver success: syntax-invalid edits belong to the new revision even though
their status is `preflight-rejected`. A pre-publication cancellation does not
advance accepted identity. Responses identify `version`, requested
`revision`, `acceptedRevision` (null before an accepted initial snapshot),
`status`, diagnostics and queries. Checked responses carry usage and import
facts, and metrics expose transferred source/edge counts separately from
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
  Query binding locations do not yet universally identify the declaration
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
