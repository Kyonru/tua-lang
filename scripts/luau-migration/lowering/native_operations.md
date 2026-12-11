# M3 source-backed Luau operations

The M1 controls established that the pinned Darklua multiple-elseif transform
changed branch order and neither generator could establish the required
comment and source-map contract. This is the bounded source-backed emitter
fallback permitted by the plan, using upstream syntax and compiler legality.
It is not a language parser, separate type engine, formatter, project
resolver, or a license to omit M3's semantic target gates.

## Boundary

- `native_operations.cpp` parses the exact authored module through the
  pinned upstream Luau parser with CST and comments enabled, reads its
  lexer token intervals, and checks compiler legality with the pinned
  upstream compiler (bytecode construction, not VM execution).
- It builds nested source recipes from actual AST nodes/CST positions and
  composes them into disjoint ordered operations against the **original**
  source bytes. It never compares generated text to source to infer origins.
  It does not discover files, invoke require, infer types, execute user-defined
  type functions, or execute project Lua.
- The separate production translation unit is built in the native
  static/shared libraries and worker with `TUA_LUAU_OPERATIONS_LIBRARY`;
  the isolated control executable reads one module from stdin. The
  existing immutable pinned sources remain untouched.
- `tua_luau_lowering_plan(const char*, size_t)` accepts up to 1 MiB of
  authored UTF-8 source and returns an owned NUL-terminated JSON string
  (up to 32 MiB), or null on boundary failure. The caller releases it
  with the existing `tua_luau_spike_free`; no C++ AST pointers or type
  arena contents cross the boundary.

Version 1 result for the authored source `return 1_000\n`:

```json
{
  "version": 1,
  "status": "checked",
  "diagnostics": [],
  "requirements": [],
  "operations": [
    {
      "kind": "number-literal",
      "range": [7, 12],
      "span": {"start": [0, 7], "end": [0, 12]},
      "segments": [
        {
          "text": "1000",
          "kind": "number-literal",
          "anchor": [7, 12],
          "span": {"start": [0, 7], "end": [0, 12]}
        }
      ]
    }
  ]
}
```

Every range is half-open original UTF-8 bytes; every span uses
zero-based line and UTF-8 byte coordinates. A copy means those exact
source bytes, and may intentionally repeat a simple identifier.
Generated text has an authored interval or, for a generated runtime
prelude, null anchor and span. The plan is tied to the exact parsed
source, not merely a length or path. A leading zero-width operation
at byte 0 is allowed only for generated prelude text. All other
operations consume nonempty source intervals in original order.
Outside those intervals, the source is copied unchanged. A nested
recipe must be composed into its containing source copy; arbitrary
overlaps, splitting or silently dropping a child are errors.

Status `checked` means syntax, compiler legality, and extraction passed;
it **does not** mean target semantic validation succeeded. The shared
host must qualify every returned requirement at the corresponding
snapshot before emission:

- `generic-for-iterator`: exact value-expression interval for the iterator;
  establish standard callable iterator/explicit Lua iterator triple using
  resolved upstream facts. Direct generalized table literals are
  rejected, and unresolved generalized iteration cannot be assumed
  portable.
- `standard-runtime-helper`: an additional `helper` field names
  `tostring` or `math.floor`. The generated local captures the standard
  target function before authored local bindings. Shared target policy
  must qualify availability and the standard environment, rather than
  search generated text or change global libraries.

Rejects return no operations/requirements. Upstream syntax and compiler
diagnostics retain their origin and spans; unsupported semantics have
target diagnostics. Extraction failures return `extractor-error`, not
partially lowered source. The renderer validates all ranges, exact source
identity, and requirements before applying the plan.

## Qualified initial recipes

