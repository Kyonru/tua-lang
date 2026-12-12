# M3 adopted-project formatter qualification

## Decision and pin

The M1 upstream StyLua 2.6.0 comparison demonstrated actual loss of
the comment between a table's named key and its equals token, even
with AST verification enabled. It also rejected a valid stock LuaJIT
hex fraction (`0x1.fp3`). A wholesale upstream dependency swap would
therefore violate the existing formatting and host contracts.

Use the already pinned **vendored StyLua 2.6.0** adapter for both
project modes, with the retained layout/comment/verification patches.
This is a transitional narrow adapter decision, not a second
formatter or semantic engine. The adopted path explicitly selects
`LuaVersion::Luau`, whose lossless Full Moon parser mode has no
`VERSION_TUA` bit. Native Luau checks the authoritative grammar;
Full Moon/StyLua is only the layout and AST-equivalence consumer.
There is no custom dialect parse or project type-check in this path.
Retain the legacy mode separately until M8's removal gate.

Direct upstream base pins (same downloaded package archives as M1):

| Package | Revision | SHA-256 of package archive |
| --- | --- | --- |
| StyLua 2.6.0, MPL-2.0 | `56f9630407f6bf6ee524fb1d7fe71f005a570478` | `266dd1a94f4f6743235c61d05836aac3e9ba034dadf9bf27b9f032f266f3b8eb` |
| Full Moon 3.0.0, MPL-2.0 | `83b6f2957ed63132abcb270dd6f75e685273c02b` | `5bc70b300f9b09c409fa0a68a9f0c3e6b43573e47680d16932a0f8dade11a193` |
| Native Luau parser | `54a2ea00831df4c791e6cfc896a98da75d1ae126` | [Exact analyzer pin](../analyzer/pins.json) |

No newly downloaded package, dependency upgrade or Cargo lock change
is needed for this adapter slice. The existing vendor diff against the
downloaded base includes:

- `formatters/{block,expression,functions,stmt,table}` and
  `src/shape.rs` layout families: expanded
  multi-action statements/blocks, nested callbacks and table grouping,
  canonical width, compact single-action guards and stable indentation.
- `formatters/{table,trivia,trivia_util,general}`: comment/trivia
  ownership around field keys/equals, quote and payload handling,
  blank lines, and related layout repairs. The M1 named-key loss is
  specifically covered by the key/equals trivia-preserving code in
  `table.rs`.
- `lib.rs` and `verify_ast.rs`: explicit grammar selection and
  AST-equivalence/number/literal checks. The host LuaJIT grammar
  uses `LuaVersion::lua52().with_luajit()` rather than the upstream
  LuaJIT-only mode, retaining valid LuaJIT numeric and label syntax.
  This is the existing qualified host format behavior, **not** permission
  to accept Lua 5.2-only syntax in typed Luau projects.
- `formatters/luau.rs` and the vendored Full Moon AST/parser/visitor
  files also retain old Tua grammar extensions for unconverted projects.
  These are still necessary to the legacy path, but the adopted
  `LuaVersion::Luau` excludes the Tua-specific grammar. The later
  retirement audit must remove those branches/features when their
  consumers are gone, and retain only evidenced style/compatibility
  patches with MPL notices and source availability. Do not call
  the transitional vendor tree the final minimal fork.

Two additional regressions were reproduced and patched narrowly in
M3, without a grammar change:

- `formatters/general.rs`: pinned Luau allows unknown escaped bytes.
  Unconditionally removing these escapes blocks the payload guard and
  can **change the value**: `"\z\ "` contains one space in pinned
  Luau, whereas removing the second backslash exposes the space to
  the skipping escape. In the explicitly selected Luau mode only,
  keep otherwise unnecessary escape boundaries; configured quote
  delimiter adjustment still works. Actual native traces verify
  unknown, brace, Unicode and whitespace-skipping escapes.
- `formatters/compound_assignment.rs`: upstream 2.6.0 emitted
  `a += -- comment1` from `a += -- comment\n 1`, swallowing the RHS,
  and similarly commented out the operator after an LHS line
  comment. Reuse the ordinary assignment formatter's existing
  comment hanging and indentation helpers on the compound operator
  token and actual RHS; preserve all operator variants, without
  inventing another formatter.

