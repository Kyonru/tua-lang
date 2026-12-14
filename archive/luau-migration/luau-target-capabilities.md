# Luau target capability evidence

The analysis tool targets ordinary LuaJIT/LÖVE and Lua 5.1 output, not the
Luau runtime. The generated [capability manifest](../../config/luau-target-capabilities.json)
records actual stock host library availability, separate from the upstream
analyzer's general-language semantics and the generated LÖVE/Tua type
catalogs.

## Reproduction

Run the inert development fixture against explicitly selected stock target
binaries. Neither this probe nor arbitrary project runtime code is called
by a CLI/editor/API/MCP analysis operation.

```sh
E=internal/luau-migration-evidence/m0/projects
O=internal/luau-migration-evidence/m2/target-capabilities
python3 scripts/luau-migration/target/probe.py \
  --lua51 "$E/deps/lua-5.1.5/src/lua" \
  --luajit "$E/luajit-runner" \
  --love /Applications/LOVE.app/Contents/MacOS/love \
  --output config/luau-target-capabilities.json \
  --evidence "$O"
```

The LuaJIT runner links the actual stock LOVE Lua framework from M0. Each
host runs in an empty disposable directory; the Lua path/init environment is
removed and the known require-module probes only invoke already loaded or
preloaded stock host modules, never an ambient Lua/C path search.

The local macOS arm64 run verified PUC Lua 5.1.5, LuaJIT 2.1.1700008891,
and stock LÖVE 11.5.0. The manifest includes the probe source hash and
actual globals, standard library members and trusted built-in require
availability. Its SHA-256 is
`1f597bcf791016118a78c7fcba8adbae47b47de533853b7537aec0979458b6e2`.
The formatted repeat produced the same bytes. The plain Lua source passed
the frozen formatter and actual Lua 5.1 parse.

## Important observed differences

| Contract | Lua 5.1.5 | LuaJIT | Stock LÖVE 11.5 |
| --- | --- | --- | --- |
| `table.move` global member | absent | present | present |
| `table.clear` global member | absent | absent | absent |
| `require("table.clear")` | unavailable | function | function |
| `require("table.new")` | unavailable | function | function |
| `bit`, `jit` globals | absent | present | present |
| `require("ffi")` | unavailable | table | table |
| `require("string.buffer")` | unavailable | table | table |
| global `utf8` | absent | absent | absent |
| `require("utf8")` | unavailable | unavailable | table |

The observed absence of a global is not an instruction to reject arbitrary
user-defined globals: target checking must identify the actual resolved
upstream builtin binding and distinguish local/global replacements. The
manifest must not be used as an ambient filesystem resolver or an excuse to
erase known native module types. Generate analysis-only signatures for
available native modules from authoritative metadata, with the actual
runtime require key preserved. A dynamic optional external module remains
an explicit dynamic boundary, not a fabricated stock capability.

This is local capability evidence, not complete M3 target validation. M3
must use the manifest and upstream binding/source facts to enforce target
legality under all strictness/suppression modes, preserve ordinary Lua
passthrough, test aliased/computed accesses, and validate emitted Lua under
both supported runtime families. Cross-platform host qualification remains
mandatory in M7/M8. No runtime Luau VM dependency is introduced.
