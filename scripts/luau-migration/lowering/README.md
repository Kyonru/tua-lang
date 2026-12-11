# M1: Lowering and formatter qualification

This is an isolated **experiment**, not a supported Tua compiler mode. The
main workspace still uses its current parser, checker, formatter and emitter.
This crate is not a dependency of it. It deliberately reproduces two current
Darklua limitations and one StyLua comment-loss regression alongside portable
syntax that works.

## Reproduce

Use release-built binaries from the frozen Tua baseline
`5938117f43834a2d7b745471a11bf7281868ee33` and pinned upstream Luau
(`54a2ea00831df4c791e6cfc896a98da75d1ae126`), a Lua 5.1 interpreter, a
LuaJIT interpreter, and optionally stock LÖVE 11.5.

Acquire the exact dependency graph once during development, then run offline.
From the repository root:

```sh
cargo fetch --manifest-path scripts/luau-migration/lowering/Cargo.toml --locked
export CARGO_TARGET_DIR="$PWD/internal/luau-migration-evidence/m1/lowering/cargo-target"
python3 scripts/luau-migration/lowering/verify.py \
  --out internal/luau-migration-evidence/m1/lowering/new-run \
  --legacy /absolute/path/to/baseline/tua \
  --luau /absolute/path/to/pinned/luau \
  --lua51 /absolute/path/to/lua5.1 \
  --luajit /absolute/path/to/luajit \
  --love /absolute/path/to/love
```

Omit `--love` for headless qualification only. The output directory must not
exist; the harness does not modify the source example projects.
The LÖVE window quits after drawing and validating the converted example
module and Windward flight/draft functions. The runner bounds launch time.
For M1, off-screen-only execution is not evidence of an actual graphics host.

The probe has a separate, checked-in lockfile and no root manifest changes.
It configures `Resources::from_memory()` with isolated one-file inputs,
explicit `**/*.tua` and `**/*.luau` Luau loaders, no bundle, and precisely
the plan's candidate rule list. The rule list is experimental; it is not a
complete target validity check. In particular, user-defined type functions
must be rejected before any semantic analysis, and meaningful attributes
must be validated before the candidate rule may remove them. The probe does
not execute project source to analyze it.

The source-backed fallback oracle is separately verified by the test:

```sh
cargo test -p tua-core --lib --locked --offline \
  luau_migration_spike_if_expression_source_provenance
```

It uses structural source spans, validated `LoweringOperation` replacements
and the unchanged `LuaEmission` model; the test compares exact output
with `fixtures/provenance.expected.lua`. The runtime harness executes
those same bytes on both LuaJIT and PUC Lua. The deliberately unformatted
`formatter.lua` and `provenance.expected.lua` files are test inputs and
expected emission respectively, not authored project sources to reformat.

## Exact dependencies tested

Acquired from crates.io package archives, identified by Cargo checksum and
archive `.cargo_vcs_info.json`. The following are the direct candidates and
the additional parser pulled in by Darklua. The full dependency graph is
pinned by `Cargo.lock` (SHA-256
`7b9e149505a3fa68b69340c799cd6f3f0c131ced4f9bcdd9e964f5e8ac0aa663`).

| Package version | Upstream source revision | License | SHA-256 of crate |
| --- | --- | --- | --- |
| darklua 0.19.0 (library darklua_core) | ec0f536bf8d52e149b0fd80516d57d3240073d22 | MIT | 7345394f4d5ea10b0fbe2bf19b32a2a138cd5efe11c6e6b400dae5fafcb07271 |
| stylua 2.6.0 (library stylua_lib) | 56f9630407f6bf6ee524fb1d7fe71f005a570478 | MPL-2.0 | 266dd1a94f4f6743235c61d05836aac3e9ba034dadf9bf27b9f032f266f3b8eb |
| full_moon 3.0.0 | 83b6f2957ed63132abcb270dd6f75e685273c02b | MPL-2.0 | 5bc70b300f9b09c409fa0a68a9f0c3e6b43573e47680d16932a0f8dade11a193 |
| full_moon 2.2.0 | 47d4bf94104c0de70e26075e0f2c991b97af64ef | MPL-2.0 | a083d6f598bbe9d70e694f2a5cf78f0354678a8c13528da2df6467b089586404 |