## Shared contract

`tua_core::formatter::{format_luau_source,format_luau_source_range,
format_luau_source_on_type}` is the adopted typed API, gated by the
native migration build. Caller-selected project grammar applies
equally to `.tua`, `.luau`, configured typed extensions, and a virtual
stdin path. These inputs use existing `FormatOptions` (two spaces,
100 columns, double preferred, LF and final newline by default).
The core shared layout function retains every supported option and
existing spacing/call-parentheses policy.

Every formatting operation validates input syntax with the shared
pinned native Luau require scanner using exactly one immutable document,
without creating a Frontend/type arena, reading disk, traversing
dependencies, or evaluating source. It validates changed output
syntax again, and uses the pinned StyLua full AST verifier plus a
shared string/comment payload guard. The guard includes exact
interpolated string chunk bytes and kind, decoded ordinary string
bytes, and ordered comment content. The Luau raw-string payload
normalizes only LF/CRLF as the pinned lexer does, preserving lone
CR bytes (which stock Lua treats differently). Escapes the existing byte
decoder cannot interpret (e.g. Unicode escapes) remain opaque
except for quote-delimiter escaping, rather than an assumed runtime
value. No unproven string rewrite is accepted.

A StyLua parse/verification failure after native Luau has accepted
the input is an explicit formatter limitation; it is not declared
an upstream language error or interpreted through the legacy grammar.
Incomplete syntax returns diagnostic(s) and no output/edit. Runtime
target restrictions and type errors are not formatting errors, and
formatting does not bypass later semantic/target checking.

Range and on-type edits share the existing conservative local-edit
selection policy. The actual reconstructed whole edited document
must pass the same native syntax, AST-equivalence, and payload
checks. Unsupported/nonlocal changes return no edits rather than
delete/relocate unrelated code. The on-type trigger and line-count
policy is identical to the existing formatter path. No editor-only
formatter or full-project secondary analysis is introduced.

Plain Lua and dialogue remain separate: explicit Lua harnesses use
the existing host LuaJIT profile, and `.tdialogue` goes through the
prose-preserving dialogue formatter. Normal project formatting does
not implicitly rewrite plain Lua assets. In a native-less migration
build, adopted typed formatting must fail explicitly instead of
falling back to legacy Tua; explicit plain Lua/dialogue still use
their independent formatters.

## Current local evidence

The final feature core test snapshot at
`internal/luau-migration-evidence/m3/formatter-03/` passed all 114
formatter tests: 11 adopted (including the eight converted M1
standard source slices, 18 named/indexed key-comment permutations,
commented compound assignment boundaries, standard Luau generics,
packs and defaults, quotes/tabs/CRLF/final-newline, UTF-8 and opaque
escape payloads, raw lone-CR string values, partial edits, incomplete
source and explicit Lua/dialogue separation) and all 103 existing
legacy/Lua/dialogue formatter tests. The existing suite covers the
larger formatter corpus and dialogue emitted-semantics corpus.

- Full 114-test log SHA-256:
  `bab9138d4609c0a9c79cd7c8932b9e125b21784b19ceb18ed2f3066e4e4e5bae`.
- Core API-exported original/formatted runtime fixture: both typed
  sources run on pinned Luau, and their independently source-lowered
  outputs run on PUC Lua 5.1 and actual stock LÖVE-linked LuaJIT.
  All six traces matched `café 3 {literal}`, with assertions for
  single-return casts, multi-return packs, callback RHS comments,
  false/nil branch behavior, unknown escape boundaries and lone CR
  raw string values. Plain LuaJIT hex fraction raw/formatted both
  printed `15.5` (not claimed portable to typed Luau/Lua 5.1).
  Runtime report SHA-256:
  `18810badecfc19ed16fe2b02a633a61df57c9ccc5bbfb32faf6521ed239a1ae2`.
