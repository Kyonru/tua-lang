# Measured stock-host Luau interfaces

The Luau checker needs to know the host that will run the emitted Lua. These
interfaces are analysis-only; do not ship substitute native modules or load
native extensions during analysis. Their availability is taken from
[`config/luau-target-capabilities.json`](../../config/luau-target-capabilities.json),
not from whether the analyzer's own host happens to have a module installed.
See [target capability measurement](luau-target-capabilities.md).

## Ownership

`tua-core::analysis::luau_host_modules::generate_luau_host_modules` returns
owned declarations and virtual interfaces from a configured target. Every
native module has its original Lua `require` key, an internal reserved
`@tua-host-modules/<key>.luau` analysis identity, and an ordered catalog of
member contracts with documentation, origin, and explicit dynamic-boundary
metadata. The virtual stub is not executable project code; it is supplied to
the upstream Frontend as a module containing a typed return. The resolver and
emitter retain the original runtime key. No runtime edge is emitted for the
virtual source itself.

| Target | Measured native modules | Measured initial native globals |
| --- | --- | --- |
| Lua 5.1 | none of the seven extension modules | none of the seven |
| LuaJIT | `bit`, `jit`, `ffi`, `table.new`, `table.clear`, `string.buffer` | `bit`, `jit` |
| LÖVE 11 / LuaJIT | same plus `utf8` | `bit`, `jit` |

An unavailable module is distinguished from a qualified native module. A
measured extension member not represented in the catalog fails generation
explicitly, rather than silently creating an untyped placeholder.

Ordinary Lua globals and library members absent from upstream Luau are
provided by candidate type aliases, also filtered by measured availability.
The native environment installs missing bindings or missing properties on
the actual upstream library table. It does not replace an existing precise
upstream type with a catalog approximation. This covers such stock Lua APIs
as file handles, `io`, `package`, `debug`, and the target-specific
`collectgarbage("isrunning")`, `load`, and `file:read("*L")` contracts.
Missing measured catalog entries are reported as unqualified.

## Contracts and narrow native extensions

* `bit` uses the existing Lua API metadata. Supplemental `jit`, `ffi`,
  `string.buffer`, UTF-8, and ordinary library signatures come from the stock
  interfaces. Known function results, fields, numeric arguments, optional
  values, and ordinary return packs remain typed.
* `table.new` is a fresh unsealed upstream table, just as a new Lua table
  literal is. The trusted `FreshTable` magic function binds this TypeId
  using the actual call scope, preserving independent arrays and records
  without an annotation. The declaration still checks both numeric capacity
  arguments. A generic or sealed empty record alone cannot provide this
  behavior.
* `string.buffer` is represented as an external userdata class, not a
  dynamic table. Its methods preserve the receiver, string/number values,
  length, and concatenation. `BufferGet` projects exact return cardinality
  when the upstream argument pack is finite; truly dynamic cardinality
  preserves a typed string pack. `BufferNew` supplies the exact stock
  options record as upstream contextual type for literal table arguments.
  This is necessary because an expected union of capacity and options loses
  nested singleton `false` information. The native hook does not infer the
  table's properties or check its elements; those remain ordinary Luau
  inference and type checking. Both hooks are attached to the trusted
  generated type's function, not keyed by an authored function name.
* Distinct string-literal overloads in `collectgarbage` and file read calls
  retain discriminants in the pinned solver. A union of singleton literals
  in an overload may select an incompatible return type; it is not used for
  these branches. File reads return optional values where EOF or I/O failure
  can prevent a result. `*a` reads an empty string at normal EOF, but a
  stream error is still possible.
* `utf8` includes typed iterator position/codepoint values and optional
  offset/length results, including the invalid byte-position result.
* The C declaration language, actual native symbol contracts, dynamic Lua
  chunk/environment mutation, and arbitrary serialized object graph shape
  are genuine host/dynamic boundaries. They cannot be inferred from the
  measured availability manifest. FFI's ordinary known boolean, number,
  string, and optional introspection-record results are still typed.
  `string.buffer.decode` returns `unknown` for the unknown decoded shape.

Reference contracts: [Lua 5.1 reference manual](https://www.lua.org/manual/5.1/manual.html),
[LuaJIT extensions](https://luajit.org/extensions.html),
[JIT control](https://luajit.org/ext_jit.html),
[JIT library source](https://github.com/LuaJIT/LuaJIT/blob/v2.1/src/lib_jit.c),
[FFI API](https://luajit.org/ext_ffi_api.html),
[FFI library source](https://github.com/LuaJIT/LuaJIT/blob/v2.1/src/lib_ffi.c),
[string buffer](https://luajit.org/ext_buffer.html),
[LÖVE UTF-8](https://love2d.org/wiki/utf8), and
[UTF-8 Lua library](https://www.lua.org/manual/5.3/manual.html#6.5).

## Verification

`scripts/luau-migration/target/probe_host_contracts.lua` is a standalone inert
runtime fixture separate from analysis. It checks initial module/global
availability, stock file and GC result types, FFI introspection only,
independent allocated table shapes, buffer methods and exact runtime
return cardinality, and LÖVE's UTF-8 behavior. It does not load arbitrary
native libraries, execute C declarations, or dereference native values.

The fixture passed the baseline Tua formatter and `fmt --check` for the
explicit plain Lua file, stock Lua 5.1 parse, and execution in the actual
M0 Lua 5.1.5 interpreter, LuaJIT runner, and installed LÖVE 11 host. For
LÖVE use a disposable project with a `love.load` callback invoking the
fixture and then `love.event.quit(0)`. The native hosts may need an
interactive graphical session. Logs are retained under the ignored
`internal/luau-migration-evidence/m2/host-module-contracts/`.

The focused Rust tests select every measured target, compare exact module
keys and member kinds, verify no global alias is invented, preserve the
catalog metadata and known contracts, and check the true dynamic
boundaries. The feature-gated native test analyzes source using all seven
stock modules in one real upstream Frontend, real virtual-module identities,
the generated host definitions and the same stock environment registration
used by the project session.

This slice does not by itself qualify every stock host operation on every
platform. The measured manifests represent the tested hosts. Heterogeneous
multi-format I/O read packs and custom objects convertible by `__tostring`
need further host-specific precision; general dynamic ABI/chunk/serialized
data boundaries remain explicit. End-to-end emitter/package proof and
systematic target diagnostics are part of subsequent migration gates.