| Syntax | Source operation | Runtime constraint |
| --- | --- | --- |
| Local, parameter, return, loop annotations; type/export aliases; generic type/pack declarations | Erase AST/CST intervals, retain exact trivia/comments. | No type-level expressions evaluated. Remaining runtime import decisions are made from shared resolved binding/module facts. |
| Type assertions | Parenthesized original expression plus preserved trivia. | Preserve one-value adjustment, including a multi-return operand. |
| Compound assignments | Simple identifier copies; captured receiver/key for every field/index target; separate comments and operand copies. | Exactly one receiver/key evaluation, read before RHS, one write even with metamethods. |
| If/elseif expression | Lazy truthy wrapper around the single selected branch. | Predicate order, only chosen branch, false/nil values, single-return adjustment. |
| Continue | Inner repeat plus outer break flag only where targeting break exists. | Nested control targets follow AST loop/function scope. Repeat/until captures needed body locals by actual `AstLocal*` identity, hoists whole declaration groups, preserves initialization/closures/recursive local functions and never renames unrelated shadows. Upstream compiler checks skipped condition-local declarations. |
| Interpolation | Captured operand values, then ordered conversions through local standard tostring; source-backed literal/chunk anchors. | Evaluate all operands before conversions as pinned VM does. Lexical tostring shadow is not invoked. Captured-expression bound of 64; runtime standard-environment requirement. Backticks without interpolation use the pinned constant-string lexer kind. |
| Modern numeric literals and string escapes | Pinned decoded value, finite round-trip decimal or Lua 5.1-safe quoted bytes. | Nonportable escapes (including valid Luau unknown escaped bytes) decode from the actual upstream AST; preserve ordinary portable escape spelling. Raw strings containing lone CR bytes use actual decoded bytes; CRLF/ordinary raw spelling stays copied. Reject nonfinite/overflow literals. Hex fractions are outside this upstream pin's grammar. |
| Numeric floor division | Standard floor of finite literal numeric operands (including unary minus/group), RHS nonzero, finite quotient. | Reject dynamic operands, zero/overflow, compound floor assignment; do not erase metamethod behavior or pretend unknown numeric types suffice. |

The pinned grammar governs availability; no fast-flag extension is
enabled to accept additional newer features. Type functions and
runtime-significant function attributes are rejected, not silently
erased. Neither the extraction stage nor this test qualifies runtime
globals/members, aliases, helper injection, canonical require rewrites,
LuaCATS emission, formatter edits, final project publication, or
editor/debugger protocol behavior. Those must be tested in the
integrated M3 path; this is not an M3 exit claim. The final renderer
also has to validate every emitted module as Lua 5.1, and the
runtime checks below separately establish only the listed behaviors.

## Reproduce the evidence offline

Use the M1 archives/control build and M0 host runners. The script
revalidates the exact archive checksums and every regular extracted
source file, compiles both the standalone and library modes with
warnings-as-errors, runs the authored inert fixtures on pinned Luau,
and independently applies the source operations and runs the emitted
Lua on PUC Lua 5.1 and the stock LÖVE-linked LuaJIT runner.

```sh
e=internal/luau-migration-evidence
python3 scripts/luau-migration/lowering/native_operations_verify.py \
  --deps "$e/m1/deps" \
  --out "$e/m3/native-operations-verify-new" \
  --lua51 "$e/m0/projects/deps/lua-5.1.5/src/lua" \
  --luac51 "$e/m0/projects/deps/lua-5.1.5/src/luac" \
  --luajit "$e/m0/projects/luajit-runner"
```

The local macOS arm64 run at
`internal/luau-migration-evidence/m3/native-operations-verify-07` passed
14 positive differential fixtures, all parsed separately by PUC
`luac -p`, and 12 negative upstream/target/legality fixtures. It
established deterministic plans and byte-exact copied segments,
anchored generated segments, repeated identical statement origins,
UTF-8/CRLF coordinates, preserved comments, and real error-line
provenance after a combined continue/compound expansion. The escape
regression distinguishes actual unknown escaped bytes (including a
separately escaped space after `\z`) from literal backslashes
followed by u/q, and verifies exact copied spelling for the latter.
The raw-string control verifies leading, embedded and LFCR lone CR
bytes against the pinned VM, while retaining the portable CRLF raw
token as an exact source copy. The pinned
VM reported authored zero-based line 4; Lua 5.1 and LuaJIT reported
generated zero-based line 9, whose actual copied interval was
authored bytes [94, 131). Another candidate on that generated line
was the compound operator anchor [91, 93); the script retains both,
rather than claiming a line-only runtime frame identifies an exact
expression.

- Luau revision: `54a2ea00831df4c791e6cfc896a98da75d1ae126`.
- JSON headers from luau-lsp revision:
  `cfa5c378c6370f0eca852910e6fbdf8e4d8921c6`.
- Extractor source SHA-256:
  `b95645726de1edb6ee37ae4331b0bf80f7eb5410afd1f7b2a557ea8fd071c52e`.
- Standalone executable SHA-256:
  `cbe63625a2429fcbe84ed65bcc316c63246c9ed07149ab1e11137609c511efcb`.
- Production-macro object SHA-256:
  `ea185c596be95e430e13687135ee704a40a1231d04ecc12fa0383b4cd4132e41`.
- Harness SHA-256:
  `9a124a1d8e314c84276e0d566ceaca3f9592bc9d419c7b2bf098bc55e8212821`.
- Complete report SHA-256:
  `5dece78a0cf46537254e2d0119f2a23c1ad03a165ae2954122a9e9144a70df86`.

The report records every module source, plan, Lua output, VM trace
and library artifact checksum. Full plans/maps/runtime traces remain
in the ignored evidence directory. Other host build/runtime
qualification belongs to the integrated migration gate.