- The final linked release feature CLI passed all 39 project/file/
  stdin/dialect/config/confinement checks, including the eight M1
  standard-source corpus/idempotence checks and a custom-extension
  control. Exact executable:
  `m3/project-build-final/tua-luau-build`, SHA-256
  `625a19a2cf99079a2d6da6c895d1677e39042cb79a287409c5e387143aab2dc5`.
  Report: `m3/formatter-cli-final/report.json`, SHA-256
  `430b87cb1bde8ce0efca4d3e8dde7df3c76e55037259be86375ca048b4276be3`.

This is not a claim of final M3 or installed-editor parity.

### Reproduce

Use the exact native libraries, no dependency downloads, and the M0
VM runners plus the M3 isolated native operation executable. Run the
core tests with a dedicated ignored evidence directory:

```sh
e="$PWD/internal/luau-migration-evidence"
mkdir -p "$e/m3/formatter-new"
TUA_LUAU_SPIKE_NATIVE="$e/m2/native-libs/static" \
TUA_LUAU_FORMATTER_EVIDENCE="$e/m3/formatter-new" \
CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 \
cargo test --locked --offline -p tua-core --lib --features luau-migration-spike formatter::
python3 scripts/luau-migration/lowering/formatter_verify.py \
  --evidence "$e/m3/formatter-new" \
  --operations "$e/m3/native-operations-verify-07/native-operations" \
  --luau "$e/m1/deps/build/luau/luau" \
  --lua51 "$e/m0/projects/deps/lua-5.1.5/src/lua" \
  --luac51 "$e/m0/projects/deps/lua-5.1.5/src/luac" \
  --luajit "$e/m0/projects/luajit-runner"
```

The core runtime test writes only its own inert fixtures when the
evidence environment variable is explicitly provided. The harness
executes those fixtures, not project code during formatting.

For an actual feature CLI binary:

```sh
python3 scripts/luau-migration/lowering/formatter_cli_verify.py \
  --tua /absolute/path/to/feature/tua \
  --out "$e/m3/formatter-cli-new"
```

The CLI checks adopted project formatting/check and both suffixes,
definition sources, scoped plain Lua, dialogue prose, virtual stdin,
configured line endings/quote/indent/final newline, incomplete input
and path confinement. All temporary project source and logs remain
ignored evidence. The LSP integration must independently route the
same API from the actual adopted document/config snapshot and test
range/on-type/protocol/installed-editor behavior. Full example
formatting and grammar-lag audit remain part of M6/M7, not proved by
these focused controls.

### Shared nested-call width regression

A compact `Save.shape(Save.record({...}))` argument could initially hang the
outer parentheses because the infinite-width heuristic hid the inner table's
actual line breaks, then hug them on the second pass. The narrow shared
StyLua actual-width probe applies only to one over-budget nested call
argument, using existing simple heuristics rather than a second formatter.
The adopted core regression and all 12 adopted formatter tests passed. The
actual CLI path/stdin/CRLF/comment/full previously failing Dialogue read-view
fixture idempotence report SHA-256 is
`e13c1ddd141bce66487c2b9fb9edf812fc32764fbf941d76694ca010f7a86d0c`:

```sh
python3 scripts/luau-migration/lowering/formatter_nested_verify.py \
  --tua target/release/tua \
  --out internal/luau-migration-evidence/m5/formatter-nested-final
```

### Prefix-operator comment boundary regression

The shared formatter previously compacted a unary operator's line-comment
boundary and could corrupt the operand. Formatting now retains a real newline
and operand indentation through the shared trivia handling, including
comment-separated unary minus, `not` and `#`. The exact AST verification
remains mandatory. All 13 adopted formatter tests passed, and the final
workspace-linked CLI repeated nested-call fixture/path/stdin/CRLF/comment
idempotence (`52e89764a56a8a7bd432de7b5be2668e10782d2f79aecdafe14095d7fb1936e4`).
The actual vector-length diagnostic transport fixture also passed `fmt` and
`fmt --check` with the previously failing hash/comment boundary
(`5627dccdc12239e86005d56674d392c35e3160f7ce736f94306e6ae9359488bc`).