Darklua pulls in Full Moon 2.2.0 with the roblox feature, whereas
StyLua 2.6.0 and the probe's Lua 5.1 validator use Full Moon 3.0.0. These are
distinct package versions and grammar intersections, not unified parser
instances. StyLua is built without default CLI/LSP/wasm/editorconfig features,
with explicit `luau,luajit` features. Native Rust/C toolchain and lockfile
qualification succeeded on arm64 macOS only, Rust/Cargo 1.97.1; first standalone
offline release build took 24.80 s (warm Cargo registry, fresh probe target).
Third-party dependencies remain development tooling, not game runtime modules.
Distribution of any patched MPL-2.0 files must retain notices and source
availability; this evidence is not yet a complete production SBOM or
cross-platform release qualification.

## Observations at the baseline host

`verify.py` passed with the prepared dependency cache on macOS 26.6.1 arm64,
LÖVE 11.5, linked LuaJIT 2.1.1700008891 and PUC Lua 5.1.5, running the
actual pinned upstream Luau executable for differential tests. Local evidence
is under `internal/luau-migration-evidence/m1/lowering/verified-native/`.

| Evidence | SHA-256 |
| --- | --- |
| `probe.log` | c51f36f5c80893e0d5520f31f10779a5ab0ee50fff404fff594b01ae5b1d7a57 |
| `love.log` | c44f54c3dc8b3bc19fb08507c83404aa16e363cbe7557c173ce875f3f144e5a2 |
| Both Windward traces | bbcc7d87d403999dd2383d87cb1dcfe2a719667d1f94f7214484d6055596c7f6 |
| Both type-import traces | 367fe78092d66bb5806a34dbd4a58f3a16fc5ea9c6aaa6c3316dfe85ea03b651 |

- All seven converted input fixtures produced identical Lua for the two
  virtual filenames/extensions, validated as Lua 5.1 and passed upstream
  StyLua AST verification/idempotence. The compound fixture comes from
  `examples/features/src/compound.tua`, replacing only postfix array syntax.
  The Luau conformance fixture passed upstream Luau, Lua 5.1 and LuaJIT
  assertions for single evaluation of an indexed compound update, continue,
  false/nil conditional branches, binary/decimal literals, string interpolation
  and type casts on multiple returns. Numeric floor division was tested for
  one negative case, not yet for all metatables, precision or dynamic types.
- The Windward module copies replace `FlightStats`' erased import with a
  local structural copy of the same shape and postfix arrays with Luau table
  types. No runtime algorithm or seed is changed. Keeping
  `upgrades -> flight` as the sole runtime edge avoids loading upgrades when
  flight is required. Both the old build and generated Lua passed the
  `package.loaded` assertions, then matching traces for 64 seeds (all 16
  cards and 3 extra-jump drawbacks) and twelve 36-draft extreme stacks.
  This is a module-slice test, not the full game's reachability replay.
- The declaration-only fixture emits no `contracts.lua` in the old build
  and requires no runtime stub in the candidate. Its side-effecting module
  prints exactly once, after the explicit runtime require, in both builds.
  Explicit local copies of erased types preserve the existing import order
  and absence of runtime loads; this is not a scalable automatic shared-type
  conversion or proof of generated interface parity.
- The stock LÖVE window loaded these actual modules, asserted the game slice,
  drew using `love.graphics.rectangle`, then quit cleanly with code 0.
  The same attempt inside the restricted graphical sandbox aborted; the
  successful run was with local graphical-host permission.

## Why the candidates are not production-ready as-is

**Darklua:** `multiple_branches.luau` is legal upstream Luau, and passes its
assertion. The candidate emits an expression equivalent to
`false and 0 or (true and 2 or (true and 1 or 3))`. This chooses the last
matching `elseif` instead of the first, fails under PUC Lua and LuaJIT, and
can reorder attempted predicates. Upstream's `src/rules/remove_if_expression.rs`
folds the forward branch iterator over the else expression in reverse
semantic order. The included source-backed fallback test instead replaces
the actual keyword token spans, preserving authored branch order, false
values, comments and UTF-8, and passes exact mapped line/range assertions.
It demonstrates feasibility for that one expression form; nested
conditional bindings, allocations, varargs, diagnostics and full
production lowering are not qualified by this fixture.

Generalized iteration also parses in final Lua but attempts to call a table
as the iterator, failing both target interpreters. Syntax validation alone
cannot establish target compatibility; it needs the qualified semantic
target restriction. No automatic `pairs` rewrite is implied.

