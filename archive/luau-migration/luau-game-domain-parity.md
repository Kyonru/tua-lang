# Luau migration: game-domain inference and tooling parity

**Status:** supplemental acceptance checklist for the
[Luau migration plan](luau-migration.md) and
[execution prompt](luau-migration-prompt.md). This is not a claim that the
migration is implemented. The goal is to eliminate editor friction while
retaining the intelligence that makes Tua useful for game development.

**Principle:** upstream Luau owns general-purpose language semantics. Tua
owns game-domain knowledge, the LÖVE/LuaJIT target, and game development
tooling. Do not retire specialized capabilities merely because their
implementation currently lives in the Tua checker.

Use the [current model contract](../../docs/llms.txt),
[Features coverage inventory](../../examples/features/coverage.json), and
runnable [Features sources](../../examples/features/src/) as the baseline.
The focused feature pages describe supported behavior. Track each supported
contract in the migration execution ledger with baseline and candidate
evidence. The difficulty estimates below are architectural judgments, not
measured migration results.

## 1. Specialized inference and domain knowledge

These features require more than a handwritten global library declaration.
Qualify them before retiring the corresponding legacy semantic implementation.
A replacement can use upstream generics, built-in type operations, declaration
generation, or minimal domain-fact projection into Luau. Do not create a second
general-purpose type solver. Do not replace existing precision with `any`,
casts, or mandatory repetitive annotations.

| Feature | Current advantage | Estimated migration risk |
| --- | --- | --- |
| ECS | Component schemas, heterogeneous queries and ordered system callbacks | Very high |
| Signals | Bidirectional event/payload inference and bus identity across files | Very high |
| Sprite sheets | Config-derived animation, marker and child names | High |
| State machines | Derived state unions, event methods and callbacks | High |
| Shaders | Actual GLSL uniform names and types | High |
| Save contracts | Schema-derived snapshot types and typed historical migrations | High |
| Dialogue | Cross-language script, context, action and event contracts | High |
| Audio | Config-derived names, handles and events | High |
| Localization | Catalog-dependent keys, arguments and return types | High |
| Input | Config-derived control names and scalar/pair returns | Medium–high |
| Stores | State inference and key-specific watchers | Medium–high |
| Behavior trees | Actor context through nested combinators and runners | Medium–high |
| Object pools | Factory-derived payloads and lifecycle callbacks | Medium |
| Readonly | Deep, erased read-only borrowed views | Medium–high |

### ECS — P0

[Feature contract](../../docs/ecs.md) ·
[Runnable fixture](../../examples/features/src/ecs.tua)

- [ ] Derive component payloads from literal field schemas, including strings
  naming local aliases and imported types. Preserve type-reference navigation
  and unused-type/import behavior.
- [ ] Check payloads passed to world:add and complete their fields.
- [ ] Return the payload from world:add; preserve nullable results from
  world:get, world:remove, and world:reader.
- [ ] Infer heterogeneous query and system callback parameters in component
  order, including entity ID and (for systems) dt. Use distinct component
  shapes in tests so an accidental swap cannot pass.
- [ ] Preserve reader and query payload types through exported, nested and
  re-exported component handles, with nullable guards and wrapper functions.
- [ ] Keep dynamic schemas permissive where the current contract intentionally
  cannot infer; do not invent a shape or discard known static precision.
- [ ] Retain the ECS Explorer, source links, schema validation, access facts,
  and unknown-component/query diagnostics. Respect disabled ECS and shadowed
  module bindings.

The following existing authoring pattern must retain inferred payload fields
and callback types without introducing annotations:

```lua
local Position = ECS.component("Position", {
  x = "number",
  y = "number",
})
local Velocity = ECS.component("Velocity", {
  x = "number",
  y = "number",
})
local world = ECS.world()

ECS.system(world, { Position, Velocity }, function(_, position, velocity, dt)
  position.x += velocity.x * dt
  position.y += velocity.y * dt
end)
```

