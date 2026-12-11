# Native static game inspector qualification

The actual checked StateMachine and BehaviorTree constructor/builder magic
identities authorize static previews. The retained entry is traversed only on
an explicit `inspect` operation and cached until that module is rechecked;
ordinary diagnostic and cursor requests do not build another preview graph.
The original source spans drive the existing shared `InspectorItem` and LSP
protocol. Value selection follows actual upstream lexical binding spans; a
checked top-level setRoot updates its tree, including immutable local aliases.

Computed state-machine configurations have no claimed static graph. Computed
BehaviorTree nodes remain explicit `dynamic` nodes, not simulated runtime
state; the documented 1000-node/64-level bound is preserved. A flat, validated
owned native wire representation avoids recursive JSON depth loss, then the
core projects the existing tree model. No callback, condition or project Lua
is executed.

Exact-pinned isolated upstream report SHA-256
`2d466751f7c8dc8d5e31833d3a6cc008361d5b3a08c2c661d04f181090a21ffa`.
Actual v2 retained native adapter report
`aeebbcc3341e86addf2ca989f13b551ae65d6c49a3bbee74aa126a9459001c33`:
zero warm checks/recaptures, dirty overlay only, imported actual constructor
aliases and source ranges. Actual adopted project CLI formatting/check and
LSP static inspector all-kinds, cursor binding, setRoot, fallback, imported
alias and Unicode/CRLF overlay report
`8b15270d51dcf4f8650be37036fb20fa9cf6503e29d487635a12c4ca428fb714`.

```sh
python3 scripts/luau-migration/domains/inspectors/verify_native.py --help
python3 scripts/luau-migration/domains/inspectors/verify_adapter.py \
  --library internal/luau-migration-evidence/m2/native-libs/libtua_luau_spike.dylib \
  --definitions internal/luau-migration-evidence/m5/fifth-generated-host.d.luau \
  --output internal/luau-migration-evidence/m5/game-inspector-adapter/report.json
python3 scripts/luau-migration/domains/inspectors/verify_cli.py \
  --tua target/release/tua \
  --out internal/luau-migration-evidence/m5/game-inspector-transport
```

These static preview proofs are distinct from the opt-in runtime inspector
and installed editor rendering/freshness acceptance gates.
