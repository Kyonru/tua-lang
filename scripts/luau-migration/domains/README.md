# M1: P0 domain signature projection

This inert analyzer probe addresses the supplementary
[game-domain parity checklist](../../../archive/luau-migration/luau-game-domain-parity.md).
It does **not** enable game APIs in the production Luau frontend. It tests
which relationships the pinned upstream Luau solver can express once Tua
supplies exact domain facts. No user-defined type functions, project
execution, general-purpose inference, `any` casts, or new annotations on
the exercised authoring patterns are used.

Run from the repository root with the pinned upstream luau-lsp 1.62.0
(`cfa5c378c6370f0eca852910e6fbdf8e4d8921c6`, Luau
`54a2ea00831df4c791e6cfc896a98da75d1ae126`):

```sh
python3 scripts/luau-migration/domains/verify.py \
  --server /absolute/path/to/pinned/luau-lsp \
  --out internal/luau-migration-evidence/m1/domains-new-run
```

The probe uses `luau-lsp analyze --platform standard
--flag:LuauSolverV2=true --definitions @tua=FILE --annotate SOURCE`.
Each case's exit code and actual upstream displayed inferred types are
asserted. Output is written under a new evidence directory. The generated
definitions and analysis copies are segregated from authored fixtures,
ordinary emitted Lua and runtime libraries. In particular, the
`__tua_m1_*` selector names are experiment-only analysis declarations.
Normal authored code must never see those names as extra supported globals.

## First experiment: ECS declaration relationships

The fixtures follow [ECS](../../../docs/features/ecs.md) and
`examples/features/src/ecs.tua`, using distinct component field shapes.
The runtime's actual immutable handle members are `name`, `schema` and
`__tuaEcsComponent`. The test declaration retains these rather than making
up a member containing a phantom payload. Given known static domains,
`Component<N>` preserves the literal name key. Luau's **built-in**
`index<Payloads,N>` maps the key to its payload. It is not a user-authored
type function.

These are actual inferred types, not annotations added to the user code:

| Expression | Upstream result |
| --- | --- |
| `ECS.component("Position", {x = "number", y = "number"})` | `Component<"Position">` |
| `world:add(id, Position, {x = 0, y = 1})` | `PositionPayload` |
| `world:get(id, Position)` | `PositionPayload?` |
| `world:remove(id, Position)` | `PositionPayload?` |
| `world:reader(Velocity)` | `(number) -> VelocityPayload?` |
| Forward system callback | `(number, PositionPayload, VelocityPayload, number) -> ()` |
| Reverse system callback | `(number, VelocityPayload, PositionPayload, number) -> ()` |
| Forward and reverse query callbacks | Same component order, without trailing dt |

Payloads remain typed through a nested exported component table, a second
bridge module, and aliases in the consuming module. The analyzer rejects
a string in Position's numeric payload, unguarded nullable reads, Velocity
fields on Position, and the mismatched string field assignment. A projected
reversed-list negative control also rejects using the wrong parameter types.

### Limitations of the first experiment

- On this pin, read-only fields and the built-in `index` relation require
  the new solver. A generic `add` value parameter
  `index<Payloads,N>` reduces too early to `never` even though the return
  type is correctly inferred. Per-component overloads work for static
  add calls. Do not assume generic type packs map an arbitrary array to a
  heterogeneous callback.
- A homogeneous array of a union of component handle types does **not**
  encode the order. The naive global signature accepts the deliberately
  unsafe reversed order fixture, and rejects the correct reversed callback.
  The probe supplies an otherwise-identical monomorphic signature at each
  already-proven static list, demonstrating one possible analysis-only
  selector mechanism. In this probe the facts and ranges are explicit
  fixture inputs; the string replacements are **not** a production resolver
  or a source map algorithm. Production must use the existing resolved ECS
  domain facts and source-backed spans, account for all scopes, aliases,
  generations and overlays, and compose provenance if it projects source.
- The illustrative `Component<N>` lookup uses names only because these
  fixed fixtures have unique names and known schemas. Real projects can
  have different components with the same name. Production needs stable
  resolved declaration identity and a qualified representation of distinct
  typed handles; it cannot simply merge payloads by name.
- **Required nullable wrapper precision was blocked by declarations alone:** the legacy pattern
  that returns nil from an early guard, then returns the reader value,
  infers a nil-only return type under the pinned upstream solver even when
  the generic reader itself is correctly typed. The source returns the
  nullable payload at runtime, the analyzer rejects it, and later guarded
  member access loses the payload. See the dedicated investigation below.
  The direct-reader and separate callback successes do not count as
  passing wrapper parity.
