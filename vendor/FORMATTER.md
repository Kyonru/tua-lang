# Tua formatter dependencies

Tua maintains a local, unpublished StyLua fork:

| Directory | Upstream release | License |
| --- | --- | --- |
| `tua-stylua` | StyLua 2.6.0, JohnnyMorganz/StyLua | MPL-2.0 |

The source baseline is the corresponding crates.io package. The fork retains
the original package metadata and authors in `Cargo.toml.orig` and includes the
MPL-2.0 license text. Binary distributions include the modified StyLua source.
The formatter and compiler share the unmodified [Full Moon 3.0.0 source
package](https://static.crates.io/crates/full_moon/full_moon-3.0.0.crate), which
includes its own MPL-2.0 license and package metadata.

The layout fork preserves trivia and protected string contents, maintains
stable table and nested-call layout, and exposes the existing AST verifier
for range and on-type edits. The table formatter preserves trivia on both
sides of a single-token key. The pinned Luau Frontend owns typed source
acceptance and semantics.

Run `make formatter-fork-check` to test the formatter with plain Lua and the
`luau,luajit` feature combination.
LuaJIT mode also enables full_moon's Lua 5.2 numeric grammar for hexadecimal
fractions and exponents.
The root workspace lockfile governs shipped builds. Standalone fork checks
create an ignored local lockfile.

For upgrades, compare against the pinned upstream source, retain license notices,
run upstream tests where available, and run Tua formatter, parser, emitter,
CLI and LSP suites. Review all AST, traversal, trivia and output-verification
changes. A dependency update must not silently expand the compiler's language.

The shared adapter is `crates/tua-core/src/formatter/stylua.rs`. Add regression
cases in the core formatter corpus, including second-pass stability and emitted
program checks. Range and on-type tests belong in core and LSP. The dialogue DSL
retains its own formatter.

Upstream `.vscode/{extensions,launch,settings,tasks}.json` files use JSONC.
The repository's strict JSON gate reports and excludes these editor settings;
it still validates vendored package manifests and data files. These upstream
settings are not validated as strict JSON or used as Tua's editor configuration.