The public `process` call returns a `WorkerTree`, and the public in-memory
resource output is only code. `GeneratorParameters::generate_lua` calls
`TokenBasedLuaGenerator::into_string` or the readable/dense generator; no
emission-origin map is returned. Tokens internally carry origins, but
the token generator's private `write_token_options` only pads to a later
original line; relocated tokens can share different generated lines, and
generated tokens have no origin exposed through this API. Retain-lines
preserves the sample comments but expands indexed operations and continue
into densely packed, unindented generated statements. The readable generator
discards all sample comments, including those on erased syntax. Neither
generator is an oracle for both source-map precision and readability.
Do not create source maps by reverse matching text or line offsets.

For these cases, retain the validated source operation model until an upstream
correctness and provenance interface is qualified. The existing emitter's
Tua-only grammar/lowering and legacy semantic engine are not required by the
test-only source-backed fallback. It is not evidence yet that any complete
production emitter or analyzer has been replaced.

**StyLua:** the 2.6.0 upstream formatter (explicit LuaJIT mode, full AST
verification) is idempotent for `formatter.lua`, splits crowded statements
and expands its callback just as the baseline formatter does, but silently
deletes the comment between a named field key and its equals sign.
The baseline preserves it. Upstream LuaJIT mode also rejects the supported
LuaJIT literal `0x1.fp3`, while the baseline formats it. Full Moon's
LuaJIT parser selection requires the baseline fork's additional Lua52
numeric grammar, not arbitrary Luau/Lua52 source classification.

Compare the remaining patch families in `vendor/tua-stylua/src` to the
upstream 2.6.0 package: local modifications are in `formatters/block.rs`,
`expression.rs`, `functions.rs`, `general.rs`, `luau.rs`, `stmt.rs`,
`table.rs`, `trivia.rs`, `trivia_util.rs`, `lib.rs`, `shape.rs` and
`verify_ast.rs`. Non-language behavior includes nested/callback table
layout, trivia/comment ownership, line-shape and partial-edit verification,
and explicit LuaJIT grammar. Keep the shared formatter's string/comment
payload guard; AST equivalence alone does not prove payload survival.
The Tua dialect grammar patches are distinct from these still-needed
regressions. A narrower formatter fork or adapter needs full corpus,
range/on-type and dialogue qualification before removing the existing
forks. No release or cutover decision follows from this experiment alone.

### Formatter gates for the experiment

The seven positive authored Luau fixtures are checked for exact equality to
the formatted source as well as a second-pass identical result, with full
upstream AST verification. The frozen Tua formatter cannot format the
converted standard-Luau array in `compound.tua`: the actual baseline command
returned TL0004 (requires native postfix arrays). Therefore, the experiment
uses the explicit Luau formatter profile rather than claiming baseline
`tua fmt` accepted the converted source. The legacy `type_imports/legacy`
fixtures are formatted/checked with the baseline CLI, and the authored
`windward_check.lua` harness is gated separately with explicit Lua filepath
format/check. No shipped Tua project is edited.

### Standard-platform upstream LSP comparison

The real Windward converted source pair was also tested with the pinned
upstream `luau-analyze --mode=strict` and
`luau-lsp analyze --platform standard`. With the original `flight.tua`
module path, neither upstream CLI resolves it (with either the project's
dotted/stem name or a relative require). With a virtual `flight.luau` name
and a relative require, both pass with no diagnostics. This comparison
shows why the production adapter needs Tua's original source identity and
shared resolver; disk renaming is not an authoring requirement.

The separate upstream LSP protocol replay can be reproduced locally:

```sh
node scripts/luau-migration/lowering/probe_upstream_lsp.js \
  /absolute/path/to/pinned/luau-lsp \
  internal/luau-migration-evidence/m1/lowering/upstream-lsp-new-run
```

With those virtual filenames, the real upstream server returned
`function flight.balanced(stats: upgrades.FlightStats): boolean` in hover,
navigated to the virtual flight definition, and completed `balanced`,
`vertical`, and `range` after an incomplete `flight.` edit. An unsaved
change in the imported function return type refreshed hover to
`...: string` without writing the file. The captured local results are in
`lowering/upstream-lsp-standard-2/responses.json`, SHA-256
`8d34080b72c5970c0d8e517f0f4cb6d6c685a282fca5ac016e94c5963e925e8d`.
This is one bounded standard-server protocol proof, not installed editor
UI, production snapshot integration, cancellation or original-URI parity.