Prove both single-component generic relationships (e.g. a component handle
carrying its payload type) and the harder heterogeneous array-to-callback
relationship. Do not assume generic type packs alone solve that relationship.

### Signals — P0

[Feature contract](../../docs/signals.md) ·
[Runnable fixture](../../examples/features/src/signals.tua)

- [ ] Infer known event names from handlers, declarations and emitters.
- [ ] Propagate typed listener/declaration schemas to emit signatures and
  unannotated listeners; infer listener parameters from consistent emitters
  when no explicit schema exists.
- [ ] Preserve schema precedence, conflicting-payload diagnostics, conservative
  behavior for dynamic/contradictory calls, and variadic/multiple payload types.
- [ ] Track bus identity across files, aliases, exports and re-exports. Two
  different buses may use the same event name without sharing schemas.
- [ ] Preserve handler registration/removal, pattern operations and typed
  signatures; event-name completion, hover, definition, references and rename.
- [ ] Preserve the source-linked Signal graph and unsaved refresh behavior.

This is bidirectional project-aware domain inference, not just a generic
`Signal<T>` declaration.

### Stores — P1

[Feature contract](../../docs/stores.md) ·
[Runnable fixture](../../examples/features/src/store.tua)

- [ ] Infer the entire state shape from the initial table.
- [ ] Preserve contextual get/set/update/subscribe typing and unannotated state
  callback parameters.
- [ ] Derive field-specific watch signatures, including current/previous field
  types and state, valid key completion and navigation to the field.
- [ ] Preserve specialized state types through nested module exports.
- [ ] Retain revisions, unsubscribe semantics, Runtime Inspector integration
  and causal-trace presentation.

A generic store should cover much of the state typing, but keyed watcher
relationships must be qualified rather than assumed.

### State machines — P1

[Feature contract](../../docs/state-machines.md) ·
[Runnable fixture](../../examples/features/src/state_machine.tua)

- [ ] Derive exact state and event unions from static initial/event definitions.
- [ ] Preserve config-derived event methods (e.g. light:warn()).
- [ ] Validate state/event names, transitions, multi-source/wildcard routes and
  callback names; retain contextual lifecycle callback signatures.
- [ ] Preserve completion, signature help, hover and definition from the
  actual machine declaration, including through imports.
- [ ] Preserve dynamic configuration fallback and static State Machine Preview.

### Sprite sheets — P1

[Feature contract](../../docs/sprites.md) ·
[Runnable fixture](../../examples/features/src/sprites.tua)

- [ ] Derive exact animation keys and typed animation collections.
- [ ] Type-check player/play/gotoAndPlay/gotoAndStop animation names.
- [ ] Preserve marker names and contextual callback signatures.
- [ ] Derive named child sheets and their recursively specialized players.
- [ ] Validate configured frame geometry, dimensions, atlas bounds, origins,
  durations/fps, animation markers and image paths.
- [ ] Preserve source-linked previews and scrubbing, with unsaved changes
  refreshing the same static facts as checking and completion.
- [ ] Preserve shared frame/interval data and runtime ownership semantics.

### Save contracts — P1

[Feature contract](../../docs/save-contracts.md) ·
[Runnable fixture](../../examples/features/src/save_contracts.tua)

- [ ] Infer snapshot shapes from Save.record, Save.array, scalar and optional
  schemas, nested composition and literal enum unions.
- [ ] Preserve inferred defaults, Save.shape validation/copying, typed load
  and save payloads, and issue/result types.
- [ ] Check historical migration input schemas and migration output contracts.
  Preserve the documented dynamic old-payload fallback where no historical
  schema is declared.
- [ ] Type store binding and selection callbacks; retain persistence,
  validation and recovery behavior.
- [ ] Carry composed schema types through module imports/exports.

Do not make developers maintain duplicate runtime and static record schemas.

### Behavior trees — P1

