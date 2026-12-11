# M5 Shader nominal asset identity: isolated upstream proof

This slice qualifies the C++ attachment architecture against the complete
generated LÖVE host catalog, not a structural mock Shader definition. The
Rust GLSL/include parser remains authoritative for shader metadata. The
fixture supplies known metadata; no claim of production GLSL extraction or
editor transport parity follows from the isolated worker.

## Mechanism

- The generated catalog's Shader is a real nominal upstream
  `ExternType`. Allocate a trusted per-source Shader subclass in a retained
  session-owned arena. Its parent is the actual catalog Shader TypeId, its
  display name remains `Shader`, and its trusted tags carry only the asset
  identities. Mark it persistent, so upstream cloning of public module
  interfaces retains the same nominal handle. No synthetic authored field
  or fake structural userdata is introduced.
- Attach Magic to the actual generated constructor. At this exact pin,
  `MagicFunction::infer` dispatches before overload resolution and doesn't
  see a function intersection. The two catalog `newShader` variants
  (one string or two strings) admit an exact ordinary optional-second
  superset with trusted validation rejecting non-string, non-nil
  second arguments. Stock LÖVE explicitly accepts a nil second argument;
  the exact optional signature preserves that behavior. The worker asserts the
  actual catalog overload shape before installing this specialization.
  No unrelated LÖVE declaration is replaced.
- Resolve the actual checked receiver TypeId and actual resolved send or
  sendColor function identities after a dirty module check. Validate names
  and vector/matrix/array values against the supplied metadata, using
  upstream checked expression TypeIds and original positional table AST
  facts. Preserve ordinary LÖVE overload checking and inherited methods.
  Unknown/dynamic receivers and unresolved GLSL models have the ordinary
  declared boundary; there is no invented uniform schema.
- A metadata delta identifies only changed source IDs/literal paths. Mark
  modules that really constructed or sent to those asset IDs dirty, then
  let the same upstream Frontend's dependency graph propagate. Keep
  persistent class identities across edits of a shader's contents.
  Missing file literals are tracked so a later added asset invalidates
  the constructing module. No project execution, second type engine, or
  checker-output type-string inference.

Production additionally needs to consume actual AssetIndex/inline GLSL
metadata, map includes and inline declarations to source paths and ranges,
retain shared query facts for all adapters, support incomplete/pattern-name
editor contexts, and preserve real LÖVE/glslang validation and ShaderScan
runtime behavior. The worker is bounded to 128 sources, 1 MiB authored
source, 1024 asset metadata entries, 16,384 uniforms, and 2048 persistent
nominal handles per session. A production session must account for
cancellation and reclamation on reset.

## Reproduce

```sh
python3 scripts/luau-migration/domains/shader/verify_shader_contract_spike.py
```

The script uses the already downloaded Luau
`54a2ea00831df4c791e6cfc896a98da75d1ae126` and Luau-LSP JSON header
`cfa5c378c6370f0eca852910e6fbdf8e4d8921c6` with the exact offline static
Analysis, Ast, Config, Compiler, VM and Common archives from M2. It
compiles only this worker, writes ignored evidence under
`internal/luau-migration-evidence/m5/shader-contract-spike/`, and uses the
actual full generated LÖVE definition file from the M2 project-model
qualification. No source, archive, or evidence is published.

Five persistent controls passed:
- Imported nested shader handle from aliased constructor in a wrapper,
  real `setShader` assignability, actual inherited method completions,
  exact unknown-uniform and value diagnostics, vector and matrix/table
  dimensions, array truncation and unread uniforms.
- Shader-only metadata overlay changes names and bool/number validation
  while reusing the same nominal identity; restore the previous metadata.
  Cold: producer+consumer checked. Warm, disconnected ordinary edit,
  unrelated asset edit: zero actual module checks. Asset edit:
  producer+consumer only, no new nominal type.
- Separate asset identities sharing the same uniform name do not share
  types, and two-source shader calls merge consistent stage metadata.
- Missing asset creation and deletion invalidate the constructing module;
  shadowed authored APIs never gain native asset identity.
- Exact one/two string constructor validation remains active, including
  incorrect type/arity negatives.

Report SHA-256:
`63d9c099cf68dc62c574879e818637cff53235dc763b014576f80982a854cfba`.

Initial stock LÖVE 11.5 graphics probe aborted inside the graphics-restricted
sandbox; the actual local graphics host was subsequently verified separately
(see below).

## Integrated native boundary

The isolated header was promoted to the single production
`shader_contract.hpp` implementation used by both the worker and adapter.
The final worker passed **nine** groups (report
`74f765e33e0c356d20978e082bdb8b539ab11790deb4c630202ae9ad3237fbfa`),
adding exact concatenated/format pattern names and finite numeric loop
ranges, distinct identical-code inline source sites, actual resolved loader
facts, and missing-entrypoint diagnostics. Two documented vector/matrix
catalog overloads have identical nominal argument and result TypeIds; the
native attachment removes only that exact monomorphic duplicate (including
the variadic tail) to avoid upstream ambiguous calls for dynamic uniform
names. The external documentation remains the original catalog.

