# LSP contributor fixtures

The small, medium and large projects use standard Luau syntax with the existing
`.tua` source paths. The medium and large projects explicitly export their
shared type aliases; their ordinary `require("types")` modules remain in the
require graph. The medium project also includes an annotated plain Lua module.

Run the existing protocol profile from the repository root:

```sh
node editors/vscode/scripts/lsp-profile.js target/release/tua \
  benchmarks/lsp/small benchmarks/lsp/medium benchmarks/lsp/large
```

These are editor protocol round trips, not visible editor latency. The large
fixture deliberately contains placeholder image and sound files for asset path
analysis. It is not a runnable graphical LÖVE example. To check emitted runtime
values without decoding those placeholders, build each project and run the
shared Lua oracle from its output directory:

```sh
TUA_BENCHMARK_FIXTURE=small lua ../../verify-runtime.lua
```

Use the corresponding `small`, `medium`, or `large` mode. The oracle supplies a
minimal loader stub only for the large fixture; the small and medium modes
execute ordinary emitted Lua with the real interpreter.