- Imported schema alias references, duplicate-name identity, dynamic
  schemas, shadowed/disabled modules, full schema diagnostics, generated
  source links, ECS Explorer, cancellation and installed editor behavior
  remain unresolved. The projected signatures are not a production
  definition generator or proof that the old domain machinery can be
  retired.

## First experiment: Signals declaration relationships

The fixtures follow [Signals](../../../docs/features/signals.md) and
`examples/features/src/signals.tua`. The first-pass definition permits
emitted values as `unknown` at the intentionally unprojected event boundary.
Upstream correctly infers a boolean return from `enemy:damage(4)` and the
consuming local `dead` as boolean. The two source-specific bus identities
are exported through a nested bridge module and aliased separately. Domain
facts in the second-pass fixture specify:

| Bus / event | Payload contract |
| --- | --- |
| game / player.hit | Explicit declared `(Player, number)` |
| game / changed | Inferred from consistent emitter `(boolean, number)` |
| menu / changed | Inferred from consistent emitter `(string)` |

The same event string on two different buses does not share a payload
contract. The analyzer checks wrong emitted payloads and precise callback
parameter use. This validates a potential projection interface **once
supplied exact identity and payload facts**; it is not proof that the
underlying project-aware signal inference algorithm has been migrated.

An overloaded handler signature chosen by the literal event name alone is
insufficient in this revision: the contextual callback parameter types are
`unknown` for some overload positions. A generic `index<Handlers,K>`
handler input similarly reduces to `never` prematurely. The probe retains
both failures, then checks a single resolved event signature selected at
the analysis-only call site. This supplies contextual `Player, number`,
`boolean, number` and `string` callback parameters without changing the
authored signatures or runtime.

Dynamic/contradictory calls, schema precedence/conflicts, variadic payload
packs, no-schema declares, once/off/pattern semantics, event-name
navigation/completion/rename, stable bus identity extraction, Signal graph,
and unsaved/installed-editor behavior remain required. In particular,
unknown first-pass payload facts must remain conservative rather than
being converted into fabricated types. A real shared analyzer would
derive payload types from upstream type facts, not parse its human-readable
annotated output. Tua owns the event-domain relation, not the underlying
general-language type inference.

## Nullable return investigation

Reproduce the precise baseline ECS negative control and upstream alternatives
with the frozen Tua 0.12.0 binary from
`5938117f43834a2d7b745471a11bf7281868ee33`, the original luau-lsp candidate,
and the release Luau 0.749 analyzer:

```sh
python3 scripts/luau-migration/domains/verify_nullable.py \
  --original /absolute/path/to/pinned/luau-lsp \
  --alternative /absolute/path/to/luau-0.749/luau-analyze \
  --legacy /absolute/path/to/baseline/tua \
  --out internal/luau-migration-evidence/m1/nullable-new-run
```

Luau 0.749 was acquired from the exact source commit
`5d0e79e61d11ac01888802afabf2476d4e18a0f4` (MIT, GitHub codeload archive
SHA-256 `0a2c4e40177a4c46fd471169c1b6585aa76dc0de139ad2d2c3ddf7c020f946b5`).
Reproducing the unmodified release analyzer:

```sh
cmake -S /absolute/path/to/luau-source -B /absolute/path/to/build -G Ninja \
  -DCMAKE_BUILD_TYPE=Release -DLUAU_BUILD_TESTS=OFF -DLUAU_BUILD_CLI=ON
cmake --build /absolute/path/to/build --target Luau.Analyze.CLI -j 4
```

The binary built on arm64 macOS had SHA-256
`c1ffa0ced3773aa100a1f44c4999ae904aaeecf85ccfe260c3ba769f556e662a`.
The newer stable luau-lsp 1.70.1
(`0382dc76ca9b73df3c8e7c9cd85a8dd493cbd0ae`) pins Luau 0.740
(`c0e346edd89066b44dca174c9f54ce84c746a540`), not 0.749. The newer Luau
experiment is a comparison, not a production dependency selection.

| Input mode | Original pin, old/new | 0.749, old/new |
| --- | --- | --- |
| Strict, nil-first guard | Both reject; inferred return nil | Same |
| Nonstrict, nil-first guard | Accepts but old yields any, new nil | Same |
| Strict, explicit return type | Both accept, inferred number? | Same |
| Strict, contextual function type | Both accept, inferred number? | Same |
| Strict, accurately negated condition and nil-last | Both accept, inferred number? | Same |

