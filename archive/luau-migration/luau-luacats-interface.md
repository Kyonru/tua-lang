# M2 LuaCATS interface projection

The source-backed generator in
`crates/tua-core/src/analysis/luau_luacats.rs` is an analysis boundary for
mixed Lua/Luau modules, not a Lua runtime implementation. It uses the
existing LuaJIT source parser and LuaCATS annotation parser/model from
`tua-core`. It does **not** construct the legacy type environment, lower a
legacy HIR, infer ordinary expressions/control flow, execute a library,
or synthesize declarations by parsing human-readable checker output.

Ordinary Lua-compatible source without a LuaCATS contract remains an
upstream Luau analysis input: the existing source-only annotation parser
detects whether a type-bearing contract exists before invoking the LuaJIT
AST parser, and its parsed annotations are reused rather than parsed
twice. The interface generator handles
source-visible annotation contracts and statically visible returned
module shapes. It returns an explicit unqualified issue when known facts
cannot be projected accurately; a broad any interface is not a substitute
for a known contract.

## Owned contract

- `luacats_declared_module_key(declaration_path, source, library)` discovers
  an explicit LuaCATS `@meta` module identity directly from immutable
  source, independently of runtime module resolution. The path must
  be inside the configured declaration library root. Prefix matching
  respects a full namespace boundary. The mapped runtime require key,
  source path, original meta span, and both configured prefixes are
  returned. Duplicate identities in a file or invalid mappings are
  rejected; the caller indexes mapped keys and diagnoses duplicates
  across files. There is no filesystem search.
- `project_luacats_interface(LuaCatsInput)` consumes the shared resolver's
  `ResolvedLuauModule` and the selected annotation source. It verifies
  that a configured declaration's mapped key matches the resolver's
  canonical runtime key. The result owns both analysis and optional
  actual runtime path, canonical and authored runtime keys, the original
  declaration path, and the mapping metadata. It never creates a
  placeholder runtime file for a declaration-only module.
- `project_static_lua_interface(LuaCatsInput)` uses the same
  source-visible representation for an unannotated LuaJIT module **only
  after** the upstream parser has established ordinary source syntax is
  incompatible. Its caller must not substitute a stub for ordinary
  compatible Lua analysis. The tested static subset includes a returned
  record with a hexadecimal fractional number and a function using a
  simple local goto/label before a direct parameter/boolean return pack.
  The known numeric field and boolean second return remain precise.
- `LuaCatsProjection.analysis_source` is Luau interface text. It exports
  source-declared aliases and structural class types, renders the
  statically returned value contract, and returns it from a bottom
  (`error`) analysis-only function. This expresses the actual type without
  fabricating runtime values or casting an any result. The project
  resolver/session can supply it as an immutable source override under
  the already-resolved analysis identity.
- `annotations` and `annotation_diagnostics` retain the original parser
  model and documentation/metadata. The generator uses actual
  `@class`, `@field`, `@alias`, `@type`, `@param`, `@return`,
  `@overload`, `@vararg` and unbounded function `@generic`
  contracts. It retains `@deprecated` and `@nodiscard` metadata for
  later game/editor diagnostics; recognition alone does not implement
  those diagnostics.
- `origins` map generated token or type ranges to original source byte
  ranges. Both are zero-based half-open ranges into their respective
  immutable UTF-8 strings; the original includes any BOM and CRLF.
  Named fields, classes, aliases, function contracts, receiver positions,
  parameters, returns, overloads and generics have source-backed ranges.
  The generator retains parameter documentation, callable prose docs and
  annotation metadata. The smallest enclosing origin wins for nested
  ranges. Generated and authored type spellings may differ in length;
  a source-map consumer must map to the original *range*, not interpolate
  offsets within it. Synthetic glue lacks an independently authored
  range; a generated-definition failure should be reported as such,
  not fabricated as a source diagnostic.

## Qualified implementation slice

The generator uses the actual selected Feel and HUMP declarations from
`examples/love-tua/lib/feel/types/feel.lua` and
`examples/type-libraries/hump/timer.lua`, not manually recreated
contracts. It builds exported class/alias shapes, returned records and
functions, direct local aliases, nested statically assigned member
records, declaration/assignment function forms, explicit dot and
implicit colon receivers, `Self`, structural inheritance, repeated
function-valued fields and overload intersections, contextual callback
function types, optional parameters, typed varargs, literal unions,
array/dictionary annotation types, complete multiple-return packs,
and unbounded first-order function generics. Overload-only declarations
do not gain a fictitious untyped base signature. Genuinely unannotated
Lua parameters use the documented intentional dynamic boundary, recorded
as such in source provenance rather than replacing a known annotation.
Class value attachment requires a contiguous block directly preceding
the value; a separately declared instance schema is not the module
constructor merely because it occurs somewhere in preceding comments.
The actual HUMP returned Timer table and HumpTimer instance remain
separate contracts, while Feel's adjacent class declaration retains its
module identity.

