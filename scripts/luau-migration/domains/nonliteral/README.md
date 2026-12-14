# M1-EXT-04: capture nonliteral Signal payloads in one Luau frontend

This is an isolated extension feasibility experiment, **not a shipping
Signal index or a new CLI/LSP mode**. It addresses the
[parent domain probe](../README.md)'s concrete failure when the emitter
payload comes from an ordinarily inferred method result instead of directly
from a primitive literal. It uses the same exact pinned Luau, owned native
C ABI, upstream `Frontend`, static domain projection and source map as the
existing M1 analysis integration.

## Mechanism

For the existing `../fixtures/signals/emitters.luau` producer:

```luau
local enemy = makeEnemy()
local dead = enemy:damage(4)
game:emit("changed", dead, 4)
```

the trusted projection inserts **analysis-only** type exports at the
resolved emitter call's lexical site:

```luau
export type __TuaM1CaptureReceiver = typeof(game)
export type __TuaM1CaptureArg0 = typeof(dead)
export type __TuaM1CaptureArg1 = typeof(4)
```

The first export preserves the upstream receiver type. The payload exports
delegate the ordinary method call and expression inference to Luau,
without extracting a human-readable type string, serializing native
pointers across arenas, or writing a second expression evaluator.
A source-backed call-site selector checks this single establishing emitter
against those payload types and the resolved event literal.

The listener gains a synthetic **type-only** import of the emitter and an
analysis-only specialized expected callback signature. The type references
are `Emitter.__TuaM1CaptureArg0` and `Emitter.__TuaM1CaptureArg1`, rather
than guessed or hardcoded boolean/number declarations. The normal upstream
module dependency orders the emitter before its listener, and normal Luau
contextual inference checks the listener's original callback body. The
authored callback parameters and method return do not require redundant
annotations. Existing explicit Signal schema contracts are supplied by the
static parent projection, and still constrain emitters in the other
direction.

The caller supplies the resolved bus identity and both original operation
anchors from the fixture's known domain relation. The pinned Luau AST
validates that each anchor identifies the requested top-level operation,
literal event and local receiver. The wrapper composes its edits with the
already existing bounded static-domain source map and sends **one** projected
snapshot to one persistent native session. The real analyzer validates and
checks that snapshot. No project code or type functions are executed.
No synthetic module edge is written to the original sources, public
imports, or runtime input. The actual native occurrence facts show exactly
three synthetic namespace type references and zero value references; the
wrapper filters generated type/value uses, names and namespace import from
its author-facing experimental response. This experiment does not invoke
Lua emission; the production rule must be to emit from the original
snapshot, never these analysis copies.

## Reproduce

From the repository root, first build the exact offline adapter as
described in [the analyzer README](../../analyzer/README.md). Then run:

```sh
python3 scripts/luau-migration/domains/nonliteral/verify_capture.py \
  --deps internal/luau-migration-evidence/m1/deps \
  --out internal/luau-migration-evidence/m1/lowering/nonliteral-new-run
```

The harness compiles one small C++ projection worker linked to the existing
shared library (no upstream rebuild or network), and sends ten successive
owned input revisions through the **same session**. No Git or disk source
changes are needed for the overlays.

## Results

Arm64 macOS, 2026-12-11, exact original Luau
`54a2ea00831df4c791e6cfc896a98da75d1ae126`, matching luau-lsp 1.62.0:

| Revision / control | Real checking and native dependency metrics |
| --- | --- |
| 1 Exact existing method-produced fixture | No errors; dead:boolean, amount:number, unrelated menu reason:string, Player hp:number/name:string; checks buses, bridge, emitters, listeners exactly once |
| 2 Warm unchanged snapshot | Same queries; no new projection, preflight validation, or checked modules |
| 3 Remove the method's explicit return annotation | Same precise inferred callback, no errors; only emitter dirty; emitter and listener checked |
| 4 Unsaved method return expression changes from boolean to number | Dead inferred number, amount still number and menu still string; actual number→boolean mismatch at original listener byte span [21,26]–[21,30]; original callback-local binding mapped correctly |
| 5 Restore original method | Same original precise results; no diagnostics or disk change |
| 6 Explicit Player schema declared in listener, valid emit in separate producer | No diagnostics; no emitter-side annotation needed |
| 7 Change producer Player.hp from number to string | Structural mismatch from actual checker at original emitter argument span [19,24]–[19,30] |
| 8 Conflicting explicit declaration in producer | Domain conflict plus real checker errors, generated definition change rebuilds frontend |
| 9 Producer has an actual require edge back to listener | Synthetic dependency cycle is explicitly rejected before handing the snapshot to the analyzer |
| 10 Restore valid original request | Original queries and diagnostics recovered |

