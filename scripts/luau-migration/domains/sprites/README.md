# Adopted sprite sheets

The standard Luau constructor uses the retained upstream Frontend and
trusted native Sprite inference. Exact animation and child members, marker
names and callback context are derived from actual checked TypeIds and
bounded authored configuration tables, including single-use lexical
configuration locals. The ordinary input schema and final leaf compatibility
checks remain upstream-owned. Invalid keys, conflicting options, wrong
callback parameters, unavailable source order and unsupported escaping
constructor values are rejected; nocheck does not erase target requirements.
The constructor's real expected configuration and literal name types drive
upstream completion/signature/navigation.

The runtime wrapper consumes the configuration exactly once plus the
native checked original animation/child order. Source-backed token edits
retain table-call sugar, ordinary parentheses, nested expression
composition, comments and debugger maps. The wrapper delegates grid,
animation and playback to the existing replaceable anim8 and tuasprite
runtime contracts. No unused sprite runtime ships.

Qualification:

- `verify_native.py`: 25 exact pinned native semantic/domain cases,
  including invalid configuration and real upstream contextual completion.
- `verify_adapter.py`: actual production retained native v2 calls,
  import/overlay/warm facts, completion/hover/signature/source navigation,
  source-owned runtime construction facts.
- `runtime.lua`: actual PUC Lua 5.1 and LÖVE-linked LuaJIT deterministic
  runtime assertions with a graphics stub.
- `verify_cli.py`: fresh actual adopted CLI formatter/check/build,
  Lua 5.1 parse of all emitted modules, stock graphical LÖVE with the
  existing atlas, honest nocheck target diagnostics and shadow/no-runtime
  controls.

Additional static preview, atlas/path validation, literal-name references
and broad existential-view parity remain part of the M5 acceptance gate.