Ordinary LuaJIT control flow and number suffixes inside a function body
with an explicit return/type contract need not enter the generated
interface. The original Lua source remains the runtime input. A computed
returned record, an unresolved nested member owner, or a visible call
that may dynamically assemble a returned record is explicitly
unqualified. A simple direct literal/parameter return pack can be
preserved without analyzing a body; an unannotated computed return with
no static interface must use upstream body analysis or a more complete
source projection, not a guessed type.

The original focused default-core test command passed 18/18 tests
(including six new pure projection tests and twelve established
LuaCATS/parser/emission controls):

```sh
CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 \
  cargo test --locked --offline -p tua-core --lib luacats_ -- --nocapture
```

An additional feature test
`luacats_generated_interfaces_drive_actual_upstream_checking`
drives the actual native session with the generated Feel, HUMP and
custom interfaces, a typed consumer, real callback member types,
overload/return/generic facts and negative controls. This verifies actual
upstream checker behavior separately from Rust generator text tests.
The final feature suite passed 21/21 (nine new LuaCATS controls and
twelve established parser/emission controls):

```sh
TUA_LUAU_SPIKE_NATIVE="$PWD/internal/luau-migration-evidence/m2/native-libs/static" \
  CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 \
  cargo test --locked --offline -p tua-core --lib \
  --features luau-migration-spike luacats_ -- --nocapture
```

The real upstream result checks:

- Feel's amount number and cue parameter contract.
- HUMP's unannotated contextual during callback dt and remaining as
  numbers, optional after argument, separate constructor and instance
  contracts (calling Timer:clear() fails).
- Actor's inherited id member and recursive Self field, contextual
  callback body and upstream id completion, callable-field overloads,
  ordinary generic identity/table field propagation and typed varargs.
- Unannotated LuaJIT static interface numeric field and boolean second
  return pack without executing or changing the original source.
- Wrong Feel payload, timer delay, constructor/instance method confusion,
  overload input, callback member assignment and literal overload
  selection all produce real checker diagnostics on the original
  consumer.

The first negative run discovered an upstream overload supplemental
diagnostic with an empty module name ("Available overloads: ...").
The owned native boundary correctly rejected that foreign diagnostic.
The native adapter now attributes supplemental errors to the actual
containing freshly checked upstream Module (not a guessed request entry);
the final run verifies their original importer identity. No error
ownership validation was weakened.

Evidence: `internal/luau-migration-evidence/m2/luacats-interface/native-tests.log`
SHA-256 `166923d620db182f6949dc824d11ddd619d15aa97ae1039db4d646193e9a1dbd`;
linked native static adapter SHA-256
`f8b83c0e734eaa4db5e6335c13d188352fd213f324bec9591e242c7a99a374ba`.
The integrated project resolver/source override evidence is recorded
separately in the migration ledger.

## Remaining gates

The following are deliberate limits, not accepted shipping regressions:

- Modules without type-bearing annotations are left to upstream ordinary
  analysis unless it rejects their LuaJIT-only syntax. The static
  interface mode preserves known direct literal/record/function shapes
  only. LuaJIT long-long/imaginary literal suffixes denote cdata rather
  than ordinary numbers and are explicitly unqualified without a user
  contract; a top-level goto that may skip returned record construction is
  also unqualified. Complex unannotated body inference (e.g. the existing
  `sumOdd` goto-loop fixture), computed exports, dynamic
  metatable/callable modules, control-flow-dependent public fields and
  arbitrary returned expressions need further source-backed syntax/type
  support. They cannot be replaced by a general-purpose stub inference
  engine.
- The interface generator currently handles self-contained LuaCATS
  declarations; it does not yet synthesize type-namespace imports or
  forward ordinary runtime requires/re-exported imported modules.
  External/dotted LuaCATS types and cross-declaration namespace visibility
  need the shared project resolver's canonical import mapping. A
  projected require must never be a runtime dependency unless it
  corresponds to an original runtime edge.
- LuaCATS tuple-as-table contracts, escaped string literal type tokens
  without decoded provenance, unqualified generic bounds/advanced class
  generics, arbitrary indexed property/record forms, and complete
  LuaCATS variable/cast scope semantics remain explicit work. The existing
  parser's documented forms are the input authority; unsupported
  annotation forms must not be quietly lowered to any.
- Every source-backed class/member/parameter origin must be consumed by
  the actual navigation, hover, completion, signature help and diagnostic
  paths. Generated interface names and byte ranges are not user-authored
  bindings. Full LuaCATS editor/ordinary Lua lint behavior is M4/M5;
  actual installed editor and runtime interoperability remain M7/M8
  gates.
- Optional emitted LuaCATS, runtime singleton identity, native syntax
  compatibility, source precedence, declaration duplicate/conflict
  diagnostics, immutable overlay versions and package omission of
  declarations need integrated project tests. Do not retire the existing
  annotation/editor infrastructure before those tests pass.

The existing LuaCATS parser/catalog remains useful domain metadata; this
generator is a bridge into the single upstream type engine, not another
general language implementation.