[Feature contract](../../docs/behavior-trees.md) ·
[Runnable fixture](../../examples/features/src/behavior_tree.tua) ·
[ECS composition fixture](../../examples/features/src/behavior_tree_ecs.tua)

- [ ] Infer actor context from typed actions/conditions through combinators,
  decorators, new(root), tree instances and runner.context.
- [ ] Reject incompatible actor contracts while allowing context-free waits.
- [ ] Preserve contextual callback/status types, imported tree definitions and
  ECS schema alias references.
- [ ] Preserve the documented dynamic cases (empty new plus later setRoot,
  extracted constructors and unknown callbacks).
- [ ] Preserve authored tree previews and source-linked node selection.

### Input — P2

[Feature contract](../../docs/input.md) ·
[Runnable fixture](../../examples/features/src/input.tua)

- [ ] Derive valid control and directional-pair names from configuration.
- [ ] Preserve scalar versus two-number return signatures for get.
- [ ] Preserve keyboard/gamepad source completions, validation and device types.
- [ ] Preserve cross-module specialized objects and dynamic configuration
  fallback.

### Audio — P1

[Feature contract](../../docs/audio.md) ·
[Runnable fixture](../../examples/features/src/audio.tua) ·
[AudioDesign fixture](../../examples/features/src/audio_design.tua)

- [ ] Derive exact bus, cue, scene, layer, effect and event names.
- [ ] Preserve name-specific completion, valid relationships, typed voice/bus
  handles and event callback payloads.
- [ ] Retain audio asset metadata, analysis catalog typing, authored settings
  and Audio Workbench source links/isolated audition.
- [ ] Preserve audio runtime configuration, playback/voice/fade behavior and
  procedural AudioDesign option/result types.

### Shaders — P0

[Feature contract](../../docs/shaders.md) ·
[Asset/uniform fixture](../../examples/features/src/assets.tua) ·
[ShaderScan fixture](../../examples/features/src/shaders.tua) ·
[Preload fixture](../../examples/features/src/shader_preload.tua)

- [ ] Extract actual uniform names, types, vector/matrix/array dimensions and
  relevant source spans from GLSL assets and inline shader strings.
- [ ] Use those facts for send/sendColor validation and completion, hover and
  go-to-definition; retain optional uniform handling.
- [ ] Resolve include files to their original paths/ranges; respect project
  roots and unsaved shader/source overlays.
- [ ] Preserve real LÖVE-backed shader compilation diagnostics.
- [ ] Preserve ShaderScan nullable handles, asset path checks, preload and hot
  reload behavior, including last-working shader recovery.

Do not expect upstream Luau to parse GLSL; keep the existing game-domain asset
and shader analysis independent of the general-purpose type solver.

### Localization — P1

[Feature contract](../../docs/localization.md) ·
[Runnable fixture](../../examples/features/src/localization.tua)

- [ ] Complete actual keys and configured locale names from catalog data.
- [ ] Complete and check required named placeholders and plural arguments.
- [ ] Preserve precise inferred return types for statically guaranteed string
  or dialogue entries; retain broader types for dynamic/unknown entries.
- [ ] Preserve missing-key/locale/placeholder/plural diagnostics and missing
  translation quick fixes.
- [ ] Preserve source navigation, references and rename across catalogs,
  literal uses and authored dialogue, including conflict checks.
- [ ] Preserve Localization Explorer and runtime fallback behavior.

### Dialogue — P1

[Feature editor contract](../../docs/dialogue/editor.md) ·
[Runtime overview](../../docs/dialogue/index.md) ·
[Context/action/event contracts](../../docs/dialogue/events-and-actions.md) ·
[Runnable fixture](../../examples/features/src/dialogue.tua)

- [ ] Preserve the .tdialogue grammar, generated typed data modules and
  source provenance, independently of the Lua/Luau grammar.
- [ ] Preserve schema-derived context and local state types, bindings,
  read-only views, context-field completion and navigation.