The exact inverse condition `if not (resolved and resolved < 0) then
return resolved end; return nil` retains Lua truth behavior including NaN.
It is a possible reviewable migration edit. It does not prove the original
unannotated, nil-first wrapper authoring pattern is supported. Adding
explicit annotations or accepting nil/any in nonstrict mode does not meet
the P0 precision contract.

The reduced plain-language fixture intentionally separates this general
Luau restriction from ECS. Legacy Tua also mishandles precision in that
plain-language reduction, but **its existing domain-specific ECS wrapper**
has the required precision: `fixtures/ecs/legacy-wrapper.tua` passes strict
legacy checking (including deny-warnings); changing the inferred label
from string to number fails TL1003, expected number, found string. This is
the supported legacy behavior at issue.

### Rejected general solver change

An isolated 0.749 experiment in `ConstraintGenerator::visit(AstStatReturn)`
preallocated a fresh positive scalar in a free inferred return pack when
the first return expression was a literal nil. Although the reduced
nil-first wrapper then passed, this changed ordinary language inference.
The upstream regression suite on the unmodified 0.749 source passed
5,626/5,626 cases and 35,951/35,951 assertions; the patch passed only
5,624/5,626 cases and 35,948/35,951 assertions. In particular:

- `oss_2065_bidirectional_inference_function_call` regressed from no
  errors to a mismatch between a function return and nil.
- `we_cannot_infer_functions_that_return_inconsistently` stopped reporting
  its expected error and changed the inferred number to number?.

The comparison used the same exact 0.749 source and
`Luau.UnitTest` target (`-DLUAU_BUILD_TESTS=ON`). The isolated diff and both
logs are retained under
`internal/luau-migration-evidence/m1/lowering/upstream-alternatives/`:

| Artifact | SHA-256 |
| --- | --- |
| `nil-first-spike.patch` | 9bea06bde35198e4530176befaea16b8054c86e1bf8c68ca9978e628099b7f17 |
| `nil-first-upstream-tests-unmodified.log` | b9200703eb12653a1a9c67692c6d24fdabdffb68241e1678266e1e33e1d541e8 |
| `nil-first-upstream-tests-patched.log` | 39fee9aeb0ec967748a5ce82aaf3272633295e607074f754c59f1a89eb73335a |

This change is **rejected**: no dependency upgrade, general solver patch,
or change to authored program syntax is needed for the narrow ECS proof
below.

## Second experiment: native, source-backed contextual projection

The supplemental [extension strategy](../../../archive/luau-migration/luau-extension-strategy.md)
permits trusted Tua-owned domain extensions before upstream contextual
inference. `projection.hpp` tests that approach with the exact original
Luau pin and the same owned native frontend as the
[analyzer integration](../analyzer/README.md), rather than requiring a
precomputed fixture signature. It consumes the caller's in-memory source
snapshot and canonical require edges. It uses the upstream AST to discover
the supported domain construction sites, literal schemas, lexical aliases,
and nested import/re-export records; it generates analysis-only definitions
and source-backed call-site selectors before normal Luau checking. There
is no separate general-purpose checker, filesystem search, project code
execution, or handwritten callback parameter annotation in the positive
fixtures.

Run the actual native ABI tests:

```sh
python3 scripts/luau-migration/domains/verify_native.py \
  --library /absolute/path/to/libtua_luau_spike.dylib \
  --out internal/luau-migration-evidence/m1/native-domains-new-run
```

Supply `--binary /absolute/path/to/tua-session-spike` from the
[pinned preview checkout](../analyzer/README.md) to include the same
fixtures through the experimental Tua core CLI `check` and stdio LSP
`tua/luauMigrationProbe` paths. The script opens the files using LSP
`didOpen`, compares actual native diagnostics and import identities with
the CLI result, tests contextual member completions and parameter types,
and uses and restores a `didChange` overlay without writing it to disk.
These are experimental paths enabled explicitly for M1, not production
commands or installed-editor evidence.

### What this proves

The native harness checks **actual upstream callback-body types, field
completions, and negative diagnostics**, not merely declarations or
reported callback signatures.

- M1-EXT-02: static ECS schemas determine payloads for add/get/remove/reader,
  including local and imported structural type aliases. The mixed-extension
  project resolves distinct component handles through a nested re-export.
  Nominal generated analysis types distinguish separate component
  construction sites even if names match. A known ECS reader plus the
  narrow nil-first local/guard/return shape receives a generated nullable
  contextual return type. Luau then checks the original function body and
  downstream guarded reads; its ordinary non-domain nil-first behavior
  remains unchanged and is tested as a negative control. No annotation
  needs to be added to the authored wrapper.
