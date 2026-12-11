# Standalone migration review planner (M6)

The mechanical planner is a separate, offline migration utility. It builds
against the preserved legacy parser at
`5938117f43834a2d7b745471a11bf7281868ee33`, not the adopted compiler.
It neither requires that the old parser remain in the shipped product nor
runs any project code. Its output is a reviewable patch and source-derived
JSON report; it never overwrites or formats an authored source file.

## Build and review

From the repository root, with the locked Rust dependency cache available:

```sh
E=internal/luau-migration-evidence
python3 scripts/luau-migration/convert.py build \
  --work "$E/m6/converter"
python3 scripts/luau-migration/convert.py plan \
  --work "$E/m6/converter" --root . \
  --paths "$E/m0/inventory/parser-paths.txt" \
  --report "$E/m6/conversion.json" --patch "$E/m6/conversion.patch"
```

The build materializes the exact baseline using `git archive` into an empty
work directory, builds its core with Cargo's locked offline mode, then
compiles the two read-only planners against those exact artifacts. Its
manifest includes compiler commands and SHA-256 digests. Planning selects
only the requested typed suffix (default `tua`) from a newline-separated
manifest of relative paths. Symlinks, missing or unconfined inputs, changed
planner binaries, overlapping source spans, mismatched original bytes and
existing report/patch outputs fail explicitly.

The planner converts source-qualified arrays, record field optionality,
optional parameters and erased string enum declarations to standard Luau
syntax, including nested representable type expressions. It verifies the
canonical legacy token sequence against authored tokens before each edit;
comments inside a proposed replacement force manual review. Parse recovery
is not used for edits. The report preserves original byte ranges, original
and replacement text, source hash, exact inventory and manual sites.

Default argument evaluation, type import ownership, positional tuples,
protocols and generic bounds, classes/inheritance, `Self`, `Readonly`, and
runtime-sensitive operators require semantic review. A mechanical patch is
not a proof of semantic equivalence. Do not use it to replace a precise
contract with a wider type or add repetitive annotations. Review and apply
it only to a candidate copy, retain meaningful library/API and runtime tests,
and run actual adopted `tua fmt`, `tua fmt --check`, `tua check`, `tua build`,
Lua 5.1 syntax validation and stock runtime comparisons.

## Reproduce the qualified fixture

```sh
python3 scripts/luau-migration/verify_converter.py \
  --work "$E/m6/converter" \
  --baseline "$E/m0/rust-baseline-target/debug/tua" \
  --candidate target/release/tua \
  --puc51 "$E/m0/projects/deps/lua-5.1.5/src/lua" \
  --luajit "$E/m0/projects/luajit-runner" \
  --out "$E/m6/converter-fixture"
```

Both compilers format, type-check and build the fixture. Actual emitted Lua
has the same output under PUC Lua 5.1 and stock-LÖVE-linked LuaJIT
(`run\t12\t15`). The controls require no edits for malformed input,
preservation of comments and explicit class manual review, and rejection of
traversal and symlink manifests. It verifies that planning does not mutate
input files. This fixture qualifies the mechanical scope, not the entire
example or tutorial corpus.
