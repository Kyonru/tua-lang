# linter

Standard Luau sources with intentional diagnostic examples for declarations,
control flow, library calls, symbols, and directives.

From the repository root:

```sh
cargo build -p tua-cli
cd examples/tooling/linter
../../../target/debug/tua lint
```

The command prints diagnostics and exits with status `1` by design. Comments
next to the examples identify the diagnostic codes. The files use ordinary
formatter output. Layout-sensitive lint cases are exercised separately in
the compiler tests.