The actual owned v2 session uses `shaderAssets` metadata separately from
host definitions. Verify:

```sh
python3 scripts/luau-migration/domains/shader/verify_shader_native.py \
  --library internal/luau-migration-evidence/m2/native-libs/libtua_luau_spike.dylib \
  --definitions internal/luau-migration-evidence/m2/project-model/host-generated.d.luau \
  --out internal/luau-migration-evidence/m5/shader-native-new-run
```

Passed on integrated native dylib
`6a24c8e46446a5e3070e2c3d20dc95d1579f5caccd4ea72a4e6338f3b52b128e`;
report
`1867195f52f8d244368ac12affc86b08666c928e624e096e1b2b59fd98cbd7a7`.
Actual metadata-only overlay changes check only the constructing/importing
modules and never rebuild the Frontend; warm queries, unrelated asset
edits, and entry switching check zero modules. Retained constructor facts
contain exact decoded authored literal and original token span. An inline
shader in the same file as generated Signal projections retains its
original source-site identity, loader/send spans and value diagnostic.
An incomplete unterminated send string also retains the actual checked
receiver asset ID and authored recovery span, with no invented uniform
name. These are native boundary results, not yet proof of installed
editor responsiveness or the complete shader tooling checklist.


## Shared core / transports / actual shader compiler

The production project model now consumes the existing AssetIndex/GLSL parser,
owned source maps for includes and inline literals, and independently cleared
unsaved shader/include overlays (restored from captured disk state, not an
editor query's filesystem read). Retained resolved loader/send facts are
shared by CLI, LSP, API and MCP; hover, uniform completion and navigation
use the same source-backed GLSL model, not checker output strings. Source
excerpts remain workspace-confined. The LSP background validator consumes the
actual current-revision checked-loader map, including imported unopened
modules, with no legacy snapshot or second Luau check on the adopted route.
Freshness/stale result cancellation and the existing external compiler trust
policy are preserved. The adopted fake-validator worker test passed (1/1,
including overlay failure/clear and unchanged result reuse).

```sh
python3 scripts/luau-migration/domains/shader/verify_shader_cli.py \
  --tua target/release/tua \
  --out internal/luau-migration-evidence/m5/shader-transport-new-run
# Add --love /path/to/love on a graphics-capable local host to also verify
# actual external compiler diagnostics and source maps.
python3 scripts/luau-migration/domains/shader/verify_shader_stock.py --help
```

Actual release CLI SHA-256
`bedb74d8d1736addb54d62b11a2bfde16f89011fa08709d01800c4b22be6bc57`
passed fmt/check and real API, MCP and LSP transport qualification, including
simultaneous source/include edits, independent clear, exact include location,
and completion on incomplete `send` text. Evidence in ignored
`m5/shader-cli-transport/`:

| File | SHA-256 |
|---|---|
| API JSONL | `0bee08387cdaa452ade1b7795b3307081959ee0f1f2a329bea4fff7eeec9ad21` |
| MCP JSONL | `06261f22f7e1ab863ca812a64a35ea11abd949a18d98ac6332e91791e85adc6e` |
| LSP responses | `3b65513bf223fd162c0f68f48d9799c7daaf9d7c8e3ed269f83a1b3cdca4870f` |

The actual local LÖVE 11.5 graphics host (outside the graphics-restricted
sandbox) accepted `newShader` with one source, two sources and an explicitly
nil second source; `sendColor` accepted three elements for vec3 and four for
vec4, rejecting three for vec4. These six stock controls supersede the earlier
constructor/nil assumption; log SHA-256
`252bd254d63779da0a9bb5d79d3e934f5a3aae08e61736eb6d3f8c889d35d949`.
An actual emitted build with implicit shader and inline GLSL also ran in
stock LÖVE (`shader-runtime true true`). An actual CLI check with
`[shaders].validate = "love"` passed compilation of the valid included GLSL,
then reported TL2016 at `params.glsl:2:1` and the actual referencing `main.tua`
loader on malformed included GLSL. Positive/negative log hashes
`897982db0e6fa34ddaa98cd4d0342f689469d42d67f8ec05a7291546b815578f` /
`d805012fe10d8213ce4b9213025b96a0346465543734ff61348a289cb7c8114a`.
The same checks are reproducible by the above optional `--love` transport
harness argument.

Remaining qualifications: disconnected never-checked typed modules need
retained dirty-only workspace indexing for complete background loader scans;
ShaderScan's whole host catalog/runtime and contextual preload/nullable
behavior remain a separate gate. This proof does not claim installed editor
visible latency or all of GP.GLSL.05.