- M1-EXT-03: a resolved ordered static query or system list selects a
  concrete upstream expected callback type **before** the body is checked.
  Forward and reversed distinct Position/Velocity shapes receive the
  corresponding parameter types; unexpected fields and wrong payload
  values fail checking. Upstream completions are correct in the inferred
  callback and guarded reader body. Callback-local binding spans map back to
  the original source, including after generated callee replacement.
- M1-EXT-04: two separately exported signal buses with the same event
  string retain distinct payload contracts. A statically declared
  `(Player, number)` schema governs both listeners and emitters, including a
  wrong emit in a separate module; conflicting declarations produce a domain
  diagnostic. Cross-file literal emitters infer `(boolean, number)` and
  `(string)` for otherwise unannotated listeners. An unsaved change from
  `"pause"` to `false` revises the listener's actual upstream parameter
  type to boolean and produces the original-source mismatch diagnostic.

A separate CRLF/UTF-8 fixture checks original byte-level diagnostic
positions and member completions after a length-changing projection. The
projection validates nonoverlapping edits and UTF-8 boundaries, remaps
query positions, diagnostics and binding spans, reserves its generated
selector prefix against collision, and filters it from completion names.
Source copies and definitions are analysis-only; this probe neither
compiles nor runs game Lua.

### Scope and unresolved production requirements

This experiment is deliberately narrower than full P0 domain parity.
It discovers supported **top-level static** facts using the exact
snapshot's AST bindings, not the complete existing Tua domain indexes.
It does not yet cover arbitrary nested declarations, global replacements,
dynamic schemas, all schema type syntax or expression forms, stable domain
identity across changed declaration order, feature gates or every require
form. The shadowed-local negative case does not prove all binding and
shadowing rules. The generated handle classes and per-site overloads
qualify a concrete representation, not a complete generic ECS library.
The reader specialization is limited to a known domain reader and the
tested three-statement return pattern; it must not be widened into
general-purpose return inference.

For Signals, emitter extraction is limited to supported literal values and
already explicit simple local types; it does not yet obtain generally
inferred emitter payloads from upstream expression types. For example,
the earlier separate emitter experiment infers the return of a typed
method, but the actual native emitter fixture intentionally uses primitive
literals. The control replacing that fixture with
`fixtures/signals/emitters.luau` in the actual native request reports a
missing `on` member and `unknown + number` inside the otherwise valid
listener; the second payload parameter remains unknown. The precise
failure is recorded in
`lowering/native-domains-04/nonliteral-emitter-limit.json` (SHA-256
`2a21e34738788057c99139b58b6b7065a10111b5fb916f94c26c9b056ef4da5b`).
Compound expressions, inferred function calls, variadic and
contradictory packs, unsupported static types, resolved domains in nested
scopes, dynamic calls, pattern semantics and complete graph/navigation/
completion/rename contracts still need qualification. An unresolved fact
does not justify broadening to `any` or pretending that a completion-only
label is a type.

An unchanged projection input can reuse the native session's projected
snapshot. On changed domain input, this prototype scans the bounded source
set and may rebuild the native frontend when generated definitions change.
Its bounds include 128 modules/components/buses, 64 schema fields, 32
ordered components per query, 256 query sites, 128 events per bus, 16 signal
call arguments, 512 signal uses, 1 MiB source and generated definition
limits, 2 MiB projected source, and 4,096 source edits. Those are
experimental work bounds, not project-size limits suitable for production.
Incremental per-module/domain/dependency invalidation, upstream-derived
emitter facts without a second whole-project analysis, cancellation and
incomplete sources, stable persisted declaration identity, full original
source navigation, formatting and rename, and measured warm/contended
responsiveness remain explicit work. CLI/LSP probe parity is not API/MCP,
runtime, installed-editor or M8 retirement proof.
Generated selector names are excluded from completion names, but the
research response still exposes generated nominal type names in some
hover-type strings and diagnostic text. Production presentation must use
authored schema names or meaningful structural types; it must not expose
analysis-only internals as public library names or editable bindings.

### Native evidence and source formatting

On arm64 macOS, 2026-12-11, the first successful run of the domain harness
against the session-capable native adapter is
`internal/luau-migration-evidence/m1/lowering/native-domains-02/native-domain-report.json`
(SHA-256 `25f6a67e05236bd099456f718d4a09f76f126436723db44e0ea28e82783fa1db`).
The report includes the success and negative controls above, including
nullable wrapper precision, source remapping, distinct bus identity,
and changing/reverting the unsaved payload fact.
The full native harness also passed against the subsequent offline adapter
build (library SHA-256
`7bb9a7751b6182c020a011254fff9f8d19a08c8f81da970b21e3b14564a4b63d`);
its `lowering/native-domains-04/native-domain-report.json` report has
SHA-256 `47d9856028aedc837272098274d4760515f395329aef590e3fb4019d9276a027`.