For revisions 3–7, the upstream session reports one validated input, only
`emitters.luau` in `dirtyModules`, exactly
`[emitters.luau, listeners.tua]` in `checkedModules`, four retained
modules, and `frontendRebuilt=false`. The synthetic type exports and
definitions remain stable across the ordinary body edit: Luau's own
incremental dependency analysis updates both types. This is an actual
single-frontend feasibility proof, not inference from the callback's local
annotations or a completion-only approximation.

The final artifacts under
`internal/luau-migration-evidence/m1/lowering/nonliteral-capture-04/`:

| Artifact | SHA-256 |
| --- | --- |
| `capture-worker` | c59628c02ea57aa65abc40407cce00509b42320c09cf91846faad4a1275a07f9 |
| `capture-report.json` | b0d7c63565be8732e748ee02aec8befb7b5a9fc4edd54c3d79d82e7f8a0a51f1 |
| Native adapter library | 7bb9a7751b6182c020a011254fff9f8d19a08c8f81da970b21e3b14564a4b63d |

The report records actual upstream type queries, completions, diagnostics,
bindings, revision and check metrics. It is not a wall-time/installed-editor
benchmark.

## Limits and next architecture decisions

- This proof consumes **caller-provided** resolved domain site identities.
  It does not establish complete bus resolution independently, discover
  arbitrary subscriptions or prove stable identities under every edit.
  The source-backed anchors are validated against the exact AST, but not
  an authorization model for externally supplied projection requests.
  Production must obtain them from Tua's shared domain index.
- The selected nonliteral event has one statically known top-level emitter
  and one direct listener. Multiple independently inferred producers,
  interrelated events, local/nested emits, forward declarations, same-module
  event dependencies, variadic/multiple-result packs and contradictory
  inference require further design. This is not an unknown/any fallback for
  those cases. It deliberately rejects unsupported capture shapes instead of
  inventing their payloads.
- **Synthetic module dependency cycles are a real unresolved constraint.**
  Adding a type-only edge cannot assume the producer doesn't already reach
  the listener. The experiment checks this explicitly and refuses the cycle;
  production needs a correct bounded domain-contract/SCC strategy or an
  earlier native contextual extension that handles those graphs without
  changing ordinary module semantics. It cannot reject a legitimate cyclic
  game-domain relationship merely because this proof doesn't cover it.
- An actual resolved emitter body edit dirties only the upstream emitter
  and listener closure. The wrapper's cache skips all projection work on
  identical input snapshots, but changed input still runs the parent's
  bounded static AST projection and parses the two selected operation
  sites. Per-module/per-domain fact caching and invalidation, cancellation,
  incomplete source, and source-aware identity stability remain necessary;
  this is **not** a claim of production incremental extraction or memory/
  responsiveness qualification.
- The specialized expected signature is conveyed via a projected local
  function, not a broadly patched general solver. The independently studied
  early native expected-argument hook could alternatively consume a
  resolved typed payload contract before a callback body is generated.
  That hook alone does not order separate module checks or discover their
  payload facts. Choose the smallest combination after qualifying cycles,
  cross-module type lifetimes and all parity contracts.
- As with the parent static projection, generated nominal names can still
  appear in upstream type strings and diagnostics. Full authored navigation,
  rename, formatting, real CLI/LSP/API/MCP integration and installed editor
  behavior remain M2–M7 obligations. Never retire the established Signal
  domain index or tooling merely because this restricted proof succeeds.
