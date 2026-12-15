# Luau migration records

These are the engineering records for the completed migration. The
[architecture guide](../../docs/architecture.md) describes the current
implementation.

- [Migrate a Tua 0.12.0 project to Luau](migrate-to-luau.md) covers source
  conversion, verification, and rollback.
- [Execution ledger](luau-migration-status.md)
- [Original plan](luau-migration.md), [execution prompt](luau-migration-prompt.md)
  and [frozen inventory](luau-migration-inventory.md)
- [Architecture decision](luau-migration-architecture.md),
  [extension strategy](luau-extension-strategy.md) and
  [game-domain parity](luau-game-domain-parity.md)

Commands in the records use the scripts and output layouts available at the
cited revisions. The maintained native build and direct qualification
commands live with the [analyzer](../../scripts/luau-migration/analyzer/README.md).

## M1 upstream control build

The reference CLI and LSP build and the `--adapter-out` fixture mode are
preserved at revision `af0e3a8189e441804079afe7ff5052e25b5e7ce7`. Use a
separate checkout of that revision and point the build at a copy of the
verified native source archives.

```sh
python3 scripts/luau-migration/analyzer/build_native.py --deps "$DEPS"
python3 scripts/luau-migration/analyzer/verify.py \
  --library "$DEPS/adapter-build/libtua_luau_spike.dylib" \
  --worker "$DEPS/adapter-build/tua-luau-worker" --output "$DEPS/contract.json"
```

Use the `.so` adapter on Linux. For the original projection-cache replay,
pass `--adapter-out "$DEPS/incremental-build"` to the archived builder.