- [ ] Preserve typed action handlers, payloads, outcomes, event declarations,
  character modules and expression names.
- [ ] Preserve flow-label navigation, completion, rename, reachability
  diagnostics and conditional checks.
- [ ] Preserve localization text IDs, placeholders, voice cue indexing,
  character/locale relationships, explicit authored text semantics.
- [ ] Preserve checkpoint/history integration and context refresh, ensuring
  successful edits do not replay events.
- [ ] Preserve authored conversation previews and live dialogue inspection as
  separate contracts; keep the prose-preserving formatter.
- [ ] Retain analysis without executing project modules.

### Object pools — P2

[Feature contract](../../docs/object-pooling.md) ·
[Runnable fixture](../../examples/features/src/object_pool.tua)

- [ ] Infer the factory payload type and flow it to acquire, release, reset
  and cleanup callbacks, including imported pools.
- [ ] Preserve definition links to options schemas and constructor wrapping
  quick fixes.
- [ ] Preserve the existing conservative unreleased-acquisition warning and
  its ECS ownership guidance; do not claim a complete ownership proof.
- [ ] Preserve Object Pool Explorer, duplicate/foreign release behavior,
  cleanup and active/available ownership.

### Readonly — P1

[Feature contract](../../docs/typing.md#read-only-borrowed-views) ·
[Runnable fixture](../../examples/features/src/readonly.tua)

- [ ] Preserve deep read-only borrowed records, arrays and nested payload
  types, including iteration and imported aliases.
- [ ] Reject nested writes, standard table mutations and unsafe mutable
  parameter escapes detectable under the existing contract.
- [ ] Preserve erased view semantics: no new runtime copies, freezing,
  object identity changes or mutation of existing mutable aliases.
- [ ] Keep explicit dynamic trust boundaries and qualify the dialogue/store
  contracts that rely on this behavior.

A shallow readonly type or runtime table.freeze is not an equivalent
replacement.

## 2. Typed runtime/library contracts

These are largely standard generic, structural, literal, overloaded, or
metatable-based type contracts. Generate accurate Luau definitions from
existing sources and qualify inference rather than merely checking API
presence. All remain required at cutover.

| Feature / source | Required advantage |
| --- | --- |
| [Vec2](../../docs/vectors.md) | Inferred vector types, numeric fields, operator results, normalized vectors, methods and typed arithmetic fusion |
| [Camera](../../docs/camera.md) | Constructor options, enum/follow modes, typed camera handles, zoom/rotation and coordinate conversion |
| [Tween](../../docs/tweening.md) | Numeric tween values, easing names, fluent chain inference, groups and callbacks |
| [Rot](../../docs/roguelike.md) | Typed procedural structures, map/path/FOV callbacks and generic choice/shuffle; preserve deterministic seeded/named streams |
| [Scene3D](../../docs/experimental-3d/reference.md) | Typed world/character/collider/camera/mesh/pose/material/particle/motion/query APIs, signed/nullable/multiple query results as documented; preserve named annotation types |
| [Object pools](../../docs/object-pooling.md) | Generic factory/payload types and contextual ownership callbacks |
| [BoundedQueue](../../docs/bounded-queues.md) | Generic initial payload, nullable pops, typed drain callbacks; false is valid, nil is not |
| [Shove](../../docs/shove.md) | Viewport configuration, coordinate conversions and correct multiple-return types |
| [PGM and authored levels](../../docs/asset-pipelines.md) | Typed raster decoder/access and generated modules |
| [Log](../../examples/features/src/logging.tua) | Typed scope, level/configuration and logging methods |
| [AudioDesign](../../examples/features/src/audio_design.tua) | Typed waveform/envelope/filter options and returned LÖVE Source |
| [ShaderScan](../../docs/shaders.md) | Typed shader handles, nullable lookup, preload and hot-reload callbacks |
| [Game math](../../examples/features/src/game_math.tua) | Existing math/love.math helpers, colors, optional argument signatures |

Prove, for example, inferred Vec2 arithmetic:

```lua
local position = vec2(100, 200)
local velocity = vec2(12, -4)
local moved = position + velocity
local speed = velocity.length
```

And Scene3D factory/method propagation: SceneWorld, ScenePoint,
SceneCharacter, SceneCapsuleContact, SceneMeshAsset, SceneMeshPose,
SceneMeshVertex and other documented annotation types and returns must
remain useful without local re-annotations. Test the existing game replays,
not only catalog declarations.

## 3. Compiler, runtime and target-specific advantages

| Contract | Required preservation |
| --- | --- |
| Implicit game module globals | Existing modules such as ECS, Tween, Camera, Scene3D, Rot and BehaviorTree resolve and lower without manually written imports |
| Factory helpers | Existing vec2, store, signal, spriteSheet, objectPool, stateMachine, input, audioSystem and asset helpers |
| Native asset lowering | image, font, sound, music, shader, imageData, canvas, quad, spriteBatch, particles |
| Runtime inclusion | Only referenced helpers and required transitive dependencies; no unused runtime in plain Lua/ordinary LÖVE output |
| Feature gates | Disabled domains expose/inject no unavailable APIs |
| Runtime replacement | Respect project-provided compatible implementations and explicit literal runtime imports |
| Lexical identity | Local/shadowed bindings are not mistaken for built-in factories or special methods |
| Vec2 fusion | Preserve qualified allocation-saving arithmetic, evaluation order and fallback for unknown operand types |
| Game math overlap | Preserve existing LuaJIT/Tua helper contracts where native Luau names/signatures differ |
| Generated assets | Preserve typed glTF/FBX/OBJ, level-authoring, audio analysis and declaration outputs; migrate and regenerate producers |
| LuaCATS | Retain optional generated Lua annotations, existing third-party declaration libraries and module-prefix mappings |
| Plain Lua | Preserve ordinary Lua/LuaJIT interoperability, module identity, LuaDoc type inference, useful receiver/constructor/return/overload facts and source navigation |
| Readonly | Preserve erased deep views, not copies/frozen replacements |
| Source provenance | Preserve both existing map contracts, generated Lua navigation, mapped tracebacks, breakpoints, profiler source attribution |
| Supported target | Lua 5.1 output, LuaJIT and unmodified LÖVE; no Luau VM or extra development tooling in runtime packages |

No custom general-purpose Luau syntax, independent language type solver or
framework requirement should be introduced to achieve these contracts.

## 4. LÖVE-specific typing and editor assistance

- [ ] Generate Luau definitions from the existing authoritative LÖVE catalog.
  Preserve object inheritance, constructor types, methods with the correct
  receiver, overloads, multiple returns, docs, parameter names and enums.
- [ ] Preserve contextual callback inference, signatures and validation for
  LÖVE lifecycle/input callbacks; preserve typed love.conf configuration.
- [ ] Propagate native object types through user helpers, imported tables and
  inferred/multiple returns. For example a texture returned by
  love.graphics.newImage has typed methods; getDimensions supplies two
  numeric results.
- [ ] Preserve native-loader and helper asset path completion, path and format
  checks, source-linked metadata hover/definition/references and asset previews.
- [ ] Keep target definitions honest: actual LuaJIT/LÖVE runtime APIs,
  signatures, availability and platform caveats, not blind Luau/Roblox
  standard library assumptions.
- [ ] Preserve ordinary dynamic Lua interoperability and optional helpers.

See [LÖVE authoring and project tools](../../docs/lsp.md#love-and-project-tools),
[Lua interoperability](../../docs/lua-interop.md) and [asset pipelines](../../docs/asset-pipelines.md).

## 5. Game-specific editor and runtime tools

These are Tua product features, not responsibilities of the upstream language
server. Verify the actual installed editor, source navigation, freshness and
runtime behavior. Preserve static declarations vs sampled live state as distinct
views. Keep background refresh/indexing from blocking ordinary editing.

| Static and authoring tools | Live and development tools |
| --- | --- |
| ECS Explorer | Run, stop, restart and run configuration commands |
| Signal graph and event navigation | Hot reload and mapped runtime errors |
| Module Explorer | Source-mapped debugger |
| Object Pool Explorer | Game console and logging |
| State Machine Preview | Runtime Inspector and supported sampled game state |
| Behavior Tree Preview | Store causal traces |
| Sprite preview, animation and scrubbing | Frame presentation timing |
| Audio Workbench | CPU profiler and stack sample heatmaps |
| Localization Explorer | Native LÖVE test scenarios |
| Dialogue preview, context and authoring | Test Explorer and coverage |
| Asset inventory and previews | Game packaging for supported targets |
| LÖVE API reference and shader assistance | Generated Lua/source navigation and traceback mapping |
| Procedural previews and level authoring | Reproducible asset generation and build/watch |

One user-facing integration should provide language intelligence, with no
competing diagnostic/completion streams. The game-specific tools should work
for both .tua and .luau project inputs. Preserve ordinary Lua editor workflows.

## 6. Specialized diagnostics, validation and code actions

Do not simply replace every existing Tua diagnostic with upstream Luau
diagnostics. Preserve documented game-specific checks; use upstream general
language diagnostics where equivalent and explicitly migrate their codes,
settings and suppressions.

- [ ] ECS schema/value checks, query components and ordered callbacks.
- [ ] Signal event/payload conflicts and bus-specific contracts.
- [ ] Conservative pool lifecycle and ECS ownership-transfer hints.
- [ ] Asset path, format and source-root validation.
- [ ] Sprite frame bounds, atlas regions and timing.
- [ ] Shader uniform names/types, includes and compilation.
- [ ] Save schemas/migration signatures.
- [ ] Dialogue labels, reachability, contexts, contracts and conditions.
- [ ] Localization catalogs, missing translations and placeholders.
- [ ] Input binding sources and configured name constraints.
- [ ] State/event transition validation.
- [ ] Audio config relationships and asset status.
- [ ] LÖVE callback contracts and target-specific API checks.
- [ ] Optional LuaJIT guidance, including hot-loop hints and table shape
  guidance where currently supported.
- [ ] @nodiscard and deprecation advice, including editor hints and quick fixes.
- [ ] Target compatibility failures for unsupported Luau constructs/runtime
  capabilities; target safety cannot be bypassed by nocheck or severity.
- [ ] Existing project config schema completion, hover, diagnostics and fixes.

Retain appropriate fixes, completions, navigation and other source-linked
assistance associated with each domain; compare the current and candidate
behavior, not just diagnostic counts.

## 7. Compositions and cross-module inference

Specialized types must remain useful when game systems are combined, not merely
when each helper is checked in isolation. Use existing examples and equivalent
migrated fixtures; do not replace real workflows with disconnected mock APIs.

| Combination | Required advantage |
| --- | --- |
| ECS + BehaviorTree | Typed actor and runner contexts in components and systems |
| ECS + ObjectPool | Acquired payloads match component contracts; lifecycle hint behavior preserved |
| ECS + Vec2 | Component vector fields retain typed operations |
| Store + Save | State and persistence contracts remain connected |
| Store + Signals | State and emitted/listened payload types remain accurate |
| Save + Dialogue | Schema-derived context, locals and checkpoints remain typed |
| Dialogue + Localization | Placeholders and text identities remain synchronized |
| Sprite + ECS | Components with players retain specialized animation APIs |
| Camera + Tween | Camera values and fluent animation types remain usable |
| Scene3D + generated assets | Imported model, pose, animation and geometry types propagate |
| Shove + Scene3D | Viewport/picking conversions preserve their argument/return contracts |
| Shader + asset pipeline | Generated assets and uniforms retain navigation and checks |

For each supported relationship, test direct calls, aliases/shadowing, nested
exports, re-exports, imported modules, inferred callbacks, invalid payloads,
incomplete and unsaved editor changes, as appropriate to the existing contract.
If a case was intentionally dynamic in legacy Tua, preserve that boundary;
do not silently broaden previously precise static cases to any.

## 8. Risk-driven implementation order

This prioritization is for architectural qualification, not scope reduction.
Every supported P0–P3 capability is required before cutover.

| Priority | Work |
| --- | --- |
| P0 — Critical | ECS, Signals, LÖVE catalog, module inference, LuaCATS interoperability, shader uniforms |
| P1 — High | Store, Save, Readonly, BehaviorTree, state machines, dialogue, sprites, audio, localization |
| P2 — Important | Input, Vec2, ObjectPool, BoundedQueue, Scene3D, Tween, Camera, Rot |
| P3 — Integration | Other runtime definitions, generated assets, optimizations, previews, debugger, profiler, packaging |

At minimum, prove a vertical slice of P0 inference against the upstream
analyzer early in the feasibility work. Keep the existing implementation until
each replacement has demonstrated equivalent or better type precision and
useful editor behavior. A runtime test passing is not proof of typed parity;
a completion list existing is not proof that its members have correct types.

## 9. How to retain the advantages without another type system

1. Reuse Luau's general-language type inference, narrowing, generics, type
   packs, structural typing, navigation and diagnostics.
2. Express ordinary game API relationships through accurate generated Luau
   declarations, generic contracts, overloads and supported type operations.
3. Retain Tua domain fact extraction where types depend on game declarations,
   configuration, project data or other asset languages. Project those facts
   into standard Luau types through the chosen supported integration where
   feasible, and retain domain diagnostics/navigation.
4. Do not assume declarative generic signatures express every heterogeneous
   list, cross-file event graph or config-dependent method. Demonstrate the
   difficult relationships first.
5. Preserve one shared semantic snapshot, binding identity and project resolver;
   the extension, CLI and LSP must not each reinvent a domain resolver.
6. Preserve the non-executing analysis contract. Do not depend on evaluating
   user-defined Luau type functions or project runtime code during analysis.
7. Keep UI responsiveness, accurate inference and game workflow friction as
   acceptance criteria, not optional improvements after the migration.

## 10. Additional instruction for the executing migration agent

Copy this section's instruction into the ongoing migration session, or direct
the agent to read this entire checklist and include it in the existing
execution ledger.

> Treat existing Tua game-domain inference and annotation-free developer
> experience as mandatory migration acceptance gates.
>
> Inventory and preserve specialized inference across ECS, Signals, Store,
> StateMachine, SpriteSheet, Save, Dialogue, BehaviorTree, ObjectPool, Input,
> Audio, Localization, shader uniforms, Vec2, Readonly, Scene3D, Rot,
> BoundedQueue, Tween, Camera, native LÖVE APIs, generated assets and mixed
> Lua/LuaCATS modules.
>
> Preserve configuration-derived names, payload types, callback inference,
> generic return types, cross-module type propagation, literal unions,
> asset-dependent types, domain diagnostics, source navigation, previews
> and runtime integration. Test feature combinations, not only isolated APIs.
>
> Do not replace existing inferred types with any, casts, repetitive
> annotations or weaker definitions simply to pass the migration. Use upstream
> Luau for general language semantics. Retain Tua-specific game-domain fact
> extraction and the minimal integration required to expose those facts
> accurately to Luau.
>
> Record each parity item and regression test in the existing migration ledger.
> Do not retire the corresponding legacy semantic implementation until the
> replacement has demonstrated equivalent or better editor behavior and type
> precision through automated regression tests and actual editor-host
> qualification. Keep stock LÖVE/LuaJIT behavior, existing source maps,
> packaging and runtime tests intact. Do not weaken gates to manufacture
> completion.

The migration succeeds when the language feels invisible while Tua's
game-specific intelligence and development tools remain indispensable.