The final run including the real shared Tua CLI and LSP transport passed
against `core-slice/tua-session-spike` (binary SHA-256
`cabf4070918c5574844a3db33b922fb52f1d732b62a041e76da9f0f835764c0a`).
The combined native/CLI/LSP report is
`lowering/native-domains-core-01/native-domain-report.json` (SHA-256
`87203e1d85f4d0726c47536a93d33db4287310f05e6a65b1c01454ee4da68069`).
For each saved project, both transports agree on actual diagnostics,
imports, and value/type use facts. LSP returns exactly x/y for Position
in both callback orders, dx/dy/label for Velocity (including the guarded
nullable wrapper), and hp/name for Player; the other Signal parameters
are boolean, number and string as appropriate. The LSP Signal overlay
changes the listener from string to boolean at revision 20, reports the
type error at original listener range `[26,23]–[26,29]` (zero-based byte
coordinates), and restores types with no diagnostics at revision 21.
The emitter file's original disk content is unchanged.

The two authored `.tua` files pass the frozen baseline `tua fmt` and
`tua fmt --check` commands. All 19 ordinary authored `.luau` fixture files
pass the pinned StyLua 2.6.0 Luau mode with the same two-space, 100-column,
double-quote-preferred, preserve-input-parentheses configuration and full
verification used by the lowering probe. The candidate production
formatter is not yet implemented; this is a fixture-formatting check.
The five `.d.luau` host definition fixtures use analyzer-only `declare`
syntax that the candidate StyLua parser does not accept, so neither
formatter check is claimed for these files. They are validated through
the actual host definition loading and checker experiments instead.
Logs are retained in
`internal/luau-migration-evidence/m1/lowering/domain-format/`.

### Evidence

Arm64 macOS, 2026-12-11. Successful complete probe logs under
`internal/luau-migration-evidence/m1/lowering/domains-05/`:

| Artifact | SHA-256 |
| --- | --- |
| `ecs-generic-add.log` | a64061d7efcea823fbf900ad381c138e73c9695f682ffae8b8de5eb47f446483 |
| `ecs-naive-reverse.log` | f794d71f80c0683a06b2e53e91b4b19db99971aee939974d13a64a5b6a96e225 |
| `ecs-unsafe-order.log` | 68e6b0aa08abb8fb13c4e5264a39bddc228e246fa3e0e7527558b849de5b37bd |
| `ecs-wrapper-blocked.log` | ee857ab6399f11f3f564c615b4e13b071b168182b13fc4691b58820419ad5afa |
| `ecs-project-direct.log` | c6aab9597025cfa5538f83ff6050f7cee22b2639be2fb7178c6be4669e41e139 |
| `ecs-negative.log` | 8ca4057f3e527764309aefc38d58fa310fa4ff745faf5a3c0982ac1b9aa8f74e |
| `ecs-projected-unsafe-negative.log` | 9b38642ef5a549101c3712a5e9dc9781a41c06afd1ffa6d27edcc6e2ec43d8ea |
| `signals-inference.log` | 4bcc04ab79a991104a01cbaab3038b8cb1af2354d2c814e0438c528f2e592c29 |
| `signals-overload-context-blocked.log` | 607ffaed9e1e19986f6371b17a8e01ca197b828e1c85d1558e107733a08e0e17 |
| `signals-generic-index-blocked.log` | 6483136d417b94a8e0fd9bb3a4c1a5a6c64fb304e4aeeb9c98ddc0b4e7a95f79 |
| `signals-projected-listeners.log` | ec322868b72f13e20e9dcb69158ad4ae18c7966361d86203ec9b90a762536931 |
| `signals-projected-emitters.log` | 648c096c85d657ca932c4af7403b35a06a80ac0d0d5866f1a91f73a1c0908efd |
| `signals-negative.log` | 537d10f3958c5c4ba4e7f7fc325352c7e598ed5637b154c8c10bf8d623b20267 |

The nullable matrix completed in `lowering/nullable-final/`.
This first experiment established several P0 type relationships; the
second experiment establishes contextual inference in the actual native
analyzer for the specified static patterns. Neither marks full domain
parity or the overall M1 gate passed.
