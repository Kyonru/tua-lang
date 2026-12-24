# Native unit testing

Install Busted for the Lua interpreter you intend to test with:

```sh
luarocks install busted
```

From this folder, run:

```sh
tua test
tua test counter_spec.tua
tua test --filter independent
tua test --tags unit
```

The example has three passing tests: two typed class tests and one plain Lua
spec. Change `assert.equals(13, ...)` to `assert.equals(14, ...)` to see a failure
mapped back to the original Tua line, then restore it.

Tests run in plain Lua through Busted, without LOVE. The runner builds into a
fresh directory under `.tua/`, leaves `build/` untouched, and cleans its temporary
output on normal completion. `tua check` and the editor use the listed diagnostic
globals; `tua test` also supplies Busted globals to its build automatically.

Open `tests/counter_spec.tua` in a trusted VS Code workspace to see gutter play
buttons beside `describe` and each `it`. The suite button runs both Counter
tests; each case button runs only that named test. Discovery does not run tests.

Use **Tua: Run Unit Tests** for the whole project, or see
[Testing Tua](../../../docs/tooling/testing.md) for setup, executable selection, and limits.

The dedicated `tests/` directory is included in checking and formatting, receives
test-scoped Busted types, and is omitted from production builds and packages.
Specs import `counter` from `src/`.

With LuaCov installed for the Busted interpreter, run `tua test --coverage coverage.json`
to export line coverage mapped to these source files. See [testing](../../../docs/tooling/testing.md#measure-line-coverage)
for the report format and limitations.
