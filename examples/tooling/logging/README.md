# Game logging playground

A small LÖVE game for trying Tua's Game Console, structured events, rotating
JSON Lines logs and the on-screen log overlay.

Open this folder in VS Code or VSCodium with the Tua extension and LÖVE
installed. Run **Tua: Run LOVE Project** or **Tua: Run LOVE Project With Hot Reload**, or build and run manually.

```sh
tua check
tua build
love build
```

| Key | Action |
| --- | --- |
| S | Emit an ordinary print, scoped messages, a structured event and a handled logged error |
| B | Emit repeated events to exercise collapse and file rotation |
| F | Trigger a deliberate nil-index error in `src/failure.tua` |
| C | Clear the on-screen overlay |
| Esc | Close the game and flush its log |

The console follows the runtime error back to the authored source. In
`src/failure.tua`, replace the deliberate `nil` with `{ health = 42 }` and
restart the game (or save with Dev hot reload and press F again). Restore the
deliberate failure before running the smoke test.

The game keeps up to three 16 KiB JSON Lines segments in the LÖVE save
directory under identity `tua-logging-example`. Stop the game, choose
**Open log…** in Game Console, and select a file under its `logs` directory.
Filter `position.x` or `enemy.spawned`, select an event and inspect its fields.

Run two managed instances with arguments `host` and `peer` to see independent
session output and separate file histories. The `fail` argument triggers the
deliberate failure after start. The `smoke` argument emits a burst, records a
caught exception, draws the overlay once and exits.

See the [logging overview](../../../docs/tooling/debugging/logging/index.md),
[Game Console guide](../../../docs/tooling/debugging/logging/console.md), and
[logging API reference](../../../docs/tooling/debugging/logging/reference.md).
Run the isolated native smoke test with the installed tools:

```sh
python3 tests/verify.py --tua tua --love love
```

Regenerate the documentation screenshots from the repository root with
`make logging-docs-capture`. Build the CLI first with `cargo build -p tua-cli`
if you do not have a current executable. Set `VSCODE_EXECUTABLE_PATH`, `TUA_REAL_SERVER_PATH`
and `TUA_LOVE_BIN` to the local editor, compiler and LÖVE executables as needed.

Run `make logging-docs-capture-check` to verify the captured PNGs without launching an editor or game.
