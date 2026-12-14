# Tua formatter dependencies

Tua maintains these local, unpublished forks:

| Directory | Upstream release | License |
| --- | --- | --- |
| `tua-full-moon` | full_moon 3.0.0, Kampfkarren/full-moon | MPL-2.0 |
| `tua-stylua` | StyLua 2.6.0, JohnnyMorganz/StyLua | MPL-2.0 |

The source baseline is the corresponding crates.io package. Original package
metadata and authors are retained in `Cargo.toml.orig`; local manifests rename
packages to keep the formatting AST separate from the compiler's full_moon AST.
Both directories include the MPL-2.0 license text. Tua modifications to these
files remain under that license. Keep the source of these forks available with
binary distributions; do not describe them as upstream releases or relicense
these files under the root MIT license.

The layout fork preserves trivia and protected string contents, maintains
stable table and nested-call layout, and exposes the existing AST verifier
for range and on-type edits. The parser fork keeps ordinary ASCII whitespace
and token trivia and handles exhausted token streams during Luau syntax
recovery. These packages use standard Luau or stock Lua syntax. The pinned
Luau Frontend owns typed source acceptance and semantics.

Run `make formatter-fork-check` to check the parser without optional features
and test the formatter with plain Lua and the `luau,luajit` feature combination.
LuaJIT mode also enables full_moon's Lua 5.2 numeric grammar for hexadecimal
fractions and exponents.
The root workspace lockfile governs shipped builds; standalone fork checks
create ignored local lockfiles.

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
