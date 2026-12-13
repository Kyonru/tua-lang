# Migrate a Tua project to Luau

New projects created by `tua init` use standard Luau. For existing projects,
adopt Luau explicitly with the steps below. Use matching Luau-enabled CLI
and editor builds. The remaining qualification gates are tracked in the
[execution ledger](plans/luau-migration-status.md).

The explicit `language = "legacy"` selector requires the 0.12.0 toolchain.
When the 0.13 candidate reports that selector, use the conversion workflow
below before changing it to `language = "luau"`.

Tua adopts standard Luau syntax and upstream type analysis, with generated
LÖVE and Tua helper contracts and trusted game-domain rules. The emitted
program remains ordinary stock Lua. You do not install a Luau VM, Roblox
libraries, or another language server to run your game.

## Keep a reversible checkpoint

1. Keep the original source, configuration, dependencies, assets and working
   tool version in a version-control checkpoint. Save a baseline build,
   tests and any reproducible native replays you depend on.
2. Make a separate review copy of the project. Never overwrite the only
   original sources. If an existing output directory contains authored Lua
   overrides or old helper files, preserve those too; use a fresh output
   directory for the candidate until you explicitly review replacements.
   Tua will not delete or overwrite unowned custom runtimes.
3. Use the matching Luau-enabled build from [Installation](installation.md).
   In the **candidate** `tua.toml`, set:

    ```toml
    language = "luau"
    ```

    All typed files in that project use the same language. Both `.tua`
    and `.luau` are supported, including mixed imports. No rename is
    required. Ordinary `.lua` remains ordinary Lua with its existing
    LuaCATS interop; `.d.tua` and `.d.luau` are analysis-only interfaces.

4. Review mechanical edits and migrate semantic patterns before calling
   the compiler. The independent review planner below can help identify
   candidates; it does not prove runtime equivalence.
5. Run `tua fmt`, `tua fmt --check`, `tua check`, `tua build`, and
   your tests. Explicitly format/check authored plain Lua paths separately.
   Compare generated behavior under the actual target, including a stock
   LÖVE launch for games, and check editor navigation/unsaved edits.

## Standard replacements

| Legacy construct | Standard Luau authoring |
| --- | --- |
| `Item[]` | `{ Item }` |
| Optional field `name?: string` | `name: string?` |
| Positional tuple type | A return pack `(A, B)`, or a suitably typed table with a real runtime representation |
| Erased string enum | A literal union `"idle" \| "run"` |
| Default parameter | Explicit parameter `T?` and a nil check in the function |
| Custom class, superclass, `Self` | Ordinary prototype tables, explicit receiver type where necessary, metatables and constructors |
| Protocol, generic bound | Structural table/function type and standard Luau generics |
| Runtime `is` | A real discriminator, ordinary Lua `type`/metatable check or a suitable domain predicate |
| `import("path")` | Standard `require("./path")` or configured canonical module path |
| `Readonly<T>` | Trusted read-only type function; retain the borrowed view and mutation checks |
| `import type` | An erased type expression over `typeof(require(...))`; see [Modules](modules.md#share-types-without-loading-code) |

Do not replace precise structural or game-domain contracts with `any`,
repeated casts, or routine manual annotations just to satisfy migration.
Luau's contextual callback inference and Tua's trusted domain intelligence
are intended to preserve inferred ECS components, Store watchers, Signal
payloads, Save shapes, shader uniforms and configuration-derived names.

For defaults, preserve the original invocation-time expression and nil
semantics, rather than treating false as missing:

```tua
local function createSpeed(speed: number?): number
  if speed == nil then
    return 120
  end
  return speed
end
```

For prototypes, see [Classes and prototypes](classes.md). Preserve
constructor order, field evaluation, shared method identity, dispatch,
and receiver binding. If a class used to rely on nominal checking, design a
structural contract or actual runtime tag rather than inventing a
compiler-only runtime type.

Type dependencies must not introduce runtime effects. Standard `typeof(require(...))`
inside a type expression is erased; an ordinary value require must still
execute in its original order. See [Modules](modules.md) for type-only
declaration records and recursive groups.

## Runtime compatibility

| Authored source | Target |
| --- | --- |
| Standard Luau syntax, supported target operations | Lua 5.1, LuaJIT, stock LÖVE 11.x according to project target |
| `.tua` and `.luau` | Same typed grammar and checking, ordinary `.lua` emission |
| Ordinary `.lua` | Existing Lua runtime source; optional documented LuaCATS interfaces |
| Declaration-only type files | No executable Lua output |
| `.tdialogue` | Existing source-aware dialogue DSL, typed interfaces and ordinary Lua runtime data |

The project language marker applies to typed sources. `tua check`, `tua lint`,
`tua build`, `tua watch`, `tua dev`, `tua test` and `tua package` require
adoption for the typed inputs they use. Projects using ordinary Lua and
Dialogue can run these commands without a marker. Fresh and cached asset
imports that contain typed sources require adoption before publication into
the source tree.

Compound assignments, supported if-expressions, continue and interpolated
strings are lowered to the selected target. Type declarations and assertions
erase. The Luau VM's runtime-only facilities (including unsupported buffer
and task APIs), Roblox environment, and unqualified iterator or metamethod
behavior are not available merely because the syntax is Luau. The target
catalog validates the selected runtime. User-defined type functions do not
execute in analysis. See [Language overview](language.md) and
[Lua interop](lua-interop.md) for specific restrictions.

## Review planner and rollback

The pinned independent converter is
`scripts/luau-migration/convert.py`. It uses the preserved legacy parser at
`5938117f43834a2d7b745471a11bf7281868ee33`, not the active compiler.
From a source checkout containing that revision and a locked Cargo cache:

```sh
python3 scripts/luau-migration/convert.py build --work /tmp/tua-converter
python3 scripts/luau-migration/convert.py plan \
  --work /tmp/tua-converter --root /path/to/candidate \
  --paths /path/to/relative-source-paths.txt \
  --report /tmp/conversion.json --patch /tmp/conversion.patch
```

The source list is a newline-separated manifest of relative typed file paths.
The report contains exact source hashes, byte ranges, mechanical replacement
text, and explicit manual sites. It makes no source changes. Review the patch
before applying it to the candidate. Comments, unresolved syntax, inheritance,
default evaluation, and type-import ownership can require manual review.

Rollback means restoring **both** the original project source/configuration
and its matching legacy CLI/extension. The last legacy distribution is
0.12.0. You can also rebuild the preserved parser revision in a separate
directory using its locked dependency cache. Restoring a marker in converted
source does not reverse its syntax and type edits.
[Tua 0.12.0 downloads](https://github.com/Kyonru/tua-lang/releases/tag/v0.12.0)
