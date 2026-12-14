# Luau migration execution ledger

This is the execution record for [the plan](luau-migration.md) and
[execution prompt](luau-migration-prompt.md), and supplemental
[game-domain parity plan](luau-game-domain-parity.md), and
[extension strategy](luau-extension-strategy.md). Neither this ledger nor a spike
changes the supported language. An item passes only on recorded evidence;
a passed baseline is not qualification of the replacement. No cutover or
legacy deletion is authorized by a partial spike.

## Latest checkpoint

- M0–M8 are complete on `migration/luau` within the accepted host coverage.
  See [final 0.13.0 qualification](#final-0130-qualification). Clean
  `fa0bbe8f` is the qualified shipping source. It passed the Apple silicon,
  native Linux x64 and native Windows x64 gates, the final quiet timing
  comparisons, stock runtimes, converted examples and independent rollback.
- The Intel x64 packages, stock LÖVE, fused launch and watch/dev passed
  under Rosetta. The exact Intel compiler passed the adopted installed
  suite in the Apple silicon VS Code host. The user accepted the Rosetta
  evidence and directed skipping the remaining Intel editor gate.
- The 100-module diagnostic p95 fell from 24.057 to 14.070 ms against
  the frozen baseline. Checked inlay caching and retaining the session
  during cancellation of read-only presentation work restored the
  latency gates while preserving source and dependency freshness.

### Earlier checkpoints

- On `migration/luau`, the retained editor now owns standard language queries.
  The legacy snapshot, completion, type index, and editor query implementations
  have been deleted. The standard formatter passed 107 Core tests, all 643
  editor tests, 11 CLI tests, and the 39-command direct replay. The latest
  clean source replay passed 53 buildable projects and the diagnostic-only
  lint example. See [the current formatter qualification](#requalify-the-canonical-set-and-formatter-cli).
  The old checker, linter, emitter, type solver, module export index, and
  custom grammar have been removed. Dialogue declarations now regenerate
  from standard Luau. The linked replay after dormant adapter removal
  passed 622 Core tests and all 643 editor tests. M8 still needs the full
  clean-revision and packaged release qualification. The recorded platform
  replays below are preview results.
- M7's fresh-project marker and 0.13.0 metadata are committed. The
  independent conversion and rollback path passed. M8 began by removing
  the former M1 transport mode and retaining the pinned proof binary.
  Resume from the [retirement boundary](#m8-retirement-boundary).
- Resume on `migration/luau` from the evidence recorded at the end of this
  ledger. Exact `36f1ae5b` passed extracted packages, the installed editor
  and stock LÖVE on Apple silicon and in the offline Linux x64 guest. The
  previous `6fe1e567` extracted packages and installed editor also
  passed the generated LuaCATS, Readonly, native LÖVE return-pack, Signal,
  ECS schema alias, State Machine snippet and shader checks, plus stock
  LÖVE Run/Restart/Stop.
- The local isolated Linux x64 replay of `26faf705` passed the exact
  build/package, installed-editor and stock LÖVE gates. After the private
  Windows runner failed to start, the approved [public Windows replay](#public-windows-preview-qualification)
  passed the offline MSVC build, extracted package smoke and standalone
  and fused stock LÖVE runs. It passed 3,306 Windows Rust tests. The installed
  editor passed its editing and preview controls, then timed out at the stock
  launch marker. The public recovery on snapshot `71bb4d36` passed the
  installed editor, both stock LÖVE package launches, and all 3,307 active
  native Rust tests.
- `a7ccae8e` restores shader uniform operand checking, including stock
  numeric-string and 4×4 Transform sends. The original shader corpus,
  shared CLI/LSP/API/MCP, stock rendered output, and the 52 canonical
  projects passed locally. See [the shader checkpoint](#stock-shader-operand-parity).
- `a23c864c` restores the literal field in a mixed ECS schema and preserves
  the computed field's ordinary Luau refinement. The imported callback,
  exact unsaved dependencies, both stock interpreters, and installed
  editor checks passed. See [the ECS checkpoint](#mixed-ecs-schema-qualification).
- The latest offline Linux rebuild and Firefox playback used clean
  `a23c864c`. The stock LÖVE replay and installed Linux VSIX passed.
  The previous matched real-game, representative and installed-editor
  timing gates passed locally. The Rust and extension suites passed and
  the representative smoke succeeded in its separate local-permission
  replay.
- The generated LuaCATS schema repair and stock/installed proof are
  linked below. The existing Features checkout also passes with its
  two preserved stock Lua runtime overrides. The latest native and CLI
  checks restore Input, Audio and Sprite configuration diagnostic IDs.
  The mixed-suffix Input, recursive Sprite and stock Audio replays are
  also recorded below. The latest linked preview matches the frozen
  LÖVE callback diagnostics and passes all 52 canonical projects after
  updating Starfall's startup callback. Repeat the parity and native
  host matrix on the final retirement artifact.
- An earlier M8 slice scoped legacy lowering to historical Core tests, with shipping
  check, build, watch, dev, test and packaging on the pinned path. The
  latest complete quiet CLI workflow replay passed all 199 cases and the
  complete linked Core replay passed 2,360 tests with one ignored. The
  later 636-case editor inventory recorded 364 passes, 169 failures and
  103 cases that reached its 15-second cutoff. A lower-concurrency retry
  and focused fixture replays recovered all 49 previously passing cases
  that reached the cutoff. No completed earlier pass failed in the initial
  replay. Native type-import and namespace suggestions are qualified, and
  the compiler passed all 52 canonical projects. Value completion passed
  the checked existing-namespace and new-import replays for authored
  export tables. Duplicate key, local self-assignment and Fix All edits
  passed the editor and stock runtime replays. File moves that resolve
  existing runtime ambiguities passed the adopted fixture replays.
  Later replays qualified the optional assignment and callback lints,
  watched asset refresh, mixed Lua declaration facades, and workspace
  isolation. Standalone typed and stock Lua buffers now use the retained
  frontend for editor queries outside a project, including source-only
  inline completion and LuaCATS. The earlier isolated editor inventory ran
  643 cases with 620 passes, 23 failures and zero timeouts. It
  consolidated three old class-editor fixtures into a checked prototype
  replay of the same completion, documentation, signature, return-pack
  and navigation behavior, and recovered asset navigation, Sprite
  navigation, authored LuaCATS highlighting, checked import source actions
  and LÖVE constructor assists. The latest navigation cases cover exact
  cross-module references and rename, the Object Pool constructor assist
  and named table type generation. The latest authoring cases cover
  expression extraction and inlining, exact identifier completion edits,
  source documentation refresh and standard completion during incomplete
  typing. Assignment result-pack checks and authored parser recovery
  diagnostics passed their focused replays. The optional sequence
  ranker and saved adaptive statistics now reorder checked Luau completions
  in the retained session. Optional multi-token menu suggestions use the
  upstream parser to validate their authored edits. Uninitialized-local
  diagnostics use the existing Luau dataflow graph. Standard structural
  contracts now cover dependency lifecycle regressions in the editor suite.
  The single retained Frontend preserves the last checked public type
  when Luau cannot recover it from an incomplete provider. Recoverable
  edits update consumer types immediately, and definition links use
  verified current ranges. The project pattern corpus lifecycle ran in
  adopted workspaces, including background merge, stale result rejection
  and deletion tombstones. Structural callback diagnostics also passed
  consumer edits, watched dependency replacement and rapid re-export edits.
  Worker results computed before dependency edit, close, deletion or
  creation were discarded and refreshed against the current snapshot.
  The retained diagnostic workers also passed large-document revision
  checks, save freshness and interactive request capacity. A missing
  literal key in a declaration re-export now reports only the primary
  error, and watched deletion and restoration keep consumer types current.
  Completion and hover use checked receiver types across inferred factories,
  generic structural constraints, LuaCATS files and incomplete imports.
  Equally ranked completion candidates prioritize the nearest checked
  local binding and expose the same order in the editor sort keys.
  Navigation follows annotated locals, primitive fields, inferred array
  receivers and globals that a checked runtime require brings into scope.
  All 643 adopted editor cases passed at `17343505`, including structural
  implementation lookup, exact related diagnostics and checked method
  stubs. Legacy infrastructure removal and exact final host, package and
  latency qualification remain open. Intel editor qualification stays local.

## Baseline and resume point

- Local `main` at `5938117f43834a2d7b745471a11bf7281868ee33`, clean staged,
  unstaged and untracked status at start (2026-12-11). Both plans already
  committed. `origin/main` was 139 commits behind. No changes to other branches
  or worktrees (`experiment/luau` at `aad0d1d8`, `experiment/scene3d` preserved).
- Branch steering (2026-12-11): user requested migration on its own branch.
  Created `migration/luau` at the first ledger commit `0bde50fc181a1e96fc07a83df57c91ab914f7384`.
  Main retains that planning-only commit; no history was rewritten. All further
  migration commits go on `migration/luau`. Existing experiment worktrees unchanged.
- Git identity: Roberto Amarante <robertamarantec@gmail.com>. Use unsigned
  commits and omit attribution trailers. Upload approvals cover the
  private qualification repository and the reviewed source snapshot on the
  separate public Windows test branch. No migration-branch push, tags or
  release publication.
  Intel macOS qualification stayed local. The Rosetta CLI and stock
  LÖVE replays passed and translated VS Code timed out. The user accepted
  the Rosetta results and directed skipping the remaining native editor gate.
  Final audit found one earlier local migration commit (`8a1b94ff`) with
  an extra `o` in both Git email fields. It is unsigned; preserve the
  history rather than silently rewriting it. Later commits use the exact
  requested identity.
- Host: macOS 26.6.1 build 25G76, arm64; Rust/Cargo 1.97.1, Node 24.15.0,
  Python 3.14.4, Lua 5.4.8, stock LÖVE 11.5, VS Code 1.142.0 arm64.
  Standalone `luajit` is not on PATH. The host's bundled Lua framework is
  LuaJIT 2.1.1700008891; baseline native harness uses that library directly.
- Baseline `Cargo.lock` SHA-256:
  `6bd6a615b789754026d33fd09aeeda8a72113323e364e9a2b173af89f92ce5dd`.
- Evidence root (ignored): `internal/luau-migration-evidence/`. In the
  tables below paths are relative to that root. Do not commit private/bulky
  logs, binaries, assets or downloaded sources. Retain them for comparison.
- **Latest resume:** use the [latest checkpoint](#latest-checkpoint) and
  [public Windows preview qualification](#public-windows-preview-qualification). Earlier
  hosted runs record per-platform preview evidence at their own revisions.
- **Resume (M2/M3/M4 parallel independent slices):** M0 frozen baseline
  and M1 conditional go remain unchanged. Explicit adopted projects use
  one retained upstream Frontend for actual CLI check, native stock
  modules, and standard LSP first route; legacy projects stay on their
  existing path during transition. Native source-backed emission, exact
  debugger maps, nested canonical require composition, stock helper
  restrictions and standard Luau formatter tested. Actual release CLI
  build/stock runtime smoke passed separate-output positive, canonical
  aliases/singleton, helper inclusion, type erasure, repeat deterministic,
  target negatives and collision preservation; first in-place run
  exposed blanket VFS output exclusion (fixed via shared output-only root
  policy, shared manifest refactor; integrated actual re-test now passes). M2 remaining
  complete game definitions/precision, M3 full emission/ownership and
  target gates, M4 native navigation/signature/references/all editor
  features and actual API/MCP, M5 entire domain GP corpus, M6 all
  examples/docs/tutorials, M7/M8 hosts/release/performance/retirement
  remain mandatory. No production cutover or legacy deletion.
  Next: retain immutable M0 baseline and actual M3 native/check/build/format
  and M4 protocol evidence; continue integrated target facts, code navigation
  and game-domain parity. Continue independent source-backed
  game-catalog and contextual native-hook work; do not treat
  annotation-free object-pool/BT/ShaderScan gaps as acceptable typing
  fallbacks. All adopted paths remain opt-in, no research env required.

### Current resume checkpoint (M5/M6 integration, before M7 cutover)

All 52 maintained projects in the frozen M0 inventory now have committed
standard-Luau source and explicit project selection. This is **corpus
adoption**, not a declaration that M6/M7 or the full GP/editor matrix passed.
The last eight were committed in `42ac7f44` (context/reveal/rich),
`f43cc87f` (audio/checkpoint/durable/showcase), and `a6a356b1` (feature
tour). Raw Lua dialogue verification files were formatted separately in
`b29e1b76`. All 52 were actually checked/built during staged qualification.
The latest independent prior release build and test binary use the exact
readonly native adapter; current combined fusion/readonly readers/domain
registry/warm-retention build is being qualified. Do not restart completed
milestones or switch branches.

- Readonly: exact marker-specific native patches and trusted type function
  `8e7ff633`, deep borrow/read-only dictionaries/iterators/generic escapes,
  cross-module/reassignment/mutation controls, real optional dialogue read
  views and Save backend contract. Exact pinned upstream 88-source suite
  (4481 cases, 29347 assertions) passes independently on baseline and
  candidate; `m6/readonly-proof/final/report.json` SHA
  `12f7915d4a8f2280a57cf08394d5042ef5924505399fd4fa4dc0a74f0d17ede3`.
  Actual adapter `m6/readonly-proof/actual-adapter.json` SHA
  `b8ecaf951f6df6c48d7197bf30189fe513cc5bd1154fda589f807bc3f987e53f`.
  Actual linked Dialogue positive, negative, projected source, character and
  read-view fixtures `m6/dialogue-readonly-proof/final-static/report.json`
  SHA `ad7fd1b43f0de865bdd324335d5b7717c96bbeb05f27db90e5e590f99a087639`.
- Actual core 2346 pass / 1 ignored and LSP 568 pass (readonly/rank build),
  logs `m5/readonly-core-full.log` SHA
  `035fb22db4f3442ac4169f459addd6b3f9fa8a75ff541d27ca93875f2a600050`,
  `m5/readonly-lsp-full.log` SHA
  `d267d46fe974fc535503ef76a5881565827e76d084e416a057c04a757dfbf328`.
  Native authored member ranking `da5623b6`: actual shared API/MCP/LSP
  order and original completion-ranking smoke pass; bounded occurrence
  index rejects shadow/non-member, excludes current cursor, preserves
  native expected-type and deprecation groups, incremental cache retry.
- Actual context/reveal/rich main entry assertions both PUC Lua 5.1 and
  stock-LÖVE-linked LuaJIT pass; each check/build/fmt/fmt-check passes.
  Advanced four check/build/fmt gates and native audio, showcase five
  documented graphical routes, four-phase checkpoint and five-phase
  durable persistence across processes (8 native runs) pass. After raw
  formatting, 28 PUC/JIT headless runs and all 8 native runs repeat;
  `m6/dialogue-other-native-02/report.json` SHA
  `e152dc2e25ca59d7a2cac1380085bebdb7fc0e22dc8718038cfb30e7a56c275e`,
  headless `m6/dialogue-other-headless-02/report.json` SHA
  `5cb550b279d057b1cf7f6fb1ce8b31ef64bf68c3b57e4a85398597e0f4ecede6`,
  explicit raw gate `m6/dialogue-raw-format-01/report.json` SHA
  `879d72b1918549be9ca23bf2334155bc9163751815dff0eb46a0270593b8931b`.
- Feature tour: 56 checked source files including generated terrace level,
  123 emitted/copied files (113 Lua files PUC51 syntax verified), 35
  headless modules on both stock VMs, `m6/third-stage/features-stock-headless-02.log`
  SHA `7bffc89a2fea24e2fb247292f80f8905314ce4aa29744ebdf4be1ce32906bc16`.
  Actual whole-tour stock LÖVE load with explicit temporary valid WAV/OGG/font
  replacements and audio enabled (authored placeholders and conf preserved)
  passed `m6/third-stage/features-stock-host-01/host.log` SHA
  `55964ebcdb5f63a9ab0999150c092843fcaf5fd63d001e3eda0f2b3fc2210cb7`.
  Equivalent original M0 fixture fails its inherited argumentless
  `setfenv()` call in `legacy.lua` (SHA
  `91f34c7a142792a5e4e1b2b2ee28a1912212427dedd805592d30816ddb320202`);
  converted example now uses ordinary documented Lua interop. Explicit
  raw Lua fmt gate passed for the two edited authored files. The checkout's
  pre-existing ignored feature build contains unowned July 2026 runtime
  overrides with `null` manifest ownership and older ECS/state-machine
  bytes; adopted checks reject their unavailable `table.unpack` access.
  Do not delete or overwrite those files. Fresh tracked-source copy at
  `m6/feature-canonical-clean` successfully check/build/format-check;
  clean-source build is the reproducible evidence, not local output cleanup.
- Model contract `0107de2f`: standard generated docs/embedded contract and
  actual native candidate context/validation with shared API/MCP/LSP,
  source capability, stale revision, wrong type/unsupported target/Markdown
  rejection, no source or build mutation; `m4/model-context-transport-02/report.json`
  SHA `0940273afe9a37a7b62668d96fc5ceeb5106831ea2c4be0398e60af0cd9060de`.
  Original adopted API/MCP suite also passes, SHA
  `a1342caf00992d10c285372db61c04249aad12051146ecf3be7f40b738bcab09`.
  Separate frozen legacy model contract applies only in explicit transition.
- Core language/types/modules/prototypes, contributor guidance, README,
  target/formatter/editor/tutorial docs migrated `5f905c03`. Docs build
  clean `m6/docs-build-standard-03.log`, model/AI drift gates passed;
  annotation guide source and generated resources `5dce9f5a`.
  Editor suffix selectors, watcher, graph/console/debug location routing,
  shared snippets and standard highlighting `22fdaaff`; extension
  328/328 unit tests with authorized loopback inspector tests, standard
  grammar 75-line fixture and activation smoke; actual installed VSIX and
  visible editor replay still must be qualified with final native binary.
  Original tuning replay reanchors the same love-full operations to migrated
  authored lines; retired class-constructor comma case replaced by actual
  repeated Sprite atlas record field. M0 original source/hash retained.
- Native Vec2 checked fusion, nominal length lint TL4060, source-owned
  quickfix and actual stock PUC51 / LuaJIT / JIT-off runtime allocation
  comparison committed `37192850`. The matcher excludes shadows, custom
  replacements and unqualified values. Shared formatter nested-call width
  and unary-comment round-trip corrected `aa381757`.
- Borrowed readonly stock readers and safe copy destinations `732dff76`;
  generic forwarding and owner-write identity correction `af970c40`.
  `m6/readonly-proof/library-cli-01/report.json` SHA
  `2e1ada545b49f4d3070caac2af7c0ec3104c3449dd30956ace7ebaba275dccb7`,
  generic fixture report SHA
  `dd0197cf376d13b3226ac00243608724bab08ef61f27b375fba110eaa0d5b852`.
  Latest combined exact static upstream archive relinked 88 upstream units:
  4481/4481 tests, 29347/29347 assertions, no failures/skips
  `m6/readonly-proof/generic-wrapper-fix/unit-production-native-03.log` SHA
  `51e030f8cc8714a22f2a522fc14f489a6ba48601ef105ae0693070eca1e02195`.
- Shared deterministic local inline completion uses pinned native syntax and
  target validation, exact document identity and authored suffixes
  (`361cf10c`); actual core/LSP tests passed. Optional project/statistical
  corpus and final visible replay remain open. Retained exact prepared
  snapshots and minimal cursor facts `5b8e9526`, `a2fcb8f2` (actual 100
  module request 40,507 -> 562 bytes, warm native discovery approximately
  1.005 -> 0.039 ms), native range inlay dedup `7b04d284` (1000 modules
  2001 hints identical, 12 varied ranges, no fresh checked modules,
  discovery median 45.814 -> 6.630 ms). Inlay evidence
  `m7/entry-retention-draft/inlay-final.json` SHA
  `3d7f88c24932f800cd9fea825c5681a40b5eb851c327268a7a21468f66a2dff3`.
  Actual matched quiet protocol, 10-minute churn soak and visible installed
  editor comparisons remain mandatory; discovery timings are not the gate.
- Preview build and notice tooling `d1b55137`; reversible adoption and
  explicit preview docs `10bb307b`; native stock host replay, watch/hot
  reload and debugger `d4c267b8`. Local Apple silicon preview package
  contains exact statically linked analyzer and target-filtered locked
  SBOM plus pinned licenses (no network/runtime analyzer dependency).
  Actual extracted archive and VSIX legacy + mixed suffix native commands
  pass (`m7/preview-arm64-01/smoke.log`, SHA
  `d1b3e6a21303eb9657730d449a3caa5aedeb72a902ca658067ffd5f204b040b7`).
  Installed VS Code 1.142 disposable-profile activation with both suffixes,
  actual ECS contextual completion, cross-file definition, unsaved
  type mutation/restoration and native formatting passed
  (`m7/installed-native-vsix-01.log`, SHA
  `609e4464b80a54032d211472a7e6b0f39b35ae1dd80cafd41316fa7f20e8f938`).
  These are pre-final artifacts, not final HEAD acceptance.
- Actual stock LÖVE: watch rejected invalid edit without losing last-good
  output, repaired and hot-reloaded retained state (count 48, no restart;
  `m7/watch-dev-02/report.json` SHA
  `d92ca3a9f2353ebf71f1012e8041aa3b5ac2d90e5e5faacee6cb288f9d36a466`);
  debugger 0.3.9 hit authored .luau line 4, step line 5, watches 41/42
  (`m7/debugger-native-02.log` SHA
  `4b42e639e11c387dedb84f26c252cdd87a6f3320cf5c55bbe71fc35fb327178a`);
  real inspector pause/refresh/resume and inspector-free archive
  (`m7/inspector-native-02.log` SHA
  `e2e9fc4964dd248837746fc86f5727913c6edd4c58b0b2a895fa42dd81ac475b`);
  real emitted annotation-free ECS/Store game, original .luau mapped
  inspector/profiler origins, 57 frames/14 samples and standalone stock
  archive passed (`m7/adopted-runtime-host-03.log` SHA
  `a06d2d3f06f411d93c3531cec43e8c2924a87d4496684dce8533d9d89d17b08d`).
  Actual locally fused macOS app deep strict ad-hoc signature verification
  and launch `ADOPTED_RUNTIME_PASS` (`m7/macos-fused-launch-01.log` SHA
  `c037e6bad86190f6de068c30e385ddfa41f26dfd680324fc57a0e75f485a3d38`).
- **Current resume (M7 local qualification, not retirement):** native
  `final-native-03` shared SHA
  `e29c18121c5c3f0b75dc0c5dfd51fb80065237c8e7ffa045241eb5a827cdc612`
  and archive SHA
  `676ceef7ff1dd48bb006f1d660956f26da778224eccbd7b02b37d70828256d03`.
  Actual isolated and combined native DSL registry, ObjectPool/ECS graph
  provenance and TL5007 proofs pass; real linked shared editor/API/MCP
  graph, DSL, grouped module-export details and type explanation
  qualification in progress. Feature smoke found real zero-width parser
  recovery name incorrectly treated as unavailable stock member; narrow
  correction and negative controls prepared for next native build.
  The first full native workspace run passed 2350 core unit tests (one
  ignored) and most earlier CLI suites, but failed inherited debug asset
  timeout, copied canonical fixtures still using legacy syntax/config
  assumptions, unowned generated copies, and migrated Dialogue runtime
  fixtures using legacy emission. Preserve the original tests and
  assertions; retest against actual optimized candidate as well as native
  Rust units. Fixes are underway, not represented as passed. Clean-copy
  bundled nine-project check/build/formatter discovery passed
  (`m7/clean-examples-discovery-01.log`, SHA
  `7126357994d627cd30241c3a6f701cb597faf4b7475ff5132638eeee273dc30e`).
- Final broad CI, portable game/package qualification and matched visible
  timings are still open. Only macOS Apple silicon host is locally
  available; no Linux/Windows/macOS Intel native runner, VM or authorized
  remote execution. Docker installed but daemon unavailable. Prepared
  non-publishing workflow has not been dispatched. Keep the explicit
  language marker and legacy infrastructure until the actual GP,
  performance, platform and release gates close.

### Subsequent M7 integration qualification (native05/06)

- Exact retained Dialogue registry and editor ownership committed
  `e5c50730`: actual LSP completion, overlay character imports, event/action
  and nested property navigation, Unicode labels, references/rename,
  previews, authored I18n links and read-only API/MCP. Actual release05b
  report `m6/dialogue-readonly-proof/editor-all-release-05b/report.json`
  SHA `cd95d82e50adac35eada7dec1e99e49fae5bd16284c51d2aade90a6447c2cdd8`;
  release06 repeat also passed. Readonly 10 stock PUC51/JIT format/check/
  build/runtime replays, `m6/readonly-proof/generic-wrapper-cli-release-05b/report.json`
  SHA `dc097a7087f99a820e34246ae2c901b75d25582a135c092ce6161851925dcf3d`.
- Authored-output source admission fixes `6cc4b668`, `bd08cad1`:
  disconnected output-only raw utilities do not poison ordinary entries
  with unresolved requires or rejected static interfaces; direct and
  transitive reachability still reports original source diagnostics with
  preserved output / last-good build, API overlay and restored state,
  original LSP/watch/collision checks. Actual release05b report SHA
  `59615e26b5e33c0558a34f7b7681f6404a7300cd65049e10391683625d21e148`
  (`m4/authored-output-rejected-release-05b/report.json`). Global
  native stock-target preflight of syntactically compatible disconnected
  output-only files is still conservative; do not mask real unsupported
  files or overwrite pre-existing unowned outputs.
- Stock member parser recovery `53857b32`: only pinned upstream zero-width
  parser-error name is excluded from the target-member check; strict build
  continues to reject incomplete syntax and an actual unsupported member
  continues to fail even when another expression is incomplete. Native05
  proof SHA `b978b8d5d2e02d37ef0706e8b5e4114f5c05321ad4f9cfdd01683d94b25fabda`.
- Scene3D world/particle option read views, disabled-helper configuration
  hint, actual canonical protocol/polymorphism/Scene3D copied fixture
  regression tests `70272481`. Four previously failing exact tests replayed
  on release05b: inherited debug asset-timeout test passed in 0.67s,
  protocol 0.31s, Scene3D 3.09s, polymorphism 0.35s; actual stock render
  readbacks and negative type diagnostics also passed. Integration test
  helper explicit absolute staged CLI, clean tracked-source copies and
  all emitted Lua syntax `9512328b`. Actual LuaJIT syntax test and
  three stock LÖVE example tests passed release05b; no dropped assertions.
- Shared native Module Explorer and type explanation `f439712f`: exact
  admitted sources, actual TypeId export-only queries including real
  definition-module identity behind re-exports, explicit type-only /
  partial coverage, deterministic SCCs and bounded inclusion paths, no
  simulated inference trace. Actual API/MCP/LSP across overlays and
  original source ranges, long Unicode literal type display explicitly
  truncated without changing checked type, real Features 60, Love Tua 8,
  Dialogue rich 3/localization 5 graph nodes. Actual release05b graph
  SHA `e6460c0ca7f80752fa91a032646fc1d183fd5ea6c5c2c764bd978a03ce1dfe89`,
  original API/MCP regression suite SHA
  `190222fbaba35b48217960ac0b636cf83bc3c81d5659b09c1870cec403629c68`.
- Actual native ECS/ObjectPool Explorer graphs, ownership TL5007, schema
  key navigation and two-edit source-aware wrapper assist `13ed76e7`.
  Release06 graph proof SHA
  `2819a1a0d7e5d61b955275146b35b363d3206cda8aeb66bed05da320ab0622e6`,
  schema/editor proof SHA
  `393fcf2a34d50270974b11fc2e41c55bb0e42a7446fdb138de69c7edc6e40780`.
  Literal components retain exact TypeIds, source identity across modules,
  contextual mixed callback payloads, and omitted/dynamic schema retains
  documented unknown boundary (negative typed assignment). ObjectPool
  now tracks actual lexical acquired/released identity, not same-spelling
  locals. Starfall acquires then transfers ownership to a collection;
  baseline had no warning, actual adopted check has one conservative
  TL5007 at the acquire, because later iteration uses a different
  lexical binding. Keep visible; do not hide with a blanket suppression.
  Precise collection transfer proof remains an improvement/parity item.
- `4640d48d` clean verification gate and all canonical adopter verifier,
  standard Features protocol smoke (including actual post-edit table
  completion) passed on release05b. **52/52 projects, 971 emitted/copied
  Lua files**, actual format/check/build/second format plus stock target
  syntax. Report `m7/canonical-final-05/report.json` SHA
  `4a4f1ebbeb0760a087343278339d13e9e5ba1f2fb215532a5679f61206d57ccc`.
  Starfall LÖVE configuration now uses existing contextual callback
  without the prior explicit any (`ac408ac9`), clean actual check/build/
  fmt-check passed. Vendor runtime suite 14/14 on PUC51 and on stock
  LÖVE-linked LuaJIT; host executables and original output remain intact.
- Exact release05b completion presentation memo discovery passed repeated
  p95 0.156ms, 40 varied genuine misses p95 0.271ms, bounded 32 entries/
  ~169KiB, true dependency/source edits and exact client policy changes;
  report SHA
  `157f004e85fdffe9dbb5f373e26ccf38214ed394964d19120ac4099ee7f5cdc0`.
  No second engine. Actual 05b visible editor completion passed but
  hover widget lacked the authored member spelling; do not relax the
  frozen assertion. Native06 exact upstream AST selection label proof
  SHA `5e137c2fd7199adc6fc233a6b58d0cc4986688e2b9a54a39c234c6416b9fa146`;
  actual release06 stdio re-export/shadow/UTF16 checked label and range
  passed. Final matched quiet UI/protocol and long-session verification
  underway; optional legacy lexical-scope project/statistical corpus
  still not invoked in adopted projects.
- **Current candidate/resume:** native06 shared SHA
  `cb873c7dc31e3634a81b570d527ad6ee54614a45f1f3a1c4cb084a8573df51d9`;
  actual release06 binary SHA
  `d3565a3b66ac1e48aea3ab79b1b1cecace4ddfab418e49c9ded0ec3f293f0bff`.
  Combined offline `make -k verify ci-check` running
  `m7/make-verify-ci-06.log` with explicit optimized CLI overrides,
  native build, stock host launchers and cached advisory audit; previous
  test compile failure was fixed missing test import; full final test
  results still pending. Native fuzz targets now exercise adopted syntax,
  pure lowering, parser/config and retained query transport; local actual
  bounded coverage campaigns running, not just compilation.
  Final clean 52-project verification repeating; local arm64
  archive/VSIX staging path `m7/preview-arm64-06`, actual extracted
  native and legacy smoke pass. Final installed-host graph and gallery
  capture, real runtime and package playback, and performance gates still
  required. Do not retire legacy or change default prematurely.

## Milestone state

| ID | Prerequisites | Status | Gate / next action |
| --- | --- | --- | --- |
| M0 | none | passed (frozen baseline) | Freeze actual baseline artifacts, full inventory, tests and measurements |
| M1 | M0 | conditional go (bounded feasibility) | [Decision](luau-migration-architecture.md); retain source-backed lowering and qualified formatter, one upstream engine with trusted domain extensions |
| M2 | M1 conditional go | passed after retirement | The shared project model, source classifications, marker, resolver, generated host declarations and upstream facts serve the adopted CLI, editor, API and MCP. |
| M3 | M1, M2 | passed after retirement | Source-backed emission, target controls, provenance, output ownership and the shared formatter pass. The canonical replay covered 53 buildable projects and the diagnostic-only lint project. |
| M4 | M1, M2 | qualified | The retained editor passed its native query, installed and timing gates. HOST.02 records the accepted Intel exception. |
| M5 | M3, M4 | qualified | The domain parity matrix, contextual authoring, installed editor and stock game replays preserve the checked game contracts. The final timing and edit soak passed after the diagnostic and inlay repairs. |
| M6 | M2–M5 | qualified | Canonical projects, tutorials, runtime replays, offline model checks and the independent converter and rollback passed on `fa0bbe8f`. |
| M7 | M3–M6 | qualified | Fresh `tua init` marks Luau. Existing projects have an adoption and rollback workflow. 0.13.0 metadata, notices, archives and editor packages passed the accepted host matrix. |
| M8 | M7 | qualified with the accepted HOST.02 exception | The retired engine and obsolete query routes are absent. [Final qualification](#final-0130-qualification) covers the post-retirement build, installed editor, stock runtime, CLI/API/MCP, timing, fuzz and resource evidence. |

## M0 baseline evidence and qualification

| ID | Status | Scope, command and actual result / open action |
| --- | --- | --- |
| M0.01 | passed | `git status --porcelain=v1 --untracked-files=all`, `git rev-parse HEAD`, branch, identity, remotes, worktrees: clean requested baseline; `m0/environment.txt` |
| M0.02 | passed | `cargo build --release --locked --offline -p tua-cli` (36.94 s, exit 0). Preserved `m0/tua-baseline` (SHA-256 `fbc26f23213e28940048efe42feade70333cf25a7f28df1006f9fcb9fdabe225`), build log and CLI help |
| M0.03 | passed | [Frozen inventory](luau-migration-inventory.md), `scripts/luau-migration/inventory.py`, `legacy_inventory.rs`: 52 manifests, 965 tracked sources, 341/346 accepted typed inputs (5 intentional negative fixtures), 319/319 project typed inputs parsed; 122 diagnostics, 62 LSP methods, 16 CLI commands, 14 API dispatch methods, 12 MCP tools, 129 VS Code commands, 3141 Rust test declarations. Corpus replay and probe positive/negative controls passed, exact artifact hashes in inventory; `make docs-build`, Python compile and Rust formatter passed |
| M0.04 | passed (known baseline failures recorded) | All 52 archived tracked projects, 281 invocations; check/uncached/default/repeat build 50/52 each (both failing only benchmark LSP medium/large, TL1001 unknown Types.* and consequent TL1003); typed fmt 49/52 (dialogue benchmark fixture, authored-level, Features fail baseline); authored Lua fmt 15/31 project groups pass, 16 fail, 136 files/18 upstream or generated exclusions. Full logs `m0/projects/project-results.json` SHA `e557f1e2f86797fdccae9e69624a9a12470166dda7aac3d4289a86c1839efb84` and `authored-lua-format.json` SHA `d47ecbc88e3c9ae920cbcef96294beb2784b513f980a1c9112ee86e6a99a6f5e`. All 330 mapped emitted Lua parse via actual `luac` 5.1.5 (`typed-emitted-lua51-parse.json`, SHA `39b2a979fe57ea8e926cf7d46d0bfa2039decf818ef9070f938a91e1502fb2c1`); plain Lua files byte-identical in mixed love-tua fixture; declaration library excluded. `make runtime-test` passed under stock LÖVE-linked LuaJIT 2.1.1700008891, PUC Lua 5.1.5 and Lua 5.4.8. Baseline failures need conversion/fix, not waivers |
| M0.05 | passed (functional baseline) | `m0/projects/game-output-inventory.json` SHA `afeb8a5d24786fc3557b84d3e1055b3f71cb0d69c6fbe08a34e95064b0864f6e`: Features 235 files/112 Lua/56 mapped/50 vendor runtime matches; Salvage 22/11/5/6, Relay 77/41/12/8, Windward 54/25/10/8. All 3 games strict check pass; headless assertions (Salvage 9, Relay 100 layouts, Windward all 16 cards/12 upgrade stacks/12 Challenge seeds to island 65/10 stable colliders). 88 other headless runs incl 37 arena assertions under both Lua 5.1.5 and LuaJIT (`headless-results.json`, SHA `cd7bdb9e6097acaec268f1b17d56ae27769fb78f204b5a436a2aea32838175dc`). Stock LÖVE replay via `scripts/love_replay.py` seed 71 fps 60, 520/2400/5700 frames, all pass after GUI escalation; provenance SHA Salvage `ab0bf330bd4bdb13fa9c39ba643cd87d5c24434ea304e894dafb682c452b010b`, Relay `497dc2285a034f5998a346e170483036b202bf044c0c59c93786968eaa00b5c4`, Windward `cf162a9b2c4d529d9d25580988a37dc0ad206cd501f75f107071aba7d8a3c7fc`. Screenshots inspected. Functional fixed-dt not frame timing |
| M0.06 | passed (frozen baseline) | Representative profile succeeded with host permission after sandbox ps EPERM. SHA `40ca8c15aa3bedb196fd19d4ce6b8685d67334b1cb8b53144bcb6342f0aa5c5f`, `m0/representative.json`. 100 modules cold/warm completion p95 1417.21/1.10 ms, hover 1576.29/2.19, diagnostic after edit 44.66, contention completion 59.71, peak RSS 239.55 MiB; 1000 cold/warm 1245.10/11.23, hover 1207.35/39.49, diagnostic 5311.81, contention 153.52, RSS 877.59 MiB; stale 0 both. Concurrent build/replay load means provisional measurement, quiet representative repeat passed: `m0/representative-quiet.json` SHA `b8da156976f39e0d9750ee4a4da28ccc163f04092e7499b1060d7d93434dce18`, 100 modules cold/warm completion p95 926.07/.46ms, hover 931.20/1.59ms, diagnostic 24.06ms, contention 32.06ms, RSS 248.875MiB; 1000 modules cold/warm completion 724.69/10.42ms, hover 751.25/38.68ms, diagnostic 5802.37ms, contention 266.22ms, RSS 900.656MiB; stale 0 both. No concurrent compiler (low-duty resource soak overlapped part); Quiet 3-game CLI/LSP repeat passed with zero failures: `m0/projects/real-game-profile-quiet.json` SHA `7218b704bdf51de4b95f4bac4413a9bfaa99c4c8d407e1464f5b64d84396dcd3`. Salvage/Relay/Windward CLI check median 5723.50/12159.84/8232.07ms, uncached build 5597.32/14400.58/9389.47ms, cached build 96.91/106.41/109.58ms. Cold completion p95 6518.87/18790.03/13276.33ms, warm .205/.565/.203ms; cold hover p95 6307.16/21808.27/13743.26ms, warm 16.407/.878/.497ms; diagnostic p95 3817.83/5620.43/4197.15ms; sampled RSS 711.02/1193.58/1030.94MiB. Actual 5 cold/20 warm samples each and 5 CLI samples after warmup. No concurrent compilers. Real-game matched profile under contention timeboxed (SHA `ed4c063e24ae33d4f44848f6c262e2484c73a05a16bc187dc52cbe64f5e78adc`); Salvage full 5/20 cold/warm samples (check median 4171.32ms; warm completion p95 .287ms, hover 13.46ms), Relay partial, Windward UI only; rerun quiet and long-session before accepting performance |
| M0.07 | passed (baseline host) | Frozen isolated VSIX darwin-arm64 SHA `13ec26fe7f60eeda476ed3adbe4dbcd4d1d31f3af0a24780d4acb498e78ec372`; standalone archive SHA `d6203f1d4a888077d2fe2cedc3ea16574b2d69aca73d71d17f9834112a31af06`. `vsce package --target darwin-arm64`, `package_release.py archive`, `unzip -t`, `smoke_release.py`, `npm run test:vscode-real` (local VS Code 1.142 disposable profiles with staged VSIX) passed. `m0/extension-artifacts/native-vscode-real.log` SHA `02aa3235098ed1fa538081fd3276d2214d089f3c86cf3ed464047489d6a84a63`. Windward actual command-to-visible-widget timing, 20 cycles after warmup: suggest median/p95 918.35/945.76 ms, hover 29.93/44.96 ms; report SHA `46dacbf28a5e65c31814adf221978faf53487f0dec07429ebff5f2e840d0f04e`. Provisional concurrent load, not physical trigger-to-paint latency |
| M0.08 | passed (baseline captured, specific failure retained) | Frozen archive `cargo test --workspace --locked --offline --no-fail-fast`: 3132 pass, 1 fail, 3 ignored (34 target summaries), log SHA `aac39dadc3983fba27af51b2cc2c975009e1bbf44f9bab13cf2898492ecd7a7b`; CLI debug `asset_pipeline_times_out_and_removes_staging_output` reproducible <1500ms elapsed failure, same release CLI TL2011 timeout diagnostic 709.8/718.7ms vs debug 3100.7/2846.1ms (`asset-timeout-reproduction.json`, SHA `bb823f1e203dc9f31a4d8dd97ab0a03dbeecb7cd156d0a00b0f99312b3c60a61`). Core 2224 passed/1 ignored, LSP 532/532. Clippy `-D warnings` passed. Baseline non-Rust verify constituents passed, 43/43 offline model references and 43/43 negative controls, no actual model runs; first contended Features LSP smoke 1012ms exceeded 1000ms; exact repeat passed. `cargo audit --no-fetch` cached scan exit0, unmaintained paste warning; no fresh audit implied. Baseline fuzz target/corpus inventory complete; final bounded fuzz campaigns still TEST.07 |
| M0.09 | passed (plan/matrix prepared, not executed) | Release workflow and installation doc agree on Linux x64, Windows x64, macOS Intel and Apple silicon. `.github/workflows/luau-migration-qualification.yml` prepares a manual read-only native offline Rust build/test and staged archive smoke matrix; not dispatched. Native analyzer libs, actual editor/LÖVE hosts and final platform results still mandatory M7/M8 |
| M0.10 | passed (baseline artifact only) | Frozen source revision, independent release binary and VSIX retained; reproduce via locked offline build of that revision. Separate converter and rollback/adoption qualification remain MIG.07/M6–M8 |

### Frozen comparison protocol

Use this baseline binary and identical tracked fixture revisions/inputs. The
existing generator and profiles are at `scripts/generate-lsp-benchmarks.js`,
`editors/vscode/scripts/lsp-representative-profile.js`,
`scripts/profile-examples.js` and `scripts/profile-large-tables.js`. Keep raw
reports, exact invocation, source hash, median and p95, timeout/error counts
and sampled peak RSS. Run candidate and baseline on the same OS/CPU under
matched conditions, with no concurrent compilers for acceptance samples;
initial contention/discovery measurements must be labeled accordingly. For
comparative CLI and warm p95 metrics use the plan's +5% maximum regression;
repeat if noise between matched repetitions exceeds 5%. Use 5 cold rounds
and 20 warm and 20 contention rounds, background burst 32, contention delay
10 ms, per-request timeout 60 s and workspace warm timeout 120 s. For
per-project CLI/IDE use one warm-up and five samples, preserving every error.
Use existing smoke ceilings for 100-module warm p95 (250 ms), all-request
completion p95 (1500 ms), RSS (1024 MiB). For 1000 modules capture RSS against
4 GiB absolute ceiling and seek reduction from matched baseline; baseline
failure is not an exemption from candidate convergence. Run at least ten
minutes of edits (at least 114 edit cycles) and ensure bounded cache/revision
retention and fresh responses. Qualify visible editor timing on the same host
with matching UI delays independently. Native fixed-dt replay is functional
evidence, not presentation timing or a performance benchmark. Capture real
frame/presentation timings separately. Do not relax the agreed performance
threshold to pass a later candidate.

### Platforms (M0.09 / M7 / M8)

Source: `.github/workflows/release.yml`, `docs/installation.md`,
`docs/packaging.md`. Stage and exercise locally or via explicitly authorized
non-publishing native test facilities.

| ID | Target | Baseline | Final candidate / open qualification |
| --- | --- | --- | --- |
| HOST.01 | `aarch64-apple-darwin`, darwin-arm64 | Local release17 preview verified | `fa0bbe8f` passed local link/archive/installed VSIX, stock LÖVE, all 1,708 workspace tests, quiet protocol and real games, and visible editor gates. |
| HOST.02 | `x86_64-apple-darwin`, darwin-x64 | Focused native job `150514527952` passed Rust, archives, installed VSIX and stock/fused LÖVE | `fa0bbe8f` x64 archives, bundled compiler, stock runtime and watch/dev passed under Rosetta. The identical extension bundle passed with the Intel compiler in Apple silicon VS Code. The user accepted this evidence and skipped the native Intel editor rerun. |
| HOST.03 | `x86_64-unknown-linux-gnu`, linux-x64 | Native preview verified | Final native job `151932804232` passed the offline build, archives, installed editor, canonical projects, stock LÖVE, debugger, watch/dev and 1,708 Rust tests. |
| HOST.04 | `x86_64-pc-windows-msvc`, win32-x64 | Native preview verified | Final native job `151932801732` passed the offline build, archives, all three installed editor suites, stock standalone and fused LÖVE and 1,669 Rust tests. |
| GAME.01 | `.love`, LÖVE 11.5 / LuaJIT | baseline helper-free and optional-helper archive launch passed; 4 deterministic/integrity-tested archives, no source/maps/extras, `m0/projects/package-results.json` SHA `7feb85229f6fe931e94e464454e2ef4dcd4139aaf2b666a02f75debc9c7712f8` | Final stock standalone archives launched on macOS, Linux and Windows. Native macOS replay passed all three seeded games. |
| GAME.02 | Windows desktop fused | Native stock packaged launch passed | Final native Windows job launched the fused artifact in stock LÖVE. |
| GAME.03 | macOS desktop fused | Native Intel and Apple silicon fused launches passed | Final Apple silicon and Rosetta x64 runs launched the fused artifacts in stock LÖVE. |
| GAME.04 | web standalone player | assembly and playback passed | The final mixed-suffix ECS package reproduced every file of the independently Firefox-tested site byte for byte with the pinned LÖVE 11.5 player. |
| GAME.05 | custom configured pipeline | passed on the staged Apple silicon release and CLI regression | Final CLI regressions qualified explicit custom invocation, archive contents, and output preservation after failure, empty output and timeout. |

## M1 candidate evidence (not approved production dependencies)

| ID | Status | Reproducible evidence / unresolved action |
| --- | --- | --- |
| M1.01 | passed (bounded feasibility) | Direct sandbox network lookup failed DNS; explicit development-only escalation succeeded. Downloaded luau-lsp 1.62.0 commit `cfa5c378c6370f0eca852910e6fbdf8e4d8921c6`, archive SHA-256 `45109699f44aa72a7d1377704e1a4a18fb22abc4cdc394cea1cfb9d2b55c0eef`. Its tree's `luau` gitlink is `54a2ea00831df4c791e6cfc896a98da75d1ae126`, archive SHA-256 `574ce5c8cac019463d081464a2072f0d15542182b4e348ba29180a277c0438da`. Darklua 0.19.0 archive SHA-256 `7345394f4d5ea10b0fbe2bf19b32a2a138cd5efe11c6e6b400dae5fafcb07271`. `m1/deps/`; Offline source/archives verified by checked-in `build_native.py` and `pins.json` (license hashes in analyzer README); local static library, shared library and worker rebuilt successfully with CMake/Ninja and C++17. Shared library SHA `7bb9a7751b6182c020a011254fff9f8d19a08c8f81da970b21e3b14564a4b63d`, worker SHA `08782001751505db212142b40ff9b5685d8fb4cda2746c17ecec7336475b3c93`; other platform qualification open |
| M1.02 | passed (bounded feasibility) | Actual pinned native shared adapter uses generated LÖVE signature subset, extern Vec2 methods/operators, Store generic state and ScenePoint, imported Lua/typed module facts, same module ID for dotted/relative, both suffixes exact; strict/nonstrict/nocheck and compiler legality demonstrated. Initial shared contract SHA `fda3ea68c36de2cfe9375b5e3c957cb5ad783c2b27ddb2d98712284b875128b6`. Larger host/domain catalog proof EXT-05/06, full host capability contract pending |
| M1.03 | passed (bounded feasibility) | Lowering probe (`scripts/luau-migration/lowering/README.md`) pins Darklua 0.19.0, StyLua 2.6.0, Full Moon 2.2/3.0; offline build, both suffixes explicit loader, portable compound/continue/interpolation/if suite passes LuaJIT and PUC Lua 5.1.5; Darklua multi-elseif reverses order and generalized iteration produces target-invalid runtime behavior. Retain-lines lacks exact mapping; readable drops comments. Test-only existing `LoweringOperation` source-backed if-expression fixture passes exact anchor and Lua5.1/JIT runtime tests. Demonstrated fallback for that form only; qualify all transformations and both map consumers in M3, not Darklua wholesale |
| M1.04 | passed (bounded spike) | Converted isolated Features compound and LÖVE callbacks, actual stock LÖVE 11.5 load/update/draw/quit success; Windward `flight`/`upgrades` full modules, 64 seeded card drafts incl all 16 cards/3 drawbacks and 12×36 extreme chains exact baseline/candidate trace SHA `bbcc7d87d403999dd2383d87cb1dcfe2a719667d1f94f7214484d6055596c7f6`. Explicit shared types preserve declaration-only absence/side-effect load count/order and no introduced cycle (`type-candidate.trace` SHA `367fe78092d66bb5806a34dbd4a58f3a16fc5ea9c6aaa6c3316dfe85ea03b651`). `m1/lowering/verified-native/`, checked-in harness and final headless formatter recheck. These are slice proofs, not all migrated games |
| M1.05 | passed (bounded feasibility) | In-process vs persistent worker same snapshot answers; initial 20-round microbench ~3.45/3.61ms medians, not final performance. Actual optional CLI/LSP VFS probe shared diagnostics/import/value/type binding facts, precise upstream member type and completion; unsaved type edits/type-function reject/restore (initial binary SHA `4dfb5e6d1221f9aead43174cec034d6210154a188554dc8dd9e7d9235ea01cfe`). Upstream standard LSP virtual Windward probe succeeded but original .tua path unsupported; use core resolver and original IDs. Final retained-session binary SHA `cabf4070918c5574844a3db33b922fb52f1d732b62a041e76da9f0f835764c0a`, `m1/core-slice/session-shared-contract.json` SHA `5d54447b40cefafa451a70f18f24a7654812a082c19a513d6ca42ca9032b4719`: actual shared VFS CLI/LSP query, binding/use identities, diagnostics, overlay edit/recovery and no-execution preflight pass. Ordinary legacy requests/work disabled in selected research mode |
| M1.06 | passed (comparison; replacement not qualified) | Upstream StyLua 2.6.0 explicit Luau formatting seven positive authored fixtures exact/idempotent; baseline-compatible typed and authored Lua harness independently gated by legacy fmt. Existing comment between named key and `=` is lost by upstream even AST verification; LuaJIT hex fraction rejected (legacy formatter accepts). Retain justified narrow fork/adapter until full style/semantics/dialogue/range parity; do not delete forks. See lowering README exact dependencies and gate commands |
| M1.07 | passed (bounded feasibility) | Native AST preflight before analyzer across all supplied sources/definitions (incl unreachable, malformed and unsaved overlays); inert type-function fixtures blocked, no execution, direct unsupported globals/member references blocked under nocheck, shadow accepted. Syntax and non-type compiler validation tested. Shared CLI probe additionally refuses configured asset importer execution (real matching inert input and nonexistent commanded importer; actual CLI/LSP fixture passed, `m1/core-no-execution/core-contract.json` SHA `e8ad4c421e21f6de5249c5f5856114f1410c051e549adee364cbe2861a179479`). Full alias/computed target graph, all overrides and final build/emission path are M2/M3 obligations; research mode refuses build entirely |
| M1.08 | conditional go | [Decision](luau-migration-architecture.md): retained core native Frontend, exact pinned optional early argument hook and bounded source projections, existing source-backed emitter for failed Darklua cases, retain formatter until qualified. No broad fork; local build and licenses proved, explicit platform build path and all native host tests M7/M8 |
| M1.09 | passed (bounded P0 slice) | Actual contextual ECS, static and method-produced Signal payloads, real LÖVE/LuaCATS/shader, module binding and upstream completion proofs; see EXT-01–06. No general parity claim, all GP rows remain mandatory |

## M2 implementation checkpoint

M1 decision commit `290db5fb` authorizes implementation, not cutover. M2
currently integrates the exact pinned native early-context patch, retained
revisioned delta ABI, native upstream literal require/Config parsing, and
automatic incremental Signal domain facts. Native local build passed; core
and all shared public tool integration still require qualification. The
explicit marker remains fail-closed wherever an operation has not yet
been routed to the upstream engine; there is no legacy fallback.

- Native CMake/Signal/v2 transaction commit `5fa5a922`; Rust owned semantic
  delta/cancellation commit `d4846c74` (requested unsigned identity).
- Quiet M0 real-game profile finished during M2 source changes (no compilers),
  released native/Rust build gates. Baseline retained separate from candidate.
- Source classification and project marker, shared snapshot module candidate
  map (exact relative/dotted identity, both suffixes, declaration-only/runtime
  split, collision and root escape), initial legacy query isolation: focused
  default core tests pass (16 project-model, 5 module-path, 46 config).
  Logs `m2/project-model/*tests.log`. CLI/LSP route tests and feature build
  still required; no M2 acceptance row is passed yet.
- Native CMake patched static/shared/worker build and native analyzer, M1
  regression contracts passed. Final native dylib SHA
  `267202903dbf4704dfa852450d04170b4003441dae681ca28f84a549a7c3397b`,
  static adapter `541aaad6af6cedcd1d90017c42a9dbe69b63b500d5c862905284e79581ad5f90`,
  contract `m2/native-contract-final.json` SHA
  `14a2706dd8a1f81dcfc2289a70f4f4b67c0f1908cabde3c0db15f28779b59521`.
  ECS add table completion uses exact checked expected payload TypeId,
  restored only for checked modules, warm zero restorations. Native v2
  direct 1000 reachable modules report SHA
  `dd60d92e8a69f36981c1f3615a63facafdec5713f16b87f610a58e09c002cbdf`:
  warm 146-byte request/zero sources/validation/check, leaf edit 216 bytes,
  validates 1/checks 2 without rebuild. Native path static-only to avoid
  mac linker picking dylib; actual Rust test binary has only system libs.
  Pending coherent commits, Rust shared-core integration, generated
  host catalogs, complete configuration/identity and target capability.
- Automatic native SignalIndex selected fixtures pass on native library
  SHA `880c17d011c4181c4b200c29e46717e38530f1220c4b53fe35a1d161b57abd68`,
  report `m2/signal-index-01/signal-index-report.json` SHA
  `672ae042ad7c0a204a5a13e5d883aba1ea8ebda04430409eb28be90a4c499b32`.
  Final SignalIndex report `m2/signal-index-final/signal-index-report.json`
  SHA `1018fae510659080d8c8439a9b59318db114fee7f1e7e5a11faef1af47a6d314`
  on final native artifact, no synthetic require/binding occurrence leaks.
  Nonliteral method edit updates only emitter+listener without rebuild;
  cached source/domain sites and explicit reverse schemas verified. Cyclic
  inferred nonliteral dependency SCC remains explicit unqualified state,
  not a permitted production fallback. Continue domain integration and
  regression proofs, preserve legacy infrastructure.
- Uncommitted M2 project-model/host/CLI slice under test: mode marker and
  metadata, source kind parity/definition roles, canonical candidate
  resolver and relative init/@self identity, lexical alias confinement,
  legacy core query isolation, native per-revision/source require caching,
  typed diagnostic conversion and explicit CLI check dispatch. Focused
  default config/module/legacy unit tests passed; generated catalog pure
  tests 2/2 and actual full generated LÖVE/Vec2/ECS/Store/Signal native
  shared core fixture passed (`m2/project-model/native-definitions-test-3.log`)
  before native generic host alias and final .luaurc changes. The real
  catalog's single middle-vararg `love.graphics.clear` overload requires a
  checked-operand native rule; tested stock LÖVE 11.5 positives confirm
  trailing bool/nil/numeric flags. Native hook adds upstream primitive
  table/function aliases rather than unsound structural generic indexing;
  final actual native clear+catalog rules PASS on artifact SHA
  `87e977e1cd025473330cbe22bbf6909f35f92e90c5eae5cd8cbd930b3a4f514a`,
  static adapter `49abe955108177d4b4c511787e5478cd2eb467928b826116e433e9638d5a35fd`.
  See native README exact tests/reports; true inferred/re-exported arrays,
  actual checked color/flag operand order/count/type and stock 8-case
  LÖVE positives pass; conservative multi-any pack limits recorded.
  Native scanner now marks actual erased typeof require sites, and v2
  source roles distinguish analysis-only LuaCATS projected interfaces.
  Final combined feature core tests 44/44 and LuaCATS 21/21 pass
  (`m2/project-model/combined-final-tests.log`,
  `combined-final-luacats.log`), including actual full generated catalog
  and native game-domain controls. Actual release feature CLI binary
  SHA `27f36bd5b9b2cf277f415e2628d34d63eff0b76e8027855b7aa33066665faac9`
  passes explicit marker without research env, mixed suffixes, .luaurc
  aliases, actual generated LÖVE/Vec2/ECS/Store/Signal, real paired Feel
  LuaCATS and static LuaJIT source interface; negative checker, paired
  interface, output collision, runtime require of declaration-only module,
  literal erased typeof require, conflicting package.loaded keys and
  target/typed-Lua config controls. Expanded report
  `m2/project-model/project-mode-expanded.json` SHA
  `628e641320bbcb342adfc822b0d800de39d5ef93893f9d80209321f59f34d38e`.
  Native static-only actual CLI system linkage (`otool -L`), unmarked
  legacy Features check 56 files, M1 actual shared CLI/LSP probe regression
  pass. Full feature core suite 2262 passed/1 ignored at Makefile's
  `RUST_MIN_STACK=16777216`; initial default-stack test overflow also
  reproduces identically on frozen baseline same test and passes both at
  CI 8MiB; no new regression attributed. Full feature LSP suite 532/532 passed with the same Makefile stack.
  Remaining: generated native host module/target environment completeness,
  final source-role/optional modules, standard LSP/API/MCP adapter routing,
  complete domain and release gates.
- LuaCATS production-core source interface generator in development
  (`analysis/luau_luacats.rs`), focused 18 default tests passed including
  actual Feel/Hump and exact declaration/annotation anchors; actual native
  interface/projection boundary and source plan combined feature tests pass; source-only @meta runtime identity, exact owned source override
  mapping and static LuaJIT projection after upstream syntax rejection.
  Remaining supported contracts still required.
- Final LuaCATS source override uses original VFS source versions, explicit
  analysis-only role, content-versioned deltas and exact source-backed
  generated spans; rich annotation/origin metadata retained in shared core.
  Actual generated Feel/HUMP and static LuaJIT interface plus negative calls
  passed. One real upstream secondary overload diagnostic had empty module
  ID; native repair assigns actual owning checked Module, not guessed entry.
  Final nested dependency and warm ownership regression report
  `m2/attribution-regressions/delta.json` SHA
  `b04b81fcb90015bbf3e7682bf001bd53c2ad5e3604eca97d090e9a25dc93f3d3`,
  final static adapter `f8b83c0e734eaa4db5e6335c13d188352fd213f324bec9591e242c7a99a374ba`.
  Prerequisite actual LuaCATS suite `m2/luacats-interface/native-tests.log`
  SHA `166923d620db182f6949dc824d11ddd619d15aa97ae1039db4d646193e9a1dbd`.
  Native M1/M2 regressions all pass. Effective .luaurc actual 6/6 tests
  (nearest aliases/mode, confinement, duplicate keys, native directives,
  config marker/target override rejection).
- [Actual target capability manifest](luau-target-capabilities.md) commit
  `2dbda805`: stock PUC Lua5.1.5, LuaJIT and actual LÖVE 11.5 probe
  generated exact digest `1f597bcf791016118a78c7fcba8adbae47b47de533853b7537aec0979458b6e2`;
  formatted repeat byte-identical, Lua5.1 parse passed. Native require-only
  modules (including LOVE utf8, LuaJIT table.clear/new) distinguished from
  globals. Core manifest loader/tests and actual target enforcement/host
  module interfaces in progress.
- **M3 independent native extraction** (`a6d2a980`): pinned upstream
  parser/compiler/CST owned operation plan, C ABI linked into static/shared
  adapter. Isolated differential suite 12 positive fixtures across actual
  pinned Luau, PUC Lua 5.1, stock LÖVE-linked LuaJIT; 12 rejection fixtures,
  CRLF/Unicode/comments and expanded runtime error frame mapped back to
  authored source. Report `m3/native-operations-verify-05/report.json` SHA
  `71a1febac64317b9ffb2458d951dfa1a30795ee8c0b72f061925381899ee193c`.
  Floor division only finite nonzero literal arithmetic with proved helper;
  general iterators require actual callable first result; no semantic
  approximation. This is not full project build qualification.
- **M3 shared provenance renderer** (`f375a261`): bound exact source revision,
  UTF-8 range/CRLF checks, nested source copy/generated anchors, exact
  bidirectional mapping and v3 UTF-16 points, unmapped synthetic prelude,
  existing Tua traceback v1 format plus v3 atomic writer (unchanged legacy
  writer). Actual feature FFI 8/8 pass
  `m3/rust-provenance/native-feature.log` SHA
  `7b1dc9707dc72b2f50cffe5547596ebc37e5e6872e74f85be406e4df2684da64`;
  core default 7/7 and CLI maps 9/9 pass (core-final.log and cli-map.log
  in same evidence path). Actual native nested canonical require composition
  and full build integration underway.
- **M2 measured stock host interfaces**: seven actual native require keys
  (as applicable to Lua5.1/JIT/LÖVE) represented by typed virtual
  `@tua-host-modules` interfaces, never authored VFS files or emitted
  copies. Actual stock globals/members are selected from pinned measurement;
  missing library bindings are installed via generated precise aliases,
  existing precise upstream bindings are not overwritten. Trusted actual
  function TypeId hooks provide fresh unsealed tables for `table.new`,
  exact `string.buffer:get` pack cardinality and contextual buffer option
  literal shapes. Existing FFI/data-dependent contracts retain explicitly
  dynamic boundary only where runtime is genuinely dynamic. See
  [contract doc](luau-host-modules.md). All 4 host tests pass including
  actual native seven-module signatures, negative calls and typed
  inference; `m2/host-module-contracts/final-core.log` SHA
  `15153d37aedabbb8328095550522a024b9de2a145f377deda424c25caa51b3d5`.
  Actual adopted release CLI check/build and stock LuaJIT example
  `bit/table.new/table.clear/string.buffer/ffi` ran with no generated
  native module files; project `bit` stock key collision diagnosed. M2
  previous explicit marker verifier also re-passes (`m3/project-build/m2-mode-recheck.json`
  SHA `62f3304d5f3106215a79d6c36f7e790ac1c47eae2a59d57675d786f458692478`).
  Remaining stock dynamic/cross-module alias enforcement, complete Tua game
  catalogs and M5 semantic parity still open.
- **M3 host operation composition** (`04c75355`): actual native plans compose
  canonical require source child anchors inside enclosing if/compound
  lowering, fail closed on partial/lost/doubled effects; actual exact
  canonical nested runtime trace on both stock VMs. Core 14/14 feature
  tests including actual native FFI
  `m3/rust-provenance/composer-core.log` SHA
  `4efa9eb8ad49a15fa261888e2e770eeb89b11d3efef125cf9ed64132d9024667`.
  Quoted unknown Luau escapes (e.g. escaped whitespace after `\z`)
  now encoded from actual decoded pinned AST, not copied to incompatible JIT
  syntax (`ff561e93`); 13 positive and 12 negative differential controls.
- **M4 recovery groundwork:** same retained native session uses pinned
  recovery AST for incomplete editor queries, not legacy syntax/type
  fallback. Strict/target preflight remains mandatory; recovered syntax
  errors cached with exact bytes and replayed, generated interfaces must
  remain valid, UDTFs rejected before semantic evaluation even when
  another authored line has a syntax error. Actual v2 direct recovery
  `dep.` returns real upstream `value: { score: number }` completion,
  same-revision strict request rejects, malformed UDTF request rejects:
  `m3/editor-recovery-native.json` SHA
  `23c5969ba660a4220c07dca31d1e6110f1522e0576b3fd9451566472fa93558d`.
  First Rust recovery test found missing cached preflight facts at the
  signal projection boundary; fixed and direct native recheck passed.
  Final core and actual protocol tests pending. No false claim of complete
  M4.
- **M3 target and formatter**: branch-sensitive lexical library provenance
  catches alias-chain, conditional alias and computed unsupported stock
  access under nocheck; local shadows and definite reassignment retain
  ordinary Lua behavior, stock LuaJIT table.move allowed. Actual native
  recovery/target report `m3/recovery-target-final.json` SHA
  `facbdf7218c8e291ab25f89ff369cba6af8e00a9dfa3b40e1c5baa788bd0f997`
  (`40ed4697`). Native raw quoted/long-bracket string compatibility
  includes exact standalone CR vs stock runtime difference, CRLF retained;
  final 14 positive, 12 negative three-VM differential and expanded frame
  map `m3/native-operations-verify-07/report.json` (`8fab78ba`).
  Shared formatter explicit pinned Luau mode, narrow comment/escape/raw
  payload corrections (not a second language formatter); 114/114 actual
  feature core tests, 11 adopted and 103 existing legacy/Lua/dialogue,
  actual original/format/lowered VM runtime equivalence. Previous release
  CLI 21 actual format checks pass, final expanded CLI corpus re-test
  pending integrated rebuild (`d2382aa2`). See
  formatter qualification (`scripts/luau-migration/lowering/formatter.md`).
- **M4 first real LSP path** (`8a1b94ff`): per-workspace marker dispatch,
  standard hover/completion/diagnostics/format, real imported member
  inference, dependency dirty overlay/close restore, incomplete upstream
  completion, .luaurc alias/invalid overlays and close, mixed roots,
  original UTF16/CRLF coordinates, scheduler cancellation and stale
  dependency results, no legacy parse/typeenv/warm for adopted file.
  Actual LSP focused 6/6 test report
  `m4/lsp/feature-second.log` SHA
  `7d665e5d12705059de736a858acf716a412cd28486923dfb94a4e515672f837f`;
  full feature LSP 538/538 pass from proper crate cwd
  `m4/lsp/feature-full-crate-cwd.log`. Earlier direct run from repository
  cwd was stopped due configless fixtures scanning large ignored evidence
  directory, not a regression; proper cargo-equivalent cwd pass.
  Native core editor recovery and virtual source tests also pass.
  Shared in-place manifest read-only utility and actual LSP ownership
  regression underway. Navigation, signature, references, full
  language intelligence, exact game previews, editor UI and performance
  gate not yet qualified.
- Current M2/M5 work in flight: trusted runtime LuaDoc AST declaration
  generator cached per module, no legacy project solver; precise
  ordinary Camera/Rot/Log/PGM/AudioDesign/Shove/Scene3D/BoundedQueue
  catalogs and qualified native Tween numeric-values rule with actual
  alias/group/after/shadow/negative controls; explicit bundle interfaces
  retain canonical runtime keys and project override precedence.
  ShaderScan preload contextual callbacks proven, ordinary module
  not yet qualified until annotation-free on_compiled and uniform facts.
  Core implicit brinevector/signal constructors qualified; raw explicit
  callable table module shape and SignalIndex explicit factory
  propagation pending; do not expose narrower function-only fallback.
  Worker researching bounded native dependency ordering for annotation-free
  ObjectPool create→reset/dispose; ordinary generics and early expected
  argument hook alone insufficient; no broad upstream flag change.
- Current M3 optional LuaCATS metadata: same pinned AST, optional
  source-backed annotations and exact Luau documentation comments for
  unrepresentable forms (typeof/readonly/generic packs); no approximate
  new type metadata or runtime execution. Direct C ABI plan generates
  alias/typed local/generic and multi-return function comments; Rust
  exact composition, actual CLI and stock runtime tests pending.
- **M3 actual adopted build/check path verified:** final static feature
  release binary `m3/project-build-final/tua-luau-build` SHA
  `625a19a2cf99079a2d6da6c895d1677e39042cb79a287409c5e387143aab2dc5`.
  Existing asset/build/output/cache pipeline uses upstream core facts,
  native source operations, exact both-format maps, no legacy workspace
  type snapshot. Actual mixed suffix build and canonical require alias
  singleton, nested if/continue/interpolation/cast/standard iteration,
  type-only dependency erasure, exact helper use, plain Lua bytes,
  optional LuaCATS comments (representable metadata, explicit original
  Luau comments for typeof/generic pack/read-write forms), both PUC
  Lua5.1 and stock LÖVE-linked JIT runtime traces, second deterministic
  build, hard target syntax/aliases/generalized iteration/floor/native
  availability errors under nocheck/emit-on-error leave output unchanged,
  output collision no overwrite, in-place first/repeat build and edited
  generated output preservation, actual stock native module runtime
  require keys and no synthetic runtime file. Report
  `m3/project-build-final/project-build.json` SHA
  `8eb49c7ad8493df847e0e7093b719a7767ec4b48c49aad7cb5685ae266105a80`.
  Shared read-only output ownership captures exact content fingerprints
  for both build and editor; artifact overlay collision LSP test found
  early native resolver transport error instead of the already-planned
  collision, addressed by fail-fast planner reporting, re-test pending.
  Core LuaCATS emission actual FFI test passed. Final actual adopted
  formatter CLI 39/39 checks (both suffixes, custom extension, M1
  corpus+idempotence, stdin/range and runtime-preserving comment/escape
  policy) report `m3/formatter-cli-final/report.json` SHA
  `430b87cb1bde8ce0efca4d3e8dde7df3c76e55037259be86375ca048b4276be3`.
  Remaining full target dynamic binding/host helper breadth, watch/test/
  package/dev, maps/profiler actual installed host/tooling and
  comprehensive migrated corpus gates; not full M3 yet.
- **M4 actual adopted API/MCP first route** (`b3623ad1`): 68 API and
  9 MCP persistent stdio requests with actual native shared analysis,
  dirty dependency/close/explicit refresh, .luaurc overlays, incomplete
  completion, strict diagnostics, capability-gated source/format preview,
  confined paths/symlinks/bounds, no user type functions or runtime
  importer execution, marker stability, explicit unimplemented tools
  not advertised as legacy native substitutes. Report
  `m4/api-01/report.json` SHA
  `d0f078c52bc30ab6f267548c24960e95a31a88feb9991ebcff0435f797ae71ff`.
  Full model contract/graph/code actions, signature/navigation and
  shared emission-target diagnostics pending.
- **M5 ordered contextual proof (research, not cutover):** actual
  ObjectPool factory return fully solved at early context hook, but
  reset/dispose AST bodies already generalized without explicit
  dependency ordering. Isolated narrow pinned solver extension releases
  only trusted eager argument-region edges, defers selected sibling
  callback constraints, then binds real factory return TypeId. Actual
  inline/method-created/cross-module alias/reset/dispose context and
  negative overlay precise. Exact same 88 untouched pinned upstream
  test objects linked baseline/patched: BOTH 4481/4481 cases and
  29347/29347 assertions pass. `m2/game-catalogs/pool-order` and
  `upstream-tests`. Header/patch hardening and production integration
  pending; no broad flags or second type solver.
- **M5 production ObjectPool and LÖVE config vertical slices:** exact
  ordered upstream patch `bdd5a81d` now materializes only the pinned
  additional solver/header changes (zero-context patch reissued
  byte-identically; SHA
  `8f02639a2f8335a5003f1d42f896f2c96df82eea41afc0eb1802fe0db528ddb6`).
  Two full exact upstream suites pass, real contextual callback
  create→reset/dispose and cross-module edited values/native subtype
  negatives plus formatted 9-file fixture. Production generator and
  native registration uses same actual static runtime catalog and
  upstream TypeIds. LÖVE `love.conf` now generated precise config
  write contract from existing host catalog plus trusted source-backed
  entry facts: default window/audio/modules tables, initial numeric
  width/height, union write contract allowing only nil/literal false,
  invalidation after writes/calls/branches, early disable read errors
  and no completion after disable or arbitrary mutation, actual
  original-source typed negatives, no user annotations or runtime cast
  code. Native proof `m4/love-conf-native-final.json` SHA
  `5b6f11726ba8c6da34cf7a98dd1250a7cecd53a3cf84732818f5f11c0b8a12d1`.
  Actual combined core game 5/5 tests and upstream editor DTO 2/2;
  LSP 11/11 (including projected Signal signature) in
  `m4/editor-intelligence/rust-focused-final.log` SHA
  `db3f2f497ee4a54759faab78a1cc76ee9ac7ec76dca37f80803f3e2f72898ad1`.
  Broader Save/StateMachine/BT/Signal-domain contracts and shader/
  asset/preview integration remain open.
- **M4 actual upstream definition/type-definition/signature** (`7eadd436`):
  optional typed query operations using upstream checked AST identities,
  property/type alias/module locations, exact checked function/overloads
  incl generic, explicit varargs and implicit receiver suppression;
  incomplete calls and generated Signal selectors retain exact authored
  parameter slots. LuaCATS metadata origins mapped, generated-only
  targets explicitly omitted, no fake locations. Actual v2 proof
  `m4/editor-intelligence/native-v2.json` SHA
  `b0320495839660ed7bdb5c31aa09fa32439dd680e1374b98a1562e9c27c1c9d4`.
  In-place source ownership LSP 7/7 and full 539/539 pass
  (`f6fa3777`); prior full core feature 2297/2298 (1 ignored)
  separate recorded gate. Continue references/rename both lexical and
  cross-module, symbols/tokens/actions/inlays/call hierarchy etc.
- **M5 Signal native contract research in flight:** one retained
  Frontend captures actual producer payload TypePacks after upstream
  checked-module callback, arena-owned clones supply precise listener
  expected argument types. Actual nested/non-final/tail packs including
  finite heterogeneous and homogeneous varargs, reverse authored
  dependency SCC, number→string overlay and restore, unrelated edit
  zero solver checks, warm zero, seeded event cycle deletes sole seed
  and refuses provisional facts then restores. Existing
  `prepareModuleScope` supplies concrete type packs for callback
  variadic context without adding an upstream general patch. Production
  integration/actual adapter regression and performance still pending.
- **M5 Signal retained contract integration:** isolated proof
  `c186250d` (SHA `3229db405024f3b743cbffd7d2ff9de269473e7325f0119ac56d8aec0b3506e4`)
  advanced to actual native production adapter (`93109c43…` static,
  `8678b684…` dylib). Expanded `verify_signal_index.py` report
  `m5/signal-index-production-01` SHA
  `ce96a1058e3f07d1bf9fa029bed8d61962d3eb90b8e76300b5b127ff40d272e8`
  passes reverse/seeded SCC, actual heterogeneous callback packs including
  nested/nonfinal/tail/vararg cases, source-mapped errors, warm and unrelated
  zero checks, restore. Actual CLI fmt/check/build + stock Lua runtime and
  API hover/completion/unsaved overlay restoration passed
  `m5/signal-cli-01`. Subsequent off/declare exact contextual/native pack
  repairs plus exact-record dedup PASS on final `ee41702f…` static/
  `ff0db0bd…` dylib; complete production report SHA
  `b031d073ce27533b3a7d2e5202a5ae3bd68161d2752b732b032804200f43f664`
  (`m5/signal-index-production-final`), commit `94bceee1` plus doc
  `a25017c2`. Seeded imported **record** cross-event SCC remains an
  explicit unresolved case (scalar seeded SCC passed).
  Dynamic unknown/free payloads, full GP case corpus and final performance
  remain gated; no provisional contract publication.
- **M4 native refs/rename:** lexical source-exact local/import namespace
  reference and rename incl type prefix, shadowing, keyword/capture and
  generated-origin rejection, UTF16 mapping, cancellation, Signal bus
  references, warm zero checks. Actual native report
  `m4/editor-intelligence/native-refs-v2.json` SHA
  `5b08e514aeac5db76b1d554dac96af821e39d5f27360cf68e44592722d39010e`,
  focused core 2/2 and LSP 13/13, commit `a6b05cc6`. Subsequent
  cross-module exported aliases/property identity qualified in actual
  native query: source-exact contextual constructor/read/write/bracket,
  generic shadow and unrelated record exclusion, bounded reverse closure
  checks only previously unchecked sibling, warm zero, explicit failure
  on unqualified dynamic access, no second engine. Cross report SHA
  `243bb1c601ac7a687212f9e6809912ff9c14ae62b8d856e0022d2f6626373c9a`;
  final verifier with actual lazy Signal contextual reference SHA
  `47607ebc619d56e02bdae26e569c21fd9328d479bda6713c6c24a85d15352d6c`.
  Full core 2306 pass/1 ignored and LSP 546/546 pass; commit
  `a6fc7cd7`. Separate document symbols/folding/selection/inlay proof
  underway; no unqualified rename edits.
- **M5 Save contracts:** exact minimal additional ordered hook patch
  `b68dea4c` proves nested descriptor regions and resolved nonliteral
  Store operands needed for early contextual callback inference (not
  general-purpose type changes). Same baseline/new upstream 4481 cases,
  29347 assertions. Qualified tagged descriptors, literal enum union,
  nested arrays/optional/record, defaults and snapshot, historical
  inline migration context even callbacks before schema, Store bind
  callback and actual cross-module import. Integrated native V2 direct
  report `m2/game-catalogs/save/integrated-native.json`: clean 3 positive
  groups, negative groups 13/7/4, retained schema points:number→string
  on source delta with actual contextual diagnostics and no frontend
  rebuild (report SHA
  `b6b090f4963ee7b53777ecfa7c323b455ccb747f6dcafec89156b3fbd4fc77c7`).
  Actual 7/7 core game tests, formatted CLI Save contract and shape
  projects check/build, PUC5.1 parse, stock PUC5.1 and LÖVE-linked LuaJIT
  shape/runtime and existing save + migration runtime tests PASS,
  `m2/game-catalogs/save/cli/`; commit `48f5abe6`. StateMachine
  isolated native proof continues.
- **M2/M4 shared target policy and actual diagnostic configuration:**
  pinned config parser opposing-default metadata retains explicit
  inherited lint bit settings, lintErrors/typeErrors and dynamic globals;
  known host API types never downgraded by globals allow-list. Native
  lint origin and mapped IDs, check/lint separation, deny warnings,
  exact pinned lexer comment facts drive legacy inline ignores (string/
  block comment fake directives do not suppress); target/syntax/
  infrastructure hard failures never downgraded. Shared target plan
  qualification now uses original cached project-wide upstream lexical
  global writes including stock alias/member provenance across modules
  and is used by CLI/build/LSP/API/MCP. Native archive
  `356df686c1484a546808001bf8e0328c24270c128c12d115f1710deb736c9d36`,
  dylib `23a9836838dad888de8ef94ee39b6b1589afc32f1b2927ad9b1de58f1fbbf7d4`.
  Actual `verify_project_policy.py` PASS CLI and API overlay/revert,
  target and syntax immunity under severity overrides, ignores, nocheck,
  emit-on-error; report `m4/project-policy-01/policy.json` SHA
  `2d91abcd9d0e371b1b97c588255042e4ebc60f5c3239afc18a69d85a2227ce3a`.
  Final release repeat report SHA
  `edde66d94434488fcc06e61c14674e10c8c2c88ca3384be2294aae197c2cd081`;
  prior actual project-build verifier repeat SHA
  `dfa03519ed8b06d44d93fe57f15934a4e6c2cebdc7ce72c01f109c72d3f6c108`
  and API/MCP repeat SHA
  `33f2afbcbf3d780a152451a432a0871f4b7b37612efabe281a5e746ef9587a58`.
  Full documented TL-equivalence/intentional retirement, game/domain
  lint migration, plain Lua IDE and origin/severity parity still open.
- **M3/M4 actual tooling in progress:** package archive excludes typed
  suffixes/declaration/config/maps/test/development artifacts, in-place
  owned manifest preserves and packages nonowned authored Lua/assets.
  Watch retains one native host and uses same build pipeline; dev
  instrumentation updates exact ownership fingerprint, rejects authored
  runtime conflict, validates generated Lua before hook install. Actual
  formatted separate/in-place fixture produced same exact 6 archive
  entries; polling watch and dev no-launch each reproduce hard failed
  edit (old output retained) then 2 valid changes/reload, both layouts
  pass, `m4/project-tooling-02/package-watch-debug.log`.
  Stock installed LÖVE 11.5 actually ran separate .love fixture with
  output `adopted-package-ok` (local host permission, no publication).
  Busted test-only native environment uses existing catalog and
  pinned AST test discovery; initial generic class declaration bug fixed
  via ordinary upstream generic type alias (actual number/string type
  query and wrong assignments prove precision). Latest end-to-end test
  exposed documented `assert.equals` alias missing from the old static
  catalog; added the real direct LuaAssert aliases to the authoritative
  catalog. In-place test build then exposed pre-existing generated
  helper mistaken for authored override when changing to isolated test
  output; fixed using actual emitted/admitted runtime paths, separate
  and in-place Busted actual tests now pass. Expanded watch deletion and
  ancestor .luaurc edit controls exposed transient poll backend atomic
  stage-file race; path-specific NotFound now triggers snapshot
  reconciliation (permission/backend errors still propagate), reserve
  compiler staging names from discovery. Full actual tooling verifier
  PASS separate and in-place: formatted both suffixes, scoped Busted
  discovery/executed reports, deterministic portable .love with exact six
  runtime entries, both stock LÖVE host runs, traceback maps, watch/dev
  invalid edit last-good preservation, module deletion and .luaurc
  ancestor strictness edit, post-dev package strips instrumentation.
  Report `m4/project-tooling-06/project-tooling.json` SHA
  `3f84d252c9f13ac094c17a5db153b758ee129fc35f388eda98d489566b4170cb`.
  LuaCov host not yet qualified, native nonpoll watch and actual launched
  hot reload remain open.
- Disk housekeeping for ongoing native/test builds: removed 80 stale
  rebuildable Cargo incremental cache directories older than seven days
  (only Tua compiler-generated cached object state; no source, binaries,
  baseline evidence or unrelated tracked changes). Recent build artifacts
  retained; continue with `CARGO_INCREMENTAL=0`.

### M5 StateMachine and BehaviorTree qualification

- StateMachine integration commit 1f77e5dc uses the fourth pinned narrow
  upstream patch retaining actual free callback parameter references until
  the expected-call gate. Native hook derives exact state/event unions,
  imported config and contextual record self/from/to/args, generated event
  methods, original literal definition, actual static methods and negative
  controls. No broad general solver changes. Final native evidence
  m2/game-catalogs/state-machine/integrated-native.json SHA
  39bb53ab2224eb12d898006b651dcbd6b8ba79c419ce4093ef15c7eaed098834.
  Actual CLI format/check/build and Lua5.1 syntax, transition/route/action
  runtime on stock PUC and LÖVE-linked LuaJIT succeeded.
- BehaviorTree isolated proof commit 2d72e79b uses the already qualified
  pin, no additional upstream patch: imported actor record through
  heterogeneous composite/decorator/reactive/wait builders and runner;
  typed sibling enter gives precise unannotated tick/exit actor/dt/reason,
  named imported sibling, overlay invalidation, precise ECS Brain system.
  Mixed actor, bad status, setRoot and arity negatives. The documented
  dynamic leaves retain the existing permissive contract. Checked
  direct and imported trees preserve the exact actor contract.
  Isolated reproducible 10 control groups with 14 formatted fixtures:
  m2/game-catalogs/behavior-tree/repro/report.json SHA
  8d4f8a53cff53da6ac99ae25c6cbabe94c5a908cfe83df85e691942ecd585ce9.
  Actual shared project analysis integrates generated contract and trusted
  native hooks. Core ordinary/game tests 11/11, including cross-module
  overlay and ECS composition (m4/shader-semantic-bt/game.log SHA
  a7b2f1af356fd8c9fc263e184461c6263c8e5476db0a1115f0ec3e913ce57a53).
  Real release CLI format/check/build, only tuabehavior and tuaecs bundled,
  implicit/explicit canonical require, every emitted Lua parsed using
  PUC5.1; actor health and runner update assertions on PUC5.1.5 and stock
  LÖVE-linked LuaJIT. Evidence m2/game-catalogs/behavior-tree/cli:
  check-build.log SHA 7d744f782f9a186b17fcca16baaaa01b8e88d7dd205859c9dcbec479294199de;
  runtime.log SHA 47e150ffa75e02ed6b0030df0858179da466b11d77056dd3fc162b6d0acf5c25.
  Full domain/authoring/tool/corpus gates still open.

### M4 document and workspace structure checkpoint

- Commit e44e2063 adds actual native AST document/workspace symbols
  (including returned module exports), nested table outline, folding,
  selection and inlay hints using real inferred local/loop/callback/return
  types. Source-backed UTF-8/CRLF ranges, shared parse-only source scan cache
  for workspace symbols across overlays, cancellation and shadow exclusion.
  No additional general-purpose solver for the inventory. Direct native
  final report m4/document-structure/native-v2.json SHA
  2c0280306ae2394d3f5568ed1116b985b7d89871021756f5fac1d1ed71fc7242.
  Full then-current combined core 2314 pass/1 ignored; LSP 549/549
  (m4/document-structure/lsp-full.log SHA
  6c0a5debe6555de5b6dcff53b941a8d5e9d05142eadadd3da20a6d74de298d86).
  Semantic tokens/highlights next; full editor and visible UI gates open.

### M5 shader and implicit asset runtime checkpoint

- Native retained nominal Shader subclasses share actual LÖVE Shader
  methods and source-owned uniform contract identity across aliases and
  modules. Actual checks validate literal and supported dynamic patterns,
  scalar/vector/matrix/array payload shape, color arity, entry point and
  source-declaration spans, including inline raw strings. No general type
  recheck for a retained request: shader metadata changes invalidate only
  affected constructors/importers and do not rebuild the Frontend. The
  bounded direct verification on final native dylib 6a24c8e4... passed
  (m5/shader-native-final.json/report.json SHA
  f986970871cdc7468f1c7019e6200e8563bbcd5899e963b2262b2d9f75670586).
  Stock LÖVE controls verified explicit nil newShader second argument and
  exact vec3/vec4 sendColor arity; keep narrow measured rules.
- Captured AssetIndex owns baseline GLSL/include bytes, current overlays,
  deepest confined roots, include source map/dependency changes. Clearing
  one overlay never rereads unrelated disk or loses another overlay.
  Rust catalog/index snapshots retain actual typed source-loader facts;
  native query ownership prevents guessed calls/shadowed spellings.
  Exact CLI/LSP/API/MCP shader checks, uniform completion/hover/definition,
  simultaneous include/entry overlays and clearing independently, and
  incomplete source recovery pass. Actual transport API JSONL SHA
  0bee08387cdaa452ade1b7795b3307081959ee0f1f2a329bea4fff7eeec9ad21;
  MCP 06261f22f7e1ab863ca812a64a35ea11abd949a18d98ac6332e91791e85adc6e;
  LSP 3b65513bf223fd162c0f68f48d9799c7daaf9d7c8e3ed269f83a1b3cdca4870f.
  Actual external stock LÖVE validator reports TL2016 at include line and
  actual referencing loader; background LSP imported-unopened-loader/
  overlay validator test passes. Current retained-checked project loader
  map avoids a legacy or second solver. Disconnected never-checked modules
  still require incremental same-Frontend indexing; no full shader gate
  until that, complete ShaderScan and live reload/preview qualification.
- All ten existing implicit asset helper declarations generated from
  their authoritative runtime signatures, source-resolved local wrapper
  insertion only if used, late host-member lookup, static sound vs
  streaming music, shadowing and exact bytes. Actual CLI fmt/fmt-check/
  check/build plus stock installed graphics/audio/font LÖVE, local shadow
  control on LÖVE-linked LuaJIT. Real output 902x902 image, 320x180 canvas,
  static and stream. Fixture uses valid existing repository audio/font
  assets rather than Features metadata placeholders (first placeholder
  launch did not qualify). Repro script verify_asset_helpers.py;
  m5/asset-helpers-final/report.json SHA
  09ffa4f4749ae7e00ca829714bc21c7bfabd7eedddb7868f3a6ca256d319a602.
  General nonshader asset path intelligence and full domain inventory/
  asset previews/references remain open.

### M5 Input and M4 native semantic editor checkpoints

- Input isolated commit e4d94f7f: resolved native constructor and read
  hooks specialize literal configuration control/pair names and actual
  scalar, pair, mixed name result packs, without repetitive source
  annotations. Source strings checked against generated authoritative
  LÖVE catalog enums; typed generic Input for computed configurations.
  Contextual completion uses actual expected types and real overload
  signatures, cross-module overlay pair-to-scalar changes second result to
  nil and reports bad name/arity/type at original sites. No additional
  upstream patch. Report m2/game-catalogs/input/repro/report.json SHA
  24488ecb56be79d6646c4414a537d8d70bcf376d44552a9eb451a994c96097a6.
  Stock keyboard isDown/isScancodeDown canonical first-key/table/variadic
  contracts eliminate ambiguous single-key overloads without widening enum
  names. getJoysticks actual array of Joystick; bare Lua targets retain
  precise structural joystick input contract. Core combined game tests
  14/14 (m4/input-asset-hierarchy/game.log SHA
  acf39c3c19e1e91a6d653e1497df445f0b7c172da1765b5287199cba66f0f348).
  Real CLI format/check/build, canonical implicit input = require("baton").new
  and explicit require sharing one baton.lua, PUC 5.1 parsing, polling
  scalar/pair/raw axes/pressed/released/pointer/device assertions on PUC5.1
  and LÖVE-linked LuaJIT with inert host mock; stock actual headless LÖVE 11.5
  keyboard/mouse/joystick fixture passed. Evidence m2/game-catalogs/input/cli:
  check-build.log SHA 1a4347d10be0a6bb0a87cd5293da4a9eb0af94d120a43675765a8e3b3704da0e,
  runtime-lua.log SHA 0159af1db40595cb631844ddd4ff2ae94532c7d72cab70e0f4d0bdc2ca25d3b9,
  runtime-love.log SHA 2158481e9be41988debf390b7f756d62b3d2feb3545d70eccccd4377d2519ce5.
- M4 semantic tokens/highlights commit 29ed04d3 actual upstream AST/type
  identities, exact scoped read/write refs, Unicode/CRLF and authored Signal
  method-token mapping, semantic full/range/delta. Native report
  m4/semantic-final.json SHA 4f4fcd0ad91d5e3460ca915993112f52ab26047c0e53ede8b4dc0f773c1721c4;
  first delta control failed because old cache invalidation cleared the
  previous full token set, fixed with bounded delta base and stale-job
  rejection. Full LSP subsequent 552/552.
- M4 call hierarchy/document links commit d927638e: actual function
  definition identities and source owner for initializer/method/table
  callback/import, lazy same-Frontend reverse edges, overlays and stale
  item rejection, exact require string interior and real type/runtime
  target, no generated bodies. Native m4/call-hierarchy/native-v2.json SHA
  0c7152c8a5489bd7966bb9ec72aaf54ab291b31687116baab690453ce591bc99.
  Shared indexed source view accelerates dense outline scanner with same
  exact output hash: 109550 bytes, 3535 symbols, median 196.72 -> 14.49ms
  (non-quiet microbenchmark, not UI); native indexed doc report SHA
  83bdd216633fd094f5adeace228a257809016dbdacbad2e6799fdd2f7edc8b41.
  Adopted LSP 21/21, doc links core 3/3; LSP log
  m4/input-asset-hierarchy/lsp-adopted.log SHA
  d6b4b66101a40291de42e57d30356ef7d883aa0c34c9d18da957868f780ab7bd.
- M5 seeded imported Actor record-cycle Signal repair fab9c714:
  do not capture a nested producer's body-derived provisional pack before
  its dynamically captured listener's establishing contract is available;
  independent literal/explicit typed seeds still establish SCC. Bounded
  interval-based source-local dependencies, actual imported Actor hp
  completion and number->string overlay mismatch/restoration, remove
  seed explicit unqualified, restore, warm zero. Actual native verifier
  m5/signal-index-actor-final/signal-index-report.json SHA
  c5f009a5dd5e087aaead23cdc9f83e6bb8518c47368afff8134a52c24fdc2421.
  Explicit imported/generic callback schema and editor graph further
  in progress; not yet full GP.SIG gates.
- Build disk pressure: removed only 100 stale reconstructible Cargo
  incremental directories older than 14 days (current builds disable
  incremental); no authored sources, baseline evidence or retained
  qualification artifacts removed.

### M5 standard asset metadata and explicit Signal schema checkpoint

- Actual native nonshader path loader markers are attached to resolved
  stock constructors/implicit globals, not text names; retain exact
  source call/literal facts per clean checked module. Real cross-module
  re-exported constructor, stock overload (font size is not a path),
  stream mode, shadowed local negative, UTF-8-invalid path diagnostic,
  recovered incomplete path completion. Shared captured AssetIndex
  provides diagnostics, dimensions, hover, definition and filtered
  completion; no request-time filesystem fallback or extra semantic
  engine. Explicit asset inventory checks only unvisited/dirty admitted
  typed modules in the same Frontend, exact referenced/unused paths,
  reports partial coverage rather than falsely declaring unused for
  projected untyped Lua inputs. Actual release API/MCP asset metadata
  and overlay regression m5/asset-native-api-mcp-final/report.json SHA
  01520e7d8a9ccc289f126d0d242156ac41ce6256710d1e8c572c4acb9dcb98f3.
  LSP adopted asset query protocol test passes (implicit/real alias,
  shadow, incomplete string, generated-output exclusion), full adopted
  tests 23/23 with code action slice. General asset rename/reference
  routing, file preview and plain Lua/project inventory still pending.
- Explicit Signal schema commit ab02e135: closed callback argument packs
  captured from actual checked upstream FunctionType for imported
  generic Box<number> and function payload, explicit precedence,
  partial annotation context, optional nil/function, typed variadic
  tails/zero trailing values, contextual unannotated emitted lambda,
  disconnected declaration module, cross-module alias edit/restoration,
  conflict original range, wrong payload/arity negatives. No upstream
  patch or separate solver. Full actual native effbdafa... report
  SHA 14e9c32273b447f6ac0fdbeb3a8932add31f3f0905601dbdd3605a4fce341913;
  cyclic Actor reverse reference regression actual SHA
  f7c6b1e9c014967ad192b8b27586b9f07e311cdf5adce97dfb747874dff3f27f.
  Graph/editor facts and shorthand slot precision next.
- M4 ordinary native code actions use actual upstream diagnostics,
  exact source declaration/value identity and effective policy.
  Unused prefix/removal only for proved pure declarations, import
  binding removes binding without removing runtime require call or
  changing require order; actual case-property typo fix and disjoint
  safe source fix-all, no unsafe sort. Direct report
  m4/code-actions/native-v2.json SHA
  2cc7d696751062feb1f475ff4003555d7887fb4d45b5d1ade8eb3cf02dafea80.
  Adopted LSP 23/23 SHA
  55d3580efcf23aaf8ae92ad7966496437a6970bf4822565df5ed600831bfd53a.
  All LSP 556/556; full domain quickfixes and API/model gates open.

### M2 authored output-only runtime modules

- M6 Love Full baseline owns plain Lua and assets directly in its game
  output root. Initial adopted check correctly found source type syntax
  edits but exposed missing legitimate runtime modules due blanket
  generated-output exclusion. Native admission now fingerprints the
  exact output manifest and explicitly admits only confined authored
  plain Lua module paths (not generated outputs), reserves their existing
  runtime paths against typed collisions, never copies/emits those
  authored runtime modules. Source/VFS ownership shared by CLI, build,
  LSP, API, watch. Watch output root path edits trigger same retained
  checker and preserve last-good output. Actual CLI fmt/check/build
  twice, stock Lua5.1 and LÖVE-linked LuaJIT identical output, exact API
  overlay/restore, generated-output overlay rejected, actual hover,
  polling watch invalid -> restore, authored collision fails without
  overwrite. Repro m4/authored-output-final-01/report.json SHA
  7cbbbdcf9a3f7d976b7f21c5882c52b89c8820b878e060d4d1130ecb9c1658f8.
  Core authored-output ownership/reservation and explicit VFS admission
  regression included. Full M2/GP module corpus remains open.

### M5 ShaderScan contextual assignment and LÖVE configuration regression

- The fifth exact upstream extension (commit d9c112fe) uses actual
  AssignPropConstraint and raw contextual GeneralizationConstraint
  ownership for a resolved marked host property only. Retains its
  authored inline callback free parameters until actual write TypeId
  resolves; ordinary same-name unmarked assignment releases original
  constraints and yields byte-identical checker output. No new general
  inference or dependency upgrade. Exact pinned upstream suite
  4481/4481 tests, 29347 assertions unchanged. Hardened materializer
  exact SHA and patch in contextual_hook; actual ShaderScan callback
  name/path:string, replacement:Shader, previous:Shader?, guarded
  narrowing; typed preload callbacks, source-shadow/alias/overlay
  negatives. Isolated reproducible report
  m2/game-catalogs/shaderscan-assign/repro/report.json SHA
  5e72bc81dc357343e255204f5e8ddc5dd70d5721ea8d53e109a0fb87fd54fa8e.
  Generated production ShaderScan module qualifies implicit/explicit
  canonical runtime, nullable collection and lookup, precise callback
  context, source asset contracts. Actual native report SHA
  8121bb9ff5be2d1e8b5d73bafc74b2d52692dcaa9abc6ece8aae5f218c56b306.
  Real CLI two files formatted/checked/built, only tuashaderscan helper,
  emitted all Lua parsed PUC5.1; real offscreen stock LÖVE11.5 exit 0:
  one compile per update, callbacks, nullable previous, optional safe
  send, bad GLSL retains last working, failed setup retains old and
  no automatic retry until change, direct retry, hot reload replacement,
  cancellation completion once. Evidence cli/check-build.log SHA
  e7a9f46dd0ef2dfa4d002cc11101c6389f26eeeaa725bf25a7c1feb8821065d9
  and runtime-love.log SHA
  c504d4bde3b6669d11c8d7339cb06dc890fcf43626fb40e76e291124565262e1.
- Real Love Full conf.lua exposed a projected LÖVE receiver cast
  beginning an assignment after a previous indexed RHS. Preserve
  original AST statement boundary by adding analysis-only semicolon
  after actual prior statement only if it lacks one (not at first
  statement in a block). First leading-semicolon attempt rejected by
  pinned parser; corrected, regression with consecutive nested writes
  and original spans passes. No emitted Lua changes. Combined final
  actual game/catalog tests 15/15 (m5/fifth-model-refs-final/game.log SHA
  2062efc005f37620a486098775b148e92a7b69a928da872634d8697570cd1827).
  First fifth combined editor archive also exposed an unrelated Signal
  root-free projection inverse-coordinate bug; native guard fixed,
  same 6 unrelated domain fixtures actual no diagnostic/type regression,
  final combined LSP adopted 24/24. Signal graph display/signature
  and integrated transport still being qualified; no retirement.

## Combined M4/M5 implementation checkpoint (continued)

- Signal graph and event intelligence `4f57f0e1`: exact checked bus/event
  identity, disconnected event-module lazy checks, finite producer packs,
  named and portable labels derived from actual types, exact signature
  packs, retained original locations and incomplete-literal recovery.
  Native archive cc4ec93915c615a243d016265a5990bcaabe98eeab7b92167babdb479f9adb1c,
  graph/root-free/captured-signature report SHA
  cd08d539c7a5356dc2a23c776629c57046dba3fe4a2bc02d3e6f174b083bb210.
  Actual released adopted CLI, LSP, API, MCP transport: returnless script
  producer, exact UTF-16 hover/definition/references/rename across imports,
  isolated same-name buses, payload shape changes and reversions,
  incomplete completion, explicit graph portable payload and lossless
  event literal. Actual LSP response SHA
  8bf467aaee52aee3f9b8ee79d167bf4ecd50a4ff98a231f89e12eb7ec18feb54,
  API c848746a79623208dcdff84467f0db6a8d8853ddaaf37d43ef7e0c61a9742014,
  MCP eb2cb87613af4c8dcc4c7b85802cd57d092307038264f2c744fb9e418812f449.
  VS Code activation smoke and preview tests pass, installed UI still
  separately required. Private diagnostic alias presentation fix pending.
- Actual upstream completion metadata and stale-revision resolve
  `d68b9807`: real callable/expected-type/deprecation/index/parenthesis
  metadata and source-owned documentation; correct bracket/string insertion
  and contextual generated callbacks. Native verifier PASS, live LSP
  `m4/completion/protocol/report.json` PASS incl stale response rejection.
  Initial Rust protocol test selected a declaration instead of call; corrected
  unique CRLF call anchor. Full combined test rerun required.
- Audio production native constructor and exact selector/context hooks
  `65d21e31`: configured cue/bus/layer/scene/event unions, typed
  subscription/voice/status/watch, precise computed event alternatives and
  cross-provider overlay. Actual release 2-file fmt/check/build, seven outputs
  with only required Audio dependencies, every emitted Lua parses PUC5.1.5;
  actual stock headless LÖVE 11.5 procedural playback/voice priority/stealing,
  stale handle, fades, scene transitions PASS, existing runtime suite on
  emitted runtime PASS both PUC5.1 and LÖVE-linked LuaJIT. Evidence
  m2/game-catalogs/audio/cli/{check-build,runtime-love,runtime-puc51,runtime-luajit}.log.
  Source-owned Workbench graph capture and incremental explicit graph query
  still in progress; no completion-only approximation.
- API/MCP actual retained model facts, module graph, checked references
  and read-only code actions `d65c3052`. Model facts use checked scope
  bindings and return/exported type facts; LuaCATS projected interfaces
  explicitly report interface coverage, not generated source bindings.
  `verify_adopted.py` actual stdio overlay/capability/confinement PASS,
  m4/api-model-facts-final-02 report SHA
  aafd06a0475c3ef0b8015c46c33d313f68d66f12ef83f093ddd831d838292f07.
  Raw Lua source dependency coverage, model completion contract and
  remaining domain operations remain open.
- Combined 06:25 actual release build with native feature completed in
  2m27s. Test binaries from both crate workdirs: core 2333 pass, 1 ignored
  (m5/audio-completion-signal-final-core.log SHA
  750efb1c6510f457c943861323e41d22f0d9c51712fd75561c74259f82ae5b3d);
  LSP 557 pass, 1 test-cursor fixture failure explained and corrected
  above, live actual protocol passes. No claim that broad final gate passed.
  Next: graph query, native type-only autoimport, sprite domain and
  source-owned runtime ordering, remaining domain/asset tooling.

- Audio Workbench `36eb986f`: explicit retained graph targets use source
  candidate/reverse closure, actual checked constructor and source ownership,
  warm zero captures/checks, changed provider recapture, deletion no stale
  graph. Actual graph native and LSP transports PASS (including Unicode
  UTF-16 ranges/overlay close restore/stable IDs); core converter 2/2,
  a Rust test's old byte-only range helper corrected for UTF-16, rerun
  combined suite pending. No static inspection on ordinary warm requests.
- Erased type-only autoimport `38b2b441`: real upstream unknown-type
  diagnostic and exact checked returned property/export alias identity,
  reject wrong/generic/cyclic/private candidates, bounded candidate-only
  checks; actual API/MCP same read-only previews, LSP edit, actual
  fmt/fmt-check/check/build and PUC5.1/LÖVE-linked LuaJIT demonstrate
  no runtime type require or side effect. Report
  m4/type-autoimport/transports-runtime-final/report.json SHA
  d01eae90eda195f57fd28b1a990221f287906eb69c88f5434d45577e870a8f45.
  Later corpus found a **genuine upstream generic inference bug** for
  arrays of types derived via standard `index<typeof(require(...))>`
  (and plain typeof): direct indexing/identity precise, `first<T>({T})`,
  pairs/ipairs yield unknown. Reproduced in pinned upstream independently
  and downloaded 0.749; no broad upgrade. Isolated narrow Unifier2
  candidate preserves actual unresolved TypeId bounds for actual call
  generic substitutions while keeping normal deferred unification,
  actual reproducer passes and combined pinned 88-unit-source relink
  (with next LÖVE context solver) passes all 4481/29347. Broad negatives,
  pin integration and actual type-only corpus requalification pending.
- Signal actual type mismatch rendering `40391b28` preserves native
  error origin/code/reason/range while resolving only exact synthetic
  alias token from actual checked producer TypeFun. Full production
  graph/root-free/direct/cross negative native regression PASS on
  dylib 132d3e7a, report SHA
  6945eb27eec85521b4a1107bae5923d781aed3898445d7b77702a71a74654d55.
- Sixth exact narrow pinned solver stage `c606aa7d`: upstream
  PushFunctionTypeConstraint already contextualizes standard function
  statements but declines optional property functions. Reuse the
  existing trusted assignment marker on actual generated LÖVE callback
  types; keep reads/writes nullable. Isolated actual unannotated
  `function love.update(dt)` and alias keypress parameters now number
  and exact string union instead of unknown; wrong body annotation
  rejected, unmarked same-name ordinary/shadow controls byte-identical.
  Exact materializer, patch SHA
  9b66219182b8ffd4e0c0337eb0b1e24297b7b6204f5b82d5f4ee5ec10ac3a18f,
  final solver SHA
  5c2b74a17786741c173ea476fdce8a57c6d3a89d3263d45f4891484ec0a798ff.
  Actual prior-stage comparison report SHA
  14ef70314c5074988db8fb606823e32c530d89731e6868d7625da85deb841182,
  full upstream 4481/4481 tests, 29347 assertions PASS, log
  m5/love-callback-context/upstream-tests.log SHA
  51e030f8cc8714a22f2a522fc14f489a6ba48601ef105ae0693070eca1e02195.
  Production smoke next; no general solver fork.
- Sprite constructor runtime `198ab7ba`: source-ordered config wrapper
  preserves replaceable anim8/tuasprite runtime contracts, actual PUC5.1 and
  LÖVE-linked LuaJIT deterministic assertion harness PASS (frame selection,
  borders, offsets, origins, trim, markers, explicit onLoop, default order,
  nested order, shared arrays, independent mutable playback state).
  Native isolated actual Sprite constructor inference proof: precise
  animation and marker singleton selectors, heterogeneous nested child
  players through imports, onLoop and marker callbacks, source-owned
  key order, completion/signature/definition origins, sole-use local
  config, exact static negative diagnostics and nocheck unqualified
  target. 25 retained-session fixture cases report SHA
  8e630c6f6b81c2ee343aac97668b17e5e339744cac76f9d1ed16d00745096f3d.
  Integrating production definitions, retained facts, exact source token
  emitter operations and runtime injection in current build. Broad
  existential view and static preview/asset/name editor facts not yet
  fully qualified; keep existing legacy tooling.
  Native current a8b1e182db496522808a092c424765269a805455b1395d6977ab12680c83f7bf,
  Rust core/LSP lib test link passed; release/test execution ongoing.

- Sprite production `739d6fb4` qualifies exact source-backed construction
  and ordinary Lua helper composition. Actual production v2 native
  completion/hover/signature/imported child definition/overlay/warm-zero
  report SHA ba7d96c98740fdf449518c44089e3bba8e52ae1b7ab437a99ef5fa73478656b9.
  Actual `verify_cli.py` clean source fmt/fmt-check/check/build, six
  emitted/copied Lua files parse PUC5.1, stock graphical LÖVE real atlas
  marker/onLoop/nested player callbacks and Canvas draw PASS, exact
  authored order injected for parenthesized/commented and table-sugar
  calls, nocheck invalid arity rejected (TL2010), local shadow includes
  no Sprite/anim8 helper. m5/sprite-cli-final-01/report.json SHA
  15853434bfed63ba7a7fccf3ad3d32308548afc39ffb9409b621516988104e64.
  Nested local source-owned span validation unit passed.
  Static preview/atlas validation/name reference routes still being
  integrated; do not claim complete Sprite domain parity.
- Actual combined broad core 2335 passed / 1 ignored and all 560
  LSP tests passed in crate workdirs (m5/sprite-love-context-{core,lsp}-full.log);
  corrected completion, UTF-16 Audio graph, type-only autoimport and
  all earlier domain regressions included. Native release a8b1e182
  stock-target and package checks remain separate.
- Type-only generic inference exact upstream correction `54fe011a`:
  one additional pinned Unifier2 translation unit, preserve actual
  unresolved TypeIds in existing bounds only during real generic
  substitutions; no general alternate checker or version upgrade.
  Original pinned 88-source unit suite relinked with both new exact
  solver and unifier PASS 4481/29347. Actual production static archive
  confirmed one ConstraintSolver and one Unifier2 object; dylib
  59d0effa50c9af8e0626482e18d79f29b8ee82107dfeb68173b4d0b5d50abc2f.
  Actual native 12 positive/12 negative and recursive alias/pack/
  overlay controls, broad ECS/Signal/shader/Sprite/Audio regressions
  PASS. Remaining existing ordinary upstream map-callback limitation
  reproduced identically in old and new pin, no weakened types added.
  Strengthened actual final CLI/API/MCP/LSP cross-module array generic
  regression next release.

## M6 independent conversion checkpoint

- Standalone conversion planner (`scripts/luau-migration/conversion.md`):
  exact pinned legacy parser independent of the adopted executable. Locked
  offline archived-source build produced tools; first direct rustc link exposed
  release artifact search path (release vs release/deps), corrected to use
  the pinned dependency directory and linked both exact completed artifacts.
  Manifest m6/standalone-converter/manifest.json SHA
  6864dca8d2f27ba5aff81e6e797c84bfbddeedc45fe5c7abf7374447f7b7da2b.
- Actual independent read-only plan over frozen inventory: 346 typed sources,
  71 source-qualified edited files, 60 with explicit manual sites (overlap
  possible) and 5 unparsed intentional editor/fuzz fixtures, no authored
  mutations. Report m6/corpus-plan.json SHA
  df7efce72322c3ca22d9349b4810bbff59b3c2fda3b6b7f03746c2586fc2cbfa;
  review patch SHA
  2db3c96deb01bd95d75b0cd9c46bae46527dba54b8bce32d1d57834e609ccd7d.
  This is inventory and mechanical proposal, not the completed corpus
  migration. Type imports, class/default/constructor semantics, precise
  tuples, bound/protocol contracts and runtime-sensitive migrations still
  require manual review.
- verify_converter.py passes with exact baseline and candidate actual
  fmt, fmt --check, check, build, and two stock runtime executions
  each: identical run/12/15 output under Lua 5.1 and stock-LÖVE-linked
  LuaJIT. Read-only controls refuse comment deletion, flag classes, decline
  malformed input, reject traversal/symlink manifests. Evidence
  m6/converter-final-01/report.json SHA
  df3a60734853ae71714f2d228834c2f33bd3fc904f3b45ee1208e222b7b98fe4.
  The independently staged fixture establishes the mechanical scope of
  MIG.01/MIG.02/MIG.07 only, not M6 completion.

- First staged project copies (not canonical project cutover): Love
  Minimal format/check/build all 3 typed files and actual installed
  stock LÖVE exit 0; Project Model format/check/build 2 typed plus
  unchanged plain Lua, stock PUC5.1 and LÖVE-linked LuaJIT both
  player:Ada/100. Evidence m6/love-minimal/project-verification.log and
  stock-love-final.log, m6/project-model/project-verification.log.
- Love Full staged independent exact archived project reuses all authored
  assets and plain Lua; mechanical proposal converted 4 files and
  explicit idiomatic unsealed local record/typed storage migration
  removes existing any annotations in typed modules. Initial native
  check exposed legitimate output runtime module exclusion (fixed and
  independently verified above), then a generated LÖVE config receiver
  cast could concatenate with previous RHS at statement start. Added
  narrow source-owned delimiter regression; next native build/actual
  corpus verification pending. Do not claim Love Full passed or change
  tracked projects until tests and stock replay pass.

- Qualified standard type-only arrangement: built-in Luau index over
  typeof(require(...)) with a declaration-only returned TypeExports record.
  Actual native recursive group and declaration re-export, erased runtime
  side-effect module type query, normal require retains side effect, runtime
  declaration require hard failure even nocheck. Actual fmt/fmt-check/
  check/build and stock PUC5.1/LÖVE-linked LuaJIT both programs, no emitted
  declaration file or synthetic runtime require. Repro
  m6/type-only-final-02/report.json SHA
  05eda155303779294972a1124851e4fc419f80b41fc9aad8828a43cf4c317221.
  Migration pattern documented in scripts/luau-migration/conversion.md.
  Cross-file recursive type imports that cannot solve natively must be
  consolidated with reviewed source changes, not weakened.
- Staged Love Tua used this type-only pattern and standard arrays,
  retaining ECS/Store/Pool/StateMachine/Input/Feel/ordinary Lua imports.
  Actual format/check/build 5 typed sources, 19 emitted/copied files,
  no types.lua or runtime type require; stock graphical LÖVE original smoke
  path exit 0. Evidence m6/love-tua-stage/check-01.log, build.log, stock-love.log.
- Staged Love Full now uses standard inferred extensible local module
  records, precise existing array/optional storage, shared typed Screen
  record while preserving the intentional Lua global assignments in original
  lifecycle order, and source-backed accurate LuaCATS annotations for its
  existing plain Lua API boundaries. No new any types or gameplay changes.
  Checked explicit plain Lua formatting for five changed runtime files
  separately from all 6 typed sources, actual check and build PASS, original
  stock graphical LÖVE smoke path with existing audio stub exit 0.
  Evidence m6/love-full-stage/final-check-build.log, stock-love.log.
  First generated-conf delimiter attempt exposed Luau's rejection of
  standalone leading semicolon in first statement; fixed via previous
  actual statement end/hasSemicolon and covered by regression (combined
  final test next). These staged copies are source-reviewed, canonical
  tracked example adoption still to follow.

- Canonical first four now committed: minimal and project-model `823b6aef`,
  Love Full `0559448e`, Love Tua `f37fbcb2`. A fresh source-only verification
  of exact files with `verify_adopted_examples.py` ran actual fmt/fmt-check
  (changed plain Lua files separately), check/build, Lua 5.1 parse and
  original stock graphical LÖVE smokes, PUC5.1/LuaJIT mixed-module runtime.
  m6/first-canonical-01/report.json SHA
  04ec48b8a7b7bfb9f0130290dda927630456ca7992d7e53a741db9fd051fa9df.
  This supersedes the earlier staged-only notes.
- Pause Input canonical `1ecd4705`, Love Save `06d480d4` (raw Lua
  mechanical format), `000dccc9` (nil-only defaults preserve false),
  Unit Testing `07583581` (standard metatable type, normal require
  reuses module type namespace). All 3 actual fmt/fmt-check/check/build
  in isolated exact source copies. Pause Input stock LÖVE scenario
  60 frames and flow scenario 130 frames (30fps/seed71) PASS, logs
  m6/second-stage/{pause,flow}-replay.log SHA
  3db831708f66908bc8caa0ecd705649647d6b52af70bee25e32f4325e099c436,
  e152cdbc7f7150a261f62b9876f1fbde28febdef8ac981d85ea574abe36e0a5f.
  Love Save explicit raw harness formatting and two independent stock
  LÖVE processes PASS persistence, restart, autosave, UI isolation,
  quit, migration, future version, corruption/recovery/reset/retry,
  m6/second-stage/save-persistence-02.log SHA
  0c99680ef18c4ac0830e96e8eaef88a1482f8b9492a846183174a5f5a78c8d6a;
  130-frame replay PASS. Installed Busted actual `tua test` 3 successes,
  zero failures/errors, m6/second-stage/unit-testing-test.log SHA
  bdb06c19381dd14aa6b775955a23eb5e03243364e5c5dc9689124ed7d9a49b26.
- Third staged source-only corpus: exact pinned mechanical source edits
  applied only after input SHA and before-bytes verification, all
  remaining non-dialogue examples except Features/Audio/Authored Level.
  Actual check logs m6/third-stage/*.check.log identify real blockers:
  missing spriteSheet (numerous arena/playable character tutorials),
  legacy manual imports/defaults/nested types, Scene3D catalog overloads
  and structural optional records, and missing generated model modules
  when adopted check skips pipelines. Explicit CLI check must retain
  configured pipeline execution per base plan (the analyzer and LSP,
  API/MCP stay non-executing). Implement language-aware generator and
  cache identity, format built-in generated source before publication;
  proceed with independent standard scenes. Not a corpus cutover.
- Canonical Bridge exercise `f7fad391` and Shove `51684d5e`,
  source already standard, actual fmt/fmt-check/check/build and stock
  graphical 10-frame seeded replays with exact picking/viewport assertions.
  Repro fixtures tracked under lowering/fixtures/adopted-replays, provenance
  SHA 8ce4124982175b53cdf646a242f7a49dfbbc3c4ee144bbb388714c5b5b59e44c
  and 4ae5366aee95c4763b74230861d5b066dfb31e848f225b5e8b1fef79ca430a24.
- Language-aware generator/cache/explicit CLI check lifecycle `49f4b864`:
  adopted builtin audio/level produce standard typed facades, preserve raw
  Lua asset data and report values, exact adopted language/formatter cache
  identity; shared formatter before staged publication, no ownership bypass.
  Original CLI explicit check executes configured importer before discovery;
  lint/LSP/API/MCP remain nonexecuting. Actual durable
  `verify_pipeline_lifecycle.py` negative no execution and positive check/
  input change/legacy→standard/nested source/formatter cache and real
  harbor PNG/PGM/LDtk generated actual PUC5.1 and LÖVE-linked LuaJIT PASS.
  m6/pipeline-lifecycle-02/report.json SHA
  4d3e52529f88e95781b68ab7be570b1bac82851a1c94fa5166d7778be3f67539.
  Authored Level canonical marker `2ddbb156`; actual clean
  check/fmt/fmt-check/build/repeated cache no generated drift,
  m6/authored-level-final-01/verify.log SHA
  1eb8c163ec65b6bcff82b0456079a2eff7d29b3890c17b137018c9ed8cd9cb07.
  Audio example `a3ccd7f8` actual clean generated catalog and stock LÖVE
  source playback/control/drawing PASS, data Lua body/audio index exact
  baseline; tracked ignored old output ownership conflict is preserved
  rather than overwritten, qualified clean source build.
- Scene3D Yard `cf0d62f5`: ordinary module helper parameters explicitly
  use existing SceneWorld/ScenePoint domain contracts; actual check/build/
  fmt and 12-frame stock LÖVE replay with gate blocker/open target,
  courier reroute vs direct, lift/rider and one-shot pickup assertions
  PASS. Initial replay harness omitted mandatory verify callback, fixed
  and reran. Provenance m6/third-stage/yard-replay-02/provenance.json SHA
  1c9d6f78b9d55f591e29e5d01a288b6f08d26113e3665710148cfe3971ca9d86.
  Starfall `dfb76cde`: two declared types colocated with their only
  consumer (removed empty runtime type-only module); literal format
  keeps standard native checker and exact smoke text. No casts added.
  Actual 6 typed fmt/fmt-check/check, 12 output files, existing
  stock graphical `--smoke` exit0 log SHA
  832042cf778a3b50bf8cff606701bda5aa78ea2ed9a8c919e30853855939f5c8.
  Third-stage remaining Scene3D, sprite-backed tutorials, I18n/dialogue,
  Features and benchmarks still require full migration/runtime gates.
- Five more canonical tutorials `083ed08b` (raw harness formatting),
  `59575882` (playable character + enemy wave), `3192a8e7` arena
  playable loop, `d0267ef6` combat waves, `a899041f` enemy decisions.
  Standard Luau if-expression preserves contextual singleton animation
  names (instead of widening and/or), standard arrays, actual generic
  BehaviorRunner<Context> replaces the legacy Self alias. All five
  actual typed fmt/fmt-check, separately raw Lua harness fmt/fmt-check,
  check --deny-warnings, build, all original headless tests pass under
  actual PUC5.1.5 and stock-LÖVE-linked LuaJIT, and original stock LÖVE
  fixed-step scenario assertions and replay videos pass at documented
  150/150/125/125/350 frames, seed71, fps30.
  m6/third-stage/tutorial-*/provenance.json exact replay hashes:
  ea685905fe5b408dcfdf6b250a1699db33b8c237bc03bc3c5070ece3bf6f5414,
  4314ac9a992e8a00a8655e1a1be1bc8b19d737a47e77cf6bf058fbec42a97124,
  696c674763f4f7ddfd6a395c0e75ba40b6cd85c5543d9ae1e46eed58d3f41965,
  81479424dcb8cfcc3b12bd4f5d23d53a2f4e1fed02e949bd557f2387d6643a68,
  cd1db2e52c99949553a1627f63b7677309a94f7cb335c03c84dd2fccd6728531.
  Later checkpoints staged void return packs and nil-only reset defaults,
  actual localization/dialogue and pcall failure-pack qualification pending.
- Canonical arena Sound `79dcabf3`: real no-result callback contracts
  use standard `()` pack instead of a single nil result. Actual
  fmt/fmt-check typed/raw harness, check --deny-warnings, build,
  all prior headless game assertions plus soundscape scene/cue/focus/
  volume/mute/reset/disposal under PUC5.1 and stock-LÖVE-linked LuaJIT,
  documented 350-frame seed71/fps30 stock graphical/audio replay PASS,
  m6/third-stage/tutorial-04-sound-replay/provenance.json SHA
  2512882a43fc494080e2a21c7d9725e2430457e0e5f21ca53a658ced2ce11801.
  Matching actual sprite tutorial/runtime authoring prose `5e99c737`.
  Current Scene3D input view and LÖVE stock overload corrections pending
  actual combined compile. The real stock Lua pcall zero-success-result
  error slot is unknown (arbitrary thrown value), so a narrow actual
  host MagicFunction preserves the upstream nonempty typed success pack
  and qualifies the existing zero-result/error-handling idiom; direct
  native/stock PUC51/LuaJIT verifier PASS, production project replay next.

- Host compatibility production commit `7c5587d9`: actual stock LÖVE
  11.5 Canvas and ImageData overloads, getMode flags, read-only Scene3D
  input option views (returned poses retain writes), exact single existing
  upstream optional-read flag; actual full patched upstream 4,481 cases/
  29,347 assertions PASS. Real zero-success-result pcall error pack
  verified in PUC5.1 and LÖVE-linked LuaJIT; m5/pcall-pack-final/report.json
  SHA 77e0139d3724a4bc191286730c940f8c5a81a4e057241f25936af44c3eb6a807.
- Combined current native archive and Rust integration passed
  2,340 core (1 ignored) and all 562 LSP library tests,
  m5/i18n-sprite-require-{core,lsp}-full.log, actual release build
  m5/i18n-sprite-require-release-03.log. Sprite preview actual first
  transport passed geometry, Unicode/CRLF overlay, imported animation
  definition and diagnostics using documented loop=false; narrow proven
  strict nested source onLoop singleton correction pending final native
  archive/release rerun. Do not mark GP.EDIT.07 fully passed yet.
- Localization production commit `233f3392`: actual source-backed
  catalogs, native inference incl literal/array/dynamic and placeholders,
  cross-module wrapper identity, local source/locale deltas, read-only
  LSP/API/MCP use/rename/hover/completion and unused runtime/collision
  qualification. Actual CLI/runtime report m5/i18n-cli-01/report.json
  SHA 0e116868e5df19a2515bf407a07231086f9f628e26f6ebd5298e9995ba6967c8;
  API/MCP m5/i18n-api-mcp-01/report.json SHA
  6eac2c642d4efa76d6b4756ab593c91366131889c66c57169616a1f6f207116f.
  LSP all pre-Explorer controls passed; narrow Explorer global dispatch
  gate fixed but final actual Explorer rerun remains.
- Native typed require completion `5123df7e`; stronger erased generic
  arrays and iterators proof `4cd6012d`; bounded broad 1,100-source
  transport benchmark `399388e3`: exact 1,024 sorted candidates with
  incomplete true, ten filtered candidates complete; six-warm medians
  API43.35ms/MCP46.61ms/LSP43.75ms (protocol, not visible UI).
  Initial request 94.57/98.69/96.78ms. Actual pure module file rename
  candidate implementation and external root ownership pending combined
  build and real transport.
- Five canonical M6 projects now qualified: Scene3D beacon `a9c6e66b`,
  Shove Scene3D `14839d20`, Salvage Yard `7422df70`, Courtyard tutorial
  `d9775a98`, Arena visual feedback `b88399ce`. Ordinary typed helper
  boundaries, standard type aliases/arrays, precise optional Canvas/hit
  and callback packs; no weakened domain types. All actual fmt and
  fmt-check, separate raw Lua harness checks, check --deny-warnings,
  build and PUC5.1 parser for every emitted Lua source. Salvage and
  arena all original headless assertions under PUC5.1.5 and
  stock-LÖVE-linked LuaJIT. Stock graphical replay actual result PASS:
  m6/third-stage/{scene3d-native-replay,shove-scene3d-native-replay,
  courtyard-native-replay,salvage-native-replay,arena05-shader-native,
  arena05-combat-native}/provenance.json respective SHA:
  9aa97c3e415a4ac161365647d220320c4ec20a4de1231f8dcfdefe2e657d3aa0,
  7e9bda718fbea718a3b525cc3833005538d9591887cda6cc9728b22d389b286e,
  d9cfa8afd170b683cf1bdf2177890ef7e3785ecd6bd3e0762f061846c778b082,
  26f0ee5d98ce31b3958d5ef26b565c55759f5ed3fd99726d3d93f7f8ad1cd4ee,
  e623488ad1d40dc902eac4c18bd53bbeaaac6a31356ab0024c0ebf2aec9b541c,
  d7c2d7f58c29dbc0ec1e0d687c6c9cbbf87b8916a14ed74e428d58e8cffe8797.
  Distinct 12/12/12/520/50/350-frame scenarios; actual shader GPU
  draw-scope/error/fallback/retry and full salvage delivery assertions.
  Canonical source bytes copied from exact qualified clean staging
  inputs; no overwritten unrelated generated outputs.
- Scene3D actors/animation/model `1df1ed11`: clean source adoption,
  typed empty placement storage, native actual load/import/render and
  explicit original runtime geometry/actor/animation assertions PUC5.1
  and LÖVE-linked LuaJIT. Six paired baseline/adopted stock LÖVE replays,
  65/65 captured PNGs exactly identical. Evidence m6/third-stage/
  scene3d-small-stock-replay-parity.json SHA
  c996fbd6ee472c0b4f5f9925d9431f7cb4aaceeecd40a811615c0a5a21515372,
  output-parity.json SHA
  0447a8774c43672284129c5cb1118ec0a586948ed504ac3591946bb1ddfc00b8,
  headless-runtime-parity.log SHA
  03c640957c01a0a652bbca0f1c94e4719bf87c2c524df23ca918ae13ede524f3.
- Resume now: 43 of 52 canonical project markers. Actual pending
  Dialogue source-role projection uses existing dedicated asset parser
  and unchanged stock data renderer, actual native imported registry
  TypeIds, source provenance, cached edit-local domain diagnostics, no
  generated analysis source written/executed. Invalid DSL docs are
  explicit domain rejection, not parser fallback. Native Dialogue
  context/event/action hook/postcheck under integration, not qualified
  yet. Current shared combined compile pending Sprite preview, explicit
  asset-project candidate closure, file rename, Dialogue roles and
  localization Explorer. Continue remaining scenes, dialogue, features,
  tutorials, benchmark corpus, model/docs contract; M7/M8 still open.

- M5 final integrated I18n Explorer and LSP/API/MCP transport
  m5/i18n-editor-02/report.json SHA
  ddb1ea90f29237f44cc588cbfd78c7ae13a8c51d1daa850448472c6a0c877d3a
  PASS (including unsaved prose/restore); actual .tdialogue key navigation
  remains in the authored Dialogue cursor route.
- Sprite preview plus explicit retained asset-project `da0c58e2`:
  actual native qualified nested onLoop source fix, duration/atlas
  diagnostics, exact typed CLI/LSP/API/MCP preview and imported marker/
  animation definitions report m5/sprite-preview-transport-final
  SHA 2d231a9cd7bcf030f8d5613f0da73893fabef8c97f7e6a887f46bd8b57a843af;
  project assets m5/asset-project-transport SHA
  e11ac5a2e1980216fa092bf425b21df413be3bf8352fe5d1ebe6cd4c159326db;
  real disconnected stock shader idle compile/recovery m5/asset-idle-stock
  SHA 12d04629936156c092b61cf5fe8e4136173eb0d71499384da68ae1f2864727ea.
  Explicit graph checks at most64 dirty candidates per chunk with actual
  reverse module edges, warm zero, coverage explicitly partial for
  projected/opaque sources; no whole-project checking on ordinary edits.
- Module file move `fd4cc8bc`: actual native and shared relocated
  resolver, exact canonical alias/relative/declaration/runtime pairing,
  uniquely owned external roots, read-only LSP willRename preview then
  actual applied move/watch overlay and emitted PUC/JIT singleton runtime
  parity. m4/file-rename/transports-runtime-final/report.json SHA
  87e7b75d…; actual .tdialogue direct import move still pending source
  cursor domain route, no synthetic range edits.
- Stock LÖVE Canvas format and Mesh numeric vertex arrays `a42c4740`:
  actual stock 11.5 capability table and both vertex overloads
  m5/love-mesh-runtime/runtime.log PASS, actual focused core PASS.
- Dialogue initial source/project/native domain `814c54bb`:
  existing independent asset parser renders analysis-only typed module
  with actual imported registries and authored spans; no source
  synthesis written/executed, strict parser invalid assets are explicit
  domain errors and not admitted. Actual native contextual action
  callback, heterogeneous event union narrowing, context/locals/checkpoint,
  registry identities, cross-provider overlay type changes, finite
  expression/speech qualification; actual source CLI verifier
  m5/dialogue-source-cli-02/report.json SHA
  07e6d55222da2c28614af96c3467b68d531ab2b308c4a42fc1cdc625170386f6
  PASS (UTF8/CRLF, canonical emission, no helper absent reference,
  stock two VMs, exact original negative and rejected build). Shared
  source-role test corrected optional character property projection and
  passed later integrated test. Remaining context/reveal, programmatic
  subtype and rich option/template callback relations and actual DSL
  editor/preview remain mandatory; no broad dynamic approximation.
- M6 Windward Run `739819d5`: actual 10 emitted Lua5.1 instruction
  streams identical ignoring only debug line/closure addresses, all
  23 generated/runtime dependencies byte-identical, package42 entries,
  12-seed/36-draft headless exact M0 on PUC51 and LÖVE-linked LuaJIT,
  original 5700-frame stock replay PASS, all 18 named paired screenshot
  PNGs identical; aggregate m6/third-stage/windward-final-parity.json
  SHA 4382c73651486020f9ce423c6553030066951a454a1cf86043bea0963fa64613.
- M6 Relay Room `a953f3c2`: actual paired declaration facades for
  unmodified vendored Astray/rotLove runtime code, no extra runtime
  imports from type queries, exact ordinary typed boundaries. Stage
  typed fmt/fmt-check and separate authored harness/raw checks, check
  --deny-warnings 14, build52 + Lua5.1 syntax + package unzip, original
  100-seed headless world/objectives/patrol/fog on both stock VMs and
  full original 2400-frame stock replay orbit/alarm/retry/stealth/
  extraction/next-room PASS, m6/third-stage/relay-native-replay/
  provenance.json SHA
  332beb849881ff60d204f24f827ccc146245074dc3308bd1bde629c6439987ca.
- M6 six canonical Dialogue examples `b2dc6645` (basics, conditions,
  events, event-identity, localization, first-conversation) source
  unchanged except marker, fmt/fmt-check/raw, check/build and stock VM
  tests PASS; baseline intended missing translation/reachability
  warnings preserved. Original first-conversation stock 120-frame
  both replies/ack/restart PASS, m6/third-stage/
  dialogue-first-conversation-native/provenance.json SHA
  03d284e6b87076556c117972f2f89eb619c37dd2818c91311ea7ffba6dea31ae.
- Four canonical benchmark fixtures `3fead206`, `daaaabb2`: actual
  upstream project check/build/fmt, matching existing require workload,
  VM oracle on PUC51 and stock-LÖVE-linked LuaJIT, deliberate invalid
  large benchmark placeholder assets tested via exact loader stubs
  (not graphical proof); actual LSP profile all operations (protocol
  nonquiet). Dialogue all five negative probes and actual compatibility/
  ownership positive, nested inferred Signal payload exact; original
  stock 16-panel renderer 240 frames JIT off/on PASS
  m6/third-stage/benchmark-dialogue-renderer-final/functional-report.json
  SHA 819239e6…; existing DSL editor benchmark not yet qualified.
- M6 Dialogue actions `4be13f1f` and arena tutorial 06–08 `0c86145c`:
  actual 38 headless tests total on both VMs and 14 stock graphical
  dialogue/combat/shader/save/workload/persistence scenarios PASS,
  m6/dialogue-advanced-runtime-01/report.json SHA
  0fd248f1ec5a6e95966abc792e14ed73b956d3ee6f78b18116cd050e817693cb,
  m6/dialogue-advanced-native-01/report.json SHA
  ea6a9fe002bde4055791c34f34991e0c70546dded9d7fa1877e56100a0fa6876.
  All eight arena checkpoints canonical, original JIT policies and
  storage recovery preserved.
- Actual combined intermediate archive (inspector/math/member ranking)
  m5/inspector-math-rank-native.log, native proof static inspector
  aeebbcc3341e86addf2ca989f13b551ae65d6c49a3bbee74aa126a9459001c33
  and math ab614c3f2f7c07fa790e0b72c61bfeb646ca707d1164a5c9d25e95a192514e3c,
  complete Rust core2345 pass/1 ignored, LSP567/567,
  m5/inspector-math-rank-{core,lsp}-full.log; actual release linked.
  Production inspector/math commit `e25db4e6`.
  Actual Inspector LSP overlay/kinds/fallback/imported 8b15270d…,
  game math actual source check/fmt/build/no-unused/three stock VMs
  4fe43fc8… PASS. Actual member ranking native
  1917d894… and LSP2/2 pass, full transport next.
- Standard Luau model corpus `b2b5d1c8`: 43-task model reference and all 43 intentional negative
  controls actual CLI check/build PASS, m6/model-reference-luau-02.json
  SHA b25b60570c3e6517a49b35a0b167c1f8bba4d3643ee9f132ebd83e4ecf92146f,
  m6/model-mutants-luau-02.json SHA
  a01e9cb7b48ef2a54f85e7942940cfcab956feea036c5e695358f180ed62ccd5.
  Actual API/MCP model prompt+validation accepted standard assertion,
  rejected wrong type, unsupported runtime, stale and Markdown; LSP
  4096-byte context exposed alphabetically crowded host candidates,
  corrected native authored-name/actual expected-type prioritization
  pending rebuild. No live model quality claim.
- M6 Dialogue expressions `e092ba54`: standard source unchanged except
  marker, actual fmt/fmt-check, check/build, both stock VMs character
  expression/voice/speech tests PASS, same two reachability warnings
  as M0.
- Resume next: 44 canonical committed (eight remaining: context, reveal,
  rich, audio, checkpoint, durable, showcase and features).
  Features staged standard source checks only remaining Readonly native
  qualification; exact read-indexer unsupported by ordinary pinned
  upstream, do not weaken it. Isolated native trusted deep Readonly
  TypeFunction, marked indexer subtype, generic unifier and narrow
  declared flow protection: actual 10-group tests pass, exact three
  changed upstream TUs relinked 4,481/29,347 full suite PASS. Durable pin
  integration and shared domain read-view qualification under way.
  Vec2 allocation-preserving fusion and authored Dialogue DSL editor
  still open. Core docs standard mode, model contract and benchmark
  cards updated; remaining docs, extension/model transports, release
  host/performance/default and legacy retirement gates not complete.

## Acceptance traceability

These rows track the baseline requirements, qualified preview evidence and
remaining checks. The evidence sections record results, candidate revisions,
and report paths and hashes. A row with only a requirement still needs its
evidence linked. Final artifacts need their own results after retirement.

| ID | Milestone/prerequisites | Public contract / expected result |
| --- | --- | --- |
| PROJ.01 | M2 | One source classification; `.tua` and `.luau` same grammar/semantics/output/maps/runtime deps/editor |
| PROJ.02 | M2, M7 | Durable explicit marker, legacy/configless/stdin/API/editor adoption, no heuristic switching. Actual standalone CLI and installed VS Code now share single-file Luau analysis with configured-project language authority. |
| PROJ.03 | M2 | Custom extensions, plain `.lua` passthrough and typed `.lua` migration; `.tdialogue` and GLSL separate |
| PROJ.04 | M2 | Output collision preflight: typed/plain, generated/helpers/maps/assets, case aliases/symlinks/roots/init/main/conf |
| PROJ.05 | M2, M3 | In-place owned outputs, unchanged files, stale/deleted/renamed files, failure/no overwritten authored files |
| PROJ.06 | M2 | Relative/dotted/alias resolution, confined roots, actual package.loaded keys, same singleton/cycle, plain Lua unchanged |
| PROJ.07 | M2 | Shadowed/dynamic/native/optional require, mixed callers and known key conflicts |
| PROJ.08 | M2, M4 | Plain Lua and LuaCATS known type precision, declaration mappings and source navigation |
| PROJ.09 | M2 | Definition-only sources, duplicate/conflicting definitions, no packaged runtime placeholder |
| PROJ.10 | M2, M6 | Generated source migration, source licenses and cache contracts |
| PROJ.11 | M2 | `.luaurc` and strictness precedence (`--!strict`, `--!nonstrict`, `--!nocheck`) |
| PROJ.12 | M2, M4 | VS Code scoped `.luau` association, original paths, multi-root target isolation |
| SEM.01 | M1, M2 | Single upstream authority, parser and compiler checks, resolved binding/value/type usages |
| SEM.02 | M2, M4 | Immutable source IDs/revisions, exact overlay-aware module resolution and typed facts |
| SEM.03 | M4 | Bounded arenas/retain/concurrency, cancellation, owned results, exception/worker failure explicit, no legacy fallback |
| SEM.04 | M4 | Revision/catalog/dependency/cache invalidation, no stale results, long-session bounds |
| SEM.05 | M2, M4 | Diagnostic origins, IDs, severity/ignores, check vs lint, deny warnings, quick fixes |
| SEM.06 | M1, M2 | User-defined type function prohibition before evaluation across source/definitions/overlays/all requests |
| SEM.07 | M2, M4 | No filesystem/process/network/project runtime callbacks, API/MCP confinement/capability privacy |
| SEM.08 | M1, M2 | Generated target definitions (LÖVE object types, callback/overload/return packs, Vec2/Scene3D/operators, ECS/store/signals/generics), one catalog |
| TARGET.01 | M3 | Type aliases/exported types/casts/generics/packs erased; no invented runtime load |
| TARGET.02 | M3 | Runtime export syntax support only if qualified |
| TARGET.03 | M3 | Compound assignment receiver/key, grouping, if expressions false/nil branches, interpolation, continue, Luau numeric literals |
| TARGET.04 | M3 | Floor division negative/zero/metamethod or explicit rejection |
| TARGET.05 | M3 | Const/conditional/new syntax legality, scope/capture/order, qualification or explicit rejection |
| TARGET.06 | M3 | Type-level versus runtime typeof, Luau-specific metamethods |
| TARGET.07 | M3 | Generalized iteration/__iter restriction versus pairs/ipairs/triples |
| TARGET.08 | M3 | Luau-only table/math/string globals/members, aliases/shadowing/dynamic access, qualified helpers or reject |
| TARGET.09 | M3 | table.create qualification or reject, allocation not promised |
| TARGET.10 | M3 | table.freeze/isfrozen/native vectors/buffer/native attributes explicitly rejected unless equivalent |
| TARGET.11 | M3 | utf8/bit32/table.unpack/string.pack availability host probes; LuaJIT bit preserved |
| TARGET.12 | M3 | LuaJIT FFI/native modules/debug/io/os/package host-dependent definitions |
| TARGET.13 | M3 | Roblox and out-of-pin features unsupported with actionable diagnostics |
| TARGET.14 | M3 | Target/syntax/output errors cannot be bypassed via nocheck/ignores/severity/emit-on-error/package |
| TARGET.15 | M3 | Coroutine/varargs/multi-return/numeric/table order/coercion/length/error/limits portable differential semantics |
| EMIT.01 | M3 | Explicit lowering rules, validated source-range host operations and helper hygiene, no independent resolver |
| EMIT.02 | M3 | Lua 5.1 validation, LuaJIT compilation/execution, plain Lua byte-for-byte passthrough |
| EMIT.03 | M3 | Source maps both formats, exact anchors (expanded control flow, nested expressions, CRLF/Unicode, generated vs source) |
| EMIT.04 | M3, M5 | LuaCATS optional annotations, comments/readability, debugger/profiler origins |
| EMIT.05 | M3 | Atomic file writes/build ownership, collisions, successful cache/manifest only after validated output |
| EMIT.06 | M3, M5 | Coherent build/watch/hot reload, stale artifacts and deletion, runtime keys, used/transitive/unused helpers |
| FMT.01 | M1, M3 | Upstream comparison, two spaces/100 cols/double-preferred, statement/table/block/comment style, config and idempotence |
| FMT.02 | M3 | CLI/stdin/range/on-type/editor, AST and incomplete input, typed extension equality, plain Lua/LuaJIT and dialogue separately |
| IDE.01 | M4 | Completion and resolve, hover, signature help |
| IDE.02 | M4 | Definition/type definition, references, rename, highlights |
| IDE.03 | M4 | Document/workspace symbols, inlays, semantic tokens |
| IDE.04 | M4 | Code actions, folding/selection ranges, call hierarchy, links, code lens |
| IDE.05 | M4 | Overlay edits, type changes, config/generated asset/cross-root changes, delete/rename, incomplete edits |
| IDE.06 | M4, M5 | Asset/shader/callback/member/domain completion, exact source declaration navigation and static preview |
| IDE.07 | M4 | One server/diagnostic owner, UTF-8/UTF-16 original URI/range, cancellation/overlay revision |
| IDE.08 | M4 | Deterministic/model completion, opt-in, shared facts/API/MCP, no hidden solver |
| IDE.09 | M4, M7 | Health/config/version mismatch, offline, missing/wrong analyzer, restart recovery |
| DOM.01 | M5 | LÖVE globals/objects/config, graphics/audio/input/physics/thread/channel/filesystem callbacks and assets |
| DOM.02 | M5 | Shader uniforms/GLSL/native shader validation, asset generation/pipeline/importer/glTF |
| DOM.03 | M5 | Scene3D/Vec2/game math, correct operators, render/collider/presentation and pacing |
| DOM.04 | M5 | ECS, signals, stores, state machines and behavior trees |
| DOM.05 | M5 | Tween, camera, pools, sprites, Shöve, Rot, bounded queues |
| DOM.06 | M5 | Audio, dialogue, localization, input and save, typed tests |
| DOM.07 | M5 | Static versus live inspector, correct source spans and runtime samples |
| DOM.08 | M5 | Debugger breakpoints/steps/tracebacks, profiler source stack heatmap and presentation timing |
| DOM.09 | M5 | Hot reload, optional explicit imports, lexical shadowing, runtime replacement/inclusion |
| MIG.01 | M6 | Postfix arrays/tuples, optional fields/parameters |
| MIG.02 | M6 | Erased enums, class fields/defaults/constructors/implicit self identity/init order |
| MIG.03 | M6 | Inheritance/super/override/final/protocols/Self/generic bounds, preserved dispatch |
| MIG.04 | M6 | Default args nil vs false, evaluation timing, runtime is checks |
| MIG.05 | M1, M6 | All 52 adopted projects build. Checked declaration records and re-exports support source-linked erased `typeof(require())` imports. Actual editor quick fixes preserve runtime absence and stock trace under both interpreters. Repeat after cutover. |
| MIG.06 | M6 | Custom annotations/LuaDoc, domain comments, typed tests and dialogue expression source spans |
| MIG.07 | M6, M7 | The mechanical planner and source/config/legacy CLI rollback passed on `fa0bbe8f`, including both stock interpreters and malformed, comment, manual replacement and confinement controls. |
| MIG.08 | M6 | Every tracked project manifest incl all tutorial checkpoints, benchmarks, generated producers; check/build/fmt/runtime per project |
| MIG.09 | M6 | Native and headless replay of all games, preserve seeds/art/licenses; Windward cards/course/Challenge slots, Relay and Salvage checks/replay |
| DOC.01 | M6 | Language/type/class/module/Lua/config/format/CLI/LSP/debug/package/install/troubleshooting docs, examples/tutorials/README and schema |
| DOC.02 | M6 | ROADMAP, AGENTS/skills, extension grammar/snippets/metadata, migration and release notes |
| DOC.03 | M6 | `docs/llms.txt`, generated root, model cards/references, embedded API/MCP, reference and negative controls; optional actual model comparison separate |
| TEST.01 | M3–M8 | Language conformance, differential lowering, target negative cases/overrides, exact mappings |
| TEST.02 | M2–M8 | Project model, mixed interop, precedence, cache/ownership, extension equivalence, runtime inclusion |
| TEST.03 | M3–M8 | Formatter, LuaCATS, plain Lua/typed/dialogue behavior and range/idempotence |
| TEST.04 | M4–M8 | Shared CLI/LSP/API/MCP semantic regression, freshness, cancellation, bounded inputs, no execution/privacy |
| TEST.05 | M5–M8 | Game runtime/native replay, packaging native launch, actual editor/debugger/profiler/inspector/shader tests |
| TEST.06 | M4–M8 | Final matched representative and real-game timing, resource soak, visible editor latency and stock frame submission passed. See [final qualification](#final-0130-qualification). |
| TEST.07 | M6–M8 | Final bounded fuzz, Rust, formatter, Clippy, docs, JSON, generation drift, offline model and extension checks passed. See [final qualification](#final-0130-qualification). |
| TEST.08 | M7, M8 | `make verify`, `make ci-check`, staged VSIX/archive integrity and installed real-server tests, every platform in HOST/GAME table |
| REL.01 | M7 | Exact dependency revision/license/features/digests/acquisition, lock/offline build, notices/SBOM and reproducible bundles |
| REL.02 | M7 | Local opt-in preview, final default marker for templates, explicit migration/adoption and recovery, breaking changes |
| REL.03 | M8 | Remove obsolete normalization, class/enum grammar, solver/inference, duplicate queries; no legacy fallback |
| REL.04 | M8 | Delete old lowering/formatter forks only after parity; retain source-backed maps, structural parsing and domains justified by evidence |
| REL.05 | M8 | Re-run M7 on actual final HEAD and staged artifacts; unchanged stock LÖVE game without analyzer/VM |

## Supplemental game-domain parity (M1, M4–M8)

The user added [this acceptance checklist](luau-game-domain-parity.md) during
M1. The previous baseline revision and milestone results remain valid; no
restart or reduction in scope. All IDs here are **pending** for the migrated
candidate until automated type/diagnostic/IDE regressions **and** actual editor
host qualification demonstrate equivalent or better behavior. M0's frozen
binary, `docs/llms.txt`, `examples/features/coverage.json`, focused feature
pages, runnable fixtures and inventory provide the baseline. The legacy
implementation of each domain stays until its individual gates close, and M8
cannot begin until all required domains and compositions pass. Prioritize P0
in M1; remaining work is mandatory, not deferred post-cutover.

Upstream Luau remains the general semantic authority. The later explicit
architecture clarification permits trusted Tua native `MagicFunction` hooks,
contextual inference, specialized checking, and bounded source-aware domain
projections. Keep game-domain fact extraction with resolved source/binding
identity in core, feed real types into the same Luau frontend, and preserve
domain diagnostics/navigation. Do not mistake domain-specific type construction
for a prohibited independent general-purpose language solver.
Do not replace existing precision with `any`, casts, repetitive annotations,
user-defined type-function execution or an independent general type solver.
Compare before/after inferred types, negative cases and actual editor assistance,
not just runtime output, declaration presence or completion item counts.

### Specialized inference (plan §1)

| ID | Priority, baseline fixture | Required candidate evidence |
| --- | --- | --- |
| GP.ECS.01 | P0, `ecs.tua` | [ECS schema alias replay](#ecs-schema-aliases-and-ordered-callbacks) verifies local and imported alias types, original definition ranges, hover, alias usage diagnostics, stock runtime and installed editor behavior. Repeat on final artifacts. |
| GP.ECS.02 | P0, `ecs.tua` | Actual CLI rejects the wrong literal type and the protocol fixture completes `motion` inside an incomplete `world:add`. See [mixed schemas](#mixed-ecs-schema-qualification) and [schema aliases](#ecs-schema-aliases-and-ordered-callbacks). Repeat on final artifacts. |
| GP.ECS.03 | P0, `ecs.tua` | Both stock interpreters observe one payload identity through `add`, guarded `get`, `remove` and the nullable reader. The checked editor reports the full nullable return. See [schema aliases](#ecs-schema-aliases-and-ordered-callbacks). |
| GP.ECS.04 | P0, `ecs.tua` | Actual type and stock runtime checks exercise opposite component order in an unannotated query and system, distinct shapes, the entity ID and numeric delta. The mixed-schema transport replay confirms callback diagnostics and overlay changes. |
| GP.ECS.05 | P0, `ecs.tua` | The [schema alias replay](#ecs-schema-aliases-and-ordered-callbacks) follows a component through a nested export and re-export over both suffixes. Its guarded reader wrapper and both ordered callbacks preserve the payload. |
| GP.ECS.06 | P0, `ecs.tua` | A computed label leaves literal fields checked and preserves its own field as unknown. Add accepts an omitted computed field. Mixed-suffix imports, annotation-free callbacks, actual editor overlay refresh, and both stock interpreters passed in the [ECS checkpoint](#mixed-ecs-schema-qualification). Repeat on final HEAD. |
| GP.ECS.07 | P0, `ecs.tua` | Installed ECS Explorer checks verify source links and unsaved refresh. The [domain diagnostics replay](#ecs-query-and-save-domain-diagnostics) verifies empty queries, disabled ECS, and lexical shadowing with only the referenced runtime helpers. |
| GP.SIG.01 | P0, `signals.tua` | The [Signal schema replay](#signal-schema-precedence-and-isolation) verifies declaration-only, listener-derived and emitter-derived completion, with the documented same-bus ranking. |
| GP.SIG.02 | P0, `signals.tua` | The replay verifies explicit schema and inferred emitter types in unannotated callbacks. A typed listener's contract rejects the wrong emit, and an unsaved emitter edit updates the imported listener. |
| GP.SIG.03 | P0, `signals.tua` | The replay verifies a conflicting explicit schema diagnostic, rejection of the wrong fixed and variadic payloads, an unknown contradictory inferred payload, and the exact variadic signature. |
| GP.SIG.04 | P0, `signals.tua` | Both stock interpreters and the retained editor distinguish the same event on two aliased, nested and re-exported buses crossing both suffixes. Repeat on final artifacts. |
| GP.SIG.05 | P0, `signals.tua` | [Signal preview parity](#signal-pattern-and-event-qualification) verifies pattern registration, emission, removal and clear on both stock interpreters, named and typed signatures in installed VS Code, and source-linked event completion/hover/definition/references/rename through the shared analysis. Repeat on final HEAD. |
| GP.SIG.06 | P0, `signals.tua` | Native, protocol and installed graph replay preserve the original emitter source link and update the imported unannotated listener and displayed payload on an unsaved producer edit. See [Signal preview parity](#signal-pattern-and-event-qualification). Repeat on final HEAD. |
| GP.STORE.01 | P1, `store.tua` | The native derived-types proof and installed Store checkpoint track the initial table shape through an unsaved provider type change. See M1-EXT-05 and the `33108f47` checkpoint. |
| GP.STORE.02 | P1, `store.tua` | The retained generic contract contextualizes `get`, `set`, `update` and `subscribe`. The `33108f47` checkpoint verifies unannotated callback bodies and the changed field type in installed VS Code. |
| GP.STORE.03 | P1, `store.tua` | The `33108f47` checkpoint verifies key-specific current, previous and state parameters, contextual signatures, valid key completion and exact field navigation. The later Store transport replay covers the same combined type and definition. |
| GP.STORE.04 | P1, `store.tua` | The installed replay verifies an imported nested Store and a provider overlay. GP.COMBO.05 exercises its checked state through a watcher and Signal listener on both stock interpreters. |
| GP.STORE.05 | P1, `store.tua` | Exact stock LÖVE verifies first revision, unsubscribe, a sampled causal tree and source mapping. Standalone and fused artifacts pass in the `0f9a5ee4` checkpoint. Repeat on final artifacts. |
| GP.STATE.01 | P1, `state_machine.tua` | The [State Machine typing replay](#state-machine-annotation-free-authoring) shows exact state and event unions through imports and lifecycle callbacks. |
| GP.STATE.02 | P1, `state_machine.tua` | The same replay follows the configuration-derived method through a mixed-suffix import and fires its multi-source transition under both stock interpreters. |
| GP.STATE.03 | P1, `state_machine.tua` | M5 native validation covers route and callback names. An unannotated lifecycle callback retains the four event literals and rejects a numeric assumption in the [State Machine typing replay](#state-machine-annotation-free-authoring). |
| GP.STATE.04 | P1, `state_machine.tua` | Source-linked completion, signature, hover and definition pass through an actual mixed-suffix import. The real installed editor inserts the restored callback snippet and infers the configured event. Repeat on final artifacts. |
| GP.STATE.05 | P1, `state_machine.tua` | The [dynamic State Machine replay](#dynamic-state-machine-and-recursive-sprite) verifies computed options and source-static aliases on both stock interpreters. Installed VS Code shows the configured static preview. |
| GP.SPRITE.01 | P1, `sprites.tua` | The [Sprite replay](#sprite-runtime-and-preview) verifies authored order and exact animation keys, including completion and navigation. |
| GP.SPRITE.02 | P1, `sprites.tua` | The replay checks animation names on typed players, with an invalid ECS-driven `play` control, and exercises switching and independent playback in stock LÖVE. |
| GP.SPRITE.03 | P1, `sprites.tua` | Both stock runtimes and the native editor checks verify typed marker names and callback parameters. The graphical fixture fires the marker at the authored frame. |
| GP.SPRITE.04 | P1, `sprites.tua` | The [recursive Sprite replay](#dynamic-state-machine-and-recursive-sprite) verifies a grandchild's independent animation union, authored definitions, an unsaved schema edit and restored diagnostics. Stock LÖVE draws and advances both child levels. |
| GP.SPRITE.05 | P1, `sprites.tua` | Native diagnostics and preview transport checks cover authored geometry, atlas and timing. The [Sprite replay](#sprite-runtime-and-preview) verifies origins, metadata, durations and marker behavior on stock runtimes. |
| GP.SPRITE.06 | P1, `sprites.tua` | Source-linked preview and unsaved metadata refresh passed through shared transports. Installed VS Code scrubbed the same native frame metadata and refreshed authored FPS. |
| GP.SPRITE.07 | P1, `sprites.tua` | The emitted runtime kept one frame and interval representation per sheet and independent player state on both stock interpreters. Creating another player allocated no new quads. |
| GP.SAVE.01 | P1, `save_contracts.tua` | [Save replay](#save-schema-and-migration-replay) verifies schema-derived scalar, nested, optional, array and enum snapshot types with only the runtime schema. |
| GP.SAVE.02 | P1, `save_contracts.tua` | The replay verifies typed defaults, shape copy, load/save, issue fields, malformed values and emitted validation behavior under both stock interpreters. |
| GP.SAVE.03 | P1, `save_contracts.tua` | The replay verifies historical input and current output contracts for named and inline callbacks, overlay refresh, and the documented unschematized old payload at runtime. |
| GP.SAVE.04 | P1, `save_contracts.tua` | The inferred Store selector sees the imported Save schema during checking and installed IDE queries. Unsaved schema changes update exact completion and reject the previous field. The stock flush and reopen scenario passes. See GP.COMBO.04 and the checkpoint below for evidence. |
| GP.SAVE.05 | P1, `save_contracts.tua` | Imported records, composed descriptors and returned contracts retain their precise types. An unsaved historical schema edit reaches both the named and unannotated inline migrations. |
| GP.BT.01 | P1, `behavior_tree.tua`, `behavior_tree_ecs.tua` | The [Behavior Tree checkpoint](#m5-statemachine-and-behaviortree-qualification) follows the imported actor through heterogeneous composites, decorators, waits and the runner. Both stock interpreters pass actor and runner assertions. |
| GP.BT.02 | P1, same | The native checkpoint rejects mixed actor contracts and wrong status values. The same valid composites include context-free waits. |
| GP.BT.03 | P1, same | The imported named sibling contextualizes actor, delta and exit reason in unannotated callbacks. The shared native tests cover the ECS Brain composition and provider overlays. The [ECS alias replay](#ecs-schema-aliases-and-ordered-callbacks) covers authored alias references. |
| GP.BT.04 | P1, same | The native `2d72e79b` replay checks the documented empty tree, later `setRoot`, extracted constructor and fully dynamic callback alongside typed direct trees. `m2/game-catalogs/behavior-tree/repro/dynamic.log` records the exact status and typed root control. |
| GP.BT.05 | P1, same | Both the retained tree graph and installed VS Code render the authored preview and navigation, and refresh after an unsaved edit. See GP.EDIT.06 and the private replay. |
| GP.INPUT.01 | P2, `input.tua` | The [Input replay](#input-and-audio-replay) verifies configuration-derived control and pair names and rejects an unknown pair field through the CLI. |
| GP.INPUT.02 | P2, `input.tua` | The replay shows one numeric scalar return and a two-number pair return in editor signatures. Both stock interpreters and LÖVE execute the fixture. |
| GP.INPUT.03 | P2, `input.tua` | The replay verifies keyboard and gamepad completion, the exact device union and source diagnostics with the original `TL5008`. |
| GP.INPUT.04 | P2, `input.tua` | A mixed-suffix imported configuration and unsaved pair-to-scalar change update the second result from number to nil and back. The earlier [Input checkpoint](#m5-input-and-m4-native-semantic-editor-checkpoints) verifies the typed dynamic configuration. |
| GP.AUDIO.01 | P1, `audio.tua`, `audio_design.tua` | The [Audio replay](#input-and-audio-replay) joins the checked native name and payload catalog with stock bus, cue, effect, scene, layer and event execution. |
| GP.AUDIO.02 | P1, same | The native hooks preserve name-specific completion, contextual event payloads and voice and bus handle types. The stock replay exercises routing, listeners, and invalid relationship diagnostics. |
| GP.AUDIO.03 | P1, same | The Workbench transport and installed editor preserve authored metadata, settings and source links. The `4fec9221` checkpoint runs the isolated cue and scene auditions through stock LÖVE. |
| GP.AUDIO.04 | P1, same | Both stock interpreters pass the runtime tests. The [stock LÖVE replay](#input-and-audio-replay) checks real Sources, procedural option/result types, voice stealing, stale handles, fades and snapshots. |
| GP.GLSL.01 | P0, `assets.tua`, `shaders.tua`, `shader_preload.tua` | The retained file and inline models preserve exact names, vector/matrix/array shapes and original spans. All 32 stock payload controls and typed dynamic inputs passed the [shader checkpoint](#stock-shader-operand-parity). |
| GP.GLSL.02 | P0, same | Verified checking, completion, hover and definition through the shared transports and installed macOS preview. The stock emitted game uses a numeric string, a Transform and an optional uniform send in the same frame. Repeat on final artifacts. |
| GP.GLSL.03 | P0, same | The captured include/entry overlays preserve original paths/ranges, independently restore disk state and recheck only affected modules. Repeat the inventory and installed-host gate on final artifacts. |
| GP.GLSL.04 | P0, same | Native LÖVE and glslang checks matched the frozen compiler across all 11 original shader files for desktop and GLES, including original GLSL and loader lines. Compiler-off preserves the static missing-entry-point error. |
| GP.GLSL.05 | P0, same | The [ShaderScan checkpoint](#m5-shaderscan-contextual-assignment-and-love-configuration-regression) verifies checked nullable results and callbacks, asset paths, preload/cancellation, and last-working shader recovery and replacement on stock LÖVE. GLSL validation remains independent and qualified in the shader replay. Repeat on final artifacts. |
| GP.I18N.01 | P1, `localization.tua` | `m5/i18n-editor-02/report.json` verifies catalog-derived key and locale completion through the shared editor, including LSP, API and MCP. |
| GP.I18N.02 | P1, same | The same replay verifies named argument completion. The `233f3392` CLI fixture and GP.COMBO.07 exercise validation and actual plural selection. |
| GP.I18N.03 | P1, same | The `233f3392` native and CLI records check literal, array and dynamic lookups, imported wrappers and returned values. The canonical dialogue/locale scenario passes both stock interpreters. |
| GP.I18N.04 | P1, same | `m5/i18n-cli-01/report.json` covers native and catalog diagnostics. The editor report records the missing-translation quick fix. GP.COMBO.07 verifies the authored placeholder mismatch. |
| GP.I18N.05 | P1, same | The editor report records definitions, six references and rename in the catalog and typed source. The `editor-all-release-06` replay checks authored Dialogue text-ID navigation and rename. |
| GP.I18N.06 | P1, same | The Explorer transport replays unsaved and restored translations, installed VS Code renders the French sample, and GP.COMBO.07 checks the locale fallback at runtime. |
| GP.DLG.01 | P1, `dialogue.tua`, dialogue projects | The `814c54bb` CLI report verifies the independent parser, checked generated interfaces, authored UTF-8 and CRLF spans and actual stock emitted modules. |
| GP.DLG.02 | P1, same | `m6/dialogue-readonly-proof/editor-all-release-06/report.json` verifies context, readonly and exact originating fields through actual typed editor queries. GP.COMBO.06 checks persisted locals and typed context. |
| GP.DLG.03 | P1, same | The `814c54bb` checker and `editor-all-release-06` prove contextual actions, event payloads, characters and expressions. The advanced stock Lua scenarios exercise real actions and outcomes. |
| GP.DLG.04 | P1, same | The `editor-all-release-06` report covers label completion, exact references and renames. The production Dialogue diagnostics and canonical conditions projects verify reachability and guards. |
| GP.DLG.05 | P1, same | The editor report covers authored text IDs and placeholders, typed character context and source-linked voice assets. GP.COMBO.07 checks locale fallback, text and arguments on both interpreters. |
| GP.DLG.06 | P1, same | GP.COMBO.06 verifies checked checkpoint recovery, fresh facts and retained locals. GP.COMBO.07 and the advanced stock replays verify locale refresh and no duplicate events. |
| GP.DLG.07 | P1, same | The installed `fd159a7e` replay covers unsaved prose, preview navigation, recovery and visibility. The separate authored Dialogue format gate and runtime scenarios preserve prose and live state. |
| GP.DLG.08 | P1, same | The `814c54bb` source-role proof uses checked interface data only and rejects malformed authored DSL explicitly. The module and transport confinement controls preserve the no-execution boundary. |
| GP.POOL.01 | P2, `object_pool.tua` | The `bdd5a81d` production checkpoint verifies actual factory return TypeIds, unannotated reset and disposal, invalid payloads and an imported provider edit. |
| GP.POOL.02 | P2, same | The [clean preview replay](#clean-apple-silicon-and-linux-preview) verifies the generated option schema's original field range, the two-edit constructor assist, LSP/API/MCP and a lexical shadow control. Applying the action to a mixed-suffix project checks and builds, and both stock interpreters produce the same lifecycle results. |
| GP.POOL.03 | P2, same | Actual CLI and graph prove the conservative unreleased-acquisition hint and known ECS cleanup. The candidate matches the frozen feature example and retains the hint for wrong world, component, pool, entity, object, or missing destruction. |
| GP.POOL.04 | P2, same | The installed Pool Explorer replay verifies authored actions and overlay refresh. The [Starfall checkpoint](#starfall-pool-ownership-parity-2026-12-11) exercises cleanup and distinct ownership; the stock runtime suite covers release and counts. |
| GP.READ.01 | P1, `readonly.tua` | The [Readonly host replay](#readonly-and-native-love-object-qualification) verifies the nested element type through an imported view and `ipairs`, including an actual installed hover. |
| GP.READ.02 | P1, same | The established ten-case runtime and type controls cover table mutators. The installed editor rejects both a nested write and a mutable parameter escape on an unsaved mixed-suffix consumer. |
| GP.READ.03 | P1, same | The stock replays read the owned alias's update through the same borrowed view on both supported interpreters. Earlier generic-wrapper and owned-identity controls remain linked in the Readonly checkpoint. |
| GP.READ.04 | P1, same | Explicit dynamic trust boundaries; dialogue/store reliance; shallow readonly not equivalent |

### Typed runtime and library contracts (plan §2)

| ID | Required inference and behavior (fixture in Features unless linked otherwise) |
| --- | --- |
| GP.LIB.01 | Vec2 factory, numeric fields, operators (including both operand directions), normalized/method results, fusion and inferred arithmetic; `vectors.tua` |
| GP.LIB.02 | Camera options, enum/follow modes, handles, zoom/rotation and conversions; `camera.tua` |
| GP.LIB.03 | Tween numeric values/easing names/fluent chains/groups/callbacks; `tweening.tua` |
| GP.LIB.04 | Rot procedural structures/map/path/FOV callbacks/generic choice/shuffle and deterministic seeded/named streams; `roguelike.tua` |
| GP.LIB.05 | Scene3D world/character/collider/camera/mesh/pose/material/particle/motion/query propagation, signed/nullable/multi-results and annotation types incl ScenePoint, SceneCapsuleContact, SceneMeshAsset, SceneMeshPose, SceneMeshVertex; real game replays |
| GP.LIB.06 | Object pools factory/payload/contextual ownership callbacks (GP.POOL.*) |
| GP.LIB.07 | The [default marker replay](#default-marker-and-independent-rollback) verifies imported BoundedQueue nullable pops, annotation-free callback payloads and overlay refresh. The CLI rejects nil and wrong payloads. Both stock VMs preserve `false` as the first queued value. |
| GP.LIB.08 | Shove viewport config/conversions and multiple results |
| GP.LIB.09 | PGM/authored-level raster/access/generated modules |
| GP.LIB.10 | Log typed scope/level/config/methods (`logging.tua`) |
| GP.LIB.11 | AudioDesign waveform/envelope/filter options and native LÖVE Source |
| GP.LIB.12 | ShaderScan typed shader handles, nullable lookup, preload/hot reload callbacks |
| GP.LIB.13 | Existing math/love.math helpers/colors/optional args (`game_math.tua`) |

### Compiler and runtime invariants (plan §3)

| ID | Acceptance |
| --- | --- |
| GP.RUN.01 | Implicit ECS/Tween/Camera/Scene3D/Rot/BehaviorTree and other module globals; no manual imports |
| GP.RUN.02 | Factories vec2/store/signal/spriteSheet/objectPool/stateMachine/input/audioSystem and asset helpers |
| GP.RUN.03 | Actual standard-Luau source with all ten helpers emits only referenced wrappers and runs on stock LÖVE (see checkpoint). All 52 canonical projects and their emitted target syntax passed on the local Linux replay of `fd95fb2e`. Repeat on final HEAD. |
| GP.RUN.04 | Reference/transitive helper inclusion only; ordinary Lua/LÖVE output no unused runtime |
| GP.RUN.05 | Disabled domains expose and inject no unavailable APIs |
| GP.RUN.06 | Project-compatible runtime replacements and explicit literal imports |
| GP.RUN.07 | Local/shadowed bindings not mistaken for builtins or special methods |
| GP.RUN.08 | Vec2 allocation-saving fusion/evaluation order/unknown operand fallback |
| GP.RUN.09 | Existing game math semantics when Luau native names/signatures differ |
| GP.RUN.10 | Generated glTF/FBX/OBJ, level, audio analysis and declaration modules from migrated producers. The [generated data replay](#generated-luacats-data-parity) verifies compact LuaCATS-typed data, original diagnostic ranges and valid emitted Lua. |
| GP.RUN.11 | LuaCATS emitted annotations and third-party declaration library prefix mappings |
| GP.RUN.12 | Plain Lua/LuaJIT passthrough, constructor/receiver/return/overload precision and authored navigation pass in the [LuaCATS module replay](#plain-lua-and-luacats-module-replay). Additional project-identity and declaration mappings remain covered by PROJ.08. |
| GP.RUN.13 | Erased deep readonly views (GP.READ.*) |
| GP.RUN.14 | Both source maps, generated Lua navigation, traceback/breakpoint/profiler origins |
| GP.RUN.15 | Lua5.1 output, LuaJIT and stock LÖVE, analyzer/VM not packaged |

### LÖVE typing and editor assistance (plan §4, P0)

| ID | Acceptance |
| --- | --- |
| GP.LOVE.01 | Generate definitions from authoritative catalog; inheritance, constructors, self, overloads, packs, docs, parameter names, enums |
| GP.LOVE.02 | [LÖVE callback replay](#love-callback-contract) verifies contextual lifecycle and keyboard types, exact `TL5006` ranges, the quick fix and a stock keyboard dispatch. Prior typed `love.conf` and `love.load` tests cover both argument lists, missing indices and real stock standalone and fused arguments. |
| GP.LOVE.03 | The [native object replay](#readonly-and-native-love-object-qualification) verifies Image and ImageData through an inferred two-result factory, alias and nested mixed-suffix re-export. Both compiler revisions yield the same dimensions in stock LÖVE. Actual installed hover and method diagnostics preserve the distinct objects. |
| GP.LOVE.04 | The installed `831003f4` replay verifies native asset completion, dimensions, exact source navigation, overlay diagnostics and recovery. See the [standard asset checkpoint](#m5-standard-asset-metadata-and-explicit-signal-schema-checkpoint) for shared metadata and the CLI/runtime proof. |
| GP.LOVE.05 | Actual LuaJIT/LÖVE target globals/signatures/availability/platform caveats, no Roblox assumptions |
| GP.LOVE.06 | Dynamic Lua interop and optional helpers |

### Native/editor tools (plan §5)

M4/M5/M7/M8: installed editor on both extensions, original source navigation,
unsaved freshness and runtime behavior; static vs sampled live state, nonblocking
background work, ordinary Lua editor workflows and single language/diagnostic owner.

| ID | Tool pairs (both required; automation and actual host) |
| --- | --- |
| GP.EDIT.01 | Installed ECS Explorer and stock Run/Restart/Stop with configured game arguments passed. Repeat the installed runtime regression after cutover. |
| GP.EDIT.02 | Signal graph/event nav; hot reload and mapped errors |
| GP.EDIT.03 | Module Explorer; source-mapped debugger |
| GP.EDIT.04 | Installed Object Pool Explorer and live stock Game Console passed. The console reported the authored `.luau` line from the exact generated Lua call-site map. |
| GP.EDIT.05 | State Machine Preview; Runtime Inspector with supported sampled state |
| GP.EDIT.06 | Behavior Tree Preview and unsaved refresh passed in the installed editor. The native Store fixture passed causal presentation, watched values, unsubscribe and mapped origins. Repeat after cutover. |
| GP.EDIT.07 | Sprite preview/animation/scrubbing; frame presentation timing |
| GP.EDIT.08 | Audio Workbench; CPU profiler/stack sample heatmaps |
| GP.EDIT.09 | Localization Explorer; native LÖVE test scenarios |
| GP.EDIT.10 | Installed Dialogue prose preview and shared source context passed the lifecycle controls. Installed Testing discovered the `.luau` and plain Lua specs and rendered mapped LuaCov coverage, including an uncovered `.tua` branch. Repeat after cutover. |
| GP.EDIT.11 | Installed Asset Explorer inventory, preview, source navigation and overlay diagnostics passed. All supported package targets launched in their qualified hosts, including Windows fused. Repeat on final HEAD. |
| GP.EDIT.12 | LÖVE API reference/shader help; generated Lua/source navigation/traceback |
| GP.EDIT.13 | Procedural previews/level authoring; reproducible asset gen/build/watch |

### Specialized diagnostics and fixes (plan §6)

Test existing rule origin/code/severity/suppression and safe migration, with
source-linked code actions, completion and navigation. Every row requires actual
correctness checks rather than matching diagnostic counts.

| ID | Required preserved diagnostic/validation contract |
| --- | --- |
| GP.DIAG.01 | ECS schema and callback negatives pass. The [domain diagnostics replay](#ecs-query-and-save-domain-diagnostics) restores empty query/system `TL5003`. The [component value replay](#ecs-component-value-diagnostics) restores `TL5002`, including undeclared fields on inline records and independent severity control. |
| GP.DIAG.02 | [Signal schema replay](#signal-schema-precedence-and-isolation) verifies typed payload rejection, bus isolation and explicit conflict `TL5005`. |
| GP.DIAG.03 | Conservative pool lifecycle/ECS transfer hints |
| GP.DIAG.04 | Asset path/format/source roots |
| GP.DIAG.05 | The [Sprite replay](#sprite-runtime-and-preview) covers frame, atlas and timing findings. The [configuration replay](#input-and-audio-replay) confirms `TL5004` on the exact unknown frame key. |
| GP.DIAG.06 | Stock LÖVE/glslang validation, invalid names/types, includes, desktop/GLES, and compiler-off policy passed in the [shader checkpoint](#stock-shader-operand-parity). Repeat on final artifacts. |
| GP.DIAG.07 | The Save checker keeps configuration and schema validation under `TL5011` and ordinary type errors under `TL1100`. The [domain diagnostics replay](#ecs-query-and-save-domain-diagnostics) verifies exact paths, ranges, suppression and refresh. |
| GP.DIAG.08 | Dialogue labels/reachability/context/contracts/conditions |
| GP.DIAG.09 | Localization catalogs/missing translations/placeholders |
| GP.DIAG.10 | The [Input replay](#input-and-audio-replay) matches the frozen compiler's `TL5008` for source, control name and range errors, and verifies source completion. |
| GP.DIAG.11 | State/event/transition validation |
| GP.DIAG.12 | The [Audio replay](#input-and-audio-replay) retains `TL5009` for configuration relationships. The Workbench verifies the current asset inventory, authored metadata and invalidation. |
| GP.DIAG.13 | The [LÖVE callback replay](#love-callback-contract) restores `TL5006` and its typo edit. The [method replay](#love-method-receiver-guidance) restores `TL4018` and the exact colon edit for imported LÖVE objects. The preview also restores `TL4076` callback order. Repeat on final HEAD. |
| GP.DIAG.14 | Qualified in preview. Native per-module LuaJIT shape and hot-loop guidance preserves checked types, severity, suppression and emitted Lua. CLI, retained LSP, API and MCP passed. Repeat on final HEAD. |
| GP.DIAG.15 | Qualified in preview. Checked `@nodiscard`/deprecation warnings, editor presentation and source edits work with ordinary Lua, typed code and LuaCATS signatures. Repeat on final HEAD. |
| GP.DIAG.16 | Unsupported target/runtime failures immune to nocheck/severity overrides |
| GP.DIAG.17 | The `67037de7` preview passed schema completion and hover but routed TOML diagnostics to Luau. `b4b37b48` passed the actual Core parser diagnostic, exact quick-fix edit and live correction in the LSP suite. Repeat on the final artifact. |

### Composition and cross-module gates (plan §7)

For each row, test direct calls, aliases/shadowing, nested exports, re-exports,
imports, inferred callbacks, invalid payloads, incomplete and unsaved editor
changes as applicable. Preserve intentionally dynamic boundaries without
widening previously precise cases. Use real migrated workflows, not mock APIs.

| ID | Combination and expected result |
| --- | --- |
| GP.COMBO.01 | Checked imported actor context through the ECS Brain component and Behavior Tree runner. Actual CLI and both stock Lua runtimes passed the actor and runner assertions. See the M5 Behavior Tree checkpoint. |
| GP.COMBO.02 | Checked ECS component ownership across acquisition and a same-world cleanup system. The canonical effect completed and released its objects on both stock interpreters, and invalid cleanup still reported TL5007. See the private qualification checkpoint. |
| GP.COMBO.03 | The unannotated ECS movement callback receives two nominal Vec2 fields. The current linked CLI preserved checked fused arithmetic, original source lines, a single runtime import and the exact result on Lua 5.1 and LuaJIT. |
| GP.COMBO.04 | Mixed-suffix Save and Store modules preserve the exact persisted schema inside the unannotated selector and update callbacks. Stock LÖVE reopens the flushed enum and numeric value. The CLI rejects an unknown field with the exact enclosing state. Installed VS Code follows an unsaved Save schema edit and restoration through both completion and diagnostics. |
| GP.COMBO.05 | An unannotated Store watcher emits checked state to an unannotated Signal listener through mixed-suffix modules. Installed completion and hover followed the unsaved provider edit. Both stock Lua interpreters passed the behavior assertions. |
| GP.COMBO.06 | The canonical checkpoint defines facts and locals with `Save.shape`, restores owned typed locals with fresh gameplay facts, and rejects an invalid choice before retry. Both stock interpreters passed. An unknown local was rejected against the exact inferred checkpoint record. |
| GP.COMBO.07 | The canonical localized dialogue retained text IDs, arguments, plural selection, locale fallback and no duplicate events after locale changes on both stock interpreters. A catalog placeholder mismatch reported the authored text ID and both placeholder sets. |
| GP.COMBO.08 | An inferred sprite player type carried its animation names into the unannotated ECS callback. A wrong animation was rejected. The stock LÖVE fixture selected and advanced the checked animation. |
| GP.COMBO.09 | A camera exported from another module retained numeric fields through a grouped, chained tween. Both preview and legacy produced identical stock LÖVE traces; invalid numeric values and easing names were rejected. |
| GP.COMBO.10 | Windward imports generated GLB geometry and an animated character. The imported model's `fitBox` retained its `SceneMeshPose` return through checking. The current compiler passed the original 5,700-frame stock LÖVE gameplay replay with the generated assets and animations. |
| GP.COMBO.11 | The canonical Shove Scene3D project retained typed viewport and picking contracts and passed the formatted build and actual stock graphical replay. See the M6 replay evidence. |
| GP.COMBO.12 | Actual pipeline-generated GLSL kept exact uniform types and source origins. Read-only queries left the importer untouched. Explicit regeneration reported the old payload mismatch, and the corrected archive launched in stock LÖVE. |

### Additional priority and retirement gate (plan §§8–10)

| ID | Gate |
| --- | --- |
| GP.GATE.01 | M1 P0 early upstream inference slice includes ECS, Signals, LÖVE, modules, LuaCATS, shaders; test heterogeneous list-to-callback and bidirectional cross-file graph rather than assume generics suffice |
| GP.GATE.02 | M2–M5 upstream syntax/type/narrowing/generic/pack/structural/navigation authority; accurate generated ordinary declarations plus minimal specialized domain projection, no independent general solver |
| GP.GATE.03 | M4–M7 one resolved snapshot/binding/index for CLI/LSP/API/domain; non-executing source analysis including type functions; correct precision/IDE responsiveness/low-friction workflows |
| GP.GATE.04 | M8 remove legacy only after each GP row has baseline/candidate type precision, negative tests, runtime where relevant and actual editor-host proof; no any/casts/mandatory annotations or weakened definition substitutes |

## Supplemental extension strategy (M1-EXT)

The user clarified the architecture after the original M1 probes. Preserve
all completed evidence, baseline and branch. This supersedes any suggestion
that Tua must force every existing domain into handwritten generic signatures.
The preferred layers are upstream Luau (general language), generated host
and library definitions, trusted Tua-specific type/checking extensions and
specialized projections, and Tua game-specific integration/diagnostics/tools.
Use the smallest mechanism preserving precision in real checking and IDE
queries. Do not use arbitrary project plug-ins or user-defined type functions.

| ID | Status | Prerequisites / required evidence / open action |
| --- | --- | --- |
| M1-EXT-01 | passed (bounded feasibility) | Actual pinned native `ecs_magic.hpp` hook attached to resolved ECS component/world function types, infer specializes payload TypeId in arena-owned tagged handle metadata without fabricated runtime property; late typeCheck uses upstream subtype test for add; alias + re-export + shadow + dynamic unknown (not any) and real upstream checking/member completion pass `verify_magic.py`, session dylib. `refine` inspected; ordinary nil narrowing uses upstream, no invented predicate. Static shared CLI/LSP projection path verified; native magic standalone controls `m1/deps/adapter-build/session-magic.json` SHA `ee4a2881b2b9e4ca5093246aff2ad4a0819c87341239182e337ae49fc9ff9756` pass |
| M1-EXT-02 | passed (bounded feasibility) | Native magic single component get/add/remove/reader passes real upstream types and negatives across reexports. Trusted bounded `domains/projection.hpp` extracts original schema facts, local/imported alias schemas, distinct same-name handles, exact reader guard-return wrapper and projects standard types before solver (no authored annotation). `verify_native.py` actual combined C ABI PASS, report SHA `25f6a67e05236bd099456f718d4a09f76f126436723db44e0ea28e82783fa1db`. Original general nil-first return difference still present; attempted general upstream patch rejected (5624/5626 tests pass, two regressions; unmodified 5626/5626). Do not ship broad solver patch; bounded domain-specific proof; actual shared CLI/LSP tests `m1/lowering/native-domains-core-01/native-domain-report.json` SHA `87203e1d85f4d0726c47536a93d33db4287310f05e6a65b1c01454ee4da68069` pass |
| M1-EXT-03 | passed (bounded feasibility) | Same native projection report verifies distinct ordered (including reverse) query/system callback params, actual upstream member types/completions, wrong-field negatives, source-mapped original binding spans, cross-module handles. Native `infer` is late; early expected context needs generated specialized signature or narrow upstream hook. Actual shared CLI/LSP exact facts and contextual completions pass in native-domains-core-01 report. Narrow early native hook (`scripts/luau-migration/contextual_hook/README.md`) adds optional RTTI-cast interface on trusted MagicFunction and one dispatch call before callback constraints. Actual native system/query and Store watchers, alias/re-export, reverse order, parameter bodies/field completions, late upstream subtype negatives; retained overlay checks only state/facade/main, no projection/rebuild; report SHA `e59470c10baad9f1262623bd6df6e717dacb747754b082a41619b5d427ef2394`. Same exact pinned upstream unit suite before/after 4481/4481 tests, 29347 assertions, no regressions. Upstream binding/navigation and literal key completion gaps remain M4/M5 |
| M1-EXT-04 | passed (bounded feasibility) | Same native projection result: separate same-name buses, cross-module/alias/reexport identity, literal emitter→listener, typed declaration/listener→emit, conflict and wrong payload negative, unsaved payload edit changes listener reason string→boolean and original-source error. Actual shared CLI/LSP exact facts, contextual completions, unsaved overlay edit and restore pass in native-domains-core-01 report. Nonliteral emitter negative control currently fails: method-produced dead payload is unknown and listener rejected (`m1/lowering/native-domains-04/nonliteral-emitter-limit.json` SHA `2a21e34738788057c99139b58b6b7065a10111b5fb916f94c26c9b056ef4da5b`); not a permitted approximation. Subsequent nonliteral capture (`scripts/luau-migration/domains/nonliteral/README.md`) fixes this selected case without a second checker: original emitter lexical site exports trusted analysis-only `typeof` alias, synthetic type-only dependency supplies actual inferred type to listener context; 10 revisions pass including removing method return annotation, bool→number overlay (validate 1, only emitter+listener checked, no rebuild), reverse explicit Player schema/wrong payload, conflict, exact original spans, no synthetic value use or disk edit. Report `m1/lowering/nonliteral-capture-04/capture-report.json` SHA `b0d7c63565be8732e748ee02aec8befb7b5a9fc4edd54c3d79d82e7f8a0a51f1`. Caller-supplied resolved sites, one acyclic establishing emitter are explicit limits of this research. Production needs independent source-aware domain graph/SCC and multiple-emitter handling; no runtime synthetic require emitted |
| M1-EXT-05 | passed (bounded feasibility) | `domain_catalog/derived/verify.py` native adapter report `m1/domain-catalog/derived/report.json`, SHA `7ff96e5cca01b753f8ed2a02532c43131233d4e47ef48809730d26fe342a2133`, six negatives, 10 whole-projection calls median 20.405ms. Real upstream state shape across nested reexports, keyed score/paused watcher callback params and fields, typed state-machine config methods and callbacks, exact source map, overlay change and shadow. Generic keyof/index and overload-only expected callback context failed; bounded source projection works in research. Recheck with incrementally filtered native library passed, report `m1/domain-catalog-recheck/derived/report.json` SHA `0d540d27f430dc0dce60c5ec742e987398978316d5e2c7fc354397867ce0dc24`. Multi-phase prototype not approved for full project double analysis. New early native hook precisely contextualizes Store watchers on actual generic state TypeIds without projection, including method alias and re-export; same e59470… report and one-frontend incremental evidence in EXT-03. State-machine projection still needs production incremental integration |
| M1-EXT-06 | passed (bounded feasibility) | `domain_catalog/verify.py` native adapter report `m1/domain-catalog/report.json`, SHA `f420a5548f64596cb0eb58d2bade32db3a186469c05f39cfb6328b40512d8921`, 12 negative cases, 20 calls median 5.073ms. Generated real LÖVE catalog inheritance/overloads/return packs, contextual nilable love.update callback and original params, actual GLSL file/include/inline types and source spans, LuaCATS Feel from source to actual runtime identity, stock framework LuaJIT unchanged runtime. Recheck with incrementally filtered native library and actual stock LuaJIT passed, `m1/domain-catalog-recheck/report.json` SHA `532013b4ca9e6565714ba448a0af90be45c9848ceb025614c9d07392a52a0aca`. Dynamic names/dimension/array validation and broader catalog/positions retain required coverage; production shared projection path pending |
| M1-EXT-07 | passed (bounded feasibility) | [Architecture comparison under qualification](luau-migration-architecture.md): inspected exact pinned `MagicFunction`, `ConstraintSolver` / `FunctionCheckConstraint` order, TypeChecker2 and `attachMagicFunction`, full RobloxLuauExt and platform headers/implementation, sourcemap arena hooks. Native magic and source-backed early type context workable; narrow optional earlier native context hook qualified on exact pin, no MagicFunction layout/ABI alteration, no ordinary solver rule changes, tests unchanged; see contextual_hook README for pin/build and platform obligations. C ABI/worker and upstream LSP reuse comparison; no mandatory TuaPlatform or upgrade. Final first production architecture selected in decision, based on actual incremental/context evidence; full integration M2–M8 |
| M1-EXT-08 | passed (bounded feasibility) | New persistent native session retains one Frontend, validation by exact bytes, dirty dependency propagation. Actual native ECS magic session test: 3 cold checks, warm 0 checked/validated, edit one component validated 1 and checked 3 dependent modules without rebuild, stale lower revision rejected, pre-cancel and restore correct. Projection cached for unchanged inputs; changed inputs still bounded full fixture-domain scan, not acceptable final incrementality. Static shared-core session build and actual shared CLI/LSP controls passed. Focused Rust unit tests (Unicode source columns, VFS/session reuse, cancellation and restoration) 2/2 passed, `m1/core-slice/session-core-unit.log`. Matched ordinary/domain upstream control PASS for 6640 samples (4 fixtures × 2 engines), `m1/performance/matched-final/summary.json` SHA `2d4fc11a89673bdaf17a6312bb64b0fa1798a8174815152a20cb0a2bff66faca`; measured p95 and limitations (`scripts/luau-migration/performance/README.md`). Warm 0 validation/dirty/check/rebuild/projection, 5/5 actual in-flight cancels per run, 99 retained through 100-module import churn. Adapter warm p95 ordinary .156ms, ECS .635ms, Signals .263ms, ordinary100 .548ms (control .061/.229/.183/.282ms), peak RSS 37.17/38.25/37.34/64.88MiB. Domain changes still invalidate generated definitions, all tested edits recompute fixture-domain scan in that original measured binary. Subsequent conservative domain-connected cache: native library SHA `85cbd7abd4c19b6b2ec4dd1180e31a6e6e4e485dcf0fcadfa15a633e2e80e2b5`, `m1/deps/incremental-build/projection-cache.json` SHA `aeb1b0af3a574f855a0973ea0e19bddcf3ba795e29ca1bf0778d46dcf3099841`; ordinary disconnected edits validate 1/check 0/recompute false, preserve updated bytes and reconnect on new import. Native contract/magic/domain tests and shared actual CLI/LSP rebuild pass, `domains-core/native-domain-report.json` SHA `364f38f9b812da5f0774366224317fbb4135099c3d5d04069461602f83d893f9`. Relevant connected scans still need finer invalidation. Ten-minute low-duty resource-only matched ECS soak: `m1/performance/ecs-soak-nonquiet/summary.json` SHA `8f0af37c6cdeab7682fa85ed3c5f356b747d3fcdc68e2cb3ce0e1edfd2b543a9`, 120 alternating edits/600.496s candidate, 120/600.515s control, 3 retained throughout; peak RSS 36.766→37.297MiB candidate (+.531), 36.438→36.938 control (+.500). Every edit actual precision, every warm zero checks; both edit rebuilds 120/120; high-water only, nonquiet, not a production leak/UI proof. Not frozen baseline or actual editor qualification. Final host performance budgets unchanged |
| M1-EXT-09 | passed (bounded feasibility) | All new gates and evidence-linked outcomes recorded here and in the conditional-go ADR. Every original compatibility/game-domain row remains required for M2–M8. No unqualified production go |

### Integration guardrails (extension strategy §§2–7)

| ID | Status | Required proof |
| --- | --- | --- |
| EXT.01 | qualified in preview | The full generated catalog and LuaCATS controls in M2's `project-mode-expanded.json` verify upstream checking, generics and packs. The exact native startup callback contract and all 52 project builds were repeated on the preview. |
| EXT.02 | qualified in checked slices | Native ECS, Store, Signals, asset and pool controls use the resolved function identity. The actual pool graph replay distinguishes shadowed or different world, entity, pool and component bindings. Domain-specific gates still track dynamic and explicit import cases. |
| EXT.03 | qualified in checked slices | Early expected types are consumed in the real upstream solver before callback bodies. The installed preview verifies heterogeneous ECS members and imported Store-to-Signal callbacks. Store-to-Save additionally verifies an unannotated selector in the installed editor after a provider edit. |
| EXT.04 | qualified in retained preview | The ten-minute resource replay preserved checked types and fresh diagnostics through 120 overlays and 12 module churn cycles. The native module hook refreshes only checked modules, and warm requests retain the owning Frontend. The matched timing gate still applies on the final candidate. |
| EXT.05 | qualified in preview | `scripts/luau-migration/analyzer/v2-contract.md` defines the versioned serialized request/result and cancellation handles. Actual C ABI, Rust session, and CLI/LSP/API/MCP checks share the pinned native lifetime. The hooks operate on trusted checked definitions and do not execute project code. |
| EXT.06 | qualified in named preview slices | The production projection guards rejected overlaps and split UTF-8 edits. The exact release checked an unannotated Signal callback and preserved authored hover, diagnostic, navigation, rename and formatter locations through an overlay. The two stock interpreters returned the expected result with one runtime helper import. See the latest projection replay and earlier LuaCATS and Dialogue checks. |
| EXT.07 | installed preview verified | CLI, LSP, API and MCP consume Core diagnostics. Installed previews refreshed on unsaved input with exact source links, and sampled runtime/inspector state was verified separately on stock LÖVE. Final timing and post-retirement repetition remain required. |
| EXT.08 | qualified in preview | Refer to the architecture decision and `scripts/luau-migration/analyzer/pins.json`. The adapter uses the M1 native pin and built-in extension points, with exact reviewed patches. No arbitrary project plug-in executes. |
| EXT.09 | qualified in preview | The exact current native archives were linked to the same 88 upstream test objects as the unmodified pin. Both passed all 4,481 cases and 29,347 assertions. Pins and patch purposes are in the analyzer README. Repeat on the final artifact. |
| EXT.10 | qualified in preview | Current native adapter completed 6,640 matched analyzer samples against the unmodified pin. The staged preview passed the unchanged frozen-Tua budgets for all three games, both representative sizes, and visible editor timing. See the measured checkpoint and repeat on the final artifact. |

Go requires actual hard contextual-inference and bidirectional project-domain
proof in normal upstream analysis, alongside all original M1 requirements.
A native late return-type hook or a handcrafted completion list alone is not
success. The GP gates and M7/M8 retirement criteria remain mandatory.

### Risk closure

Track these independently: each is open until the linked rows are qualified.
They are potential risks, not observed failures.

| ID | Risk | Closure rows |
| --- | --- | --- |
| R.01 | Incorrect builtin/module environment | M1.02, SEM.08, PROJ.06, TARGET.08–13 |
| R.02 | Missing reliable provenance/comments | M1.03, EMIT.03–04 |
| R.03 | Native build/packaging/license complexity | M1.01, M1.08, HOST.01–04, REL.01 |
| R.04 | Parser/lowering/formatter grammar lag | M1.03, M1.06, FMT.01–02, TEST.01 |
| R.05 | Two permanent semantic authorities | SEM.01–04, REL.03–04 |
| R.06 | Mixed require duplicate identity | PROJ.06–07, EMIT.06 |
| R.07 | Type-only dependency side effects/cycles | M1.04, MIG.05 |
| R.08 | Analysis execution of user type functions | M1.07, SEM.06–07 |
| R.09 | Implicit legacy reinterpretation | PROJ.02, REL.02 |
| R.10 | Stale generators/caches/ownership | PROJ.04–05, PROJ.10, EMIT.05–06 |
| R.11 | LuaCATS precision loss | PROJ.08, EMIT.04 |
| R.12 | Subtle LuaJIT behavior differences | TARGET.01–15, TEST.01, MIG.09 |
| R.13 | Editor staleness or responsiveness | IDE.01–09, TEST.06 |
| R.14 | Class/default migration regressions | MIG.02–04, MIG.07–09 |
| R.15 | Non-grammar formatting regressions | M1.06, FMT.01–02, REL.04 |
| R.16 | Duplicate catalog/drift | SEM.08, DOC.03, TEST.07 |
| R.17 | Package leaks or unsupported platforms | HOST.01–04, GAME.01–05, REL.01/05 |
| R.18 | Scope/schedule vs real qualification | M1.08 (bounded spike, no artificial go), M7/M8 gates |

## Commit and evidence log

- Actual installed release06 macOS ARM64 VSIX graph host (archive SHA
  `68acaaa97cdd13acb16b795a1fc2ef7825d3cb7a8c6f03273e28a9eebac449d8`);
  `m7/adopted-installed-graphs-release06-02.log` SHA
  `306d2aff6ae0e5295765b55f40f9a7915fe2526ebaa8b1f5138cebdf7da393e9`.
  Real installed extension ECS/ObjectPool Explorer DOM, imported component
  and pool source actions, unsaved cleanup removes TL5007 and rendered
  insight, disk unchanged. Also .tua/.luau completion, ECS context,
  mixed-suffix definition, dependency overlay diagnostics and formatting.
  Corrected test selected Pools mode rather than the intentionally
  different default Insights Source action. Functional graphical proof,
  not a performance or all-platform qualification.

- M2 shared diagnostic/target policy and scoped Busted native facts `1e3dcd38` (unsigned, requested identity).

- M5 integrated Signal `94bceee1`, Save `48f5abe6`, Signal evidence `a25017c2`; M4 cross-module references `a6fc7cd7` (unsigned, requested identity).

- M5 required-operands and Save proof `b68dea4c`; bounded Signal retained contract proof `c186250d`; M4 lexical references/rename `a6b05cc6` (unsigned, requested identity).

- M4 upstream definition/type-definition/signature `7eadd436`; in-place LSP ownership `f6fa3777` (unsigned).
- M5 exact ordered contextual patch/harness `bdd5a81d` (unsigned).
- M3 actual adopted build pipeline `eb1091d4` (unsigned).

- M3 optional LuaCATS annotation source projection `f4aa3da9` (unsigned).
- M2 generated ordinary game catalogs and resolved native Tween hook `374488f9` (unsigned).
- M4 adopted API/MCP shared native first route `b3623ad1` (unsigned).

- M4 actual standard per-project LSP opt-in route `8a1b94ff` (unsigned, early email spelling recorded above).
- M3 shared pinned standard Luau formatter `d2382aa2`, target aliases `40ed4697`, raw-string CR `8fab78ba` (unsigned).
- M2 measured native module definitions and native recovery `c956cca4` (unsigned, requested identity).

- M3 canonical host operation composition `04c75355`, string-escape runtime fix `ff561e93` (unsigned, requested identity).
- M3 exact Rust renderer and debugger maps `f375a261` (unsigned, requested identity).
- M3 pinned native lowering extraction `a6d2a980` (unsigned, requested identity).
- M2 explicit adopted project model and real native check `a951c0cd` (unsigned, requested identity).

- Native interface/source override/diagnostic identity commit `cebdff82` (unsigned, requested identity).
- Stock target capability evidence commit `2dbda805` (unsigned, requested identity).
- Native LÖVE checked variadic/primitive host extension commit `4a1b9f68` (unsigned, requested identity).
- M2 Rust owned revisioned semantic delta boundary commit `d4846c74` (unsigned, requested identity).
- M2 pinned native context/domain/transaction integration commit `5fa5a922` (unsigned, requested identity).
- M1 conditional architecture decision/no-execution correction commit `290db5fb` (unsigned, requested identity).

- Nonliteral cross-module Signal capture experiment `be333b56` (unsigned, requested identity).
- Narrow native early-context hook research commit `9abfe1e6` (unsigned, requested identity). Zero-context patch in committed file re-applies byte-identically to original tested isolated sources.
- Conservative domain-connected cache research commit `7600258b` (unsigned, requested identity).
- Matched upstream performance research commit `2fc73284` (unsigned, requested identity).
- Host catalog, shader and keyed state research commit `65fc42c2` (unsigned, requested identity).
- Shared native analysis and domain research commit `a6052731` (unsigned, requested identity), actual retained Frontend and shared-core CLI/LSP tests.

- Lowering and formatter/provenance research commit `dde65ffc3423f624e8c3361a6bbe0d334cbc14fb` (unsigned, requested identity).
- Supplemental extension strategy commit `7adcb8bd9df7ee591333e1575fe4d52f7c854324` (unsigned, requested identity), plan SHA `cb97be9f9964a97d91fd2dab89d2c8242c99cae584107edfd7ab4401d02325f8`.
- Frozen inventory and host evidence commit `223657e11c827eff69562b24a0801bcc94573402` (unsigned, requested identity); baseline inventory complete, remaining baseline timings and broad tests tracked.
- Supplemental plan and ledger commit `194064bba51aac64a8b3737eee1af203205d5238` (unsigned, requested author/committer), adds explicit game-domain parity and branch steering. Supplied plan SHA `0c5c4061dc3b070109d428f6498266295d226342dc00bf47fd9049ddc86d16c0`.
- Initial ledger slice: record baseline, open gates, dependency candidates,
  and acceptance IDs. No production changes. Commit is identified by its
  `M0` subject, `0bde50fc181a1e96fc07a83df57c91ab914f7384` (unsigned, requested author and committer).

### Resumable domain qualification checkpoint (final06 and native07)

- The actual release06 Dialogue editor verifier passes full LSP/API/MCP,
  including precise registry field and character origins, incomplete-document
  link recovery, wrong-kind registry rejection, authored placeholder navigation,
  rich/voice/I18n references and rename, mock preview, and unsaved overlays.
  Committed in e5c50730. Evidence
  m6/dialogue-readonly-proof/editor-all-release-06/report.json SHA
  1ffec9afef6109e61b31086699655fb59188757372e6e53924ab63b4d45768a9.
- Readonly erased stock readers, generic forwarding, nested imported views and
  mutable-owner identity pass the actual final06 CLI's 10 stock PUC Lua 5.1 /
  LÖVE-linked LuaJIT fmt/check/build/runtime cases. Report
  m6/readonly-proof/generic-wrapper-cli-release-06/report.json SHA
  dc097a7087f99a820e34246ae2c901b75d25582a135c092ce6161851925dcf3d.
  The final exact readonly Subtyping pin remains the tested marker-specific
  correction in af970c40; no additional ordinary solver patch was introduced.
- Authored output-only Lua diagnostics use actual canonical dependency reachability
  (6cc4b668); disconnected malformed/unsupported source-backed interfaces remain
  admitted for ownership/module graph identity but not invented native types
  (bd08cad1). Actual direct/transitive invalid imports diagnose original EOF
  source, preserve last-good output, and recover unsaved API overlays; existing
  output authored module, watch, LSP, collision and stock runtime controls
  pass. Evidence m4/authored-output-rejected-release-05b/report.json SHA
  59615e26b5e33c0558a34f7b7681f6404a7300cd65049e10391683625d21e148.
  Remaining distinction: global strict native target-preflight still validates
  syntactically compatible admitted Lua; disconnected output-only Lua using a
  target-unavailable API needs explicit preflight scope qualification.
- All 13 migrated Core Dialogue integration tests (actions, conditions including
  identified-event overlay, context, events, expressions, reveal and rich) run
  the actual retained project analysis/emitter, never legacy Tua compilation of
  migrated source, and pass the original runtime oracles on the host Lua 5.4,
  PUC 5.1 and stock LÖVE-linked LuaJIT 2.1.1700008891. Commit 26064686;
  per-suite logs m7/dialogue-core-release-06/. The ignored test-only launcher
  m7/domain-runtime-hosts/luajit supports the suite's -e, stdin, -v and file
  run modes using the measured linked library (not a standalone LuaJIT CLI).
- The actual final06 CLI dialogue_contracts regression run found one remaining
  scalar argument-map hole, 4/5 tests pass. The pinned ordinary contextual
  dictionary call accepted an actual nested empty table in the scalar map.
  The new trusted resolved Dialogue.NewPlayer leaf check (07a968fe) validates
  actual checked map values against the existing resolved DialogueArguments
  value TypeId; ordinary arity, key and options checks remain active. Native
  isolated positive0/negative8, lexical shadow/aliases/imports and all four
  constructor variants, existing native controls unchanged; actual formatted
  fixtures pass. The frozen legacy checker rejects explicitly nil scalar
  entries, preserved here. Actual **native07** v2 registry/scalar overlay
  confirms 0/8 diagnostics, only the dirty consumer checked, warm no checks:
  m7/dialogue-args-native/adapter-final-07.json SHA
  24685cf4c6f73b3995cd5890ce2e2d00b9681bcd68277876f3cade6f23e10c9f.
  Rebuilt exact native07 separately from the still-running final06 test archive:
  m7/native07/static, shared adapter SHA
  2ce63cd3d3d0b1ae91b0693eada694c64a80385fdd577b25864d26b36fb7e313,
  build log m7/final-native-07-dialogue.log SHA
  139c33b941e3b67f3852651088ef428993b81ad0e99fb9baadfb85f3ffc3e990.
  Combined final CLI link and the actual previously failing dialogue_contracts
  all-five rerun remain required before considering this additional gate closed.
  Explicit authored raw localization catalog format gate committed 592b7c85;
  the prior fixture's actual explicit Lua fmt --check passed.
- No M7/M8 cutover or legacy retirement claim: current overall broad test,
  representative responsiveness and final distribution/installed-host gates
  must be reconciled against the exact final linked artifact. The final06
  broad run had outstanding host/shader and scalar regression failures; do
  not treat the passing domain subsets as a passing broad gate.

#### Exact linked native07 domain requalification

The subsequent combined release07 uses the native07 static archive and
the retained COW/editor-response performance changes. Immutable binary:
m7/release07-binary/tua SHA
587db0796b7306728678dc17f22610eadecc38f8e67cad36c8c3e3ad0c0683bf.
The previously pending scalar-argument CLI contract gate now passes all
five migrated tests on that exact binary and the stock linked LuaJIT host;
the assertions require actual upstream TL1100 type mismatch and read-only
diagnostics, not obsolete legacy wording. Evidence
m7/dialogue-final-release-07/cli-dialogue-contracts.log SHA
afb48372dabdc0ac50a56a7022ae42a01fffe99dbcb9070e4ccfb09e60a10f84.
The same immutable artifact reruns the full DSL LSP/API/MCP verifier
(editor/report.json SHA c256485223fbcabb978fd50334494a8515be0db65a26cdb642878d9cf21d9da3),
authored-output strict malformed/import/overlay/watch/ownership gate
(output/report.json SHA cd6e7325d489ef8b8d980bbc3ed841696664af9d664df315cd482fbcd121be7f),
and all ten Readonly PUC5.1/LuaJIT CLI/runtime/format cases
(readonly/report.json SHA dc097a7087f99a820e34246ae2c901b75d25582a135c092ce6161851925dcf3d)
under m7/dialogue-final-release-07/. All pass, including unsaved overlay
freshness with the new retained VFS implementation. The linked final06
workspace's dedicated authored-output regression also passed. These domain
gates do not certify the remaining representative performance, host-wide
test and final installed distribution/retirement gates.

### M7 retained editor and real-host performance checkpoint (2026-12-11)

This checkpoint records measured evidence only. It does **not** mark M7 or
M8 complete, and does not retire the legacy routes. Paths below are relative
to the intentionally ignored `internal/luau-migration-evidence/` directory.

- `7b04d284`: exact ordered inlay deduplication (201/2001 hints over 12
  varied ranges, zero fresh checked modules); native discovery median
  100-module .941→.625ms, 1000-module 45.814→6.630ms.
  `m7/entry-retention-draft/inlay-final.json`, SHA-256
  `3d7f88c24932f800cd9fea825c5681a40b5eb851c327268a7a21468f66a2dff3`.
- `70272481`: generated precise read-only Scene3D world/particle-field
  input contracts, actionable disabled `[scene3d]` diagnostic, lexical
  shadow control, migrated structural-polymorphism tests. Actual linked
  native CLI integration tests all three passed (including installed
  stock LÖVE depth readbacks and exact negative argument diagnostics),
  `m7/copied-fixture-tests-release06.log`. The original standalone
  actual runtime controls passed both the stock linked LuaJIT and Lua5.4.
- `338c85dc`: actual installed host exposed unnamed upstream member
  hover despite correct types; attach exact authored upstream AST member
  selection, not a reconstructed semantic name. Native re-export,
  shadow, UTF-8 and warm/navigation controls:
  `m7/hover-selection-native-06.json`, SHA
  `5e137c2fd7199adc6fc233a6b58d0cc4986688e2b9a54a39c234c6416b9fa146`.
  Actual stdio hover label and UTF-16 range:
  `m7/hover-label-transport-release06.json`, SHA
  `844ac4abf6f52c3fd30bad31503b18fb4c077ccf4e5b8030cd349c3867e63e44`.
- `41098b7d`: exact already-published ordinary native completion
  presentation memo (32 entries/~1MiB; explicit independent health
  counters; no new semantic facts), 5ms native diagnostic coalescing
  through the same cancellable worker with revision/version publication
  gates, actual offline visible-editor harness. Four linked focused LSP
  tests passed: `m7/cache-coalesce-hover-focused-06.log`. Actual memo
  repeated and varied cursor/eviction/dependency/source/trigger controls
  passed using release06:
  `m7/completion-memo-release06/report.json`, SHA
  `0484533f7174e88df974198b4320493b41b89ede68a9fe9d2674c47e3d105274`.
- Actual installed offline VS Code 1.142.0 discovery: baseline 20+20
  visible widget samples, p95 completion 117.197ms / hover 15.801ms
  (`m7/visible-legacy-sandbox-ready-discovery02/report.json`, SHA
  `7dafd400d96b31c4cb8eeeb801e8589cc4992cb267d8e110ad003da25fafedd5`).
  Candidate pre-label release05b actual hover widget contained type but
  not the authored member; retained failure and screenshot in
  `m7/visible-adopted-release05b-discovery/` (report SHA
  `f7c93b2455f495aa61af046f1b8d921a8c856649e5817ff5a90e8d20e74bcc12`).
  Corrected actual release06 built into staged extension, same host
  and network isolation: 20+20 visible samples, p95 115.328ms/14.415ms
  (-1.59%/-8.78%), same expected member token, source restored. Report
  `m7/visible-adopted-release06-discovery/report.json`, SHA
  `28d6c11c1e0af90ba2a448343570d726826c17a39852e0c024c8e19846105061`.
  Both are explicitly **discovery**, not final quiet visible timing.
- Actual release06 binary SHA
  `d3565a3b66ac1e48aea3ab79b1b1cecace4ddfab418e49c9ded0ec3f293f0bff`.
  **600.163s retained LSP resource-only soak passed**: 120 alternating
  cross-module Signal payload edits and unique invalid overlays, 12
  actual unsaved-module churn cycles, exactly 3 retained modules,
  79.641MiB initial / 84.922MiB peak, first/last12 medians 80.750 /
  84.875MiB (+4.125), zero failures or stale facts. Actual warm metrics
  required zero validation/checked modules on every cycle; no legacy
  semantic engine usage. `m7/retained-editor-final-release06/report.json`
  SHA `1d72eb3ce96e41d9e6b1c21a5b7cb862b6940a60cbb7f7007c699eefee52b6a4`.
  This is resource-only (concurrent qualification), not a latency result.
- Full release06 **nonquiet discovery** matched frozen real-game
  workload (5 fresh servers/CLI processes, 20 warm queries and unique
  diagnostic overlays), no workload failures. Every warm completion,
  hover and diagnostics p95 within frozen +5% M0 budget; CLI check and
  uncached build medians improve strongly. Cached CLI build median
  failed in all three projects (Salvage 96.913→122.677ms, Relay
  106.415→146.946ms, Windward 109.578→150.306ms).
  `m7/real-games-discovery-release06/report.json`, SHA
  `44a8ab6a160e7030d95182848715d53b5fcb832cba362399793519e4bbe2d53d`.
  Exact executable SHA-256 software cost identified, not a cache
  correctness exemption.
- `1ad55227`: full-byte executable fingerprints use actual platform
  CommonCrypto streaming SHA-256 on macOS arm64, preserving portable
  SHA-256 elsewhere; no mtime or cached-digest shortcut. Exact isolated
  Rust 11 boundary vectors and actual compiler-byte digest passed,
  `m7/cache-hash/rust-exact-proof.json`, SHA
  `7f1e220fa861942bc9a20eba34f9e24d49b4d908a27be0adacfb43a9fb6e9710`.
  Actual linked release07 cache-hit medians 32.764/55.655/56.238ms
  respectively; all sixteen original cache integration tests plus
  structured exact executable hash passed
  (`m7/cache-hash/linked-integration-release07.log`,
  `m7/cache-hash/cli-release07/report.json`).
- `a80d1d4d`: immutable Arc-backed VFS disk/open maps and source bytes
  preserve independent worker overlays and source versions; isolated
  exact VFS tests 21/21
  (`m7/cow-vfs/tests.log`, SHA
  `c40fbdeb398559e7c56ad4b6590e500ba37d3a956575d108049e3c3b17edef3c`).
  Single indexed authored-line pass for native byte→UTF-16 inlays,
  actual Unicode+CRLF control passed
  (`m7/cow-vfs/inlay-release07/report.json`).
  Nonquiet representative 1000 inlay warm p95 37.75→12.07ms, both
  representative workloads actually passed native health/dependency/
  contention/inline controls with zero stale results
  (`m7/representative-profile-discovery06.json`,
  `m7/representative-profile-discovery07.json`), but ordinary repeated
  definition p95 still over frozen budget (.82ms vs .27ms for 100;
  8.20ms vs 2.26ms for 1000). Do not qualify final performance on these
  shortened discovery workloads.
- Release07 immutable artifact
  `m7/release07-binary/tua`, SHA
  `587db0796b7306728678dc17f22610eadecc38f8e67cad36c8c3e3ad0c0683bf`,
  linked to `m7/native07/static`; final Dialogue native scalar-argument
  fix and source/runtime proofs recorded in the adjacent domain
  checkpoint. A narrow, separately bounded exact ordinary-definition
  presentation memo is being qualified against this same native07
  archive (not domain-specialized navigation, null/omitted locations or
  new source revisions). Final release08 build log
  `m7/final-release-08.log`; **pending** actual linked tests and measured
  quiet gates. The older broad `make-verify-ci-06.log` run includes
  known host shader/timeouts and earlier domain-negative failures; any
  mixed-artifact continuation is not a final qualification.
- Resume required: after exact final linked verifier and no concurrent
  native/Rust/tests/renderers, run full matched representative
  100/1000, frozen real-game protocol+CLI, same-host offline visible
  baseline/candidate and retained resource soak using
  `scripts/luau-migration/performance/README.md`. Preserve all raw
  unsuccessful/over-budget samples and report stable budgets unchanged.
  Do not use protocol results as visible-editor timing or claim M8
  retirement from these discovery/resource gates alone.

#### Exact release08 domain requalification and remaining broad gates

The final ordinary-definition coordinator memo change does not replace domain
cursor facts. Repeated all domain controls against immutable
m7/release08-binary/tua SHA
1d1d28ef70e8af5c1c4957a394b6531d22b5d5dbee013560e2d13ce098e0e819:
CLI Dialogue contract tests 5/5 PASS (cli-dialogue-contracts.log SHA
663b2e50cc0f66809842b282d643e522af43ef7d0f5b0475cab0cc1b2b3eda79);
actual DSL LSP/API/MCP overlay/navigation PASS (editor/report.json SHA
45f7c43a7a18f871f4816cdf5a6f3a256fc7e2e0f2de770479d1b9ee72f3df71);
authored-output malformed/direct/transitive/API/watch/collision ownership PASS
(output/report.json SHA
9542c3145bca470beb8d3ad2dde45a2a75ac3070e8a7d04ca658698b7fe642b6);
Readonly all ten actual stock PUC5.1/LuaJIT CLI+runtime+fmt PASS
(readonly/report.json SHA
dc097a7087f99a820e34246ae2c901b75d25582a135c092ce6161851925dcf3d),
under m7/dialogue-final-release-08/. Exact native07 shared ABI remains unchanged.

The earlier whole-workspace make verify/ci run is **not** qualified: the
final06 run in m7/make-verify-ci-06.log had shader mock/host tool failures,
the subsequently fixed scalar-map CLI regression, and a failing all-targets
clippy gate. Do not waive the failures or claim the latest source/artifact
has a passing broad gate. Core clippy at that run reported ten issues:
a moved Dialogue doc comment, the cached Dialogue type complexity, host
analysis and type-import boundary too-many-arguments, unnecessary lazy
bool.then in file rename, filter_map bool.then in require completion,
nested TypeImports conditional and needless signal-slot reference in
session.rs, cached VFS snapshot type complexity, and nested init-path
guard in module_path_index.rs. A narrow **unapplied/uncompiled** mechanical
patch for eight of these (avoiding general semantic changes and lint
suppression) is kept at m7/domain-stage/core-clippy-mechanical.patch SHA
b198878effd625b5c4931496304681648482ed836487b86c8c27260e75aad797;
its patch context check alone passed. The two request-boundary signatures
still need a small typed options/request refactor or justified narrow
lint policy. CLI/LSP all-target lint remained unqualified after Core
failed. Re-run exact broad tests, lint, host and performance gates
after any final source correction before M8 retirement.

#### Exact release08 retained-editor and matched workloads

All following paths are relative to the ignored migration evidence directory.
The measured executable is immutable `m7/release08-binary/tua`, SHA-256
`1d1d28ef70e8af5c1c4957a394b6531d22b5d5dbee013560e2d13ce098e0e819`,
linked to `m7/native07/static`. Do not substitute the mutable
`target/release/tua` (an older broad verification process also used it).
The last presentation change `02703d6c` admits only fully qualified
ordinary native authored definitions into a separate bounded exact
revision/context/settings coordinator cache; domain/omitted/null locations
never enter it. The actual protocol verifier
`m7/native-presentation-memo-release08/report.json` (SHA-256
`ec3120c0b4d522242ac9325e1df62afcbad5dedf4b2ae96ce67357ae23a91582`)
passes repeated and varied real cursor, bounded eviction, alternate
trigger, imported/source edit and moved-definition tests. Repeated
completion p95 .167ms, varied 40 real misses .277ms, repeated definition
.086ms and varied definition .177ms in discovery; no secondary semantic
engine, no omitted/stale responses counted as successes.

**Functional requalification.** Exact linked feature Core 2354 passed/1
ignored (`m7/final-core-tests-08-compact.log` SHA
`a9f123664bb45fba91c9c6b6bd5e41bc06cda3680c39bddb0b586c9dcd94d860`),
LSP 576/576 (`m7/final-lsp-tests-08.log` SHA
`21723342fd9285447db374e36a8d5448df1cef9785f021c46fe62a770429519f`),
CLI library 115 passed/2 existing optional-host ignored
(`m7/final-cli-lib-tests-08-compact.log` SHA
`21a39479d360f3495c48a2f9c02f9276a54161107e897581e1af1df31e39cbce`).
CLI integration 176/176 (explicit immutable release08 test override,
serial actual host, `m7/final-cli-integration-08-serial.log` SHA
`691cc17d413521bbe87742d161ff71e7057ea978082735ed3c1d2ea4ff65f952`);
all 15 additional CLI integration suites passed
(`m7/final-cli-other-integration-08/report.json` SHA
`c8ff112c32ab3c7c1fda4e35df976eb746bf047a2e3896fb3eaf8ea50fe531ea`),
plus 16 earlier exact release07 cache tests and final08 Dialogue 5/5 as
recorded above. The six old shader unit failures and four old CLI host
failures from final06 were rerun serially outside the restrictive host
startup sandbox and passed, with original assertions
(`m7/shader-host-serial-release08.log` SHA
`6fc4a23ac8b5fa901cf009af4d015ab5c6f36d16215ec7423dc37704992fe2e2`).
These are focused real-artifact requalifications, not a passing new
whole-workspace `make ci-check`. Rustfmt all-check and the Node perf
harness tests 7/7 passed. All 52 canonical project directories checked
and formatted using the exact final08 executable; their emitted Lua
passed real stock target syntax (PUC 5.1.5 / LÖVE-linked LuaJIT
2.1.1700008891), no fixture failures
(`m7/canonical-final-08/report.json` SHA
`a0ee52fda76c0379db20f7820a525271d917ffd5b67c11607392b8f4b1a15394`).
This syntax gate supplements, not replaces, previously recorded exact
stock runtime/game-replay oracles.

**Long-lived resource gate.** First final08 soak encountered host disk
exhaustion after 44 cycles (retained failed report/log). Reclaimed only
obsolete migration-created incremental-build outputs, preserved source,
artifacts and raw evidence. Actual full retry **600.186s, 120 cycles,
12 unsaved module churn cycles** passed: alternating cross-module Signal
overlay facts and unique diagnostic overlays, exact authored types,
zero stale results/failures, native health requiring zero validation
and fresh checked modules on each warm query, exactly 3 retained modules.
Initial 78.188 MiB, peak 83.969 MiB, first/last twelve median RSS
81.156/83.906 MiB (growth 2.75 MiB). Resource-only, not quiet latency:
`m7/retained-editor-final-release08-retry/report.json` SHA
`f756092b4d4d4adae493cb6dd91462d56b2120e9ba2d101f6803200ec30cbc2c`.

**Full-count matched discovery, NOT quiet qualification.** A pre-existing
unrelated stock LÖVE renderer, PID 89045, PPID 1, started 02:39 in a
separate detached Scene3D worktree, was still using approximately 74–80%
of a CPU after all migration builds/tests/soaks were complete. Recorded
host snapshots `m7/quiet-release08-processes-before.txt`,
`m7/real-games08-renderer-active-host.txt` and
`m7/visible08-renderer-active-retry-host-before.txt`. Do not kill,
pause or modify that unrelated work without explicit permission.
Consequently the following full-count comparisons are discovery only
even where all numerical budgets pass:

- Representative 100/1000 modules: original 5 cold, 20 warm, 20
  contention, burst 32, unchanged 100-module source; 1000-module
  standard Luau local-scope equivalent uses 14 additional scope
  delimiters, unchanged 999 dependency edges. Zero workload/stale
  failures, exact native closure health, no legacy solver. Both
  absolute and every frozen M0 +5% bound pass. Report
  `m7/representative-final08-renderer-active.json` SHA
  `9e78ec01e10c7f503106bb9149223fb957eed82575effa86f6a3fa3dde520d0b`,
  comparison `m7/representative-comparison08-renderer-active.json` SHA
  `c1569092857d5caa03cc0d584282f8a88ce21fe863589161dc66c5f6db52f3d5`.

| p95 ms (M0 → final08 discovery) | 100 | 1000 |
| --- | ---: | ---: |
| Warm completion | .457 → .064 | 10.420 → .098 |
| Warm hover | 1.589 → .698 | 38.685 → 7.681 |
| Warm definition | .271 → .048 | 2.259 → .071 |
| Warm inlay | 1.297 → 1.154 | 27.686 → 10.749 |
| Diagnostics | 24.057 → 12.685 | 5802.371 → 227.596 |

Candidate contention p95 8.938/189.662ms, peak RSS 94.22/303.84MiB.
Inline nonempty 20/20 small and 0/20 large matches the frozen baseline
large inline control; this does not establish large inline suggestion
quality.

- Frozen Salvage Yard / Relay Room / Windward Run real games: all
  original repetitions (5 fresh servers/CLI runs, 20 warm and unique
  diagnostic overlays), no failures, every +5% budget passes.
  `m7/real-games-final08-renderer-active/report.json` SHA
  `ef85697cb2dfdae4c143b8ddfa0c96449d1d1845b7d806ddb04925102a24d56d`;
  explicitly discovery-only, budgetStatus within-budget.

| ms (M0 → final08 discovery) | Salvage | Relay | Windward |
| --- | ---: | ---: | ---: |
| Cached build median | 96.913 → 34.739 | 106.415 → 53.561 | 109.578 → 51.229 |
| Check median | 5723.5 → 123.29 | 12159.839 → 762.615 | 8232.074 → 740.761 |
| Uncached build median | 5597.318 → 208.896 | 14400.576 → 624.091 | 9389.466 → 489.469 |
| Warm completion p95 | .205 → .123 | .565 → .110 | .203 → .094 |
| Warm hover p95 | 16.407 → .221 | .878 → .437 | .497 → .267 |
| Diagnostics p95 | 3817.835 → 22.283 | 5620.435 → 27.151 | 4197.151 → 31.188 |

Candidate peak RSS 91.06/158.80/153.58MiB. All health, actual member and
diagnostic-overlay assertions passed. No budget weakened.

**Actual graphical VS Code still unqualified.** Two fresh paired original
20+20 offline runs on VS Code 1.142.0, same M0 Windward visible member
anchor and network policy: legacy both passed (completion/hover p95
119.388/14.581 and 117.570/14.972ms), final08 both timed out waiting for
the third suggestion-widget trigger (one measured sample, after one
warmup; no hover samples). Raw failures/screenshots retained
`m7/visible-{legacy,adopted}-final08-renderer-active{,-retry}/`.
First candidate report SHA
`7935ca8b0d252306d289a5cf095c367c40197cb7a7622e9386dc4ce22c323d23`;
retry SHA
`0165022eb7483e64bf3270095af3e8af2f8e27cd611661d4e1078eb4f3abd77c`.
Actual unwrapped test-only completion-provider timing confirms all
five requests return promptly, and a diagnostic-only extension trace
records all five correct `create` lists (complete, not cancelled),
including .395ms on the failed third widget invocation
(`m7/visible-completion-detail08/trace.jsonl`, SHA
`b4a670f2672fe1a57c45f09fd5932e26a869857d82b0e0fb31a927269493009a`).
A separate instrumented child-stdio diagnostic produced 20+20 correct
visible samples (p95 114.728/14.300ms), but client cancellation/retrigger
bursts and instrumentation make it a diagnostic only, NOT a timing pass
(`m7/visible-diagnostic08/report/report.json`, SHA
`64dc791e491e0424a9c210fb9b7f36d4b10bd1962b7dd97ab8ea2e45a35ba661`).
Extra actual diagnostic/inlay/symbol readiness and fresh focus/cursor
reset experiments did not resolve the uninstrumented failure
(`m7/visible-ready-diagnostic/`, `m7/visible-cycle-diagnostic/`).
To distinguish a new final08 regression from the current host behavior,
reran the previously passing release06 with the same unmodified suite:
same third-trigger timeout, one measured sample
(`m7/visible-release06-current-host-control/report.json` SHA
`81b3211b25042dcfe94da6ee34eb4bd073cdb2912e9d4a7c79d3e33b3b3b0203`).
Correct provider semantics and prior actual release06 passing discovery
do not qualify final visible latency. Do not add sleeps to production,
discard failed samples, or replace the visible gate by protocol timing.
Reproduce and resolve the widget issue on a genuinely quiet host, with
the original anchor, full samples and cold/warm semantics preserved.

**Local final08 artifacts (not published).** Reused exact stage06 extension
JS (SHA-256 `f5e808cfb46f418119970f7de34f4e800c0c876b5050c853ab4df7cf70b07cd5`)
and replaced bundled server with immutable release08. Actual native archive
and macOS ARM64 VSIX packaged locally with pinned dependency notices,
formatter sources and checksums under `m7/preview-arm64-08/dist/`.
Archive SHA `0272f73ad7a0dc01a542e7a5b098ee95c7c3572e33d4b86f7096195aa6e3be44`;
VSIX SHA `207f93a6fd366421a19bfadf3e48bf040c7e98a79556056b871786d049768353`.
Actual zip integrity and extracted standalone/VSIX native mixed-suffix
and legacy init/fmt/check/build/LSP smoke passed
(`m7/preview-arm64-08/smoke.log`). No changes to real user installation,
no push, tag or publication.
Actual final08 packaged VSIX installed in disposable offline local VS Code
1.142.0 profile and passed mixed suffix completion, contextual ECS,
definition, unsaved diagnostics and format, real imported ECS/pool DOM
render, exact authored source-navigation actions and unsaved object-pool
lifecycle refresh without modifying disk.
`m7/adopted-installed-graphs-release08.log` SHA
`f9004c576f66cde51faa9fa99440340c26c8a47f0a9c9feaf4703a6b245026c7`.
This is an actual installed functional host test, not a visible timing pass.

**Resume gates remain open.** The retained resource and exact local
functional/packaged tests and all discovery numerical protocol/CLI budgets
are qualified as described. Final M7/M8 still requires genuine quiet matched
representative/real-game and visible widget checks; final broad clippy and
full verification after any correction; remaining architecture and
output-preflight scope reconciliation; native/release/editor/runtime
qualification on every supported platform; and only then legacy-engine
retirement. Keep explicit marker/legacy rollback intact until those gates
pass. The previously started unrelated renderer is untouched; its owner
must stop it, or explicitly authorize temporary pausing/restoration, to
attest quiet conditions on this host. No final cutover or retirement claim.

### Defensive source qualification and final local gate resume

The bounded source pipeline campaign identified a genuine fatal-parser
recovery regression: the pinned parser can report a fatal syntax/resource
limit without an AST, and the adapter previously assumed a recovered
tree. The fix `3a5505bc` retains the exact upstream diagnostic, reports
no invented require/symbol/member facts, blocks checking a missing tree
even in recovery mode, then accepts the repaired snapshot. Actual
native09 regression report SHA
`bd78dbf9d9321468341e4f59ac6af623f2773a4dcbf851b5b133daf41d8f1c0c`.
A further source-text discrepancy exposed the upstream zero-byte
sentinel: typed source is UTF-8 text, and raw zero bytes must not silently
truncate the analyzed module while remaining in emitted source. Shared
native scan/preflight/lowering/test discovery rejects those bytes at the
authored range, while normal escaped zero string values remain valid.
Commit `e51b198e`, actual native10 recovery/target/source-text report
`m7/recovery-target-native-10.json` SHA
`20ed3737055706a4f7f719632489993471d8a20ecafdafce1893c50848705151`.
Narrow layout parser end-of-stream correction and fail-closed formatting/
Lua 5.1 output validation `b7c9a5de`; actual vendor regression passed
`m7/full-moon-recovery-test-10.log`. No alternate Luau semantic engine.

Local fuzz target ports exercise standard Luau native syntax, formatting,
source-backed lowering and the same stock Lua 5.1 output validator, pinned
config parsing, and retained native query transport. Existing original
seeds preserved; local coverage-only (no ASan) 60-second config and
protocol campaigns passed 119828 and 10512 executions on native09
(`m7/fuzz-native-06/{project_config,protocol_and_paths}-native09.log`).
Source campaign initially failed and corrective regression evidence is
retained. Stock Lua and Luau source also accept ordinary ASCII vertical
tab and form-feed separators; the narrow shared layout/output parser
correction `d839606c` round-trips these separators in Lua 5.1, Luau and
the transition dialect (actual `m7/full-moon-whitespace-test-11.log`).
The source campaign now distinguishes pure operation-plan extraction
from the final checked output gate; rejected output must return explicit
diagnostics and remains un-emittable. Final native11 campaigns and full
broad verification are underway. Do not mistake compilation or a previously passing subset
for an all-gate pass.

User explicitly authorized reversible temporary pause/resumption of the
identified separate renderer for quiet evidence; it exited independently
before any signal was sent. User also separately authorized temporary
pause/resumption of the exact identified VS Code C++ tooling process.
Verify identity, no other process, trap restoration, verify resume, and
do not pause during unrelated work. No remote publication or dispatch.

### Exact local release11 evidence

- Immutable candidate at `m7/preview-arm64-11/extension/bin/tua`, SHA
  `7d7613a394f7446a6f75bb47cb3b7cfcfee7070806e80a6239bd56f35f2b1ef8`;
  built offline locked (`m7/final-release-11.log`). The packaged extension
  JS is unchanged from release08 (`f5e808cfb46f418119970f7de34f4e800c0c876b5050c853ab4df7cf70b07cd5`).
- All three local 61-second coverage-only native boundary campaigns pass:
  source pipeline 18431 executions; configuration 114470; retained query
  and transport 16498. Logs in `m7/fuzz-native-06/` named `*-native11.log`;
  SHA respectively `3d0c4dfcdb756560401a8629fbb3391480d7c1f70c30367d528fc335c84e1bad`,
  `72fc6e09529e87c7749e0fda03f56b352cd56ed47f2db481d9451fd3a4d74c18`,
  `4ec3d4e25094d2899d5346bad0952c88764df691f2859900abe8b8481c101979`.
  CI retains both transition and adopted sanitizer campaigns (`93fa6fbe`),
  not claimed executed here. Only the generated local fuzz compilation
  cache was reclaimed; campaign logs, corpora and regression evidence remain.
- All 52 clean canonical projects, 971 emitted/copied Lua files, 0
  failures: actual format/check/build/second format and both applicable
  stock target syntax validators. `m7/canonical-final-11/report.json` SHA
  `77c76d488165c3ef89808a2dcd3e66edc2333d71a11157afb186e484b58b7d66`.
- Local native archive SHA `e2d666f1ad7beb3f585ebd030622aed459f0fa0902fcb4c7fcbc0b0b7d5688e7`,
  VSIX SHA `101c264cadf9d9766326ac4733f01358f4489574d674289a6d66c0640d7c7d04`,
  exact extracted native and legacy smoke passed; archive, VSIX, notices,
  checksums, link inventory and smoke logs at `m7/preview-arm64-11/`.
- Actual disposable installed VSIX passed mixed-suffix completion,
  contextual ECS, definitions, overlays, formatting, source-owned graph
  previews and lifecycle update. `m7/adopted-installed-graphs-release11.log`
  SHA `ccf71493733cbf357adee330a9d3a1616bdba9288d4467e0cc937212f7ed41d2`.
  Actual stock LÖVE runtime, package, inspector/profiler sample and source
  origins passed (58 frames, 15 samples). `m7/adopted-runtime-host-release11.log`
  SHA `c1fb8aea5eb0729a3261ae782c67d1d85f38d0be6a75b0c9b9878050395767f6`.
- Native workspace `cargo clippy --workspace --all-targets` with warnings
  denied, locked/offline and the adopted feature passed. Mechanical
  lint corrections `95035c9d`; exact `m7/clippy-native-11c.log`.
  Final broad test and quiet matched comparison pending. No
  release/default switch or legacy deletion. Other native hosts remain
  unavailable from this workspace.

#### Release11 matched discovery and quiet-lane disposition

The original renderer stopped naturally before the authorized pause window;
PID 89045 was absent on revalidation, so it was never signaled. The owner
also explicitly authorized temporary pausing/resuming the identified VS Code
C++ tools process only. Revalidated PID 6226, parent 4817, Wed Dec 9
13:03:04 2026 start, exact `ms-vscode.cpptools-1.35.6-darwin-arm64/bin/cpptools`
executable and working directory. The old renderer remained absent.
Prepared a trapped pause/continue runner that checks identity and restores
on exit/signals, but did **not** execute it: after all migration builds,
tests and GUI tasks stopped, unrelated system `mediaanalysisd` PID 1062
remained at 132.8–173.8% CPU for twelve readings over two minutes. No quiet
attestation was possible. The user-authorized C++ tools process was sleeping
at the initial check and later briefly active. No user or system process was
paused, resumed, terminated or modified for this nonquiet discovery.

Ran the full original workloads exactly once on linked source revision
`95035c9d05c6c1bb2f2cf46cbf5fde94bfc8fe48`, using immutable staged binary
`m7/preview-arm64-11/extension/bin/tua` SHA
`7d7613a394f7446a6f75bb47cb3b7cfcfee7070806e80a6239bd56f35f2b1ef8`;
same staged extension JS SHA
`f5e808cfb46f418119970f7de34f4e800c0c876b5050c853ab4df7cf70b07cd5`.
All raw observations are under `m7/final-release11-system-load-discovery/`
(including artifact digests, exact protocol reports, exit codes, visible
screenshots, failures and actual process snapshots). The starting and ending
OS load snapshots (SHA `6e9e85c2e763ef1a30b5c9be4be93098184d9c33ef02f065e131fd5cfcca1d57`
and `478b9bd13cc8ef6b84195e5a29bd8fd2151335e2c4c5cb535a3ec73533d0b183`)
show system mediaanalysis 162.7% and 138.0% respectively; it also measured
149.6% after representative and 160.6% after real games. The C++ tools
process transiently reached 99.7% after real games. These actual conditions
are **discovery only**, not quiet qualification.

Original representative 100/1000 workload (5 cold, 20 warm, 20 contention,
burst 32) returned exit 0 for correctness/absolute gates, no validation
failures, no stale results. Frozen +5% comparator returned exit 2: small
warm inlay p95 **1.5035ms vs 1.296833ms (+15.94%, over budget)**; every other
frozen metric and the complete 1000-module project within budget. Do not
discard this miss or claim full representative performance pass.

| p95 ms (M0 → release11 nonquiet discovery) | 100 | 1000 |
| --- | ---: | ---: |
| Warm completion | .457 → .086 | 10.420 → .150 |
| Warm hover | 1.589 → .908 | 38.685 → 9.216 |
| Warm definition | .271 → .085 | 2.259 → .099 |
| Warm inlay | 1.297 → **1.504** | 27.686 → 11.732 |
| Diagnostics | 24.057 → 13.786 | 5802.371 → 246.488 |

Contention p95 9.927/211.691ms, peak RSS 96.422/296.359 MiB. Exact reports
`representative.json` SHA
`c6915daedd8ecc7b7d8041b1338297b36a911d0fa5d8f9f0f748a43756ebf7b2`
and `representative-comparison.json` SHA
`47b85cda7bbe279db2d7e8e7bed2397dd281dada76fa69702dd55317993994b2`.

All three frozen real-game protocol/CLI workloads passed all numerical
budgets, actual expected completion/diagnostic checks and full counts
(5 cold/CLI, 20 warm/unique overlays); no failures, exit 0.
`real-games/report.json` SHA
`4b1d6d853255057f23486a00c34c7538881e5cfb3de321c5230377f3dd94c1a4`.

| ms (M0 → release11 nonquiet discovery) | Salvage | Relay | Windward |
| --- | ---: | ---: | ---: |
| Cached build median | 96.913 → 34.523 | 106.415 → 51.137 | 109.578 → 52.324 |
| Check median | 5723.5 → 128.399 | 12159.839 → 815.620 | 8232.074 → 782.905 |
| Uncached build median | 5597.318 → 209.007 | 14400.576 → 625.644 | 9389.466 → 493.457 |
| Warm completion p95 | .205 → .130 | .565 → .142 | .203 → .070 |
| Warm hover p95 | 16.407 → .252 | .878 → .359 | .497 → .475 |
| Diagnostics p95 | 3817.835 → 20.394 | 5620.435 → 25.821 | 4197.151 → 29.654 |

Candidate peak RSS 90.469/162.453/151.500 MiB. Numerical discovery only.

The original same-host, loopback-only VS Code 1.142.0 visible benchmark
ran fresh M0 baseline and exact release11 candidate, full unchanged widget
workload. Legacy passed 20+20 samples, p95 completion 926.265ms and hover
36.517ms (`visible-legacy/report.json` SHA
`084a9ac47876d0ec225d8feb4726b3fa6288f4bd04301f3f67ac3e5471ae76ac`).
Adopted timed out on the same third suggestion-widget trigger after one
warmup and one successful measured sample (105.373ms), zero hover samples;
exit 1, comparison unqualified
(`visible-adopted/report.json` SHA
`fa0912e786b73331e5e3d030c569484fa976d80d6c65f5a2dfb190b72361ddb7`).
No rerun, relaxed assertion, timing instrumentation or selective sample
discard. Prior exact release06/08 diagnostic work documents the same host
failure with valid uncancelled completion results. The release11 functional
installed-host test above remains distinct from the failed visible timing
gate. Quiet tests remain required on a genuinely quiet host; the small
warm inlay budget miss and visible-widget failure must be resolved and
requalified, not waived. M7/M8 still open; no legacy retirement or default
cutover.
### Broad local verification and resumed regression work

The release11 native workspace suite completed **3,315 passing tests across
35 Rust targets, zero failures and three ignored**. This includes 176 CLI
integration, 2,354 core and 576 LSP tests, with actual stock LÖVE enabled,
the exact staged CLI, and the stock-LÖVE-linked LuaJIT test launcher.
`make verify` passed its constituents. Combined `make -k verify ci-check`
returned 2 on four independent CI targets; do not mark aggregate CI green.
Exact log `m7/make-verify-ci-11.log` SHA
`0f1e7fdc55b8184b9387bc5956daa76404e5775eadaa206c6c5516df54809e6f`.
Cached dependency audit returned success with warnings; not a new fetch.

- Arena checkpoint 08's auxiliary profiling reference outside the normal
  source root still contained a legacy default parameter. Converted it in
  `013d20b6` without changing nil versus false behavior. All eight
  checkpoints passed clean copies and emitted runtime tests; actual reference
  and candidate checked/formatted/built separately and matched 3,600 mixed
  steps on **each** stock PUC Lua 5.1 and LÖVE-linked LuaJIT.
  `m7/arena-tutorials-check-11b/qualification.json` SHA
  `131f2b6685baa0171b5b4731d33cbd7944ee136174783789bdae1128f6c145ff`,
  `m7/arena-reference-differential-11b.log` SHA
  `bfc0e02300792d98a92c9f048b49fa1ca5ad21689693b8a62a319921ac5858a2`.
- Existing example profile smoke assumed comment-only edits always trigger
  a fresh diagnostics push, unresolved generated inputs were available in
  clean copies, and arbitrary textual matches were renameable. Retained
  coalescing and native semantic accuracy; actual profiler now supplies
  generated asset inputs outside timing with explicit scoped CLI `check`,
  profiles true changed diagnostics and authored binding targets, and handles
  both typed suffixes. Commit `dbfd82aa`. All 22 actual example profiles
  pass (`m7/profile-examples-smoke-11e.json`, SHA
  `71c59159ce29bb39d5f1521fe39bfd8f696d5e1a59eeffdf42db6094cdf859a4`),
  independent mixed-suffix, rename and two fresh edits pass
  (`m7/profile-mixed-suffix-11e.log`). These smoke changes do not replace or
  relax the frozen matched/visible performance gates.
- Both transition inline-evaluation smoke targets passed after restoring
  shared AssetIndex availability in the non-native build. Exact
  `m7/inline-legacy-smoke-11c.log`, SHA
  `7bf2e6ae06c941bcf0e113a8e3a06195fbe2c5f465a6d015dd350bdf52dd68f9`.
  This is transition coverage, not evidence that adopted opt-in project/
  statistical inline corpus has been replaced.
- Remaining output-only stock-target distinction: narrow native12
  feasibility separates deferred stock runtime capabilities of disconnected
  raw output utilities from global hard preflight. Native retained entry
  switch, compile legality and non-execution controls passed, exact
  `m7/recovery-target-native-12.json` SHA
  `2f1754da262b1f296aacc87119bc5f8e9cd3c4ac4b300003f4f789546ccd5184`.
  Actual CLI/API/LSP/watch/build integration passed `0f1b8212`; the
  direct/transitive target rejection applies under nocheck and emit-on-error.
  Unsaved repair/restoration, exact source diagnostic, case-varied reserved
  path negatives and last-good output all passed (`m7/authored-output-release12b/report.json`,
  SHA `0100ce317887eba1192fc5b5b2db30464ad1816f4066c40f2ba49b4779564708`). Reserved
  bundled runtime replacement paths are never eligible, so existing unowned
  old runtime overrides that fail target validation are not silently ignored.
- Native release12b archive+VSIX local smoke and exact 52-project, 971-file
  format/check/build and stock syntax requalification passed. Canonical
  report `m7/canonical-final-12b/report.json` SHA
  `ecd37f4a0e9ee055454b46998afa2cbf79d94ca84ccb17b4e16717d066f3b763`.
  Binary SHA `a988307a67ac1a31dd8b49955de4a413f5138fd2bfc17adda61e82be64376d49`,
  archive `154ffe99253d434308cad5cc9fab56a0dc55e2fcada385920565cc395a461b82`,
  VSIX `d60221b8711fbe7d701a0d2e6c8d781d37feb92cbc3037d2aa8b3a93c5f78c1d`
  at `m7/preview-arm64-12b/`. Native all-target Clippy (warnings denied)
  passed `m7/clippy-native-12b.log`. Legacy-only workspace check and all nine
  source-map tests passed (`m7/{check-legacy,source-map-legacy}-12b.log`);
  rollback build and optional offline test flags committed `9474dd79`.
- Actual offline GUI gallery reproduced a real adopted Module Graph
  error after a specialized exported sprite sheet (`m7/gallery-release12b/`).
  Workspace, State Machine and Sprite rendered; Module Graph reported an
  invalid location. Exact standard source/stock host fixture reproduced in
  native LSP with and without an active config projection: copied host
  property coordinates are not valid authored ranges in the sprite module.
  Retain the actual TypeId/member names, omit only unqualified source
  locations. Native13 source/range correction `62d63965`: actual ordinary
  and config-projected specialized sprite exports, imported/re-exported
  member types, original exact authored navigation and API/MCP/LSP overlay
  controls all pass. `m7/module-graph-release13/report.json` SHA
  `7668dd97c886ddc231d4aca5cf5dfee1a7d08f783412db54d3bf3617c9c4a048`.
- Gallery caught a second fixture-only incompatibility: its old injected
  `t.window.visible` is not a stock LÖVE configuration field in the pinned
  host contract. Keep stock window configuration and change only the
  disposable save identity. Exact offline GUI capture now passes all five
  surfaces including a real stock LÖVE-backed live inspector. Visually
  reviewed PNGs and verified manifest committed `876195e4`;
  `m7/gallery-release13-verified/capture.json` SHA
  `e1e19b4794faf4958598f90ac76b1b11d5cb7c418f1b548b3163806070ff2015`.
  The earlier failed captures and their diagnostic evidence are preserved.
- Final local macOS ARM64 release13 preview with refreshed gallery is at
  `m7/preview-arm64-13-verified/`. Exact binary SHA
  `694ef44e66ab5ac8e37e76b651d0280368ddb4843521a6b90a27694e56bd3d0e`;
  archive `6f70305ebe4cde805974c9c19ec52b47e3c3f1ce224f604f15775b772d522262`,
  VSIX `4db138191ebd191650b61f7878bc2e02cc93ba5f5e3537591af586391d62d2b5`.
  Exact extracted smoke passed with its original timeouts on unchanged
  retry; first extracted `--version` timed out on the loaded host and is
  retained separately. Exact packaged installation passed mixed suffixes,
  contextual ECS, authored graph navigation, formatting and overlay refresh
  (`m7/adopted-installed-graphs-release13.log`, SHA
  `38d6708a9f77fec20302477dd5f25b03ae8a6f4d97b184cc72ebac848c3ab3ac`).
  Real stock LÖVE runtime with package launch and mapped inspector/profiler
  origin passes (53 frames, 15 samples; `m7/adopted-runtime-host-release13.log`
  SHA `d5349c310c7371dc87a4453ace2bfe450b7ed7eb726019e65780590b9a376227`).
  All 52 clean canonical projects passed again (`m7/canonical-final-13/report.json`,
  SHA `b6b98f3bbd6d32c90e4643670efd63632d0e8e70eb5a4143e10ef762bef2f06e`).
  Exact full Rust replay passed 3,315 tests across 35 targets, with three
  ignored and no failures, and Clippy passed with warnings denied. Both
  bundled-runtime suites passed 14/14 on PUC Lua 5.1 and stock-LÖVE-linked
  LuaJIT (`m7/runtime-{puc51,luajit}-release13.log`). Combined local
  `make -k verify ci-check` returned **0** on the corrected staged
  candidate: 329 extension tests, Features LSP smoke, all eight Arena
  chapters, docs, offline model checks, profiler smoke and the other
  declared gates passed, `m7/make-verify-ci-13.log` SHA
  `a379e3a1afebd1ba40ec5160e651bbc2be053d4afd993148f3f6b9875b108118`.
  Cached audit warnings are retained, not evidence of a fresh advisory
  fetch. This normal local CI smoke is not quiet comparative or full
  cross-platform release qualification.
- GAME.04 local web package assembly: explicitly acquired the documented
  [2dengine LÖVE 11.5 player](https://github.com/2dengine/love.js) from
  exact public revision `87c5645cfb7b70a0b58e9ab0d656e0fb4c0960d7`,
  archive SHA `c7ecffba0e482c42bcb3a558ce4b2b80b936986d1ffe8b1372013c2ed9f8994c`.
  Exact release13 formatted, checked and built an annotation-free mixed
  `.tua`/`.luau` ECS fixture; two actual packages were byte-identical
  (`m7/web-player-11.5/package-1.sha256`, SHA
  `1931015d8cf61a01ae9aaaeb0f2241ad77dd2a0d77edde6472211c2e10170df7`).
  The `.love` contained only emitted Lua and runtime assets, no typed source,
  analyzer or debug maps. This is assembly, not browser playback. A cached
  disposable Chromium with loopback-only networking could not initialize
  its browser sandbox on this host (`m7/web-player-11.5/browser-{run,host}.log`).
  Do not weaken sandboxing or relaunch Chromium in this migration session.
  No installation, real browser profile, credential helper or Keychain
  access was requested, and the local test server was stopped. Actual web
  playback is still a gate; no user approval for Chrome is needed.

**Release13 cutover status.** Quiet-host numerical and visible qualification
remained open at this checkpoint. The release11 visible timeout and inlay
miss required retesting with the frozen workload. Local release17 evidence
below records that retest. Linux, Windows, and Intel macOS native artifact
qualification and browser playback remain open.

### Starfall pool ownership parity (2026-12-11)

- The retained native pool graph now associates a same-block append with a
  reverse loop that releases and removes the same indexed entry. A full
  `ipairs` drain followed by a field reset also qualifies. The same checked
  pool and lexical collection binding are required throughout. Different
  pool instances remain distinct even when their item types match.
- Canonical Starfall reproduces TL5007 with release13 and checks all six
  files without that warning using the updated compiler. Starfall's authored
  source and runtime behavior are unchanged. Native overlay cases compare
  the diagnostic and Explorer span and assert retained graph reuse.
  Missing, conditional, wrong-index, shadowed and foreign-pool cleanup,
  unmatched writes/removals, and duplicate handoffs still warn.
- The integrated classifier, CLI check, LSP Explorer and overlay, shared
  formatter, and emitted Lua runtime checks passed on PUC Lua 5.1 and
  stock-LÖVE-linked LuaJIT. Evidence is
  `m7/collection-ownership-integrated14/report.json`, SHA
  `0b1c9705bb8619eb95a256dcce3c7f2241c45b00d02ffe819d97a3752bb8d983`.
  Documentation and feature mapping checks passed.
- All 52 canonical projects passed format, check, build, and the relevant
  stock target syntax checks on 971 emitted Lua files
  (`m7/canonical-final-14/report.json`, SHA
  `d13f66098040abdcdfd047abb8ba5e96bcd4c28c5ac624b8bdfaf2eeb36c31f1`).

### Exact inlay response reuse (2026-12-11)

- The LSP coordinator now reuses a clean native inlay response at the same
  project revision, open-document generation and version, policy, and range.
  Changes to imported source or policy invalidate it. The scheduler test
  covers an imported type change, different range, a degraded dependency,
  and UTF-16 positions in CRLF source. All 577 native-enabled LSP tests
  passed with bounded concurrency from the crate directory.
- Actual release15 stdio LSP verified 20 identical inlay hits, a different
  range miss and a dependency-edit miss with a fresh inferred type.
  Repeated round-trip p95 was 0.0805 ms on the focused fixture. The three
  presentation caches remained bounded and the legacy semantic counters
  stayed at zero. Report `m7/native-presentation15/report.json`, SHA
  `898c1a77f6066b292434601c2e288860bed64a545ae9ffdfb71b7048e0352e66`.
  This focused protocol result leaves the matched performance and
  installed-editor gates open.
- Release15 also met every frozen representative protocol threshold on
  both the 100- and 1000-module workloads. Matching sample counts were
  five cold, twenty warm and twenty contention rounds. Warm inlay p95
  was 0.24 ms and 11.30 ms, respectively, with zero stale results or
  validation failures. The managed sandbox blocked the first process
  sampler attempt. The successful local retry recorded unrelated
  FSEvents load at 117% CPU, so this is discovery evidence. The
  quiet comparison and visible editor gates remain open.
  `m7/representative15-discovery-retry/comparison.json`, SHA
  `103c2607fa12ffd945dfa9bbea1c5114191ec1990ef40a45acdddabe4b26186f`.

### Opt-in adopted inline sources (2026-12-11)

- Exact project retrieval now consumes current authored require targets
  from the retained Luau resolver. Its background corpus keeps bounded
  original-source patterns and follows overlay, close, save and disk
  revisions. The LSP proof covers a `.luaurc` alias retarget across
  `.tua` and `.luau`, an unrelated module, and stale and refreshed
  evidence after an unsaved provider edit.
- The statistical corpus now captures local declaration and use sites
  directly from pinned Luau AST byte spans on the opt-in worker. It
  retains source-versioned scope facts for the active document, trains
  on complete files, and reuses only the unchanged prefix of older
  scope facts. Model tables and source facts share the bounded corpus
  budget. Routine speculation and corpus updates run no legacy
  semantic analysis or duplicate project type check.
- Both adopted sources retain their explicit opt-ins. The native scope
  fixture covers Unicode, CRLF, namespace aliases, callback parameters,
  loops, parser recovery, and raw zero rejection
  (`m7/inline-lexical-scan-final17.log`). Actual LSP tests cover both
  opt-in routes (`m7/lsp-inline-final17-suite.log`), and the core
  adopted suite verifies native candidate validation, cancellation
  and stale training evidence. Documentation and formatter checks pass.

### ARM64 preview requalification (2026-12-11)

- Release17 is the clean optimized build of
  `7084f4d4dee031b21ceb26a8c3019e8c697c5130` with the pinned static native
  libraries. The staged binary, archive, VSIX, checksums, native notices,
  and link inventory are under `m7/preview-arm64-17/`.
  Binary SHA `fd49ceedf14883838ec8a726610249d64d8fbaba6b9250df0e83ef7b63ba144d`.
  Extracted archive and VSIX smoke passed the legacy and mixed-suffix
  adopted fixtures with matching native notices and binaries.
- Actual installed VS Code passed mixed suffixes, contextual ECS, authored
  definition and graph navigation, formatting and fresh overlay/lifecycle
  results (`m7/adopted-installed-graphs-release17.log`, SHA
  `9a3646fc3dbd69b690340879eb82deebdad411c2b6b14e2dd9357e9e2c4406bb`).
  Outbound networking was disabled and the profile was disposable.
- Actual stock LÖVE passed runtime origins for Store and ECS, the
  profiler and the standalone archive launch (56 frames, 16 samples,
  `m7/adopted-runtime-host-release17-no-restore.log`, SHA
  `7965115548f19d25bece521c08ccfaff9bc94a3924a183f0995e0fbc6baa3137`).
  The first migration-owned instance stopped at AppKit's window restoration
  prompt. A per-launch argument disabled window restoration for the retry
  using the same stock executable.
- All 52 canonical projects and 971 emitted Lua files passed again on the
  staged build (`m7/canonical-final-17/report.json`, SHA
  `e6f59bfb0bda2b51e07d06372d75e33e560a3428a8d0fcbffc1753a422a8c344`).
  The exact stdio server verified both opt-in inline sources, alias
  retargeting and stale evidence rejection with zero legacy semantic
  cache activity (`m7/inline-release17-stdio.json`, SHA
  `a10b3e9a5a8c7f4c384ffb8257d5f4721ca6acdc27d1b08441d78f3383582ae3`).
  All 579 owning LSP tests passed. The native lexer boundary also
  passed 1,000 inert inputs with 988 recovered responses and verified
  the source size, span count and raw zero limits.
- The staged CLI also passed the real stdio API/MCP/LSP module-graph,
  snapshot, overlay, type explanation and read-only confinement controls.
  `m7/transports-release17/report.json` SHA
  `bcc35d4061a46dec33eec9324cfc8e8e0edb6cf8f11e1f13f70aff317c3e93c8`.
- The diagnostic CI run used a debug CLI and missed the importer timeout
  test's process wall-clock ceiling. The identical assertion, including
  staging removal and the original timing limit, passed on release17.
  The full combined `make -k verify ci-check` gate passed with exit 0
  against the staged CLI. It ran 3,319 passing Rust tests across 35
  targets with three ignored, all 329 extension tests, Clippy with
  warnings denied, all Arena chapters, Features LSP smoke, and the
  offline model and release checks. The cached advisory audit reported
  four allowed yanked-package warnings.
  `m7/make-verify-ci-staged17.log` SHA
  `3ba9c1faab52f7d9945ab88ef1e7b6244ee8ef6026db3ffe3d013737b41129e7`.
- The retained production LSP resource check passed 600.132 seconds,
  120 edits, and 12 unsaved-module churn cycles. It returned to three
  retained modules, with no stale results or failures. Peak RSS was
  87.50 MiB, and the first-to-last sampled-band median grew 7.08 MiB.
  This resource-only result is separate from quiet latency qualification
  (`m7/retained-editor-release17/report.json`, SHA
  `c0e93a241e6c90e7906f54f517a9e9df5849515c11f38f752dbfcded910062e3`).
- Release17 also reproduced the pinned 2dengine LÖVE 11.5 web assembly.
  The placed web payload and sibling `.love` have identical bytes.
  Repeated packaging produced identical output, and the game archive
  contains emitted Lua and runtime assets. Actual browser playback
  remains an open gate (`m7/web-assembly-release17/report.json`, SHA
  `174c8ea4353a976be1627463fbd059cd8ce69360612cc480c9f92dba464f5285`).

### Matched local release17 timing (2026-12-11)

- The original full discovery workload passed both representative sizes,
  all three real games and the installed VS Code 20+20 visible samples on
  both legacy and adopted stages. The timing values and original evidence
  are preserved in `m7/discovery-release17/`. The adopted widget showed
  all expected results throughout the same unmodified workload that timed
  out on release11.
- Two preflight-quiet attempts in the watched workspace encountered later
  Spotlight, system media-analysis and existing VS Code activity. Treat
  those timings as discovery even though the comparisons reported within
  budget. Raw conditions, results and failed attestations are retained in
  `m7/quiet-release17/` and `m7/quiet-release17-cpptools-paused/`.
  The specifically authorized C++ tools PID 6226 was verified against its
  exact start time, parent and binary, paused from 20:43:47 to 20:45:28 UTC,
  and resumed successfully. Other running applications and system
  services were left alone.
- Generated workload files under a disposable directory outside the
  watched workspace avoided the indexing load. The frozen representative
  counts (five cold, twenty warm and twenty contention) passed both sizes
  with zero stale results and zero validation failures. Warm inlay p95
  was 0.212 ms at 100 modules and 9.765 ms at 1000. All three frozen
  real-game samples passed the quiet comparison. Reports under
  `m7/quiet-release17-outside-workspace/` include
  `representative-comparison.json` SHA
  `2d4228c7fe4a1b5f182fdefd67de36d6a11eed70551f394371e2ef9de3873016`
  and `real-games/report.json` SHA
  `8a2e7d635efd5cd4da0be0dd5cb9a641941cff89463fa2dea67ffeed46dc4eca`.
- The first visible comparison in that run recorded a hover p95 miss
  (16.529 versus 14.789 ms). The process log captured an active baseline
  compiler after the baseline editor exited, overlapping candidate startup.
  Both original reports are retained. The independent repeat kept the
  same VS Code version, sources, trigger commands, waits, assertions, and
  sample counts. It confirmed the baseline compiler had exited before
  starting the adopted editor. Both ran 20 completion and 20 hover
  samples with zero failures. Completion p95 was 121.705 → 125.189 ms
  (+2.86%), and hover p95 was 14.745 → 15.164 ms (+2.84%). Both a priori
  +5% gates passed. Raw reports, screenshots, process samples and exit
  boundary are under `m7/quiet-release17-visible-drained/`. Baseline
  report SHA `dfbf2a95d200e4f754db3e5100d3f70373cdd6c209c07b04603139912ffa42a7`,
  candidate report SHA
  `1d73519058c41ce61890917d70476d67da3672f854ee767423dafdeaca87c69d`.

### Standalone web playback and Docker qualification (2026-12-11)

- Docker Desktop stalled repairing its privileged networking helper. An
  isolated Debian 13 ARM64 Lima 2.3.1 VM with Docker 26.1.5 and Rosetta
  started with host mounts disabled. Linux amd64 userspace executes in
  that guest. An RG35 was not visible via USB or as an external disk.
- Firefox ESR 153.9.0 in the VM ran the archive built by the release17
  preview with the pinned 2dengine LÖVE 11.5 player at `87c5645c`. The
  browser loaded both WebAssembly and the content-named `.love`, confirmed
  cross-origin isolation, and rendered blue only after `love.update`
  verified stock LÖVE 11.5 and the imported ECS component's field sum of
  42. The mixed `.tua`/`.luau` game passed `tua fmt`, `tua fmt --check`
  and `tua check` before packaging. Both the default window and the
  authored 480 × 320 window passed. Report
  `m7/docker-host/window-report/firefox-report.json` SHA
  `d669c63c63886e140eba1d52bc7895babb757dd81e5ee535e7d155aaca994427`.
- With `t.modules.audio = false`, the same game and a plain Lua control
  both hit the pinned player's WebAssembly `indirect call to null` during
  startup. The player’s unmodified bundled demo ran in the same Firefox
  session setup. This is a player compatibility limit reproduced without
  Tua. The original archive with audio disabled passed stock desktop
  LÖVE 11.5 in the Linux amd64 container.

#### Linux x64 translated host evidence

- Docker used pinned `rust:1.97.1-trixie` amd64 userspace, Node 22.24.0 and
  the checked Luau/Luau LSP inputs. The source archive came from
  `29db04554fa0ab579b2bc55ed4ce388b1cc7e9f1`, the release17 source with a ledger
  checkpoint. SHA `7439a7ec7ace9c9fe90d5cff6d6caddc87bd9b29632c222755f6480cd61ab75c`.
  The release Rust build was locked/offline after fetching dependencies.
  `readelf` identified x86-64 ELF, and `ldd` confirmed no dynamic Luau or
  Tua analyzer library. The standalone archive SHA is
  `7a10e8f0216f3e10a807f7d51cf973cb359d5fbdcd367490f4e000961399ec87`, and
  the linux-x64 VSIX SHA is
  `51a9254dd8dfe1fcab8a861ffbc7a7bb7b5864bcd33e3a692b168010df86d708`.
  The extracted artifact smoke passed both language routes and verified
  packaged notices and SBOM.
- The exact VSIX installed in VS Code 1.142.0 x64 using a disposable
  profile and the official editor sandbox. Mixed-suffix completion,
  contextual ECS, definition, overlay diagnostics and formatting passed.
  The actual imported ECS and object pool graph webviews opened, refreshed
  after edits and navigated to authored source. Log
  `m7/docker-host/linux-amd64-vsix-installed.log` SHA
  `7d917363e7b06c849f66d1ab5b547110d644089c1f4c6776e267c8aba8f03743`.
- All 52 tracked examples, tutorials and benchmarks passed formatting,
  check, build and syntax validation of 971 emitted files using PUC Lua
  5.1 and LuaJIT as appropriate. Stock LÖVE needed an X display for shader
  validation, provided by Xvfb. Report SHA
  `5303dcf8a141f3dbe281feac2a4ba9de3c04ce39b31bc18b73782da4bdebac2b`.
  Four stock runtime examples passed. The pinned debugger hit authored
  `.luau` line 4, stepped and watched values. The profiler retained
  82 frames and 38 mapped samples. The runtime inspector passed its
  two-player, pause/refresh/resume and inspector-free archive checks.
  The real glslang corpus, stock LÖVE smoke and Busted failure mapping
  also passed.
  Logs and packages are under `m7/docker-host/`.
- The initial parallel suite hit the importer timeout test's wall-clock
  bound. The unchanged assertion passed on the focused repeat and again in
  the suite replay. The missing-LOVE/glslang and missing-Busted cases still
  fail under translation. A standalone Rust 1.97.1 subprocess probe
  reproduced the difference without Tua. The same absent path returns exit
  127 with empty stderr under Rosetta and QEMU userspace, and returns
  `NotFound` with errno 2 in the native Debian ARM64 container. The
  original assertions remain required on a native Linux x64 runner.
- The full translated suite recorded 3315 passed, four failed and three
  ignored. The other two failures were inline completion assertions at
  their fixed timing boundaries. Both passed in the serial repeat,
  while the fixed 750 ms project corpus check missed in that repeat.
  The same corpus through the real release CLI/LSP returned the correct
  `score)` project suggestion at the 1.5 s probe. The translated debug
  server returned it at the 6 s probe. The native Apple silicon preview
  returned it at the first 750 ms probe. No test deadline changed.
  The suite log SHA is
  `8c93fec10b0c5beac445b34a2342229b1323a477a3a1bdb7588cd2d85cf24f35`.

**M7/M8 cutover remains gated.** Local Apple silicon qualification,
standalone Firefox playback and Linux x64 translated artifact and host
smoke passed. The remaining platform work requires native Linux x64,
Windows x64 and Intel macOS access. The manual qualification workflow
remains undispatched. Default switch and legacy retirement follow M7
qualification, and M8 requires a replay using its final HEAD.

### Private GitHub qualification

- The user authorized sending `migration/luau` to a private GitHub
  repository to run qualification. Created and verified the empty
  `Kyonru/tua-luau-qualification` repository. The original remote and
  project default branch are unchanged. The separate workflow-only control branch
  registers the manual workflow without triggering the main-branch
  publication jobs.
- Commit `40df9a54` adds native Linux runtime, corpus, debugger and watch
  checks, the pinned Windows LÖVE distribution and fused package launch,
  and trusted Intel Mac runner selection. Actionlint passed. The expanded
  harness passed against the installed Apple silicon LÖVE 11.5, including
  the ad-hoc signed fused app, exact .luau origins, 57 profiler frames and
  16 samples (`m7/github-qualification/local-fused-harness.log`).
- Hosted Macs can build the exact upstream LÖVE 11.5 tag with its pinned
  Apple libraries. The Apple silicon source build and its emitted-game
  inspector, profiler, standalone and fused launches passed locally
  without changing Gatekeeper settings or using a signing identity.
  Report SHA `89e7ebbc64d8b555fe1475cdb1acba546be5533d32a5b5916980e31ff56a601f`.
- The initial OAuth push failed for lack of the `workflow` scope.
  Two temporary repo-scoped SSH deploy keys uploaded the control and
  migration refs, then were revoked. The approved non-publishing
  [qualification run](https://github.com/Kyonru/tua-luau-qualification/actions/runs/48931636009)
  is running for source commit `797bead66e346b0f3a2d36072ca4866d4d8e6be0`.
  Preserve that exact candidate while the remote checks run.
- The first Windows job stopped while verifying the required-operands
  patch. An isolated Git checkout with `core.autocrlf=true` reproduced
  the same failure. With the digest-pinned patches marked LF in
  `.gitattributes`, the same checkout verified the exact contextual
  and readonly patch chains. The platform fixes through `bd069a60`
  are running in the
  [corrected qualification matrix](https://github.com/Kyonru/tua-luau-qualification/actions/runs/48932095475).
  The corrected macOS architecture check also passed for the upstream
  Intel LÖVE build under Rosetta, with a fused launch and mapped runtime
  profile (30 frames, 12 samples). Native runner results remain open.
- The independent conversion verifier now restores preserved source and
  configuration over the migrated fixture's generated output, and
  checks and rebuilds with the matching frozen legacy CLI. It reproduced
  the legacy runtime trace in both PUC Lua 5.1 and stock LuaJIT. Report
  `m7/github-qualification/converter-rollback/report.json` SHA
  `e3f7037dc8d78b03a08bf545d4b4e77daac0600223b62416c75763e71cee9419`.
- Hosted Apple silicon completed native Rust and artifact smoke, then
  installed the VSIX. Its launch failed because `@vscode/test-electron`
  returned the removed `Electron` executable path. Commit `492fbf40`
  resolves the current `Code` binary and pins the baseline VS Code
  version. The editor check suite passed with loopback access.
- The second Windows job verified the patched inputs and compiled the
  upstream Luau libraries. MSVC C1128 stopped both adapter objects.
  Commit `e6b404fa` adds `/bigobj` only to the MSVC adapter targets.
  The non-MSVC configuration kept its existing flags. The
  [qualification run with both fixes](https://github.com/Kyonru/tua-luau-qualification/actions/runs/48933329735)
  uses `e6b404faabeb4e385755ed687bbaccdaef5781a3`.
- Hosted Apple silicon passed that full job, including the installed
  VS Code test, upstream LÖVE build, standalone and fused game launches,
  and original-source runtime traces (25 frames and 13 samples).
  Job log SHA `5e112250f158b4f3a1d5d146e6d663b864f0b3cad16cb72bbc7dd2e536583d74`.
- Native Linux passed the full Rust suite, including both missing-tool
  tests that failed under translation, then the offline package smoke,
  real installed editor, all 52 canonical projects and stock game,
  inspector and profiler checks. The debugger hit the correct authored
  line, but the step harness selected the first listed thread. Commit
  `c0f5a9ae` uses the thread ID from the stopped event and retains the
  original source, line and watched-value assertions. Stock local LÖVE
  passed the corrected harness. Native Linux job log SHA
  `4de6e38f3c93c51913d41a15ea5a6f564636763eacc79feb31682ffcb21aa6ab`.
- Native Intel macOS and Linux each exposed the CLI-wide wall-clock
  assertion in the importer timeout test. The 1.5-second bound now
  applies to the importer call itself. The CLI test verifies the 20 ms
  timeout diagnostic and staging cleanup within a separate guard.
  Both focused tests passed locally. The
  [full replay](https://github.com/Kyonru/tua-luau-qualification/actions/runs/48934245317)
  includes the test change and runs artifact, editor and runtime steps
  independently of the full Rust suite. The
  [focused Linux replay](https://github.com/Kyonru/tua-luau-qualification/actions/runs/48934581318)
  also includes the debugger thread correction.
- The focused native Linux replay passed at `d671aba755e20`, including
  3320 passing Rust tests and three intentionally ignored, the installed
  VSIX, all 52 canonical projects, stock LÖVE with 213 profile frames and
  26 samples, the mapped debugger step and watch-dev. Job `150504723449`,
  log SHA `b49009324a7fd9709b91bd448980f3205a6b686f8f091eaeaa994cfd2e59ccc5`.
  The fourth matrix also repeated the full Apple silicon success.
- Native Intel macOS passed 3320 Rust tests with three intentionally ignored,
  archive and VSIX package smoke. VS Code version lookup timed out, and
  DNS resolution stopped the pinned LÖVE source download. The job log SHA
  is `21bc491a3ad9dc065b5e7a0041ac8237527e652ffc49aed44ddace8485d43896`.
  Commit `f359f336` retries transient acquisition failures with the same
  selected release versions and LÖVE hashes. The
  [focused Intel replay](https://github.com/Kyonru/tua-luau-qualification/actions/runs/48937575338)
  uses `a602f360abcedc3eee5111b2cfd0abd12e0ba905`.
- The fourth Windows job passed the archive and real installed VSIX test.
  Its core suite confirmed 21 failures caused by separator-equivalent
  entry paths, Windows fixture absolute paths, and checkout conversion of
  byte-sensitive declarations and golden inputs. Commit `8460952d` uses
  the retained source key for the native entry ID, with a duplicate slash
  regression. The focused native suite passed 117 tests locally. Its log SHA
  is `d82dfaed3ca51e2941489e57f267dbda64e0759e9651e27b88319e74ab5dd534`.
  The hosted Windows runtime reported OpenGL 1.1 GDI Generic, below the
  minimum needed by stock LÖVE. Job log SHA
  `574d00d068ad2efbd95d0c93d4bfd2be76e4d3e81ef9f1652f1f7e49e37b1508`.
  Commit `9f92d877` selects the checksum-pinned Mesa LLVMpipe test driver
  through SDL's absolute library path. The stock distribution and fused
  inputs stay byte-identical. The fixture asserts the renderer in the game.
  Local stock and fused macOS replay passed with 59 frames and 13 samples.
  The [focused Windows replay](https://github.com/Kyonru/tua-luau-qualification/actions/runs/48937804478)
  uses `9f92d877103bf4c103eeb9c291f914789d17890b`.
- Installed-editor coverage for GP.SIG.02/04/06 and GP.EDIT.01/02/03/04/05/06
  now includes the real Signal and Module Graphs and the State Machine and
  Behavior Tree previews. The release17 VSIX exercised both typed suffixes,
  imported emitter-to-listener inference, an unsaved emitter type change that
  changed both the checked callback and displayed schema, actual graph and
  preview source actions, and visible unsaved domain refresh without disk
  writes. This proves the listed views and does not close the other tool
  in each paired row. `m7/github-qualification/local-installed-state-machine-behavior-tree-final.log`
  SHA `b32949f4d4aeb4af159e0a995bb5867e00e0e604c3b744758922c004387f58f3`.
- The staged release17 custom pipeline verified that normal fmt/check/build,
  target listing and portable packaging leave a command untouched, then
  passed absolute argument and environment handoff for the explicitly
  selected target. Its mixed-suffix `.love` contained only the expected
  compiled Lua, and both a partial failing command and an empty successful
  command preserved the previous output. Commit `05cad0b2` additionally
  runs the regression for both language routes, including timeout
  preservation. Both CLI tests passed with the staged release.
  `m7/github-qualification/adopted-custom-package-tests.log` SHA
  `24f0f744bd20c00db5e12d57481b4e10ee42700200b06327fba041ab51483c02`.
- The focused Intel replay passed its installed VSIX, stock LÖVE build
  and actual standalone and fused runtime step. Its repeat Rust suite is
  still running. The focused Windows replay passed package and installed
  VSIX checks. The stock runtime step failed again in six seconds, with
  the exact failure log still gated on job completion. The independent
  [Windows renderer probe](https://github.com/Kyonru/tua-luau-qualification/actions/runs/48940122863)
  passed using OpenGL 4.5 Core, Mesa 25.0.2 LLVMpipe and stock LÖVE 11.5.
  It rendered a real canvas. Job log SHA
  `b313dfb46626683e78ddd085f7cd871b29f06b1f372dc45da5f256243974d473`.
  This qualifies the runner's renderer independently of the Tua game.
- GP.SPRITE.06 and GP.EDIT.07/08/09 installed editor slices: the
  actual Sprite Preview exposed a manual-only refresh after an unsaved
  animation edit. Commit `0e49dcd7` uses shared, debounced visible
  refresh. The installed VSIX verified multi-row scrubbing, an authored
  FPS edit changing frame time 125 ms to 100 ms, Audio Workbench cue
  routing and navigation, and a French catalog's source action and
  rendered placeholder sample. The 331 extension unit checks, activation
  smoke and docs build passed. `local-installed-assets-localization-final.log`
  SHA `d5c4b8a771ed74a7baee9e5dd9a7dc7662c57862acc573ea5f19f9f8704e37fd`.
- GP.STORE.02/03/04 and GP.ECS.04: direct release17 reproduction
  confirmed precise unannotated Store callback bodies but missing key
  presentation (`store-editor-before.json` SHA
  `be8e7df9648c916420fee3188450e22370fe97e51846dbc0fa091961f1148eac`).
  Commit `33108f47` uses the resolved Store magic and real upstream state
  types for key completion, exact field hover/definition and contextual
  signatures. It restores autocomplete facts only in freshly checked
  modules with a resolved Store watcher. Native testing confirmed alias
  identity, shadow exclusion and one validated dependency after a source
  edit with no Frontend rebuild. The installed VSIX typed distinct
  Position and Velocity callbacks and the nested imported Store without
  parameter annotations, including an unsaved boolean-to-string edit.
  `local-installed-store-ecs-final.log` SHA
  `9722002694ff80ad17d021f79d5133b392d11978b5dfd2888e53c0312f8d5aa6`.
  Shared API/MCP replay found a remaining mismatch because its combined
  type-and-definition query received the string literal type. The source
  fix and expanded shared native assertion are under verification.
- `a20aabdd` and `4fec9221` migrate the temporary procedural and audio
  audition producers to explicit standard Luau while staging the stock
  LÖVE configuration as plain Lua. The procedural test matched the
  legacy control for deterministic seeds, three algorithms, routes and
  sight. The actual silent-WAV cue and immediate scene transition passed
  the stock host, process cleanup and generated Luau-to-Lua build.
  `procedural-preview-luau.log` SHA
  `b756b24430caa2d111b895697e4a415858f4133c8f3247596239aad2167613a8`,
  `audio-audition-luau.log` SHA
  `99ca5a789fdabe1bed25192257fcb7a0206abf9b613b9de6f3a6c90a30133634`.
- GP.DLG.04/07: `fd159a7e` keeps background document structure requests
  on authored dialogue prose. The prior native document query tried an
  inadmissible cursor on the generated data interface. The fix preserves
  the baseline's word/line selection and empty ordinary language results
  with a focused UTF-16 test. The installed `.tdialogue` preview replay
  passed source navigation, unsaved and invalid edits, external changes,
  deletion/recreation, dirty-buffer discard and hidden-panel refresh.
  `local-installed-dialogue-native-final.log` SHA
  `c856bedbe4e22260083c2d8b50d8ab3b67e540ab51833289462389ef51f898b0`.
- The Windows job's detailed log confirmed that graphical inspector and
  profiler had passed before the optional host `unzip` executable was
  missing. The Rust replay reduced 21 failures to one CRLF-sensitive
  assertion in the Behavior Tree artifact test; all other Rust targets
  passed. Job log SHA
  `4a15e401fe7e79e6d55ba225bc26eff24e3d7aff2ff381609147d983d0fba655`.
  `bfc926f8` uses the already installed Python ZIP reader and validates
  exact archive members, including map, source and development exclusions.
  The stock macOS and fused harness and the focused declaration test passed.
  The [full Windows replay](https://github.com/Kyonru/tua-luau-qualification/actions/runs/48940757336)
  is using `09e9eb8a94348af106a0cd8cc13cae191e3cc665`.
- `09e9eb8a` delivers the checked Store field type to combined
  definition/type requests. The exact optimized CLI passed API and MCP
  hover, cross-module field navigation and key completions. The API's
  unsaved boolean-to-string provider edit and subsequent restoration were
  visible without changing disk. Native report SHA
  `49e24bb5c8cc681c57e8cca082256c277f59fbd5a98c18ce533186d58aa14cae`.
  Transport logs are in `m7/github-qualification/store-editor-transports-final/`.
- The real isolated VS Code webview suite passed animation, graphs,
  localization, profiler heatmap, error recovery, focus and selection
  persistence. The installed-project and stock-runtime evidence above
  supplies the underlying checked and sampled data. `webview-real-host.log`
  SHA `14b6647be0f30efe39f1b2b926ddebe771f04fb2e067cd98e52d030c31b3ab3b`.
  The pinned Luau parser/lowering legality probe also passed all 285
  typed documentation fences, including three declared table fragments
  (`current-docs-luau-syntax.json`).
- The focused Intel macOS job `150514527952` completed successfully on
  `a602f360`. It passed all 3320 Rust tests with three intentionally
  ignored, archive/VSIX smoke, the installed native editor and stock
  standalone and fused game launches. The stock game returned 16
  profile frames, six samples and the exact authored `game` and
  `world` origins. `private-run-48937575338-job-150514527952.log` SHA
  `621dc50b2c75daa1b46df9b668dc438d3124476835360bec25e1553a047aa5ee`.
- `90405f00` restores adopted Go to Implementation on the existing
  upstream static function origin. Direct local, method, mixed-suffix
  re-export and ambiguous-origin fixtures passed. The installed editor
  selected the authored `create` declaration in `factory.luau` from
  `main.tua`. `local-installed-go-to-implementation.log` SHA
  `17bc52038f3c9dcda0802b00c9f5b79dc8f69146285f702578c5441a0a5ec7d5`.
- For MIG.07/08, the exact `90405f00` candidate replayed all 52 tracked
  projects in clean copies, passing check, formatting, build and both
  applicable stock syntax oracles over 971 emitted Lua files.
  `canonical-go-to-implementation/report.json` SHA
  `d8140916a072cf0448c1c8543e13c81cd00eb334af50da4fcb3d5360293cc403`.
  The independent converter reproduced the original runtime trace
  under both stock interpreters, including restoration with the frozen
  legacy binary. `converter-go-to-implementation/report.json` SHA
  `c37fd821715877b6bb29d2e5c0ece477362439cea54909e3f1ac080e5479b898`.
  Optimized Features LSP smoke and the documentation build also passed.
- GP.LOVE.04 and the asset portion of GP.EDIT.11 now have installed VSIX
  coverage (`831003f4`). The native LÖVE constructor received asset path
  completion and dimensions; Asset Explorer opened the stock image
  preview and navigated to the exact `.luau` reference. An unsaved path
  edit removed the stale reference, published TL2004 at the loader and
  recovered when restored. `local-installed-asset-inventory-final.log` SHA
  `83e58cca0bcff808582baad54c6899f6f22c99cd0877b2a1ab2db4e88ce9d466`.
- The same candidate's real type-import quick fixes erase the analysis
  dependencies and preserve the stock trace in both Lua 5.1 and LuaJIT.
  `type-import-actions-current/report.json` SHA
  `a21a62741293611ffc5999bdd3f5c027db13e2b0156c5265f4e529eff42bfdde`.
  Adopted project policy and read-only transport controls plus the
  explicit CLI importers, generated audio and level code, cache, format
  and both stock runtimes passed. `project-policy-current/policy.json` SHA
  `6d8add545d4f8f8f26369765d82031e9849abc083f58f4487fe3c6c492e4221d`,
  `pipeline-lifecycle-current/report.json` SHA
  `b8a720f0cad5eef24330a2bbf848fca36287ccc5e026e23cb08853f449c7d623`.
- GP.SIG.01–05 replay on the exact linked native library covered resolved
  aliases, explicit and inferred packs, separate bus identities, a seeded
  imported-record cycle, seed deletion and restoration, and zero warm
  checks. `signal-index-current/signal-index-report.json` SHA
  `03bfab876c1343ee678e87f0eaad1ca87e33fd92e9a42ddbf368384da6821c59`;
  actual cross-module reference and rename report SHA
  `987d71b31540c4b851a56df000c56c49f8f73656b8472dd966b2557df7611a31`.
- GP.EDIT.10 passed installed Testing with external Busted 2.3.0,
  LuaCov 0.17.0 and Lua 5.4. The CLI returned three passes and mapped
  the exact original source files. In a disposable VS Code workspace,
  the editor discovered a renamed `.luau` spec and showed 100% on both
  specs, 90% on the `.tua` module with the deliberately uncovered branch
  and a passed project run. `luacov-0.17.0/editor-final.log` SHA
  `df258658fc0e8f118df13d10daabb2e47d4094fb50d8461114fe356e6b4f958a`.
- GP.STORE.05 and GP.EDIT.06: `0f9a5ee4` verifies an inferred keyed
  Store watcher, the first revision and unsubscribe on actual emitted
  Lua. The installed stock LÖVE sampled the associated causal tree with
  two attacks and one suppression and mapped all three bindings to
  their `.luau` source. Profiling returned 59 frames and 12 samples.
  The stock archive and signed fused macOS game also passed.
  `adopted-native-causal-trace.log` SHA
  `0e76d1697a2b7a938fa80f7e624f350fdd8ae6f4f7a7cf42f42a90161d45e019`.
- Broad local `make -k verify ci-check` completed on the preceding
  Store candidate. `store-editor-verify-ci.log` SHA
  `415e00c3c7f33639b57e3dea953486a56a14cad9ebf7b3d11eea32bafefffc32`.
  The legacy inline test occasionally queried the corpus before the
  background worker adopted its files. `53fa0265` synchronizes the
  test on that worker and still requires the same scoped completion
  payload. The focused run passed. Production scheduling and the real
  latency gates are independent of that test's synchronization.
- The scoped Windows job `150524901366` on `09e9eb8a` passed the offline
  native build, verified standalone/VSIX artifacts, installed editor,
  staged Mesa test driver and stock LÖVE standalone and fused launches.
  The full Rust suite is still running. Retrieve the exact log and record
  its result before closing the host row.
- The full current LSP suite passed 581 tests with the synchronized
  corpus test and checked Implementation route.
  `latest-implementation-lsp-suite.log` SHA
  `dc5d76a2d892f0d5780c093b7bb4067d07ca24688948fe029d39b031acbf9909`.
- `eba12142` drops repeated annotations from the canonical Store example.
  Its full feature project passed formatter, check and build. Both stock
  VMs emitted the original `score / 0 / 10 / Ada` trace. `1f1d706a`
  exercises contextual Store-to-Signal inference in installed VS Code.
  Completion showed only the state fields and an unsaved edit propagated
  boolean to string through the nested imported state and separate
  Signal provider. `local-installed-store-signal-composition.log` SHA
  `b6eedd8a47023569882afd96f56b04f3f94f5ecce5c6b89b6ea9ef93119062e3`.
- `4ecf7192` uses an annotation-free historical migration in the feature
  tour and matching documentation. The formatter, check and build
  passed. The emitted callback migrated the record on stock LÖVE using
  the native hash and an in-memory save slot. Invalid `old.unknownValue`
  reported TL1100 against the inferred `{ points: number }`.
  `annotation-free-save-example/native.log` SHA
  `ab84358171b7763df32fb67641784fa374fa068082d47fb9a61f30b8a6eaa15e`.
- `48ab1dd8` checked pipeline-generated GLSL across regeneration without
  executing the producer in read-only analysis. The regenerated boolean
  uniform rejected a stale numeric send, navigated to the generated
  shader and ran inside the ordinary packaged stock game. The independent
  CLI/API/MCP/LSP shader checks and actual idle LÖVE compile diagnostics
  passed as well. `pipeline-shader-composition/report.json` SHA
  `e379bc978ab0aa74656a4644f42ecc8b0775cfa420e99030f7443f04cd49ef80`.
- Actual editor Run exposed opaque `love.load` parameter tables. Under
  the old generated Luau contract, numeric argument reads fail with
  TL1100. `071a772a` describes both argument tables as optional strings
  indexed by number. Actual native positive and negative type checks
  passed, and the stock host received the expected argument through
  the development, standalone and fused launches. Native profiler
  captured 60 frames and 14 samples. `love-startup-arguments-native.log`
  SHA `f5c4bce25d7175d82769fd8fc489487e1439766c13c88dc4ff4ceac9d67845b7`.
  The stock reference is the [11.5 callback invocation](https://raw.githubusercontent.com/love2d/love/11.5/src/modules/love/callbacks.lua).
- The startup-argument candidate passed all 52 canonical projects and
  both applicable stock Lua syntax oracles across 971 emitted files.
  `canonical-startup-arguments/report.json` SHA
  `1d6d8c5d095976d8aaa52443d6bcb97d9a9242a23d8db020ec9fe8a3571ab435`.
  `ffb4d128` verifies the actual installed editor's Run, Restart and Stop
  against stock LÖVE, including retained configuration arguments and a
  live console message mapped to `main.luau`. The qualification fixture
  flushes its stdout pipe so the live assertion measures the console.
  `local-installed-run-restart.log` SHA
  `4d67fef13fd1f8c53be09c346dfb3227fc4341933b472a3aaf6abc3c1f03226f`.
- The complete Windows job `150524901366` on `09e9eb8a` passed on
  2026-12-12. It passed 3287 Rust tests with one intentionally ignored,
  native archives and VSIX, real installed editor, and stock LÖVE
  standalone and fused launches. The latter test captured 30 frames and
  46 samples with exact `.luau` origins. Job log SHA
  `4f1b735bc81a803391056900296d6bc719329d4f60e11d44376f8f0fd9603760`.
- [Private four-platform replay](https://github.com/Kyonru/tua-luau-qualification/actions/runs/48944124122)
  started on `8148ab474c406de0ae35be62fc627e27af95fb70` after the startup
  callback and installed-run regressions. The temporary repository deploy
  key was revoked after the update. The replay is a preview qualification
  before cutover and legacy retirement.
- The startup candidate archive and VSIX contained identical binaries and
  verified dependency notices and SBOM. Fresh local macOS process launch
  exceeded the smoke tool's 15-second per-command guard on separate
  attempts. An isolated first-launch probe recorded 17.52 s and 2.65 s
  for the byte-matched extractions. The same smoke routine and every
  assertion then passed on both retained extractions without altering its
  timeouts or changing host settings. See
  `love-startup-arguments-vsix/smoke-retained-extractions.log`, SHA
  `a1abbeb629fa44357e0fc6fbf8839494e3cd812745112e46fc229d47f6bc31df`.
- `aacee33f` accepts an explicit standalone `.luau` formatter path or
  stdin filepath through the same pinned formatter. A configured project
  continues to control language selection. All 11 focused CLI formatter
  tests passed, including nested project boundaries and no file mutation
  from stdin. `standalone-luau-fmt.log` SHA
  `e34bf0bfef231008b06b6d525267113c67f31af9a441fe3106c083b463ef4b1a`.
  `cfc00749` updated the feature coverage gate and passed the tracked
  corpus, an isolated mixed-suffix source, and a traversal negative.
- The updated Apple silicon job `150535832076` on `8148ab47` passed
  3324 Rust tests with three intentionally ignored, verified both
  native packages and ran the installed VSIX and exact stock LÖVE.
  The native host recorded 23 frames, 12 samples and the mapped Store
  causal trace; the standalone and fused argument checks passed.
  `private-run-48944124122-job-150535832076.log` SHA
  `a51b712ff9ae197deedf3cadf7bf87f5ebfd7f569b9c6ed35bc2df98f2abcb61`.
- The updated Linux job `150535832096` on `8148ab47` passed 3324 Rust
  tests with three intentionally ignored. It verified both native packages,
  installed the VSIX, ran actual stock LÖVE Run, Restart and Stop with a
  mapped Game Console, checked the 52 projects, and passed the stock
  profiler, debugger and watch/dev suite.
  `private-run-48944124122-job-150535832096.log` SHA
  `d82d387c58325c4ea3794d3211079b3e09e72a2f817816113c9bc9966c1adcbc`.
- GP.COMBO.08: a mixed-suffix direct fixture qualified the imported
  sprite player's exact animation union across an ECS component. The
  tracked regression `4e5cef3a` checks the annotation-free ECS callback,
  rejected animation, emitted Lua syntax and actual stock LÖVE playback.
  `sprite-ecs-stock-regression/report.json` SHA
  `2a6d758d17d4b9ac6bf5599358a821f1257e14bb3c29db4d9bc629e26c918c22`.
- GP.COMBO.09: the emitted camera moved to the exact expected x, zoom
  and rotation across grouped, chained tweens. Stock LÖVE run output
  matched the frozen legacy run byte for byte. CLI negatives rejected
  a nonnumeric zoom and unsupported easing in separate checks. Both
  runtime traces SHA
  `456de876aa5e98487778f592ac0042d2c545de3c1a629c64a28119850deb9327`.
- `5ae86947` restores the frozen Behavior Tree and ECS Features result.
  A bounded checked ownership check recognizes the original pool and
  component from the same world's singleton cleanup system. The actual
  linked CLI/LSP graph replay verified the positive, false-match controls,
  unsaved updates, and warm response. `ecs-cleanup-actual-graph/report.json`
  SHA `a31991ac08971445999d27ff96f590fdf30848640b775996f8942c408ff8e586`.
  The feature project passed formatting, `check --deny-warnings` for 56
  files and emitted 123 files. The original effect ran to completion and
  released every active item under PUC Lua 5.1 and the stock
  LÖVE-linked LuaJIT. The exact linked CLI SHA was
  `6e5e380ec26450392f782a444b01ee12b398e509977097b2c668a1e1ddba89ef`.
- The same linked CLI at `5ae86947` passed
  `verify_canonical_projects.py` on all 52 maintained projects and 971
  emitted Lua files. `canonical-ecs-cleanup/report.json` SHA
  `895a2a054f0493969c36e206eca61e7a3ea99859569b9e6b435fbebd751c36f9`.
  The frozen-to-candidate CLI warning comparison across those 52
  projects retained the same warning codes and messages in 50 projects.
  The two differences are the formerly failing medium and large LSP
  benchmarks, where resolved type imports remove six unused-alias
  warnings. No candidate-only CLI warnings remain.
  `canonical-ecs-cleanup/frozen-check-warning-comparison.json` SHA
  `518d9058f3b5aa2ee3a80f4fa2711d43d25869ee9897f5aa8afc3d53fc0ef7bd`.
  Its `vector_fusion/verify_cli.py` replay also passed, including GP.COMBO.03
  on both stock interpreters. `canonical-ecs-vector/report.json` SHA
  `7c6226af905e74092e1d487827abdabcc50c9506cc159a17227a70bfdb0d244a`.
- Previous broad local verification hit two environmental errors.
  `make extension-check` passed with the loopback host permission
  (`current-extension-check-local-host.log` SHA
  `2e72eef532fa98b12e62724b17f9ab1e57f6b3409552e85f2397cf531753cdbe`).
  `make representative-benchmark-smoke` then passed with process sampling
  permission against the latest pool adapter
  (`ecs-cleanup-representative-smoke.log` SHA
  `ca944899ba556d4c4ae005dd8f6397cecb14ac5c5b8cc3630ea0b00f7e50b9a2`).
- GP.SAVE.04 and GP.COMBO.04: on the same linked CLI, the unannotated
  `Save.contract():bind()` selector receives the full state, including
  `{ mode: "paused" | "ready", score: number }` from the separately
  imported contract. Substituting an unknown state member triggered
  TL1100. A stock LÖVE run reopened the flushed contract with the native
  hash and a fixture-local in-memory store.
  `store-save-composition/native.log` SHA
  `45d61ef2077f4e26e4764cac329bbe14a3da128eabef8943d34bbf2bbc87380f`,
  `negative.log` SHA
  `256aec532bba95cc6b2049069041c1ebd3f1232e025b2ba1f8d87c8613b0aa4e`.
  Installed VS Code exercised the startup-callback candidate VSIX and
  verified the exact members of the selector's nested schema through a
  separate mixed-suffix provider. An unsaved field rename reported the
  stale member, replaced its completion and restored the previous facts
  without a disk change. The same run passed stock Run, Restart, Stop and
  source-mapped Game Console. `local-installed-store-save.log` SHA
  `71744ebd17253f4518279646c8fad4a77d2cc2078d51ccec65cca11ac299b99d`.
- GP.COMBO.06 and GP.COMBO.07: exact linked CLI formatted, checked and
  built the tracked Dialogue checkpoint and localization projects in clean
  copies. PUC Lua 5.1 and stock LuaJIT produced equal behavior traces for
  the two projects. A checked nonexistent checkpoint field reported the
  closed `{ visits: number }` record, and a catalog placeholder edit
  reported the authored `harbor.hello` ID and missing `count`.
  `combined-project-contracts/checkpoint-negative.log` SHA
  `ae01f2fad3fece0ce432f95d16381e6ea037b5898409a71e2c6968216149f415`.
  `combined-project-contracts/localization-negative.log` SHA
  `7bff517ae5b328469ba5d31bb98f08bb21e8bf8e8f288362cc60c932c841bc50`.
- GP.COMBO.10: the same compiler formatted, checked and built the tracked
  Windward project from fresh GLB imports. Assigning the result of the
  generated snow model's `fitBox` to a string was rejected with
  TL1100 naming `SceneMeshPose`. `combined-project-contracts/windward-negative.log`
  SHA `5e1b2caa9537f746576eb4bd136699d52d8091325908fa7b26bf8430e7a2ebff`.
  The unchanged stock LÖVE replay passed 5700 frames at seed 71.
  `windward-generated-model-replay/provenance.json` SHA
  `061cdace822fa84156c0d6808ac59ad8901d37eff31a6d03ef92dc5f3d17c0e9`.
- Current patched production Luau archives and the unmodified M1 pin were
  linked separately against the same 88 upstream unit-test objects.
  Both runs passed 4481 cases and 29347 assertions with zero failures
  or skipped cases. The exact archive and executable hashes appear in
  `ecs-cleanup-pinned-upstream-suite/report.json` SHA
  `2c8aba78ac68f724e1ac529708c0baa59a2d525860240fb4f37aff1579354a34`.
- The refreshed Windows job `150535832091` passed 3288 Rust tests
  with one intentionally ignored. The installed Asset Explorer returned
  the correct asset and source range, but its test compared the raw
  drive URI with VS Code's encoded version. See the private job log, SHA
  `e78eefa1c8453f760728233d9931fb4d5bc1c829a0c2ff628b95ec1e6a6dcf81`.
  `0ed08007` compares the parsed URIs while asserting the same source
  selection, preview and overlay behavior. The installed local replay
  passed, `local-installed-normalized-asset-uri.log` SHA
  `c434aa39af084aeea43b9daaa6b16276fe1a8017b1b6ee3667d9bf925d8e1f3a`.
  The [private Windows rerun](https://github.com/Kyonru/tua-luau-qualification/actions/runs/48947295337)
  is running at `822fe278a4ef20117742afabfd7aa40d7368294f`. The temporary
  repository deploy key was revoked.
- `822fe278` gives an explicitly opened loose `.luau` document the
  same formatter as the CLI. A configured project keeps its format
  language, including when added or removed while a file is open.
  All 16 LSP formatter tests passed, including a loose `.tua` control.
  `standalone-luau-lsp-format.log` SHA
  `93280fca5d4bec3336ef33f35e2072f98ce8ce1347bc23afde350ca5cfe21e30`.
- Intel macOS job `150535832057` on `8148ab47` passed 3324 Rust tests
  with three intentionally ignored, staged and verified the native
  packages, and passed the installed editor. Its hosted stock profiler
  captured samples but none mapped to the authored callback. Full job
  log SHA `67dab142364eb20a986d53639effb58be31fb7ff9062a6809c17a819c02422ef`.
  `4fee76b8` gives the fixture's Lua callback 25 ms of authored CPU work per
  frame, spanning multiple existing sample intervals. The Apple silicon
  and Intel stock LÖVE builds passed the original source-map assertions
  locally, including the fused launch. Intel stock LÖVE ran under
  Rosetta for this local control. Both reports recorded 15 frames and
  39 samples, SHA
  `232b0f8c45ab4690b1a16c15fd1fc3aa1fa7b0a785dbc016abdbb2b37f38032d`.
  The [native Intel rerun](https://github.com/Kyonru/tua-luau-qualification/actions/runs/48947749790)
  is on `4fee76b8b0cd4216b4a73d5b800c5f827d125a11`. The temporary
  repository deploy key was revoked.
- PROJ.08, SEM.05 and TEST.04: the frozen API returned an authored TL0001
  and the direct importer's TL1013 for an unsaved syntax error in plain Lua.
  The earlier native API returned two transport errors for the same
  requests. The shared current analysis restores both authored diagnostics
  and leaves unrelated files checkable. A paired Lua runtime uses the
  stock syntax parser only when that runtime's diagnostics are requested.
  Its trusted declaration still owns type checking. Unannotated Lua exports
  retain the checked type without publishing Luau annotation
  recommendations on the Lua source. Calling the same function with the
  wrong argument from `.luau` still reports TL1100.
  All 118 CLI library tests passed with two existing optional-host tests
  ignored. The authored-output regression passed with the original
  `scratch.lua:2:1` assertion. `plain-lua-policy-api-and-build.log` SHA
  `314649eab37bb186864d7cf669d0ac05d9435549dcb309a5c35fdbfaac5b35bb`.
  The actual linked CLI passed format, check, build and byte-for-byte Lua
  passthrough. API, MCP and LSP verified the exact shared diagnostic
  origins and overlay restoration. Under
  `mixed-source-api-parity/verified-final/`, `api-current.log` SHA
  `c6bc47b66ea4b5eb127e25f4ba01ff82c314b9c58a03a5fd636b566ba14fd1c6`,
  `mcp-current.log` SHA
  `5a131d6f96242a85f48bdb048ec1b35be02e02af4dc6cfb84abbf35a25716dd9`,
  and `lsp-current.json` SHA
  `a3559b39ca9b660f97f3d335402814f9ebd8fc5382886aa092bee4443604d8db`.
  The exact linked debug CLI also passed all 52 canonical projects and
  971 emitted files. `canonical-plain-lua-policy/report.json` SHA
  `d5318a16bce7c452470a7058b9b6a7bee3bcb1bfa5f95c41991a7282908062a6`.
  The full native-linked LSP suite passed 582 unit tests and two doc
  tests, SHA
  `a623afefe91de7ea392fb84dd96c331a472a2409270923a51bf84b72c1b8a478`
  (`plain-lua-policy-full-lsp.log`).
- IDE.08 and PROJ.08: the actual upstream API now returns the number
  hover and exact field completions from a compatible ordinary Lua
  module. Read-only code-action previews honor the source capability,
  use the same checked lint facts as LSP, and avoid type-only syntax
  edits in raw Lua. The three mixed-source API regressions passed,
  including the earlier paired runtime and source-error controls.
  `plain-lua-policy-editor-api.log` SHA
  `d86ed3863a2a0fc05c34203a6f12fb955380b0c5cd08058e8f314762b780e382`.
- The [private four-host plain-Lua replay](https://github.com/Kyonru/tua-luau-qualification/actions/runs/48949495561)
  is running on `4433119f97c078f2f05614b2c4dfab8fc25c0523`.
  This candidate contains both native diagnostic and API fixes. The
  temporary repository deploy key was revoked.
- The installed VSIX exposed an adopted workspace-only request guard
  that also rejected an explicitly opened standalone format operation.
  The formatter now accepts that operation using the loose source's
  profile. An unrelated adopted workspace with four-space indentation
  leaves the loose file's default two spaces intact. The installed editor
  applied the expected local edit in the test's in-memory comparison,
  and the file was unchanged on disk. Stock Run, Restart, Stop and mapped
  Game Console passed again. `installed-standalone-format-final.log` SHA
  `7e1c28225deebf0c70942628e2f1a914e2db27ba9586344aafd932ddfefcb16e`.
  The separate focused LSP run passed all 17 formatter tests.
  `standalone-format-profile-final.log` SHA
  `d9ad25e1b70c5b5261665ca4fb96a6db5f48e966f2238e7931710b96ac6f0301`.
  The packaged CLI and VSIX passed the identical native artifact and offline
  smoke checks. The two staged artifact hashes are
  `543b72b9e133d517d9b903c51a46758dae3e6ad7ecc2cf726204207ca1251d9c`
  (archive) and `d78675fafc0d397c9ab59736505df9d3f99d28f601809096c7250c771c87c403`
  (VSIX).
- M7 default rehearsal: adding the durable marker to the fresh preview
  starter produced a working project with its existing starter bytes.
  It passed actual formatting, check and build. A second init kept the
  adopted configuration, and init on existing legacy typed source kept
  the source and implicit legacy behavior. `init-adoption-rehearsal/report.json`
  SHA `fe57889dc0b70a8ee5bf7bd79d241e351230b492e32e2baa6f63476582bca022`.
- The isolated converter and stock runtime rollback regression passed
  on the exact staged formatter candidate. It builds the conversion
  inputs independently of the active Tua engine.
  `exact-preview-converter-rollback/report.json` SHA
  `6f6e7a3b3a71e429c2990bda3b88ce2718add186a0a3e06f5d73fa1c2ef5667d`.
- The pinned upstream compiler accepted all 285 documented `tua` and
  `luau` snippets in the README and documentation outside the plans.
  Three Arena tutorial excerpts were checked as table fields, matching
  their documented context. `standard-document-snippet-grammar-final.json`
  SHA `80bbf9fa5e151a32d02ed3f1db5133ff1236a2ebd73229157939c97e98fe8823`.
- Private Windows job `150546058107` passed staging, the installed
  Asset Explorer regression and stock standalone/fused launch. The job
  reached the 45-minute time limit during the full Rust suite. Log SHA
  `59c1b228196d8a4a8cdc941c9de8ef63ebfe6e53c052d843e6482da9ed4fcd95`.
  Intel Mac job `150547509112` passed staging, the installed editor,
  stock standalone/fused launch, the authored profiler source assertion,
  and all 3,326 enabled Rust tests. Log SHA
  `901a97358e792e5a6c2c784020465743871cc39966f3521f232bf20a3c8d6425`.
- Apple silicon job `150553102145` passed 3,329 enabled Rust tests.
  Its installed-editor step aborted during the pinned Microsoft VS Code
  download (`ECONNRESET`). Repeat the installed editor in a hosted run.
  Log SHA `d1a534277ae79b860503f867914bd28322f1f0ead581941944c6acaf143ddf9f`.

### Pre-retirement comparison

- The `88f709a4` local Apple silicon preview combines the two transition
  engines. Its executable is 50,158,864 bytes, archive 17,487,158 bytes
  and VSIX 19,896,043 bytes. `otool -L` lists only the macOS system
  libraries and frameworks. The frozen pre-migration CLI is 33,917,424
  bytes. Preserve the preview artifact above for M8's same-build-profile
  comparison.
- Legacy general-purpose consumers still include Tua normalization in
  `parser/normalize.rs`, type checking and project queries in
  `check/` and `analysis/snapshot.rs`, the legacy emitter and formatter
  dispatch, and the legacy CLI, LSP and API branches. The retirement
  proof must distinguish these callers from stock Lua syntax validation,
  LuaCATS interfaces, the Dialogue DSL, and the source-backed emitter and
  domain queries shared by the adopted toolchain. The standalone
  converter has no dependency on the active versions of these paths.
- Before removing those consumers, qualify the M7 marker and refusal path
  for typed projects in `config/parser.rs` and `config/mod.rs`. Remove the
  transition dispatch in CLI `check/mod.rs`, `build/mod.rs`, `build/watch.rs`,
  `formatter/mod.rs` and `api.rs`, and native/legacy scheduling in LSP
  `server/analysis.rs`, `server/handlers.rs` and `server/scheduler.rs`.
  Retain the pinned converter's independent tests and assign each remaining
  legacy-only test to a migrated assertion or a documented exclusion before
  removing its fixture. Repeat the host matrix and inventory on final HEAD.
- Preview `make -k verify ci-check` exited successfully with the staged
  `88f709a4` executable and its pinned native archives. Its initial full
  Rust pass reported 3,330 enabled tests and three ignored. Later build
  targets ran while the checkout advanced, so replay the broad gate on a
  fixed final revision. `exact-preview-verify-ci.log` SHA
  `b218efbdd94a86b9af9252488ed23b5e12e1917134ea8c11321713ce6b747267`.
  The staged binary also passed the ten-minute
  resource-only retention replay with 120 fresh edit cycles, 12 module
  churn cycles, and sampled RSS first/last medians 80.72/83.88 MiB.
  `current-preview-retained-soak/report.json` SHA
  `4ea26e5a9a0342babbd6b519aa7b969de7a2ae0d4b2cf839b3151228e7fda698`.
  Complete remaining host, quiet timing and per-feature acceptance gates
  before switching default templates.
- GP.DIAG.14 regression and repair. The frozen real check reports two TL4033
  findings (late insertion and wrong field value) and a TL4034 loop hint.
  The `88f709a4` preview emits the underlying upstream type error alone.
  The pinned native probe captures the existing table property's insertion
  location through aliases and retains the checked write type at a bad
  assignment. The retained native checker now publishes identical warning
  text and locations for that fixture. CLI tests cover nested/aliased shape
  identity, all four loop forms, independent settings, shared severity and
  inline suppression, unchanged emitted bytes and the hard upstream type
  error. LSP tests cover the setting, warm requests and edit/restoration
  at the exact range. `jit-guidance-transports/report.json` SHA
  `b656f82ee1b16293b20f0f0b2d90bb50284fce94bca356d8a4a4e360f6a5cfc8`
  compares CLI findings with the real API/MCP tools and an unsaved API edit.
  The focused CLI/LSP test logs are `jit-guidance-cli-final.log` and
  `jit-guidance-lsp-final.log`. The 56 feature-project files pass `tua fmt`
  and `tua fmt --check`. No general-purpose reanalysis was added.
- The frozen checker reports `TL4076` at both top-level callback
  definitions following `love.draw`. The adopted preview now reports the
  same messages and coordinates using the retained Luau AST. The actual
  CLI test covers direct assignments and function declarations, disables
  the rule through project settings, and confirms no warnings on nested
  definitions, shadowed locals, or replacements of a seen callback.
  `love-callback-order-frozen-comparison/restored.log` SHA
  `717df2810f1dec4c5a9ff528256d73953958f5c35673c1d07e3013c0f22a278a`.
- The pinned unmodified solver V2 rejected `for index in ipairs(numbers)`
  with one binding. Its final checker compares the iterator parameter
  minimum with the number of results the source chooses to bind. Both the
  prior preview and pinned `luau-analyze --fflags=LuauSolverV2=true`
  reproduced the spurious `2` versus `2` count diagnostic. The verified
  production patch drops that comparison in `TypeChecker2.cpp` with the
  pin unchanged. Actual `check` and `build` accept single-binding `ipairs`
  and `pairs`. Stock Lua executes the emitted file, the index remains a
  checked number, and the custom iterator missing its required state is
  rejected with the original arity error. All three focused CLI suites
  passed with the production CMake archives. The same 88 pinned upstream
  test objects passed 4,481 cases and 29,347 assertions before and after
  the patch. `single-binding-pinned-upstream-suite/report.json` SHA
  `0d482a688f762694f63af0f757d48e5aac565e1232be6d98a61bd71737f8de6a`.
- The approved private GitHub matrix for `164200e5`, run `48952427793`,
  never started a hosted runner. GitHub’s check lists a payment or
  spending-limit issue. Job `150562572005` contains the check annotation;
  there is no test result for this revision. The upload went only to the
  private qualification repository and the temporary key was revoked.
  The isolated Lima Docker guest with host mounts disabled was restarted
  for a local Linux replay. It can complement the earlier hosted results;
  current native Windows qualification remains open.
- The isolated Docker Linux x64 replay of `fd95fb2e` built the pinned
  adapter and release CLI offline. All 52 canonical projects passed.
  The stock game profiled 50 samples attributed to the authored game,
  world and trace. Its archive and VSIX passed the extracted offline
  smoke. Installed VS Code passed the mixed typed suffixes, game previews,
  cross-module Store/Save edit, standalone formatting, and stock LÖVE
  Run/Restart/Stop with mapped console output. Under
  `m7/docker-host/current-fd95fb2e`, canonical report SHA
  `4342f2e594f8e3a9147fd69d1302c114a4933b5e0de189a003c3dbca28b0fab7`,
  VSIX SHA `f6f50729605b61d6e28cacc1dc3585ce8e5a377325bb64f082168fb2f789f257`,
  and installed replay SHA
  `f73e0e8505b66e2c0d6249d7488f6a2a019e6a158e84274d7b046db7689473f5`.
  This is translated Linux x64, in addition to the earlier native
  hosted Linux x64 result. The newer edits still require a final replay.
- The frozen CLI confirms the GP.DIAG.15 gap. A resolved plain Lua export
  and a local typed function each report `TL4056` and `TL4068` on discarded
  calls. A consumed imported result reports `TL4056` alone. The initial
  Luau preview reports none. The new retained annotation index has passed
  focused CLI cases for ordinary Lua and projected LuaCATS providers,
  and LSP hover, completion tags, semantic tokens and unsaved provider
  edit/removal. Actual API and MCP hover agree on the checked imported
  return type and documentation. An API overlay edits and restores the
  guidance independently of the emitted runtime. The declared source
  remains inside the selected workspace. `annotation-guidance-transports/report.json`
  SHA `9961dd5b5e79ee4c00db0e9d05a49ca0d89dd51c78905fcdf7a4baabe9008a2e`.
  The qualified annotation build passed all 2,356 active Core tests and
  all 585 LSP tests. The source-linked LSP action check returns exact
  authored edits and refuses a replacement whose checked return type
  differs. `document-actions-lsp.log` contains the focused replay.
- The same LuaCATS member guidance is preserved for `---@type fun(): number`
  and `---@return number`. The frozen direct-module-function control and
  candidate both accept the returned callable with no advisory messages.
  The focused CLI test and all 22 LuaCATS Core tests passed.
- PROJ.02 now has an explicit path for checking a standalone `.luau`
  source and a `--language luau` selector for standalone `.tua` check,
  file formatting and stdin formatting. The CLI preserves legacy
  manifest authority, invokes actual upstream type analysis, reports
  hard stock target errors under `--!nocheck`, and writes no check output.
  The API and MCP preview the same formatted bytes for both selections
  with no writes. The API rejects paths outside its workspace or another
  configured project and still requires the source capability. All 120
  active CLI unit tests passed. `explicit-loose-luau-mcp/report.json` SHA
  `b72a3157b51f92b5a9ab3104fc45a11f4b8737358a857fafa51957a7e7e124fe`.

### Preview qualification and editor repairs

- Exact Apple silicon CLI SHA
  `c581f0229c7f1c31215f3a194ec0ec5d3909a9512a891e2e04180385239baf6c`,
  with static adapter
  `9aa21edddcface4900fe55bc6a563f592bf865045ae15426091d0ee0f66fc164`.
  The archive SHA is
  `8a5cc314001043e26637f955590bf10481d4eb205f2c16ae92bfea3bd1422ff7`
  and the VSIX SHA is
  `2beca0d962a0ccbbd292e34de8b736073579131c3f23b70bc0b52c5fb0f7ea48`.
  These contain the staged notices and SBOM and passed the offline
  extracted-artifact smoke. The installed VS Code replay passed the
  adopted project previews, unsaved edits, loose `.luau` formatting and
  actual stock LÖVE Run, Restart and Stop with source-mapped console output.
  `preview-67037de7/installed-macos.log` SHA
  `99dc2b7e312b24f18ed16e99c3420b830cb277c762e4b9ecf3b196daea950a97`.
  That log also records an unsupported semantic editor query for a loose
  `.luau` outside the adopted workspace. Standalone formatting and CLI
  checking have separate passing evidence. Keep the loose semantic editor
  case open and preserve configured-project language authority.
  A direct protocol replay reproduces it for hover, diagnostics and
  semantic tokens. `loose-editor-draft/before-67037de7.log` SHA
  `c6fe61194a0db73ad71f762b4a221c9767152f0792f3c2bceddfc308e15fb564`.
- GP.DIAG.17 direct protocol replay on the exact staged binary returns
  generated schema hover and completion for an adopted `tua.toml`.
  Its unsaved unknown-key diagnostic instead fails as an unclassified
  Luau entry. `config-editor-67037de7.log` SHA
  `96d8e6f8eb1f397d901e48f47dbe078d86ca5594b0ea03ad73f1133859a8b89b`.
- The fixed-revision Rust suite passed 3,339 tests and ignored three
  optional tests. Clippy passed. The broader invocation found that
  `5262135c` changed the generated Annotation Guide directly. `2e3bfa9f`
  moves that guidance into the shared metadata and regenerates both guides.
  The subsequent extension gate passed all 331 tests and its activation,
  grammar, theme, manifest and launch checks. It is recorded separately
  from the earlier full invocation, which exited with the guide drift.
  `preview-67037de7/verify-ci.log` SHA
  `46f4eca191d6bfd99570112a2f0971ee8a812fac5732ded6e73afed9913fe89e`.
  The later build targets ran as the guide and editor fixes advanced.
  `annotation-guide-drift-extension-check.log`
  SHA `83b7a16573f23c498a1fadece52da953e70691c6bdfbdc612c7da7fed99a36fb`.
- `b4b37b48` reuses the CLI's Core config parser on the editor overlay.
  The actual LSP regression publishes `TL3001` on the misspelled key,
  offers the exact schema rename, and clears the diagnostic on correction.
  All seven config editor tests passed. `config-diagnostics-focused.log`
  SHA `9f383d3a9a5241e6411c3c85acd6c7383454471ed59f37594038e524871b595b`.
  The actual CLI server returned the same `TL3001` range, proposed only the
  key edit, preserved hover and schema completion, and left the manifest
  unchanged after an unsaved correction. `config-editor-protocol.log` SHA
  `24c49c3a6a8a9ac446d4eb6be4281415df926edec276a8bfea9db7fc32136208`.
- `d1687f16` reuses the Core standalone analysis in CLI checking and
  editor queries. The retained session admits the explicitly opened file.
  The tests verify checked hover, completion, diagnostic and semantic
  token results, unsaved edits, rejection of an import of a separately
  opened sibling, `.luaurc` changes and manifest ownership on creation
  and removal. Both prior loose CLI regressions still pass. The actual
  linked server independently returned `number` hover, `TL1100` at the
  authored invalid assignment and source semantic tokens.
  `loose-editor-focused-repeat.log` SHA
  `a42f39465b42434d0cc6074c30b70839abd0d61f4e55be8645f63321e26af8ea`
  and `loose-editor-protocol.log` SHA
  `c356a38d79addbe1c239e3bfa31dd141b2fa75d2109d7a44698c88547df4b4af`.
- The `d1687f16` Apple silicon archive and VSIX passed the offline extracted
  smoke at SHA `368293d399fa9ec86a0cf6742eb2b1be8e5b705f5574a39d997aa9dcae83cf56`
  and `2e7ecb786658b32e0b03cd5c8c9939c2b72fec127a2ae1278b0b6a68da2bd701`.
  The staged executable SHA is
  `0048af06d567bc64feb57cb00f5eb8321db4aef7bb776af20caab78695fc082c`.
  The first installed replay verified standalone hover and diagnostics.
  Its formatting assertion expected a single replacement and received two
  valid indentation edits. `26faf705` checks the exact formatted text after
  applying every nonoverlapping edit. The repeat passed standalone hover,
  diagnostics, unsaved correction and formatting, plus game previews and
  stock LÖVE Run, Restart and Stop with authored console mappings. Report
  `preview-d1687f16/installed-macos.log` SHA
  `3f50afffff385d8ba9745f9b7ece256421f7b1452cc792d223ead285e229ff22`.
  The stock standalone and fused game captured 15 frames and 38 samples
  mapped to the authored game, world and trace. Runtime log SHA
  `83617f4bf46a9ef5980f9058abf88323019c7a469a8cf6b9d82415763e28d416`.
- Exact `26faf705` Apple silicon executable, archive and VSIX SHA values
  are `a4db9a0b03f350719c430b2a8592824a063b186bfd2cef37217fe77aee9b3501`,
  `bfca612afaec68ed3d747c38f89c8f7829e8c0394cd4b8a9193158f5fe85a18c`,
  and `f8a2639015263cfd36c0f46a8d64ec401520ed584a536001324b7b049f6efe62`.
  The extracted package smoke and installed editor passed. The stock
  standalone and fused game captured 15 frames and 37 samples with
  authored game, world and trace mappings and the original causal trace.
  Under `preview-26faf705`, offline staging log SHA
  `b473313d61ade8ff43f9fd2a5879c3a982e76246195680eea50dd4e372d88c43`,
  installed replay SHA
  `d674ba6a57ad27e9ee1a6a5348bf70a81e4257f38fcc7b7e76cd0e91b2fa3a00`,
  and stock runtime log SHA
  `d37ce4a2757ca48aea85dea1a623339ebbb2e317a88dd6139a66cb260dd7680b`.
  Exact `26faf705` also passed all 52 clean-copy canonical projects and
  971 emitted Lua files on the applicable stock interpreters. Report
  `canonical-26faf705-macos/report.json` SHA
  `df8a5076a0298ea942b88f6b749fb925bfa37a395e3e8f2915a93cdc2d7c1c67`.
  The same Apple silicon CLI passed the Intel LÖVE control under Rosetta,
  including the fused package, authored origins, 15 frames and 39 samples.
  `preview-26faf705/stock-rebuilt-love-intel.log` SHA
  `232b0f8c45ab4690b1a16c15fd1fc3aa1fa7b0a785dbc016abdbb2b37f38032d`.
  The pinned local Lua debugger bound and hit the authored `src/main.luau:4`
  breakpoint in stock LÖVE. `preview-26faf705/love-debugger.log` SHA
  `53ee3b2b6f4e7d948cd6ec6608846a8ca06a3f74851994deda1c0677073b7127`.
- EXT.06 production projection controls: the actual C++ span operations
  leave authored bytes intact, map offsets across an insertion, and
  reject overlapping and split UTF-8 edits. The `26faf705` packaged
  binary inferred a `number` for the unannotated Signal callback, mapped
  the listener to the authored emitter, and proposed exactly two authored
  rename edits while leaving an unrelated bus with the same event intact.
  It formatted the original buffer, mapped an unsaved bad addition to its
  authored line, and cleared the diagnostic after restoration. The emitted
  Lua loaded only `tuasignal` and returned `8` on Lua 5.1 and LuaJIT.
  `projection-guards.log` SHA
  `402d2ce926506c6cf8867a2c34732c54718d7478744d2aec577eb799133fb908`
  and `projection-editor-replay.log` SHA
  `68352da8a0954a50846aa53cd4240c13b888561ea3ddda20e9820f71b476d54b`.
- Exact `26faf705` Linux x64 replay used the local Docker image with
  networking disabled, a guest-only temporary input mount and the existing
  Rosetta translation. It built the pinned analyzer and CLI offline,
  passed all 52 canonical projects and 971 emitted Lua files, and recorded
  nine stock LÖVE frames with 51 samples mapped to game, world and trace.
  The Linux archive and VSIX passed the extracted offline smoke. The
  installed editor passed the game previews, standalone checked editing,
  and stock Run, Restart and Stop with source-mapped console output in the
  guest's private mount and loopback network namespaces. The artifacts and
  reports were collected before stopping the temporary container and VM.
  Under `m7/docker-host/current-26faf705`, the canonical SHA is
  `a58b58e8d31d8d10f6a605c137bef953a05e6b1e7a2460eb8c832d8d46756e1f`,
  the stock runtime log SHA is
  `2b5346130fe2816b6411fc903df0995c614ffd2802f84850e06cd3d1a7da537a`,
  and the installed replay SHA is
  `725bec33f9ac879707f727aabc716607e7db60e476eb768282ef9cc5350ba332`.
  Archive SHA `15243c75b620d4b964004c854ab7b3342385e680e3d72f89e709f055e1e9b259`
  and VSIX SHA `636ab2e309a8de96ed40b39f1ee944acf58903ea77e36aeb9b2dfde34c4ebd51`.
- The optional Ollama model listing timed out and the loopback endpoint
  refused the bounded availability probe. Live model task success remains
  unmeasured. Keep this separate from the required offline reference and
  negative-control results.
- The fixed `26faf705` workspace Rust suite passed 3,342 active tests with
  three existing optional tests ignored. Core passed 2,356 and LSP passed
  588. Clippy, the 331 extension tests, offline model contracts, clean
  examples and Arena checkpoints, and docs checks passed. The parallel
  `make -j2 -k verify ci-check` run exited with the completion-ranking smoke
  timing out during initialization. After the other jobs completed, the
  identical smoke passed serially with the original timeout on the debug
  binary and on the staged release CLI. No fixture, threshold or ranking
  assertion changed. Reports under `preview-26faf705`: `verify-ci.log` SHA
  `593ea36086723bad9df5c311e93eef66547e402bfa6f5929cb0db45ba32e7d72`,
  `completion-ranking-serial.log` SHA
  `e402c915b1b4cbee007701ebfc8780b3d795d8ba75e7d9ed2c921f1044a80f00`,
  and `completion-ranking-packaged.log` SHA
  `4b5be9e876a69ddf30c9dcffd46f50de4d588d323375c08bbfae254cc7ce528f`.
  The private repository's latest run still lists `48957009867`, with
  zero registered self-hosted runners. The new host evidence qualifies
  the local preview slices. A restored Actions account or a native runner
  is needed before proceeding through the remaining release gates.
- Both pinned stock LÖVE 11.5 host builds passed the standalone and fused
  launches with the exact current Apple silicon CLI. Native arm64 recorded
  15 frames and 39 samples. Intel LÖVE under Rosetta recorded 15 frames and
  40 samples. Both mapped game, world and trace origins to authored files
  and recorded `2 attacks, 1 suppressed`. Under `preview-67037de7`,
  `stock-rebuilt-love.log` SHA
  `232b0f8c45ab4690b1a16c15fd1fc3aa1fa7b0a785dbc016abdbb2b37f38032d`
  and `stock-rebuilt-love-intel.log` SHA
  `f3d1197618f2c375f1e38e83dd3bdf49f3c25cdf98b406bb0d450cf389f663e7`.
  This latest Intel runtime control used the arm64 development artifact.
- The first matched timing replay passed while VS Code indexed generated
  fixtures under the workspace. The second used disposable directories
  outside the workspace to avoid that indexing. All three real games and
  both representative fixture sizes passed the original comparators.
  Installed visible completion p95 was 121.71 to 124.35 ms (+2.18%).
  Visible hover p95 was 14.74 to 14.84 ms (+0.63%). Both have 20 samples
  after warm-up and pass the original 5% gate. The identified C++ tooling
  process was paused with approval and resumed immediately after the test.
  Evidence under `qualified-local-performance-67037de7`: `real-games.json`
  SHA `8d1ca5cf5ed795cb4e95b1e62bae02c2c10efe303ad396d77ffa5ee5d15374bb`,
  `representative.json` SHA
  `56d95317485eb823abfdfb6d17aea03b0638bb524ca76e9f7b1c0e48bd1d3a7f`,
  `representative-comparison.json` SHA
  `f6fdc239a25a889db3a9c7c3e45fcb4131a5bfdb920407c70332c31070c67112`,
  and `visible.json` SHA
  `c0214e8f4621d573e44d4c7628b2eb98af70640f96047e337ae6add368f43279`.
- The production analyzer and unmodified same-pin control passed 6,640
  matched C ABI requests in a separate quiet run. Warm p95 milliseconds
  (upstream to adapter) were ordinary `0.059 to 0.132`, ECS `0.222 to 0.567`,
  Signals `0.168 to 0.233`, and ordinary/100 modules `0.256 to 0.373`.
  The report includes cold, local/dependency edit, incomplete source,
  contention, cancellation and RSS observations. The analyzer was unchanged
  in the subsequent Rust editor fixes. The same approved C++ tooling process
  was resumed immediately afterward. `matched-native-quiet-production/matched/summary.json`
  SHA `6a0f7483740b899ae65fd2dcc9c6cdc0f141e6fdb7aee3391278f7caa5df818d`.
- The exact release passed the 600-second retained-editor resource gate
  with 120 fresh edit cycles, 12 module churn cycles and three retained
  modules. First and last RSS band medians were 79.14 and 87.58 MiB.
  Peak RSS was 87.67 MiB. Every checked type and diagnostic followed the
  current source revision. `retained-67037de7/report.json` SHA
  `f2c90c413b940f8bf4e2e3a2350b06276af643cc76b12d832dab3abcf0d64352`.
- Fixed-seed bounded fuzzing passed all three campaigns for the current
  source and static adapter. `source_pipeline` ran 5,974 inputs,
  `project_config` 60,960 and `protocol_and_paths` 5,077, each in 61
  seconds with the Rust and FFI caller instrumented by AddressSanitizer.
  The prebuilt native C++ archives were uninstrumented. Logs and exit codes
  are under `fuzz-67037de7`.
- The exact `67037de7` CLI passed all 52 canonical projects' clean-copy
  formatting, check, build and repeat-format steps. Its 971 emitted files
  passed the applicable PUC Lua 5.1.5 and stock-LÖVE-linked LuaJIT 2.1
  syntax checks. `canonical-67037de7-macos/report.json` SHA
  `300580d6aafbb8dd46ae1118580ca3008b1606506b7a4b4e6e7974a1fd30867a`.
  The unchanged bundled runtime suites also passed both interpreters,
  including Dialogue ownership and Save version/migration assertions.
  `runtime-puc-67037de7.log` SHA
  `464ed5c6ff5c551ac001914c78b5f780379b53a5acf80fa25b15f4de2a5b066f`
  and `runtime-jit-67037de7.log` SHA
  `fdac18fbc7daa259c10caaa438810ffe7ea5deabf744fe22f99f8ae30d616986`.
- [Private Windows retry](https://github.com/Kyonru/tua-luau-qualification/actions/runs/48957009867)
  used this exact revision. The selector job `150577269522` stopped before
  any step, and the Windows artifact job was skipped. The check annotation's
  reported cause remains account payments or a spending limit. No billing
  settings were changed. The temporary deploy key `172979639` was revoked.
  The repository lists zero self-hosted runners. Under `preview-67037de7`,
  `private-windows-summary.json` SHA
  `d6ef6e13acf6550fd213841526785b8daeb05104979446046d40d4295470da1c`
  and `private-windows-check-annotations.jsonl` SHA
  `cd5dd55dd8a7d0b85ce9c4c2a73ad93eaecacccc1b6238fa5d98b55a6419dcae`.

### Public Windows preview qualification

- The user approved a separate Windows-only test branch in the public
  `Kyonru/tua-lang` repository after reviewing source and log visibility.
  `ci/luau-windows-preview-01` contains one commit
  `e245400ff485b3a3949807c4d9dccdadcfc4dd48` based on the already-public
  `main` commit `ccc44d1501a899056cccf8e5883cbae72fbc60b7`. Its implementation
  matches the tested `26faf705bac270983375ec3b93c5e25637f1cecc` preview.
  The tree differs in 29 reviewed paths covering the branch-scoped workflow,
  six omitted workflows, a public ledger stub and local-path redactions in
  21 documentation and evidence files. Workflow lint, JSON validation and
  the snapshot whitespace check passed. A targeted scan across 1,311 changed
  and added paths found no private working paths or credential patterns.
- GitHub rejected the existing OAuth credential for workflow changes.
  A temporary repository-scoped deploy key created the approved branch.
  GitHub confirmed the branch SHA and the key's removal immediately after the
  push. The named key was `Temporary Windows Qualification snapshot upload`,
  ID `173027252`. A subsequent authenticated GitHub listing filtered by both
  that title and ID returned no matches. The branch has a read-only Windows
  job with no artifact upload.
- The [public Windows job](https://github.com/Kyonru/tua-lang/actions/runs/49025236670/job/150796103545)
  passed pinned native input preparation, offline MSVC build and linkage
  inspection, and extracted Windows archive and VSIX smoke. It passed the
  stock LÖVE standalone and fused game launch with 16 frames, 46 profiler
  samples, and game, world and trace origins. The Rust workspace suite
  passed 3,306 active tests with one existing optional test ignored.
  Installed VS Code passed Store/Signal, game and asset previews, imported
  Save schema edits and standalone editing. It timed out waiting for the
  launch marker after the Run command returned the expected build location.
  The complete log `public-windows-job-150796103545.log` SHA is
  `2da78f242dacadaad4f032a760e8ff15079c7fecce67b2b70c9363706f90fde8`.
  The CLI SHA is `1783294532c4fda5b7c5025bae8fd10c93f0d703c6ab66665ea50eec96c94e7a`,
  archive SHA `c9c8299ce400b970003da24f38e14399b13f787fc2721a522abf86d6394c9190`
  and VSIX SHA `60fa069f3167b63548b2748606f540a439fc53e2fe53bc9ffcaf3cefa87d36e6`.
- `67b01990` makes the installed Run and Restart fixture's marker bytes
  portable. Windows Lua text append can change its newlines to CRLF;
  binary append retains the exact-byte assertions. The replay using the
  installed macOS VSIX and stock LÖVE passed the two launches, mapped
  console logging and Stop. This does not establish the Windows failure's
  cause. `installed-binary-marker-macos-retry.log` in
  `m7/github-qualification` contains the installed replay, SHA
  `685d74b386fa135bb49595e3dab21c38a46eecc712a8b12cdc2fc1cfc7078d5c`.
- The approved test branch fast-forwarded to
  `71bb4d36a995acbc19da5f9f25529c2fb106ba05`. The four changed files match
  the exact blobs from `a7ccae8e` and cover the binary launch marker and
  shader operand repair. Verification confirmed the previous snapshot as
  the parent, the reviewed path set and a clean diff. The authenticated
  HTTPS push succeeded with the workflow unchanged. The
  [recovery job](https://github.com/Kyonru/tua-lang/actions/runs/49027743623/job/150804180476)
  passed its native MSVC build, archive and VSIX smoke, installed VS Code
  with stock LÖVE Run/Restart/Stop and console mapping, and standalone and
  fused launch with 16 frames and 45 profiler samples mapped to game,
  world and trace. The native suite passed 3,307 active tests, including
  the ShaderScan regression, and one existing optional test was ignored.
  CLI SHA `96eadb0d66440af199f7be4dab705232cae88ad6a441cf06588fa8be8aeebd1c`,
  archive SHA `2ad7dde22afceca61fd31c682d30f04f636820e71b24e45d1704543235c81f34`,
  and VSIX SHA `f82c1069a2f8b99c4fbe1dcfc2e93120afb73990b141e6db4db8e550b9f34925`.
  `public-windows-job-150804180476.log` SHA
  `3dd40a7a58b356562e1e74ee7e417b3e43856e5aa55e773ddb1ac65d8ac1d0b6`.
  The exact same Windows setup is in the reusable workflow as of
  `88cca3ae`, which passed Actionlint and ShellCheck.

### Stock shader operand parity

- The preview comparison used every original shader fixture in
  `crates/tua-core/src/asset/fixtures/shaders` and the unchanged
  `scripts/love-shader-facts` stock LÖVE harness. The frozen compiler and
  `26faf705` matched the external compilation failures and loader lines
  for all 11 shaders under desktop and GLES, with LÖVE and glslang. The
  static missing-entry-point error stayed active with external validation
  off. `shader-qualification-26faf705/corpus-comparison.json` SHA
  `1b8ceb588184a43feb18f30786547aad7d175903271b228483f4264514153189`.
- The 32 payload calls exposed upstream overload errors for valid numeric
  strings and 4×4 Transform sends, plus lost checking of a final expression
  available as a Luau type pack. `a7ccae8e` aligns the generated stock
  overloads and uses the retained checked operand and original layout
  string for exact GLSL validation. The candidate accepted every successful
  stock payload and reported the expected TL2013, TL2014 or TL2015 on every
  rejected one. Direct or opaque Shader receivers reject invalid literal
  layouts, while runtime layout variables and uncertain numeric strings
  retain their supported type boundaries. No upstream pin or runtime Lua
  changed. `shader-compatibility-corpus/send-comparison.json` SHA
  `22ef27a90b9e37131100c89fb0d7c2c3c06f442df8b94891ba8b85c869242b2d`.
- The repaired static preview CLI SHA is
  `3339978e26a1e13673e264e7f15c8f5445cca1647ef4d41ab102262cc2332b81`.
  All seven ShaderScan CLI tests and 588 LSP tests passed. Exact stock
  compiler diagnostics, unsaved include changes and recovery, and
  source-linked completions and definitions passed via CLI/LSP/API/MCP.
  A formatted emitted project rendered and checked the exact pixels
  after numeric-string and Transform sends, and skipped an absent optional
  uniform. The clean canonical replay passed 52 projects with PUC Lua
  5.1 and the stock-LÖVE-linked LuaJIT syntax gates.
  `shader-compatibility-candidate-opaque/lsp.json` SHA
  `23f096b9e658040b9e36d8431986e4c8323c320840e6d2937c200d0308cc2e07`
  and `canonical-shader-compatibility/report.json` SHA
  `f3dd3d468d6a4141d3ffe3c22d79824d7e31dc85c7bb6595db19b4121fdf2824`.
- The installed Apple silicon VSIX returned the exact two uniform
  completions and navigated to the identifier in the original GLSL include.
  An unsaved float-to-bool edit changed the hover and rejected the numeric
  string. Reverting cleared the diagnostic without writing the include.
  The valid Transform send and stock Run, Restart and Stop passed in the
  same installed editor. `preview-shader-installed/installed.log` SHA
  `0791eac2e0da9cf378d15a056c1d7335038a6ec840d09a8500e016c416ef864f`.

### Exact macOS preview after shader repairs

- Clean `2c035dc08f8a2b21b7564ad589515fade89450df` Apple silicon CLI SHA
  `5214a431a8ced82964c3039f6bf271a5009562ae42d6e6c91b2a4aa8ae852ec1`.
  Extracted offline archive and VSIX smoke passed. Installed VS Code
  passed all previews, exact shader include queries and unsaved recovery,
  and stock LÖVE Run/Restart/Stop. `preview-2c035dc0-macos/installed.log`
  SHA `c9979374af51568d035fadcfbcb3d67437908d4a6d804730ba7ca32195f4fd9d`.
- The same clean source linked an actual `x86_64-apple-darwin` CLI with
  the pinned x64 native libraries and a Rust 1.97.1 target copied into an
  isolated sysroot. The installed Rust channel manifest supplied the
  target archive checksum. `lipo` confirmed the x64 binary and
  `otool` listed only system dependencies. CLI SHA
  `82a4515fc13fd01cfa58fae728857275c46aa4eb0645426ce91c54a3d8f14169`,
  archive SHA `835e2a1ecda59d5d1f8b079cc558e9ad6905734ae36336e81b589e7efd942178`,
  and VSIX SHA `8203e2955fd67cb8cda63313044e76f47862bcbca339dede2b8607eab218beab`.
  Both packages passed the offline extracted smoke under Rosetta. The x64
  CLI's emitted game passed the standalone and fused Intel stock LÖVE
  replay with 15 frames and 40 samples. `intel-translated-current/stock-runtime-direct.log`
  SHA `f3d1197618f2c375f1e38e83dd3bdf49f3c25cdf98b406bb0d450cf389f663e7`.
- Pinned Intel VS Code installed the x64 VSIX, then the initial Rosetta
  run timed out waiting for the rendered Dialogue Preview after shell
  environment timeouts and extension host stalls. A command-line
  environment replay with unchanged assertions passed the Dialogue and
  Store/Signal checks, then timed out opening the Object Pool Explorer.
  Keep the installed-editor gate open for this revision. Preserve this
  translated evidence alongside the earlier native Intel-host results.
  `intel-translated-current/installed.log` SHA
  `18acdbab5fd7647ce57352a7a117cd5b6cb8c5da5f7b842586e93023802046f5`,
  and `installed-cli-environment.log` SHA
  `a892be55c65c2023204934af2d0b61f5bcfd6bdb5068b050e77ea6d313825bd1`.

### Mixed ECS schema qualification

- The frozen CLI checked a component declared with a literal
  `coordinate = "number"` field beside a computed `value` label.
  The exact `2c035dc0` preview rejected both field accesses after the
  nil guard because the constructor discarded the whole payload shape.
  Reproduction is under `m7/github-qualification/ecs-partially-dynamic-probe`.
- `a23c864c` preserves the fixed field names in a mixed literal schema.
  The retained Luau callback sees `coordinate: number` and `value: unknown`
  after passing the component across modules. The trusted `add` contract
  checks the literal labels and accepts an omitted computed field. A
  bad literal field type and unrefined arithmetic on the computed field
  are diagnosed at their authored spans. Entirely dynamic keys keep
  their binding identity with no inferred layout. The upstream pin and
  runtime Lua are unchanged.
- All five focused CLI regressions passed, including the ordered query
  and nilable reader fixture, and stock Lua 5.1.5 and LÖVE-linked LuaJIT
  returned `4` from its emitted Lua. CLI formatting checks and the
  shared CLI/LSP/API/MCP replay passed. An unsaved provider edit changed
  the callback field to boolean and restoration cleared the errors.
  `native-report.json` SHA
  `ac739b6f8d163e7bac8e55ca4c3b4f43e3a6af40f564b4045addfede5985ff76`,
  `transports.json` SHA
  `dc671a532715da194fe72dacc2f7d6d4ea173e82dd594a919d012783b372cd74`.
- The installed macOS VSIX passed the same hover and diagnostic
  transition in the unannotated callback and left the provider bytes
  intact. Stock Run/Restart/Stop and source-mapped logs passed in the
  same run. `preview-ecs-installed/installed.log` records the results.

### Offline Linux x64 preview after the mixed ECS repair

- Clean `a23c864cb0969d534dae5ef67de2da7cda58283e` rebuilt inside an
  isolated Linux x64 Docker container with networking disabled and the
  pinned Luau archives and dependency caches staged inside the guest.
  The ELF uses the system C and C++ libraries. CLI SHA
  `aa1ceb3bf1aafd5bf7392a41ebb1135715632e575c998094f4c42b6c44f5d768`,
  archive SHA `de61ce1b70b43e25ef6aeef74bb0b8a422f193057e89c9f72ce7e0b66f4141aa`,
  and VSIX SHA `8d639dd17354763a2c471358df775193ff21d530927b673aed812962fe545559`.
  Both extracted packages passed offline smoke, including mixed-suffix
  formatting, checking, building, and language server startup.
- All 52 canonical projects passed with Linux PUC Lua 5.1.5 and LuaJIT.
  The stock LÖVE standalone and fused replay captured nine frames and
  51 samples with mapped game, world and trace origins. The installed
  Linux VSIX passed the asset, graph, shader, Store/Save, loose-edit and
  stock LÖVE Run/Restart/Stop checks in an offline guest namespace.
  Evidence is under `m7/docker-host/current-a23c864c`.
  `reports/canonical/report.json` SHA
  `4dfa2f6ca6f488017fdcbc9ef573c5bd6494b1c13723d25c52c4f0ae1630f90e`,
  `reports/stock-runtime.log` SHA
  `2b5346130fe2816b6411fc903df0995c614ffd2802f84850e06cd3d1a7da537a`,
  and `installed.log` SHA
  `c918b86c18f003d7c73be8b0454abef7092dce014f5f3430db4bdac7da07c709`.
  This source precedes the installed mixed-ECS fixture in `57275e6f`,
  which was qualified on Apple silicon. The guest shut down after the replay.

### Apple silicon broad preview checks

- The `make -k verify ci-check` session used the shader-repair native
  bundle and the clean `2c035dc0` packaged CLI for fixture replays.
  The workspace suite passed 3,343 Rust tests with three ignored,
  and workspace Clippy passed with warnings denied. The checkout
  advanced during the session, so treat this as preview evidence.
- The sandbox denied loopback binding in three extension tests and
  subprocess creation in both representative profiler fixtures. With
  the relevant local permissions, `make extension-check` passed all
  331 tests and the startup checks. The profiler passed both fixtures.
  Warm completion p95 was 0.05 and 0.06 ms, and completion under
  contention was 8.99 and 8.30 ms, with zero stale results in either
  fixture. Keep the separate matched native and installed-editor gates.
- Logs under `m7/github-qualification/preview-2c035dc0-macos` are
  `verify-ci.log` SHA
  `b750e38e2d8626dcee3ea5f382b9df1c4071f2b3c842fe195b572d3e3037685e`,
  `extension-check-loopback.log` SHA
  `fef904a1995c450f9ea4c4860dd6bbe35d65a0a0901e592ade8344d4f4bfffd3`,
  and `representative-profile-replay.json` SHA
  `6a0e131b752270ffc3aff6710005f48edce9855a876e77e7647781a094393b6d`.

### Signal pattern and event qualification

- The frozen project and adopted preview both preserve handler identity
  and return `32` in the same pattern registration, emission, removal,
  and clear fixture on stock Lua 5.1.5 and LÖVE-linked LuaJIT. A new event
  registered after a pattern handler stays independent of that handler.
  The emitted Signal runtime bytes match. The adopted candidate's
  restored signature exposes the same named pattern and handler arguments
  as the frozen editor and keeps Luau's generic handler and variadic
  payload types. The names come from generated function types and the
  retained upstream call signature in `bc41efce`.
- All 589 LSP tests passed. A new actual stdio replay exercised UTF-16
  hover/definition/references/rename, separate buses using the same event
  label, incomplete completion, API/MCP and producer overlay
  changes/restoration. The native index run passed both directions of
  payload inference, bad payloads, alias rebinding and narrow cache
  invalidation. Under `m7/github-qualification/signal-pattern-parity`,
  `shared-event-editor/lsp.json` SHA
  `d990dddbc5582c0088316f7bf3c42720fb4f1496c11cbec810bfb51cd1f4b7c6`
  and `native-index.json/signal-index-report.json` SHA
  `7f808e31bc01304648a4b53111f4471f36449846cd95d940b408526489b30fdf`.
- The staged Apple silicon VSIX passed named registration, emission,
  removal, and clear signatures in an actual installed editor. In the
  same run the Signal graph's clickable emitter origin and the imported
  callback's hover and graph payload changed from number to boolean on
  an unsaved producer edit, then returned to number. Stock LÖVE
  Run/Restart/Stop and source-mapped output also passed. Candidate CLI SHA
  `b03e7f271d599e737983e6e96b77c2c0cacff84f334e1eb6ec2b836c961b151e`
  and `preview-signal-pattern-installed/installed.log` SHA
  `bf2e4736055903de56c12867192e9b9069b6caaa438dccf45fa57683e79fbe45`.

### Offline web playback replay

- The extracted Linux x64 archive from `a23c864c` formatted, checked
  and packaged the previously qualified mixed-suffix ECS fixture inside
  Docker without networking. It reproduced the prior game archive bytes,
  SHA `766930a63f23505c2ece3934cfbd9d062f8be624e69ddf557c560d809853cc61`.
  The pinned 2dengine LÖVE 11.5 player
  (`87c5645cfb7b70a0b58e9ab0d656e0fb4c0960d7`) served the generated
  headers, WebAssembly and the unchanged, content-named archive.
- Firefox ESR 153.9.0 ran unprivileged in a disposable profile with
  loopback as its sole network interface. The browser reported
  cross-origin isolation, the authored 480 × 320 canvas, no player errors,
  and 892,462 matching screenshot pixels from the game background. The
  fixture only renders that color after a stock LÖVE 11.5 version check
  and a successful imported component read yielding 42.
  The audio-disabled control reproduced the existing web player's
  startup limit described in the earlier playback checkpoint.
  `m7/browser-firefox/window-report/browser-report.json` SHA
  `e72cbfc326df5bbb8bb3ad5b041b838b0ac3382dc5642cac68f097529545d7d9`.

### Plain Lua and LuaCATS module replay

- The same fixture checked and built with the frozen compiler and the
  `bc41efce` preview. An annotated plain Lua constructor returned a
  typed instance. Its receiver method returned a number and boolean,
  and two overloads propagated number and string independently. Both
  compilers rejected a wrong receiver argument, a value outside the
  overloads, and incorrect assumptions about both results at the
  authored call sites. Both stock interpreters returned 18 and the
  copied plain Lua module matched the authored bytes.
- The installed preview selected the string overload, displayed the
  two-value method result without the receiver parameter, and navigated
  to the exported constructor name in the authored Lua source. An
  unsaved change to the LuaCATS field contract diagnosed the numeric
  argument in the typed caller, and restoring the buffer cleared it.
  Under `m7/github-qualification/luacats-interop-preview`,
  `installed-author-origin.log` SHA
  `12a251e852fbf4c94fae99dd727fa3fe795a2b1bb69def8e2290eb220be80df3`.

### Generated LuaCATS data parity

- The original Lua interop guide documents a `--!tua generated` module
  with a LuaCATS class and a local annotated array. The frozen compiler
  checks its rows against the compact schema. The adopted preview
  accepts `minX = "bad"` when the schema exists only in LuaCATS
  comments. Reproduction uses the actual guide sample in
  `m7/github-qualification/luacats-interop-preview/rooms.canonical`.
- A 2,000-record control with the same contract in standard Luau
  passes checking in about 0.23 seconds and rejects a string at the
  original field on line 1505. `dec6b05b` projects the legacy LuaCATS
  contract into the retained analyzer beside the authored row expressions.
  The output contains only the authored Lua. A typed local supplies the
  same contextual check to a module whose generated value is a direct return.
- The equivalent frozen and adopted 2,000-record fixtures both format,
  check and build. They reject the same wrong type at line 1507, column
  10, and both stock interpreters print the same item and value. The
  adopted Apple silicon check took 0.23 seconds in this functional replay.
  Native warm requests received and checked zero sources. Editing a
  disconnected generated source dirtied just that source, with no
  frontend rebuild or Signal projection refresh. A focused root without
  Signal calls also returned the correct type. Under
  `m7/github-qualification/luacats-interop-preview`,
  `generated-large-qualified.log` SHA
  `e14d446bb4611d5a50781ecb8106e5ec56991f65c65562c8d2887fad55a2c959`
  and `generated-native-qualified.json` SHA
  `41da029b4e487e3c12becc670f4cfeee431a3e22f9a5356b7d9ff1de478cd458`.
- The shared API overlay and MCP refresh checked the changed imported
  field type and rejected the original row against the changed schema.
  Restoration cleared the error. The installed VS Code replay exercised
  the same transition from an unsaved provider and preserved disk bytes.
  `generated-transports/report.json` SHA
  `385c0f42840e90c5e8ea9d54c8631787cb9408431e33277f71c591d6f3c3ef0f`.
- The testable Apple silicon archive and VSIX passed extracted smoke.
  CLI SHA `e2b170572ad3b06e10832c4638ac61d147093a1150b23b89ba725eb328334200`,
  archive SHA `560d7e39b278f1d17a9a76eaf9ead318d705ced4ce4eb942e351df12f2a93667`,
  and VSIX SHA `7585a55c2f2781e9dd6bbe345a3e915bff99a254f1eadbce5e9df6a748c727a0`.
  The binary was built immediately before the implementation commit
  and embeds parent revision `cf8b1596` with the dirty flag. The
  installed replay `preview-generated-data-installed/installed.log`
  SHA is `d02461db802cc739df7c43eca3db0c0b4c9e71ebc2fe798bdf1ee07b7b10f06c`.

### Readonly and native LÖVE object qualification

- The frozen and adopted borrowed-view fixtures both retain the
  mutable owner's update through imports and iteration and return
  `5` on PUC Lua 5.1.5 and LÖVE-linked LuaJIT. In the adopted editor,
  the nested field hovers as number and an unsaved edit rejects both
  the direct nested write and the escape to a mutable parameter.
  Its restored source has no type diagnostics. The frozen compiler
  accepts those particular cross-module writes and escapes in this
  comparison. The previously qualified generic-forwarding, mutator
  and erased-identity controls remain applicable.
  `readonly-installed-parity/runtime.log` SHA
  `c9bac935f5ed1f634591831b6c1a70322d74ce0b3755f28df85781e1330058d1`.
- A stock LÖVE 11.5 game using an inferred native loader return pack,
  a re-exported alias and nested module members ran from both the
  original and adopted archives and printed `902	902`. The
  installed VS Code identified the two returned objects as Image and
  ImageData and showed the second dimension as a number. It rejected
  the Image-only setter on the second object through an unsaved edit,
  then cleared the error. The frozen CLI diagnosed the invalid
  dimensional assignment and accepted that ImageData setter.
  `love-return-pack-parity/stock.log` SHA
  `94deec885dbb5cdc5ded1153d4503bab3867083930817c33ac11203fa39e3bc4`.

### State Machine annotation-free authoring

- The feature's callback now uses unannotated parameters. The preview
  inferred all four event names and rejected a numeric assumption
  about the event. The same emitted mixed-suffix project entered red
  from yellow on panic and used the imported multi-source method to
  return to green under PUC Lua 5.1 and LÖVE-linked LuaJIT. The frozen
  project matched the runtime behavior and accepted that specific
  unannotated numeric assumption.
- The real LSP returned the imported current-state union, the
  configured event method and its signature, and definition at the
  original `"clear"` literal. A partial callback key exposed the
  right candidates but offered no snippet. The repair uses the
  checked contextual callback-table type to insert a standard Lua
  function with inferred parameter types. The LSP regression proves
  snippet insertion at the key and ordinary insertion when reading
  the instance member. Under
  `m7/github-qualification/state-machine-annotation-free`,
  `editor.json` SHA
  `1ed979b5bd6c95ef411c3fd9afda6e46870c5b10e4d3aaa0ee6c9418ad722590`
  and `qualify.log` SHA
  `65a78ef3fae2d9d05d68c1f90a9299fb21019dfd3e3dbef51a5ff2afada154b3`.
- The installed Apple silicon VSIX at
  `preview-portable-unpack-installed` returned an editable snippet,
  inserted it in VS Code, and hovered the inferred lifecycle event as
  `"start"` in the inserted body. Disk bytes stayed unchanged. All
  adopted editor controls and stock LÖVE Run/Restart/Stop passed in
  `installed.log`, SHA
  `9450192695fb77513000c5c181f86614fe5d5d80de90f5dc23849c5b44185d53`.
  The executable uses the `a411a4bc` implementation and embeds
  `f740a9f7` with the dirty flag because it was compiled before the
  stock Lua repair commit. The VSIX SHA is
  `da5da7d8da686557ac50daf3d9d0d5e8b9b3ec79d7a6ed0eee0b27f5f0702fd5`.
  The standalone archive SHA is
  `df02238343e2ac8ccc55bdb6e1a932b4d599396d69ab7d7127890788afd01179`.
  The first extraction attempts timed out at the first process launch.
  A timed replay captured 8.93 seconds for the standalone process and
  0.53 seconds for the VSIX process. The unmodified extracted artifact
  replay then passed all assertions. `extracted-repeat.log` SHA
  `d1b3e6a21303eb9657730d449a3caa5aedeb72a902ca658067ffd5f204b040b7`.

### Stock runtime feature detection

- A preview check in the existing Features checkout reports `TL2010`
  from the two preserved runtime overrides in `examples/features/build`.
  The previous manifest has null fingerprints for these files, and the
  ECS file differs from the current bundled runtime. Preserve their
  bytes and ownership. Both authored overrides use Lua's portable
  `table.unpack or unpack` selection in opposite orders. The fresh
  52-project replay passed and did not cover those existing overrides.
- The stock 5.1 analyzer now recognizes the equivalent global unpack
  choices in both orders, including grouped and bracketed forms.
  The retained typed expression follows the available authored operand.
  Direct `table.unpack` calls still report `TL2010`. The focused real CLI
  tests and direct native check passed. The scratch module's preserved
  Lua bytes were unchanged after building, and both PUC Lua 5.1 and
  LÖVE-linked LuaJIT printed `19\t23`.
- The actual Features checkout passes `tua fmt --check` and `tua check`
  over all 56 source files, with both existing runtime override hashes
  unchanged. Under `m7/github-qualification/portable-unpack-parity`,
  `direct-native-qualified.json` SHA
  `73a1fb790322e62e571a845016a33fcb9a07eddde6bfcd7ffbacdffeb905d883`,
  `qualify.log` SHA
  `d148e4672fbbced573ca0b421556096b205dcee5ca27b6e020c697dfcabe1d64`,
  and `checkout-qualified.log` SHA
  `fc5a2d645f6bf38147df0e1a868895d411765cbe307d5665b1d05cff022bc1d1`.

### ECS schema aliases and ordered callbacks

- The fixture re-exports a component with a local nested type alias and
  an imported schema type through both typed suffixes. `world:add`
  returns the same payload observed by `get`, the imported reader and
  `remove`. A nullable wrapper retains the whole shape. The query and
  system use opposite orders for distinctly shaped components. Their
  unannotated parameters keep the component order, entity ID and system
  delta. The shared CLI and both stock interpreters returned `11`.
  The frozen compiler also returned `11` on both interpreters using its
  canonical dotted module names and erased type-import syntax.
  Trace `ecs-schema-alias-parity/candidate.log` under
  `m7/github-qualification`, SHA
  `211265c1c41536332ed90dfc7b26898da19291f02b0b6c6c7e66931bb3605134`,
  and `ecs-schema-alias-parity/frozen-runtime-canonical.log` SHA
  `b2a3f357a2dd4cd9562a8ba58f7a6c06807186a010ca7e61f10047f52b53bd1a`.
- The previous actual LSP already completed the authored `motion` field
  in an incomplete `world:add` call and inferred `dx: number` in the
  callback and the nullable wrapper return. Its schema strings had no
  definition and hovered as ordinary strings. The native repair resolves
  the schema against the constructor's checked identity and upstream
  alias scopes. The focused actual LSP test passed exact local and
  imported alias name ranges after an astral character, the resolved
  imported type hover, and a shadowed constructor negative. The direct
  ABI replay yields identical results on an unchanged request.
  `ecs-schema-alias-parity/native-navigation.json` SHA
  `33d05cce8f86e729e7403baa303e805d34e5ac91e807a5db87e6c8865ca871c6`.
- The frozen strict lint control reports only the unrelated `Unused`
  type and `UnusedImport` namespace. Before the repair, the adopted
  checker also reports the schema namespace and misses the unused type.
  The repaired CLI matches the frozen findings. A focused Rust CLI
  regression additionally checks a dead alias dependency, constructor
  aliasing and an unrelated string, with the original `TL4054` and
  `TL4075` codes. The retained direct ABI replay verifies unchanged
  warm queries, a schema edit and restore, and upstream file-wide lint
  suppression. Type usage follows checked alias scopes in each changed
  module. The ECS namespace also has no unused-import code action.
  `ecs-schema-alias-parity/native-lint.json` SHA
  `e61a52dc5b85a2297322b1e414e0d905e1dd719ca54e7caf7770f3a1e3035315`
  and `strict-lint-qualified.log` SHA
  `c602f4c45534e3979f3917497900c8b5af87f37e06cd2e9dc29ef38b0dea4c0d`.
- References and type-alias rename now include the exact alias segment
  of the authored ECS schema label. The native replay updated only
  the type declaration and the suffix of the qualified label. A label
  with escaped spelling resolves to the same type and blocks automatic
  replacement when it has no exact editable identifier range. All 46
  adopted LSP tests passed. Under `ecs-schema-alias-parity`,
  `native-references.json` SHA
  `eaee2dbfb663043e1238545ee7f8994158bde4b1fe37fe0226282f23449e3754`
  and `reference-lsp-qualified.log` SHA
  `1a70e8a8b0b22e09b089c1e26b8b1aca4588bf49f8ae4b84d95c8d658cdcb5b7`.
- Renaming the imported namespace also updates just the prefix of the
  checked label and preserves its qualified type name. The same lookup
  leaves ambiguous namespace occurrences unqualified. The adopted LSP
  suite passed all 46 tests including the exact UTF-16 prefix edit.
  `ecs-schema-alias-parity/namespace-lsp.log` SHA
  `77eb2de2fd8dcc6c6e3cef820719cbf89787f996a2e287688e19e1770f1505c1`.
- In installed VS Code, definition opened the exported `Motion` alias
  and references linked the declaration. An unsaved provider edit
  changed an unannotated imported ECS callback's field hover from
  number to boolean and diagnosed arithmetic on that field. The
  restoration cleared the error and disk bytes stayed unchanged.
  The full installed replay also passed stock LÖVE Run/Restart/Stop.
  `preview-ecs-alias-installed/installed.log` SHA
  `d479a6025e8d288c844914898777242dfb0ab1be7b159297d28f08943ca909af`
  and `package.log` SHA
  `8a0e69eb46aed92cfba894642d6650febbcb045d9dc115a13cedde8705a9ea0f`.
  The package binary embeds `ffaf6b0b` with the dirty flag because it
  was built before the `6fe1e567` implementation commit. Executable SHA
  `4467dcafe9f07639b679a88567ba573e43c869b91a80e3fbf6df4805eef5e734`,
  archive SHA `48cd5c7a5687a967513e5c304037fa688d8df98906ef91b5e22579653affaf9a`,
  and VSIX SHA `cf2649900ed4c80fac6fb562b5ee230124558f9d3d3cf10efb2805aba143ea99`.

### Signal schema precedence and isolation

- Two nested and re-exported buses use the same `impact` name. One
  declaration supplies a record, boolean and numeric varargs. The
  other bus infers a string and boolean from its emitter. The frozen
  and adopted compilers both formatted, checked and built the fixture.
  Each emitted program returned `20` on PUC Lua 5.1 and stock
  LÖVE-linked LuaJIT. Both stock logs have SHA
  `60c5ec0a44b1501a5f9bfbd3398b44ee8287d24f115dd7ec67f6434b26898b16`.
- The actual staged editor session displayed the declared damage type,
  the unrelated bus's inferred string, and the exact emitter-derived
  field in an unannotated callback. It ranked same-bus declarations,
  emitters and listeners first, including a declaration with no handler.
  The signature showed the fixed and variadic operands. Rename edited
  only the two authored occurrences, and an unsaved producer edit
  changed the callback field and raised a diagnostic that cleared on
  restoration. The CLI rejected incorrect declared, listener-derived
  and variadic payloads. Conflicting explicit schemas reported `TL5005`,
  while contradictory inferred emitters retained an unknown payload.
  Under `signal-schema-precedence`, `editor.json` SHA
  `a33294cfb821082f8a687ea15bdbd32d3838fdfb6c35c22f4ac0daff93bb0efa`
  and `cli-controls.json` SHA
  `d45f401ec8ea5fabd0ea1b5143ffc6dbd0d285da678e141a3b05cbee0926d892`.

### Save schema and migration replay

- The seven adopted Save fixtures with actual project import paths
  formatted, checked and built with the `6fe1e567` staged CLI. The
  emitted helper matched the authored runtime. The original runtime and
  migration tests passed on stock PUC Lua 5.1 and LÖVE-linked LuaJIT,
  including direct historical versions, copied input, blocked writes
  after invalid input and the unschematized old payload. Under
  `save-contract-parity-current`, `current-stock.log` SHA
  `3e7886b551db613359a37125dcb73870e3179bbb4b35df6b3fcf4b771a15e775`.
- The actual LSP showed the exact enum, nullable note, issue code and
  annotation-free `old.points` field. An unsaved provider edit changed
  the field to string, rejected both the imported named and inline
  migrations, and cleared after restoration. CLI controls reject an
  invalid enum, missing and extra fields, sparse JSON array schema,
  invalid migration map, and incompatible migration signatures.
  `editor.json` SHA `ec3c6cc65da398487f93dd78ee856eedbc6fedc92a320df8d4579e11ed4b5ecf`
  and `cli-controls.json` SHA
  `a52fcd08b3495dc3f55cb401a58b87f56fa146358aec3a33e5af2c419c3785d3`.

### ECS query and Save domain diagnostics

- The frozen compiler rejects empty ECS query and system component
  lists with `TL5003` before the stock runtime's assertion. The adopted
  preview accepted both. The repaired checker catches direct and
  grouped empty lists at the original spans. The CLI matches the
  frozen direct calls. A separate disabled ECS project rejects the
  global helper and builds a lexical shadow with no bundled `tuaecs`.
- Frozen Save configuration checks use `TL5011` for an invalid slot
  and payload limit. Earlier adopted checks used `TL1100` for these
  findings, which lost the original severity configuration. The
  trusted hooks now retain the public domain IDs alongside the actual
  upstream diagnostics. CLI, LSP, local API and MCP returned the same
  codes on the combined fixture, and overlays and refresh cleared the
  corrected diagnostics. Both `TL5003` and `TL5011` can be suppressed
  independently of an ordinary `TL1100` type error. Under
  `ecs-query-diagnostics`, `transports.json` SHA
  `14fb94c6df5256b266e49f9ee969b9aac94791ad3f621cfeff4a87042a395cc6`.
  The transport and CLI regression builds link the isolated native
  implementation with Rust revision `0a0da30d`. Both CLI integration
  tests passed. The production native rebuild produced identical
  checked reports for ECS and Save. `native-domain.json` SHA
  `e0490375ef59d95ed6c65685e27ca961de230fc603a616f4ca4e5a14e7c95b6f`
  and `native-save-domain.json` SHA
  `e8b8db5039d141cc82f89966de2c44d181b7ce5ff8807099d361a43adb6c12c7`.

### Sprite runtime and preview

- The linked preview rejected the wrong animation in the unannotated
  ECS callback, preserved the authored animation and child order, and
  built Lua 5.1-parseable runtime output. Stock LÖVE ran parent and
  child playback, fired the marker, advanced the independent second
  player and drew to a canvas. The `--!nocheck` invalid constructor and
  lexical shadow controls also passed. Under `sprite-parity-current`,
  `report.json` SHA `048ced5d7957e1a4967e8b7a805018b9dc177dc36153d89eeb31c5e7fe93427d`.
- The emitted libraries passed the deterministic fixture on PUC Lua
  5.1 and LÖVE-linked LuaJIT, including atlas coordinates, registration
  metadata, two markers on one frame, per-player state, shared frame
  and interval data and no eager quad allocation. `shared-runtime.log`
  SHA `ad5faa7418951a46a36e73580fe9192bebb3480cce24fc476341c138b2491d96`.
- The retained Sprite transport test under `m5/sprite-preview-transport-final`
  verifies atlas and timing diagnostics, original animation and marker
  origins, and an unsaved child schema edit. Installed VS Code in
  `preview-ecs-alias-installed/installed.log` verified source-linked
  preview controls, scrubbing and authored FPS. Repeat on final artifacts.

### Dynamic State Machine and recursive Sprite

- The configured State Machine fixture preserved typed explicit options
  and source-static aliases. It built and produced the same `idle` to
  `running` and `closed` to `open` transitions on PUC Lua 5.1 and stock
  LÖVE-linked LuaJIT. Under `state-machine-dynamic-parity`, `stock-lua.log`
  SHA `be075254cc7f678f14a92bcf93ae047ab39f1bcfcf5f473d184dee8969d4787f`.
- The mixed-suffix Sprite fixture follows a parent, hat and emblem
  across two child levels. The checked editor preserves the exact
  grandchild animation union, child and grandchild source navigation,
  and refreshed diagnostics when an unsaved provider renames `still`
  to `dim`. Restoration clears the diagnostics. Stock LÖVE draws the
  hierarchy and prints `SPRITE_RECURSIVE_CLIPS_OK`. Under
  `sprite-recursive-clips`, `editor.json` SHA
  `a9135c36dfcb789be916e0b2a6aef14b75efeb32ff220d5e88c879dd77dc1d7e`,
  `check-build.log` SHA
  `4760600a87075088034d72f767277592ce955081e56f271f623bbd7aa26862ea`,
  and `stock-love.log` SHA
  `7fc72aa09b168b6d47e171b963c161518b9be447a040bc4d26c5a5e97c7d2eea`.

### Input and Audio replay

- The canonical Input fixture uses a named controls module with a
  `.luau` suffix and a `.tua` consumer. Actual LSP signatures distinguish
  scalar `number` from the pair `(number, number)`. The device hover
  shows `joy`, `kbm` and `none`, and completion offers keyboard and
  gamepad source names. An unsaved provider edit changes the second
  pair result from number to nil and restores it. Both stock
  interpreters validate the emitted control logic, and implicit and
  explicit imports share one byte-identical `baton.lua`. Stock LÖVE
  passes the real polling path. Under `input-parity-current`,
  `editor.json` SHA `8b630fb84215a4fc1310b0768842a0911dd61ce0c37cc137099eb64235024d81`,
  `check-runtime.log` SHA `09df3368aaf59d7d58a35d3271af2a1338fbf168f81225f3ef3f210150a5a1d0`,
  and `stock-love.log` SHA `2158481e9be41988debf390b7f756d62b3d2feb3545d70eccccd4377d2519ce5`.
- The stock Audio replay uses native LÖVE Sources with the null audio
  driver. It exercises priority, stealing and rejection, stale handles,
  fades, snapshots, subscriptions, events, and scene playback. The
  original runtime suite with its simulated audio host passes on both
  stock interpreters against the emitted helpers. The current Workbench
  transport verifies source links, UTF-16 locations, and unsaved refresh
  and restoration. Under `audio-parity-current`, `stock-love.log` SHA
  `9c54cb5b3a43576edbf3fe417946a49ec5199ecec90f3a979cdfd38740729489`
  and `workbench/report.json` SHA
  `03caec15f9b3da782139a2f19eb09f92740c111139d68b7c5907879490406671`.
- The frozen compiler reports `TL5008` at the three invalid Input
  sources and bounds, and `TL5009` for an invalid Audio voice limit.
  Earlier adopted checks used `TL1100`. The rebuilt native frontend and
  CLI preserve those public codes. Audio also retains the authored
  locations of an unknown bus parent and both cycle findings. The
  shared Sprite checker uses `TL5004` on an unknown frame field. The
  three CLI domain regression tests passed, including the previous
  ECS and Save controls. Under `input-audio-diagnostic-parity`,
  `comparison.json` SHA `6cde582bc03a64acf6e3d1260bce43c1621d43b18948a48a8802530f5c6a6931`,
  `native.json` SHA `1d6fe63f901b990e390b19a6270fcdd5f5742cdb95daffe877c3dbbc9624bdf1`,
  `cli-qualification.log` SHA `a3c34962df9f71d804c9f9f2e12bad193a0fcf0db3f9b0f8987c14861e56396f`,
  and `sprite-control.log` SHA `30ea5d47207a2b3c332785237a86cdde10c8d0bfd9c02f68b99949295f7277c3`.

### ECS component value diagnostics

- The frozen compiler reports `TL5002` for an undeclared inline key, a
  string supplied for a numeric field, and an omitted numeric field.
  The earlier adopted compiler accepted the unknown key and reported
  the two other failures under `TL1100`. The retained native Add hook
  now reports the exact offending key. It preserves the upstream type
  explanation with the original domain code. Preconstructed compatible
  records with additional data and a lexical shadow remain valid.
- The isolated production native build and `f38b5405` Rust release link
  passed the actual checker and four CLI regressions. The mixed-suffix
  CLI case verifies that suppressing `TL5002` leaves an unrelated
  `TL1100` visible. The retained native case verifies exact spans,
  correction and restoration, and zero warm module checks. Under
  `ecs-value-field-parity`, `frozen.log` SHA
  `9eeddce706d61c59bf1a909c045e27d67c8c912b1cf4c1cf5f62947458f87306`,
  `adopted.log` SHA `a661c48b6d53bf8191b36173c7a8f198d0ad547af3c359d00eb0f68eaaab590e`,
  `checked-native.json` SHA `5924cec317cff5d49347e12b24b967df21ec76724b38b3ec64474d040b44a5ea`,
  and `cli-qualification.log` SHA `8e5a37d42c3f899279dd2eb2d72395ed1d13052b19d2c7ee69023ae163fdcd2e`.

### LÖVE callback contract

- The older preview accepted a misspelled `love.udpate`, a required
  parameter on `love.draw` and a numeric key parameter on
  `love.keypressed`. The repaired CLI matches the frozen `TL5006`
  messages, severity and positions in all three cases. The native hook
  checks the marked catalog callback and uses upstream subtyping on
  explicit annotations. It visits newly checked LÖVE modules only.
  Local shadowing, omitted trailing arguments and a nilable unused
  argument pass. Warm requests preserve the findings with no new check.
- The generated LÖVE 11.5 keyboard callback uses the key, scancode and
  repeat flag in the order used by the pinned stock SDL event source.
  The shipped game sources can use that exact contextual type. The
  actual stock event queue delivered all three values to unannotated
  keyboard parameters, and the fixture ran update and drew a canvas.
  The editor offered an exact `udpate` → `update` edit, cleared
  diagnostics and the action after unsaved correction, and left disk
  bytes unchanged. The focused Rust LSP replay also passed.
- The first full corpus replay exposed Starfall's overly narrow
  `love.load` argument annotation. Removing it preserves the inferred
  optional indexed string and leaves the emitted behavior unchanged.
  The real Starfall checkout formatted and checked. A clean copy with
  an isolated save identity completed its stock scripted round. The
  corrected corpus replay passed all 52 projects and 971 emitted Lua
  files using their stock target interpreters.
- Under `love-callback-diagnostic-parity`, `adopted-qualified.log` SHA
  `57b0b853b3887d535080627f3a6e7e6a4ff7e00e2e10d2398203ba74c4c346be`,
  `checked-native.json` SHA `89c2a4fd91b30b66e7f5aa619c2d68a8b953467d7c8ae448d89b6512ff1d71b7`,
  `editor.json` SHA `26293da19b005246300a9f32a55f82c1e239e372ad348f2838e93cb35c1c0cc6`,
  `lsp-direct-corrected.log` SHA `a9dfd5dd0912fad0d66236086e406450ed9a4c83ab626b483942126a3fe2fe6e`,
  `playback.log` SHA `be704b7f7cc497499107585f562a16c5069154590dfd69c9044045971f8fc855`,
  `starfall-native.log` SHA `0bc6be83921721ac217a70ba45d744f28f0aa6b526af0680c9618ac1e0d61f50`,
  and `canonical-corrected/report.json` SHA
  `a8a3baa29e3dcc60c3826947d89b1d625fb7b0368343d0e0755bee0a107d555c`.
  The Rust release link started from `531f40b5` plus the working
  callback repair. Repeat with a clean HEAD for final qualification.

### Broad local verification before the final preview

- `make -k verify ci-check` exited successfully with the offline native
  link. The initial Rust pass at clean `0a0da30d` passed 3,350 tests and
  reported three optional tests ignored. Clippy, the clean examples and
  all eight Arena checkpoints, the extension suite, the docs and model
  contract, and benchmark smokes passed. Later targets ran while the
  ECS, Input, Audio and LÖVE fixes advanced. This is a mixed-revision
  record and the final artifact still needs a fixed-revision replay.
  Under `ecs-schema-alias-parity`, `broad-local.log` SHA
  `8dfe7669bfb80589b612e7403d2ffb67ea33e059d57a731366744d0f4a232bb9`.

### LÖVE method receiver guidance

- The frozen CLI warns `TL4018` on a dot call with a missing native
  receiver. The earlier preview emitted only a general type error.
  The new retained diagnostic recognizes a resolved generated LÖVE
  method, supplies the original warning ID and preserves Luau's actual
  argument error. A valid explicit receiver and an ordinary table with
  a same-named method pass without warnings.
- All 53 adopted LSP tests passed. The new mixed-suffix test follows the
  inferred Image through an import, verifies the exact method range and
  changes only the dot to a colon. The unsaved correction clears both
  findings. Under `love-method-diagnostic-parity`, `checked-native.json`
  SHA `7b8dca81a560d90b62f448011a4ae6b2976e8874fb2eef4e46895ee08d8df69a`
  and `lsp-qualification.log` SHA
  `55159e506deffe183d4ae5e877b2c8a11f484031ae404c55db593b444f5433d8`.

### Clean Apple silicon and Linux preview

- Exact `36f1ae5b5ce7b810ff3345c48a6aae4bf5c6e6d7` built with a clean
  Apple silicon release identity. Extracted archive and VSIX smoke,
  installed VS Code and stock LÖVE Run/Restart/Stop passed. The
  standalone and signed fused stock game recorded 13 frames and 32
  profiling samples, mapped game/world/trace origins and retained two
  attacks with one suppressed. The first packaging probe supplied a
  ZIP where the macOS fuse command expects an app bundle. The replay
  used the pinned stock app bundle. Under `preview-36f1ae5b`, CLI SHA
  `2fd79215fd8afe14c0d3e0ce0f46db84f68702804a54f69094f8a48de926df33`,
  archive SHA `f4207c836ddefbe56b6172411744a9978990bc4d29013d998bc5f468da4e3ec7`,
  VSIX SHA `752707f3516aafabb86247d4a8122ed9ad4b6d2a3b2309c261346e182df07b97`,
  `installed.log` SHA `ad541bcde5b5159c7a1d5b3b60bc4639d6330c01bf96dc7a6de507eaad5c8ea7`
  and `stock-runtime.log` SHA
  `3517cdab8ca528f6325985c8b23a145ddeea832f826d4f40e62211c1a5b7af77`.
- The same clean revision built in the isolated Linux x64 Docker guest
  with networking disabled. All 52 canonical projects and stock Lua
  syntax checks passed, and the stock LÖVE archive recorded eight
  frames, 50 samples and mapped causal trace origins. The extracted
  archive and installed VSIX passed including the ECS alias overlay and
  stock Run/Restart/Stop. Under `m7/docker-host/current-36f1ae5b`, CLI
  SHA `a682dd12b687863570682263388e30c4f31e468c29b8ea3ccad5b583e55bdeee`,
  archive SHA `8b3c3b0f5216be188e8483b5c9dc32954c33485e01343e9992e4f2be70b859fb`,
  VSIX SHA `ae96c3e6caf7ea7da223734d34c36d0c07522dd5c89d60c8dab7550848208ef8`,
  `reports/canonical/report.json` SHA
  `0d217aa3c3078338557c72f490bfc5a6bab21ce87c2f8d57abb4c785249e11e6`,
  `reports/stock-runtime.log` SHA
  `8a213b9b739603a41dad371fe6782a45883795a7509ec4c79cec2c675a8072d8`,
  and `installed.log` SHA
  `e35b3f33fb2ab2b7e1a43f93ec3faa616fac4a0ecb22e80366cfb87a87e19110`.
- The pinned converter replay passed conversion and rollback, source
  preservation and both stock interpreters with the clean Apple
  silicon binary. The exact preview starter formats, checks and builds
  after adding the durable Luau marker in a disposable copy. The
  configless nested legacy input keeps its source bytes and original
  language under the current initializer. Under `preview-36f1ae5b`,
  `converter/report.json` SHA `a31f358b0e70b2f52c56e4903a8f9796009531a22117b9cc3a2cb8d9fc28ff50`
  and `adoption-rehearsal.json` SHA
  `1e86410aa5c6d32a1fc4d7960ab824d2143450ee1b5bde2e981b32d916d99a7e`.
- The exact pool schema and constructor assist verifier passed through
  the native frontend, LSP, API and MCP. A separate mixed-suffix
  fixture follows the constructor's import, applies the two edits and
  verifies that shadowing the pool factory withholds the assist. The
  emitted fixture on both stock interpreters reports payload sum 10,
  zero active objects and one available object after reuse. It also
  checks reset, duplicate and foreign release behavior. Under
  `preview-36f1ae5b`, `pool-transports/report.json` SHA
  `0b962fe75c2d41cf9727fddeedc2947871a0d5e2089537f05bc22e6f5111552e`,
  `pool-editor.json` SHA `db72f38e9bab86de388b7335343d14545e6b48012b48df21719265f8f81f2df5`
  and both stock output files SHA
  `74a5cae7ffea757caf52656bb22fb16c7da07c70e4344e4a3ff0186da16f3307`.
- The exact broad macOS invocation completed its other targets but
  faulted during Rust test linking on full disk and during a temporary
  activation stub's version probe. All 331 extension unit tests and
  the actual installed VSIX passed. A traced standalone replay of the
  macOS activation smoke passed all assertions. The exact Linux
  extension gate passed in Docker with 330 tests and the existing
  Busted-dependent test skipped. The VM shut down after the replay.
  Older qualification test binaries were compressed with verified
  decoded hashes, and one unused, rebuildable Cargo incremental cache
  was cleared. `preview-36f1ae5b/broad-exact.log` SHA
  `f717b8694179124c381208ac03c7cfd10dc3f8407e95f3e82b2b2175ea7a3690`,
  `activation-child-trace.log` SHA
  `8849a5907dcc3416ed0a87c2726a5becae260c0ce4935266b0f696eae662c698`,
  and `m7/docker-host/current-36f1ae5b/extension-exact.log` SHA
  `de0e511c1568fda6ce374b8486521ffe855635df68e8f4765a2db24dd20a70de`.

### Exact preview workspace tests and performance

- The exact workspace retry passed 1,000 active tests with two optional
  tests ignored. The earlier out-of-space failure had left a truncated
  Core test executable. Relinking that executable with the same workspace
  features and running it with the CI stack size passed the remaining
  2,356 tests with one optional test ignored. Combined result is 3,356
  active tests passed and three ignored. The original broad command
  retained its two environmental failures. Under `preview-36f1ae5b`,
  `rust-exact-repeat.log` SHA
  `2ca6e93a81d9847d3a0f1ddc62c815b34b00edafef40f919484e823d913154ca`
  and `workspace-core-rerun.log` SHA
  `f426afba5f270ab373dc4a8f9bbcc88f02fd17d7507482e8bdda782544abf080`.
- All three real games cleared the frozen performance comparison. The
  installed VS Code widget p95 was 116.61 ms for completion (4.18% faster)
  and 13.95 ms for hover (5.41% faster), with twenty verified samples each.
  The approved C++ tooling process was resumed immediately and confirmed
  running. Under `preview-36f1ae5b/quiet`, `real-games/report.json` SHA
  `28d7a454c415cd676bdffbf202794e9a9a8741133bfc7398c2305a1bf0236919`
  and `visible/report.json` SHA
  `c84ae76b7f2edb8bc48446dec63ac348f5e3a57cd179163af82a8e92c106d461`.
- The first representative profile caught unrelated editor CPU activity
  after the game profiles and exceeded the 100-module warm thresholds.
  A separate replay with the same executable, baseline, sample counts,
  thresholds and isolated temporary fixtures passed both 100 and 1,000
  modules, with zero stale or invalid responses. Warm p95 in completion,
  hover, definition and inlay hints was 0.06, 0.52, 0.05 and 0.23 ms at
  100 modules, and 0.11, 5.19, 0.05 and 10.72 ms at 1,000 modules. The
  retry did not pause any processes. Under `preview-36f1ae5b`,
  `quiet/representative-comparison.json` SHA
  `0f072cb535343a87c57d874a7d4ecc3d7494bd87c918a5ac1d042675e2449246`,
  `representative-isolated/report.json` SHA
  `c69cf35fa0269fb97ed1acd635bf081079047afbb46e67bf3d64244404801099`
  and `representative-isolated/comparison.json` SHA
  `0496f02efee024d0835ecf5a0afcace09a0c34d090ef1e51114976336b8ee86b`.

### Default marker and independent rollback

- The qualified preview used native artifact evidence on all four
  development platforms as recorded in HOST.01–04. The final clean
  preview repeated Apple silicon and Linux x64 Docker with the latest
  domain repairs. Exact final Windows and Intel validation remains part
  of the post-retirement matrix.
- Fresh projects now receive `language = "luau"` from the shared
  initializer. Existing manifests and unmarked typed inputs in the root
  or default source tree retain their selection during the transition.
  The check and formatter still require an explicit selector for a loose
  `.tua` and accept a loose `.luau`. An owning project prevents the loose
  selector from silently taking over. The final retirement gate still
  requires refusing an unadopted typed project with migration guidance.
- Seven Core initializer tests, seven CLI initializer and workflow
  tests, and all three loose/mixed-source CLI tests passed. The fresh
  mixed-suffix project ran `tua fmt`, `tua fmt --check`, `tua check`,
  `tua build` and a repeat `tua init`. An isolated graphical VS Code
  profile ran the packaged extension's **Initialize Tua Project**
  command against that same updated CLI. The pinned separate converter
  recreated the legacy, adopted and rollback traces on Lua 5.1 and the
  stock LÖVE LuaJIT host. The docs, schema, model contract and existing
  five-image editor gallery checks passed. Four old, unused Cargo
  incremental caches were cleared when test linking exhausted free disk.
  Under `m7/github-qualification/default-marker`, `config-tests.log` SHA
  `f7436bd52fe4cc4f9830e4cc65b8fe2575abfc7df87dc3d1a837fddf862bdd59`,
  `cli-init.log` SHA `1bdae37675c08d86754064a1cf08aa0a1aa164cc976f4b1512813b04189d35d5`,
  `cli-luau.log` SHA `763f697fb8ea1f235f3843f735d46bccf58d939a198ccaab01b280bb5c5985ef`,
  `converter/report.json` SHA
  `1ee39d8d2f6ebaad90695f36d67d641767c1d094db28ab3161ec7c0a2a74f398`,
  and `editor-report.json` SHA
  `af24317b9b69cb0786114654b33669c89fc19eee413197625271ec42377f00cd`.
- GP.LIB.07: in a `.tua` consumer of a `.luau` provider, the exact
  preview API checks `boolean?` from `pop` and `boolean` inside `drain`.
  Changing the imported array to numeric values in an overlay produces
  `number?` and `number` and restoration recovers both original types.
  The CLI rejects nil and string pushes with two `TL1100` diagnostics.
  Both stock interpreters drain the second value and print `1 false 0`.
  The graphical VS Code replay above verifies the same unsaved callback
  type transition with the actual extension and leaves disk bytes intact.
  Under `ordinary-library-parity/queue`, `checked-parity.json` SHA
  `4a606aed1ab6d1c9902c1bb12f9de658650d3015be70de5ff296cbd59ca564de`
  and both stock outputs SHA
  `9c590531fa52ca990130bbef7918435af9192aabdbbd2517172acf0690436378`.

### M8 retirement boundary

- The first slice removes the environment-selected M1 V1 CLI/LSP mode
  and the extra Rust native session. The retained V2 session still owns
  native facts. Its 13 tests cover byte coordinates, overlays, invalid
  inputs, cancellation and stale revisions, recovery and domain origins.
  All 53 adopted LSP tests passed, including the retained production
  Unicode/overlay behavior previously exercised by the feasibility probe.
  Under `retire-research-probe`, `session-tests.log` SHA
  `70b1645d6f29b15cc4afe359e3dafec86b74b35b42f01e19e0f3a214915da5b4`
  and `adopted-lsp-direct.log` SHA
  `12a76554da9733ceeaa8d2070d0ecc9c06e12292bdb55a77f453728cbb22b829`.
- The linked 0.13.0 CLI passed `init`, `fmt`, `fmt --check`, `check` and
  `build` on a mixed-suffix fixture with the obsolete environment flags
  set. Stdio LSP returned number hover at the exact imported field and
  rejected the retired research method with JSON-RPC `-32601`.
  `retire-research-probe/cli-report.json` SHA
  `f228ffda5ada7fe10e2e6ee952166051b2c08d3f3c12ee894fa5e77e79d776ad`.
- The original V1 replay remains reproducible with the pinned clean
  preview executable `36f1ae5b`. The historical CLI/LSP VFS, overlay and
  hostile type-function boundary controls passed again with that artifact.
  Under `m7/github-qualification/retire-research-probe`, `pinned-v1.json`
  SHA `adaa1788604e6c1569f765600964f6da25707b69eddec138e4e5ed0bc472c2de`.
- The main retirement still needs the shared migration-required fence
  before removing the old compiler and editor paths. Classify typed inputs
  from the resolved `ProjectWorkspace` and existing input inventory, with
  a distinct explicit loose-file route. Preserve ordinary Lua and Dialogue
  structural facts, output ownership and unsaved-revision behavior. Apply
  the fence before asset generation, emission or old type analysis, including
  watch, editor, API and MCP. The independent converter and 0.12.0
  rollback path are already qualified above.

### Generated templates and retired selector

- Fresh `tua init` consumes the same generated default template that
  contributors can copy. Both the default and minimal templates declare
  `language = "luau"`. TOML completion offers the Luau marker. The config
  parser highlights the retired explicit `legacy` value and explains
  conversion and 0.12.0 recovery. The CLI test proves refusal before
  emitting any Lua, byte preservation through `init`, and a successful
  build after explicit adoption. The implicit old route still needs the
  shared fence before retirement.
- All 54 Core config tests, eight LSP config tests, both editor ownership
  and formatting controls, and four CLI adoption/loose-project tests
  passed. The CLI replay formats the fresh mixed-suffix project and
  verifies its output. Under `retire-explicit-selector`, `config-tests.log`
  SHA `8ba504a3918bc25963c712a9323fa8e7528ce97d3357f001b3fcc8f54ab73c10`,
  `editor-ownership.log` SHA
  `fb4137b48c48c3f56d6018194dcd547087a83f1fe2ad1ea5b99aa4d507be98d2`,
  `editor-formatting.log` SHA
  `54ffefb0ddadf7f8036f37be7a695bedd162bce30089874b9bd3ceb4598f1294`
  and `cli-loose.log` SHA
  `54b32104770aeba92cb80b797ba0efa87bef0b43c7d7c87b9b333bb0d5a6feca`.
- The plain Lua-only control checks, formats, builds and runs with and
  without the marker in the qualified preview. The two output modules
  are byte-identical to each other and to the authored Lua. Both stock
  interpreters print `4`. Under `unmarked-plain-lua-control`, the
  baseline and `luau-reference` stock logs share SHA
  `7de1555df0c2700329e815b93b32c571c3ea54dc967b89e81ab73b9972b72d1d`.

### API and MCP use the retained frontend

- API and MCP route all queries through one retained frontend. The old
  API snapshot, archived contract response and duplicate tool catalog
  have been removed. The shared workspace fence
  rejects unmarked typed inputs, including formerly typed `.lua`, and
  accepts plain Lua or Dialogue without a marker. Admission also checks
  overlay paths. Loose sources retain explicit formatting and can use a
  buffer that never enters the project module graph.
- The first focused replay exposed the old `.luaurc` settings gate on an
  unmarked, otherwise valid plain Lua workspace. Source admission now
  owns the typed marker check. Config capture only supplies analysis
  options, so it can serve plain Lua and loose-format workspaces. The
  first link of the corrected source ran out of disk. After clearing
  three inactive, rebuildable Cargo caches, all 17 API unit tests
  passed. The linked executable passed 68 API and 12 MCP stdio requests,
  including the 14-tool catalog, source capability, workspace bounds and
  unsaved and refreshed imported types. All 43 offline reference cases
  and 43 negative controls passed. Under `retire-api-legacy`,
  `admission-retry.log` SHA
  `e3253b9692c4651c73a59e941cac0dc00b936713ae866dd54e621c4aa7da5ea8`,
  `transport/report.json` SHA
  `a1f396ecab73a1bdecfbcbf9251550fb0782aa9afcbeead69ba6bf20ee536720`,
  `model-reference.json` SHA
  `b25b60570c3e6517a49b35a0b167c1f8bba4d3643ee9f132ebd83e4ecf92146f`
  and `model-mutants.json` SHA
  `07f92881eff0f4978f29c2d9e14c429531dd99f3c5c7d54e6b58ce4f1af9f409`.

### CLI formatter retirement

- Project formatting checks the shared marker before touching an
  unmarked typed source, including `.luau` discovered as an asset under
  the implicit configuration and formerly typed `.lua`. Explicit loose
  selection still works, and a nested owning manifest remains
  authoritative. Plain Lua and Dialogue keep their structural formatters.
- Eleven formatter integration tests passed with the stock LuaJIT host,
  including the numeric and `goto` value comparisons and rejection in
  adopted typed files. All five loose/adoption tests passed after updating
  the expected refusal text to the new migration diagnostic. Under
  `retire-cli-formatter`, `cli-format.log` SHA
  `1a3cae7433100474ef5a274e4527d225f605b9ee4dad94a6407e68abacd18ed3`
  and `loose-mode-retry.log` SHA
  `cd0414482bb17f74382f5ef169850cfa66c54c66c4484e337706e6e2a46a02e8`.
- Before changing the CLI checker route, ten original ordinary-check
  controls were replayed against exact preview `36f1ae5b` with explicit
  Luau templates. The clean project, mixed typed/LuaCATS types, parse
  and type failures, cross-module receiver arity and literal unions,
  LuaCATS optionals, unannotated bad calls and inline ignores preserved
  their intent. Upstream additionally caught a two-binding assignment
  from a one-value function. The default duplicate-local fixture missed
  `TL4043`; restore its default and optional parameter policy before
  retiring legacy checking. Under `retire-cli-check`,
  `ordinary-check-controls.json` SHA
  `55dfd60d99a1665adb7ac868bb405296be8e272ba13815132a918b8705bbb165`.

### Ordinary lint parity before checker retirement

- The pinned upstream `DuplicateLocal` rule now supplies default
  `TL4043` and preserves the parameter-only option. The checked ranges
  identify the repeated declaration and first column, ignore exact `_`
  placeholders and detect an explicit colon-method `self`. Explicit
  `.luaurc` enable/disable still overrides the inherited policy. Both CLI
  controls passed. Actual LSP and API requests observed parameter-only,
  both findings after an unsaved `.luaurc` edit, then parameter-only after
  restoration. MCP returned the parameter finding. Under
  `duplicate-local-parity`, `default.log` SHA
  `383be8494fcd7bdde1927c4ba3452f08b455b131d2d16fd5f90473d35e0df80d`,
  `policy.log` SHA `994e8fef55f7cc77187f4cd2133060d9a5f0739461ec5c7afeada03337b3c523`
  and `report.json` SHA
  `d084cf9abdf183695c1077300084851e4dec73a2fb78d8977ee6f3b8d29ce52a`.
- A discovery pass extracted 97 authored standard-lint fixtures from the
  original Rust suite and replayed identical bytes against the frozen
  compiler and the clean `36f1ae5b` preview. Explicitly enabling the
  corresponding upstream lints restored several missing warning groups.
  This raw inventory also includes obsolete syntax, intentionally missing
  imports and distinct native type errors. Qualify equivalent findings,
  syntax exclusions and residual differences by actual source/range
  before deleting the old checker. Under `ordinary-lint-inventory`,
  `report.json` SHA `bc3c062907339747eaeb9de2090970aa5197a4ee4b1a61b361c3d1794bd1292d`
  and `upstream-lints-enabled.json` SHA
  `5b6f071365706743fe643afb1be88777566b088143829dc9bf459a2a692a09ec`.
- The comparison qualified seven default upstream rules at the original
  source ranges. The replacement preserves `TL4037`, `TL4039`, `TL4046`,
  `TL4048`, `TL4050`, `TL4051` and `TL4052`. The CLI checks all seven
  together and verifies that `rules = false` suppresses them. The
  duplicate-local policy check passed again. All 52 canonical projects
  formatted, checked and built, with valid output on both stock Lua
  targets. Under `standard-native-lints`, `canonical/report.json` SHA
  `be52b893de959a638d83d2f82fd9013c456d120697d46aa7335de4b7c05c3f49`.
  The tested debug executable, built from this change before commit, has
  SHA `4d484fb6bfe36ed7413f22c7cf8031f144344b72163d55c64fd8050ad4e792b6`.

### Stock string diagnostic parity

- Luau supplies lexical receiver identity, decoded literal bytes and exact
  authored ranges from the retained stock preflight. The existing Lua and
  LuaJIT format, pattern and replacement validators now share one owner.
  Stock analysis skips Luau's format-specific lint pass and uses its
  `FormatString` selection, header suppressions and fatal lint policy.
  The shared source index validates the returned locations in one pass.
  `os.date` formats remain the selected host's responsibility.
- Five frozen fixtures matched all 14 original `TL4044` messages and
  positions. The CLI also checks escaped percent and non-UTF-8 Lua bytes,
  local and cross-module replacements, and both lint suppression routes.
  Actual API overlays and LSP configuration changes preserved the exact
  findings across edit and restore. MCP reported the same location. A
  fatal lint stopped emission, and the valid fixture formatted, checked,
  built and returned the same output on both stock Lua targets.
- All 52 canonical projects passed again. Under `stock-string-lints/indexed`,
  `report.json` SHA `d73bbcef10b2623847e44690995564317d9b069efd69b3b1cf089d8bdf6338b8`
  and `canonical/report.json` SHA
  `e9a469734ff622d0999fcaac6aea6eeec99e0cf8c04bbefc4fbde036e1429eac`.
  The tested debug executable, built from this change before commit, has
  SHA `68246cd7f331fadeab166116658171d77c804ab76b7d48fea0a172f7825f6d4f`.

### Numeric loop range parity

- The upstream `ForRange` rule now supplies default `TL4042`. Five frozen
  fixtures matched all eight reported lines, including hexadecimal bounds,
  fractional endpoints and backward array loops. Luau's range starts at
  the first bound rather than at `for`. The CLI verifies the messages,
  bound columns and silence for explicit steps. Under `native-for-range`,
  `report.json` SHA `06e10466994d5ab3f243d2e9a87efaafb0575e9f723b8c699b558dd32ab9dfa3`.

### Stock runtime type-name parity

- The pinned `UnknownType` pass accepted `vector`, warned on real LuaJIT
  `cdata`, and missed LÖVE object checks. Native modules with candidate calls
  now retain stock name facts from the upstream AST and actual LÖVE object
  inheritance. One Lua/LÖVE catalog resolves suggestions. Lexical shadows,
  configured globals and cross-module replacements preserve authored intent.
  `UnknownType` retains the upstream severity and module/header controls.
- Six frozen fixtures matched all five original `TL4041` messages and
  locations. The CLI infers a Canvas from `love.graphics.newCanvas()` and
  verifies `type`/`typeOf`, local and configured replacements, active
  `cdata`, and both lint suppression routes. An unsaved `.luau` replacement
  of the global `type` removed only its own finding in LSP and API. Restoring
  the overlay returned both findings, and MCP matched the authored ranges.
  Emitted Lua returned the expected stock types, including actual LuaJIT
  FFI `cdata`. All 52 canonical projects and the stock string CLI control
  passed again.
- Under `runtime-type-lint-inventory`, `upstream-unknown-type.json` SHA
  `ef94f5f148bfe0f07c9ac9eb728b40cf6b45b619471f1cce4dc3d007a7090d07`,
  `retained.json` SHA `a8b4a01c64abb726013dc5a85ee2e8ff1d4e78f73b58f36bc07568167ef50315`,
  and `canonical/report.json` SHA
  `9dc8fafbc2e2e7193b645e842c68e32b4ed826a7e282efcfae6854a84014d225`.
  The tested debug executable, built from this change before commit, has
  SHA `cdd9e7f83ff2add132b975606ef4b5d665a7a98de1ed362f5203cf0af0902fa9`.

### Stock and unscoped global write diagnostics

- The native stock preflight records direct lexical assignments with
  their original names, spans and function scope. Shared policy restores
  `TL4038` for reserved LuaJIT, LÖVE and Tua names and `TL4063` for the
  first unscoped typed module write. Configured names, local shadows and
  ordinary Lua remain permissive for the unscoped rule. Module/header
  lint controls still apply to protected writes.
- The frozen direct-write fixture matched all three warning messages and
  positions, including the compound write that also gets a native type
  error. Retained helper injection rejected the direct ECS replacement in
  the first CLI fixture. The test now verifies its lint and hard target
  diagnostic together, alongside
  valid stock writes. API and LSP `.luaurc` overlays preserved edit and
  restore behavior. MCP matched the authored locations. All 52 canonical
  projects and the preceding runtime-type lint control passed again.
- Under `stock-global-lints`, `report.json` SHA
  `17d41509dd9edf1de7af0a1146fd51e307e3bd893d897a4cc340c828b3e39c0e`
  and `canonical/report.json` SHA
  `e5c684c4b7e1bb5eadfe1b29e8092749e8783913787c3f26fdaccc4012c1f2cc`.
  The tested debug executable, built from this change before commit, has
  SHA `3b0aa28a500e5f35ed8e4c4bb40403ee5c6d184032a25f5b81f8dba98ca9a53c`.
- Two additional frozen controls exposed an inherited stock-target issue.
  A defining write to `warn` and new fields in `table` or `string` is
  treated as an unavailable stock read. Qualify write targets before
  using those cases to close the checker retirement gate.

### Stock target qualification of defining writes

- Preflight now treats an assignment's new global or field as a defining
  write. It still validates the receiver, computed key and right-hand
  expressions. Compound assignments still validate the existing value.
  Neither frozen control reports an unsupported target operation. The
  original warnings match. Strict Luau reports two ordinary sealed-table
  type errors in the control that extends `table` and `string`.
- A portable fixture formatted, checked and built successfully. It defines
  `warn`, adds two table fields and defines a string library function.
  Lua 5.1 and LuaJIT both produced `1`, `3`, `42` and `owned`. Four hard
  read controls rejected emission and preserved the prior file, even with
  `--emit-on-error`. The stock global lint, native source-recovery controls
  and all 52 canonical projects also passed.
- Under `runtime-write-targets`, `report.json` SHA
  `4519403e512e073d9f427fac01e02268a27978f247f0f37f75402ca039c41525`,
  `native-recovery.json` SHA
  `76238bbcaa61694d679358b6934d7f321ebab98eb1c2585027c7c92029119f59`,
  and `canonical/report.json` SHA
  `f0afa006e33ea8e20322ceb11aec019efa6c0c323c81c1becf706dfc0cf52850`.
  The tested debug executable, built from this change before commit, has
  SHA `64c6cab1152dbdfd63d169f05b9cf6c1b63b99846d0c8da1b56faba55cad7732`.

### Output planning for unmarked plain Lua and Dialogue

- The retained output planner can now handle an unmarked workspace with
  plain Lua and Dialogue sources. It applies the shared migration fence to
  typed inputs before reserving their paths. `.luaurc` is configuration
  in either workspace, and the plan excludes it from output. All 20
  project-model controls passed, including both typed suffixes, the
  in-place Lua ownership fence and portable collisions.
- Under `admitted-output-planning`, `core.log` SHA
  `3867012b172e4ff8fcc6ba29d67f426195acfd54965a4660bb6c34f179c6ac19`.
  This qualifies the planner for the shared CLI path. The existing
  compiler and editor dispatch still need retirement.

### Optional self-assignment lint

- The native AST supplies exact lexical slots for `TL4003`. The retained
  rule checks name and dotted-field assignments, including grouped right
  operands. Computed keys retain their original behavior. The CLI verifies
  the default, `lint --strict` and explicit `self_assignments = true`
  with standard rules disabled.
- The frozen and native reports match at the authored assignment. API
  and LSP observe the warning through an edit and restore, and MCP matches
  its range. Under `self-assignment-parity`, `report.json` SHA
  `99fb20ddbf5277d7323237b582980157c5a3b7b6483fb83900d4b5d43c103020`.
  The tested debug executable, built from this change before commit, has
  SHA `276ffc8efcf1bd626fdda2bf1ed972ac87abb67075cc8bf6a32dade45bb063f7`.

### Unused functions and imports

- Default `TL4054` and `TL4055` now use upstream `ImportUnused` and
  `FunctionUnused`. The exact protected global write suppresses its own
  unused warning. A local of the same name retains the warning and edit.
  Module overrides, references through exported types and dynamic require
  bindings were qualified. A function passed as a value remains a use.
- Four frozen cases matched the original diagnostic codes and locations.
  The mapped warnings use Luau's message spelling. API and LSP observed
  the import warning through an unsaved edit and restore. The shared action
  policy offered the unused-local edit and withheld it for the protected
  global. All 52 canonical projects passed again.
- Under `unused-symbol-retirement`, `report.json` SHA
  `78c6b3a360f9b9cddca5d07f7e70fca164dcdc31dfb861b72a1641a229fd68d8`
  and `canonical/report.json` SHA
  `ee4a949124472cf5cf8cf60a1db1b3ec69915118b05802f6906837cd8dff640b`.
  The tested debug executable, built from this change before commit, has
  SHA `8dc131c85a2fee4aec72c81aa8167b8cdafc43f183750a3fa1042408ff9ccdbe`.
- The next CLI admission control found a plain Lua shader regression.
  A stock `.lua` loader produced `TL2016` at the shader and loader in the
  frozen and unmarked routes. The marked route skipped both diagnostics.
  Restore plain Lua shader checking before removing the old checker route.
  Under `plain-check-controls`, `plain-shader.json` SHA
  `cd8e01552e48e4b2227595123d8058447568015a621a13c0ab13b7a7247e6486`.

### Plain Lua shaders and dependency-scoped interfaces

- The retained CLI checks file and inline shaders found by the stock Lua
  parser and lexical asset collector. That includes LuaJIT bodies and
  Lua modules with a paired declaration. It merges a shared `.lua` and
  Luau shader into one compiler request with both source references, and
  honors `validate = "off"`.
- The mixed-source fixture exposed an unrelated LuaJIT interface rejection
  before validation. Ordinary Lua with an unqualified interface remains a
  byte-preserved runtime source. A typed dependency gets a hard `TL1013`
  at its authored require and the cause's original Lua range. Unsupported
  type-library declarations retain their strict validation. `--emit-on-error`
  preserved the previous build when the typed require could not be checked.
  API, LSP and MCP matched the exact import range. An overlay with a precise
  ordinary Lua export recovered `number` hover through the same native
  session. All 22 LuaCATS controls passed.
- Stock LÖVE matched the frozen CLI on real valid and invalid shaders.
  Paired raw Lua retained both diagnostics, and a local `love` returned no
  stock shader diagnostic. The first restricted launch could not respond,
  and a concurrent retry timed out at startup. The isolated local app
  replay completed both controls. Under `plain-check-controls`, `stock.json`
  SHA `24159ee321d666c0db435f3b44e5cce59c912c30654cae8ca98cc61bb6034c07`
  records executable SHA
  `816910c4848e6fe7c9646d609e798b43f3061dada4bff86d8b15893e24e09662`.
  `scope.json` SHA `33b8ad58a2d6e34bbf2040031f77f199ccb7afbf92c5abf558d5170d73d2ad84`
  records executable SHA
  `6610948053232ae3a65a0474d3241d509cdc6951ff442d59e9b1fc3a0055e24b`.
- All 52 canonical projects passed formatting, checking, building and
  stock syntax verification with that dependency diagnostic. Under
  `plain-check-controls`, `canonical-final/report.json` SHA
  `b883fc245a75612d82672c34d31842bf02fc0cd22f753513c8b2d830d5b0a508`.

### CLI diagnostics for unmarked Lua and Dialogue projects

- Unmarked projects with ordinary Lua and Dialogue share the retained
  checker and linter. The checked inventory honors output exclusions
  and project ignore rules. Both commands report malformed `.luaurc`
  without rewriting the source or creating output. The typed and
  configured importer transition routes remain until their existing
  fixtures can move to the retained checker.
- The unmarked and marked routes matched the frozen checker for both
  shader diagnostics with an injected validator. The mixed source
  regression also exercises a stock LuaJIT numeric literal and a
  Dialogue line with a stable ID. The upstream lint fixture now
  exercises both duplicate definitions, so the default unused-function
  rule and the duplicate-definition rule are tested independently.
- Under `unmarked-plain-check`, `shader-parity.json` SHA
  `999d98b15b7e2395bcc5a459edad3138d9c1db6beab7ad8e0277369129bfa261`.
  All 27 checker tests passed in `check-retry.log` SHA
  `eb670755175c224ee04ce5860a906c8e06f4270ad38f3664e5603d7b0ec949ae`.
  All five importer controls passed in `pipelines.log` SHA
  `5521ffe4b20e47e7728817b8039befa584d1a3facc107d09fc03ab1cf275ebfc`.
  The docs site built in `docs.log` SHA
  `40fb46277eefec57d364688c63435651a4358ec684cd9e3c17f348a56682e4a7`.

### Native CLI type and lint fixtures

- The production-linked fixture suite now checks imported Luau and LuaCATS
  types on the retained path. It verifies typed properties, nested method
  arity, specific literal unions, omitted optional parameters and string
  argument failures in unannotated locals. It asserts the native EOF range
  and the additional checked return-pack failure. The exact-code tests
  cover `TL1100` severity, allow, inline ignores and warning failure policy.
- Lint controls now exercise the native route for configuration, strict
  mode, callback uses, unused functions, dynamic imports and ignoring
  ordinary type errors. The source and expected diagnostics for the
  featureless test profile remain available during retirement.
- Under `retire-cli-check`, all 27 checker tests passed in
  `ordinary-check-native.log` SHA
  `ae0d3edfabb3b1f452285542045088e30e29459c7bb5fe9a13503bd9a726f379`.
  All ten lint tests passed in `ordinary-lint-native.log` SHA
  `6ea7a6d10223cddb4a9b9c5694c9dd8ea67e5211a0c886800a80b4f034d92fb2`.
  The exact-code allow control passed in `severity-allow-native.log` SHA
  `cf36206be27a662fc30945e9401dd98006909296e2c7c3e898d577f11829f5a8`.
- A plain Lua project with a missing configured localization catalog
  exposes a retained-path gap. The frozen checker reports `TL5010`,
  and both retained routes succeed because no typed entry asks for the
  catalog. Lint correctly succeeds on all three. Reuse the cached catalog
  directly before removing any remaining checker routing. Baseline
  `catalog-only-controls.json` SHA
  `f08f606e12953eef37afa529b00af30089619a3c2c1acd22edd6488687a6f455`.

### Configured catalogs without a typed entry

- `tua check` now gets catalog diagnostics directly from the retained
  source cache when there are no typed or Dialogue entries. It reports
  missing `TL5010` once, respects configured severity and recovers when
  the catalog is restored. Lint and authored files stay untouched.
  The frozen and both retained builds already matched on the independent
  missing-file admission check `TL3002`. No build change was necessary.
- Under `retire-cli-check`, all 28 checker controls passed in
  `catalog-and-check.log` SHA
  `712732250284c10453a26ff34bffab3d0637ebe3a10011ecbbb1d2cc98208f2f`.
  The tested executable SHA is
  `20431dc48928ea497f426047b15ed361d926aa4ef53f31616939838d069ed683`.
  Localization runtime and inference passed on stock Lua 5.1 and LuaJIT
  in `localization-cli/report.json` SHA
  `a4efae6b387535c0a025d34be0978f70ba25e031caba63ab0b2b1232c79548c6`.
  The LSP/API/MCP overlays, navigation and Explorer passed in
  `localization-transport/report.json` SHA
  `b65ad6bf49298888f3f56e212a932a08f0bfd2634d75ef887f35c533ae9c078b`.
- The adopted importer control checked the generated declaration, excluded
  its Lua output, and rejected an invalid field at the consumer. It also
  exposed a `TL4075` false positive on the declaration's function return
  type. The same alias as a parameter or local annotation is correctly
  recognized, and an actually unused alias is warned in both suffixes.
  Repair the native type-pack visit before adopting the importer fixture.
  `generated-type-check-controls.json` SHA
  `3d51e3ebaab15bd07747a7db5bbcd2465677952fef16c05743345876e7ce640a`
  and `alias-usage-controls.json` SHA
  `6873771349ef8dad24f8efc5357fd320fb5ab0cb07075c76b2c64e0b4ef80bfd`.

### Type alias use in function return packs

- The retained alias-use visitor now opts into upstream type-pack traversal
  with the same cancellation and work budget as other type annotations.
  A return pack and a function type's return alias keep their declarations
  live in both a `.tua` module and a `.d.luau` interface. An independently
  unused alias still reports `TL4075` at each authored declaration.
- Under `return-pack-type-usage`, the regression passed in
  `regression.log` SHA
  `2495cf9135d82f5a7ef3255146dc7859d7d954d791db26eb74c0a041e97dd35b`.
  The tested executable SHA is
  `f411f0c6a392e1aaafc7d08da840926de884eed4a2b2088b198d69131793ec2b`.
  All 52 canonical projects passed in `canonical/report.json` SHA
  `1ee12c0dfee2339f23221868627a9554f8d7798719c46272293206f1bf83b2d4`.
  Actual type-import quick fixes preserved runtime absence on both stock
  interpreters in `type-import-actions/report.json` SHA
  `851e0807380c3399bfeedde38dd1d54b43317862f45eaf2f05aff4c5c3af7235`.
- The next native fixture comparison finds a separate Dialogue parity
  blocker. Programmatic graphs with an invalid kind, incomplete line or
  invalid text field pass through the retained constructor, while the
  frozen checker rejects them. Both implicit and explicit imports are
  affected. An ordinary mutable input shape rejects the invalid dictionary
  and a read-only field around the same shape reproduces the gap. Restoring
  the check must preserve actual read-only authored documents and the
  annotation-free constructor. Under `retire-cli-check`,
  `dialogue-node-controls.json` SHA
  `c086e4eb4c8c02d2220fe363b38f07a53c1fc56abe640abb3829ffa2d22d3d09`
  and `dialogue-declaration-controls.json` SHA
  `0dd1bbc293eafe0fcc094e6661ff1b516db46fc8ffe25e3a1232e76079b5abe3`.

### Programmatic Dialogue node checking

- The trusted constructor reads the checked node dictionary and narrows each
  authored node by the discriminator already declared in the host contract.
  Upstream subtyping validates its fields and the diagnostic points to the
  authored node or value. Unknown kinds, missing line text and wrong leaf
  types fail in both typed suffixes and through the explicit runtime import.
  No source annotation is needed.
- An initial exact replay caught a valid document reused by several players
  and passed to a shadowed local factory. The bounded native ownership check
  now accepts repeated calls to the copying constructor, scalar entry reads
  and calls to a local function proven to ignore that argument. An actual
  node mutation disqualifies the literal proof. The final contract replay
  also preserves readonly authored documents, contextual handlers and
  cross-module registry revisions.
- Under `dialogue-node-parity`, all seven CLI Dialogue tests passed in
  `dialogue-shadow.log` SHA
  `05a23cba45d60a371c75c7b34d8d2b8bd745e781abc0c7a45f0c3e44d0370ddc`.
  Full native contract proof `contract-shadow/report.json` SHA
  `c969565c2fdd0f492fb9f3a5d6fa3cfdef6f37a010ae6290b51bb1c85b4dfe31`.
  The retained source-role overlay passed in `abi-context-shadow.json`
  SHA `69883e0e5c6ae445ffd5ee715a00ca19e44cf961aa616028d4f8b92a010ddacc`.
  Audio's shared ownership and event controls passed in
  `audio-shared/report.json` SHA
  `414ff52019513f118ef6db502dbf7b8c1e50c8a0301a0abc847f75684c9fbc1f`.
- The final executable SHA is
  `95fe207bd9a3ecf36a398deecde48d474d5492a2ba104d52dbb0ecf4c67ebccc`.
  CLI, LSP, API and MCP agreed on the invalid node, and overlays recovered
  without disk changes in `final/transports.json` SHA
  `5815ece7f9bc6592ac2d321c991abf349139984b21447648cc593ca42ce4a3e7`.
  Authored source and stock-runtime checks passed in
  `final/source/report.json` SHA
  `f74f9497e27f294b06c4aca1dcc2a23f1194ad0f3a51e21f5b1e47e5e9071a5d`.
  All 52 canonical projects passed in `final/canonical/report.json` SHA
  `992fa4cc6332196bd3031b4dc3ded7edaa52c9fbbff17c3cc232e3489a008e92`.
- The next checker retirement fixtures have pinned native proofs for
  generic array invariance and an imported structural protocol constraint.
  The first rejects the unsafe write and both stock interpreters reproduce
  the expected runtime failure from explicitly unchecked emission.
  The second preserves the returned
  concrete actor fields and rejects the lookalike without the discriminator.
  Port them and the qualifying shader and importer fixtures before
  deleting the production checker dispatch. Under `retire-cli-check`,
  `array-invariance-runtime.json` SHA
  `51473181088f2c084576613f042264f887a248c950aff09f7e0077e65f400c71`
  and `generic-protocol-native-controls.json` SHA
  `92a114f6864c13aa676043457b7c4f5c4cbf4ccc9039b6d12b6ce841129b4e53`.
  The array oracle also found a build recovery blocker. On a first build
  with `--emit-on-error`, the generated file lacks a fingerprint and the
  next clean build treats it as a conflicting authored output. Qualify
  partial output ownership and preserve the fence for manual edits.

### Build recovery after explicit partial emission

- An adopted `--emit-on-error` build records the outputs it actually
  publishes, including bundled helpers and maps, without removing stale
  files. A subsequent clean build can replace those files and reconcile
  stale outputs. The build reuses its captured authored Lua output
  inventory for preflight and analysis. An edited output now reports the
  same `TL2003` collision as `check` before any writes.
- Under `retry-partial-emission`, all three partial-emission controls
  passed in `partial-retry.log` SHA
  `a6c37af1f981340284baaf407813afa314d81c7bf43a1b2b654911179d200fc7`.
  Three ownership tests passed in `ownership.log` SHA
  `791dc828f8c4f1dd09ebd1695dfbc5b4b8516501d2ff8f285738d8451eb17334`.
  The exact executable used for runtime and canonical replays has SHA
  `d9448ef81bf698c56e8ab258170f55212866a73da65b8abeb76fc853a82355dc`.
  The generic array oracle now recovers in the same workspace and
  executes on both stock interpreters in `report.json` SHA
  `8cce4994f46bb7d7af9551ed282aa73696e7a3c11c21d768105140b6f0633349`.
  In-place retry preserved existing Lua and user edits in `in-place.json`
  SHA `192b95f5e5f9cffa53584c7ddeb012e8b68a8a077d6438ded03421f7fd97e3c0`.
  All 52 canonical projects passed in `canonical/report.json` SHA
  `e00e958de319f10794d58469db848a8195480ad3ad2170877a46c8227d091369`.
- The subsequent 55 build controls, seven local packaging controls and
  dev reload control passed. Under `retry-partial-emission`,
  `build.log` SHA `73aa14d3c8628108e0bd85d4ff02b99e99f658921dc07594963b05c521ed346b`,
  `package.log` SHA `c4e4ec4f8ab2dfade06035cc92acfa215f1489a9745aa6ef5d34b6b2240337fd`,
  and `dev.log` SHA `275f59cda745431d579b65d0da762e2775460fb16579e2258447ed693936d780`.
  The temporary featureless profile still checks with existing core
  warnings in `featureless.log` SHA
  `4a60239c4021f666dd838d5074042ea0f5f2deb91cb4da725b04746578c4d939`.

### Retained shader and importer controls

- The existing CLI fixtures now run against retained Luau in native builds.
  Shader checks preserve visited source ranges, validator selection,
  disabled validation and continued checking after an unreadable shader.
  Importer checks preserve structured diagnostics, bounds, cleanup and
  content-based caching. The generated declaration uses an erased
  `typeof(require(...))` dependency and emits neither a declaration
  artifact nor a runtime import. The built-in audio analyzer's typed
  catalog, decoded samples metadata and content cache pass on the same route.
- Under `retained-tooling-fixtures`, 30 checker controls passed in
  `check.log` SHA `68606e8abd890bf3fded4fb239cd6215371800ef8674d1d87206491624e26d41`.
  Five importer controls passed in `importers.log` SHA
  `784e44a339a65ed83dcaf0a413ef5008f489bd0f9b21b6aee7634ffb60d33f4a`.
  The audio control passed in `audio.log` SHA
  `696daa26d4edf1d0270d6406f799ab03789cb8233ac98fd85e3cc6a08f64d3fc`.

### Retained generic, game and test-root fixtures

- The CLI generic array control now checks native invariance and executes
  the explicit diagnostic output on LuaJIT before repairing the same
  workspace. The imported protocol uses a standard intersection constraint
  and discriminator, retains the concrete return type and diagnoses only
  the nonconforming call. Both fixtures preserve their frozen checks in the
  featureless test profile until that profile is retired.
- Tween, Camera, Dialogue and Queue controls now exercise bundled
  signatures, runtime opt-in, replacements and invalid inputs on the
  retained route. The dedicated test root verifies ordinary test helpers,
  detection of their type errors and exclusion from production builds.
- Under `retained-generic-and-game-fixtures`, seven generic controls
  passed in `generics.log` SHA
  `8e429b3ff8b438046d96b7965761e902f827cf0ac7e737f1f2c066379230f5e5`.
  Five builtin controls passed in `game.log` SHA
  `586c49c2a2ad3f99f6bdbb4b8e6e38e31fe3b3d307cd4f49916ace9a040972f5`.
  The Queue and test root passed in `queue.log` SHA
  `7f42769df9b42541087d384bf17cae444c56113b0324c7ef011fdfc842d4fabe`
  and `tests-root.log` SHA
  `6fd07a9b456f3cd6f7bedc40324a5c14acdbfff6b181ef7ad4da17836064c36e`.
- The frozen checker warns when a used binding hides an available preferred
  game module. Upstream `LocalShadow` does not warn for the same helper
  bindings even when explicitly enabled. Keep the domain diagnostic and
  the exemptions for intentional explicit imports, unused bindings and
  disabled helpers. Under `retire-cli-check`,
  `preferred-module-shadow-controls.json` SHA
  `492c8764bf41ea2e029a00c088bf8f76c447961c775507552bbc4c99e74041b8`.

### Preferred game module shadow diagnostics

- The native authored-source pass records reads of exact local bindings
  whose names match the shared preferred-module catalog. It preserves the
  frozen `TL4035` message and range for ECS, Tween, Save and parameters.
  Explicit imports, assignment-only bindings and unavailable configured
  modules keep their exemptions. Configured severity, inherited
  `.luaurc` and upstream source lint suppression apply.
- Under `preferred-game-module-shadows`, 31 checker controls passed in
  `check.log` SHA `c81014caca22755c4beed5fcc7ddf0b51358bd07ac40533e62260701ddd36eba`.
  Direct ABI controls passed in `native-controls.json` SHA
  `2316217ab82f5ba76196a227142c57403f1f75882bc175a8aa2149f1e821706e`.
  The tested executable SHA is
  `c9d8d74a051add0f1546690f7dc55add6776dc1666ed4e82823d858f99aa8a1c`.
  CLI, LSP, API and MCP agreed on the range. The LSP and API removed and
  restored the warning through an unsaved edit in `transports.json` SHA
  `ae5f85bd579e58c73d7c744a5cccd029e33837e21a7c5cf66688b1c734d9cd6e`.
  The 52 canonical projects passed in `canonical/report.json` SHA
  `29212d64eb1271fe7070e9f6acd7d7706172844da710aafc3ad8b2fcf0b83f47`.

### Native CLI diagnostic cutover

- In the native build, project `check` and `lint` always use the
  retained frontend. The shared adoption diagnostic rejects unmarked
  `.tua`, `.luau` and the historical typed `.lua` configuration.
  Ordinary Lua and Dialogue remain admitted without a marker.
- The configured check discovers authored typed inputs before starting
  importers. Fresh and cached manifests both go through the same source
  admission before materialization. A marker-free importer can provide
  plain Lua, including when it creates the first source directory. An
  unadopted typed output leaves the earlier generation intact.
- Under `cli-diagnostic-cutover`, 33 checker controls passed in `check.log`
  SHA `698a49b4e4fed08a7427d507a097c955d571ecdb9bf8163fc3aed5f4e5220ceb`.
  Eleven lint controls passed in `lint.log` SHA
  `d63b7952d09bf9819c5a150a44ef9c06b963616f575c4abeba226cb2eef23d87`.
  Five importer controls passed in `importers.log` SHA
  `feb1f7c580c990a7e89b120b77fb506a8c6dcc62e744eed82dd9afaed58e624d`.
  The tested CLI SHA is
  `8764d9acb5f140dde56c3713ed68e8b848874846395ba360835e5344724b6ab1`.
  All 52 canonical projects passed on the stock interpreter pair in
  `canonical/report.json` SHA
  `c7d07819719ad4f83a6caca1e4e5838dbcaef2c6f14e11a4299b400e458dadd7`.
  Documentation and diff checks passed.
- The ported authored Dialogue, language emission, gameplay, helper
  defaults, imported generic method, I18n and Rot fixtures passed 22
  integration tests with the stock LuaJIT library. `suites-final.log` SHA
  `e9af394a07407f668c4a4e5fde24d7a411ef51c788cf79989483d6055d30a41b`.
  The feature interactions, Dialogue contracts and LÖVE example build
  suites passed 13 tests in `feature-and-dialogue-suites.log` SHA
  `ccdd5f104a9c2e134cc5f6f1e9855fb87e0b7e3a2a23ee984747879d1db7a8ff`.
  The LÖVE example suite did not enable the optional graphical run.
- Build, watcher, test/package and LSP retirement still follow this slice.
  The historical featureless CLI retains its test path until the native
  dependency is required throughout the product.

### Native build and watch cutover

- On top of `5eff0bc2`, the working tree routes native build, watch, dev,
  test and package inputs through retained source admission. The first
  `native-build-cutover/first.log` replay passed all four output-scope
  tests, including marker-free in-place stock Lua with generated Dialogue,
  cleanup and authored-file preservation. It also passed six Dialogue
  asset and five loose Luau tests. The full CLI suite still included
  many unmarked legacy fixtures. The second `ported-configs.log` replay
  passed 143 of 197 CLI tests and 12 of 16 build-cache tests. The rest
  required the fixture migration and production fixes recorded below.
- Keep edited bundled runtime replacements at their admitted authored
  path, with output ownership recorded as preserved. Known authored
  source collisions still prevent all publication. Typing or target
  rejections leave the last successful build intact. A typed dependency
  with only an external declaration needs a real runtime counterpart for
  emission when the dependency is used at runtime.
- The native checker reproduced the ECS nullable-wrapper early-return
  failure using a plain function with the same optional record return
  type. A single standard `if` expression retains the union and requires
  no annotation. The stock cross-module wrapper replay passed, alongside
  the earlier incompatible payload and unguarded absence controls in
  `feature_interactions`.
- The PGM baked map still emitted its legacy broad LuaCATS `table`
  receiver, which native analysis rejects for its ordinary record.
  `b8066d59` describes the raster fields and bumps the importer cache
  identity. The CLI PGM control passed with a binary raster, regenerated
  text raster, stock LuaJIT sample checks and invalid sample rejection.
- Under `native-build-cutover`, all 16 adopted cache tests and all four
  output-scope controls passed in `fixture-replay.log` SHA
  `8f41db699a07cc3a1e1d2853764b2d905eef8532ff5062cacc6c10cfe2fe4259`.
  It also passed BehaviorTree, two logging tests and seven ShaderScan
  tests. Mock shaders use stock Lua modules and explicit runtime requires.
  The separate real LÖVE shader preload and render replay passed in
  `real-shader-host-replay.log` SHA
  `830aa927cf85fa594c195a1eda95bc761ad6867e28bfe52fe3df035a30b17358`.
  It ran executable SHA
  `af22f250e029b29d3fd3f2bf4ab59beed343895eb4e485fef8ea5e25c23a3f1f`.
  The preceding sandboxed attempt could not launch the LÖVE graphics host.
- The next full CLI fixture replay passed 187 of 197 tests. The remaining
  controls cover optional exported LuaCATS metadata, Sprite runtime
  lowering, Vec2 read hoisting, indexed compound order, generic runtime
  fixtures and exact stack mappings. The shared adopted cache and
  output safety gate was green before the remaining fixes below.
- The third replay, `fixture-replay-03.log`, passed 192 of 197 CLI tests.
  Sprite runtime lowering, indexed compound assignment evaluation order,
  nullable ECS wrappers and the configured/in-place outputs passed. It
  found two actual metadata gaps and three remaining fixture issues.
  The optional LuaCATS build previously left an erased imported alias
  unresolved in emitted metadata, and omitted returned record fields.
  The working fix queries checked alias and return-record types only for
  `[emit] annotation_mode = "luacats"`. It shares the existing type
  syntax conversion and uses authored positions for the added comments.
  No upstream patch was added. The mixed-suffix direct ABI replay in
  `annotations-abi-first.json` SHA
  `1e0b1a2e7c890b44e6f31cfc78bd148c03f622517cd19f15a2d6c459a4e5d16b`
  produced both structural aliases and both checked fields.
- `2bad9b4b` sends these facts through the linked compiler only when
  LuaCATS emission is enabled. The independent consumer read only the
  emitted Lua, accepted `"I"`, and rejected `"X"` with `TL1100`. The
  linked control is `annotations-linked-direct.log` SHA
  `27ca1eada17dd988f06bfc4d171981dfd03f63c0b218bfab394c062022bdad74`.
  The integrated retained native contract passed with report SHA
  `df0dc6c9f871182839cdb8b9e55cc0603c5bfcde061aa76a10e8279401abc1c0`.
- The retained CLI replay passed all 197 integration, 16 build-cache and
  four output-scope tests, including configuration/importer edits, source
  maps with stock LuaJIT errors, protected outputs and authored runtime
  replacements. `native-build-cutover/cli-retained-final-replay.log` SHA
  `4547869c3b048f7f3961fbe85424c08cf3a2e8a099d4d8bd4dc8bf1f021e7d86`.
  The same executable, SHA
  `af52d54f9567f870820697005e14297bc2097f3544f8f5d5bea4ac8e925a0446`,
  passed all 52 canonical projects with stock Lua 5.1 and LuaJIT.
  `native-build-cutover/cli-retained-canonical/report.json` SHA
  `ef148af82761ec9bd95428203b6b324e3b489d6a2b9143ffde72ede0cd651c1e`.
- The next ownership slice removes the CLI’s featureless build, test,
  watch, diagnostic and formatter routes. Default Cargo builds of `tua-cli`
  link the pinned native frontend. All 197 workflow, 16 cache and four
  output-scope tests passed after the retirement. The rerun passed 121
  CLI unit tests, with two host-dependent validator checks skipped. It
  includes Dialogue recovery and deletion, Scene3D import reconciliation,
  compiler-owned hot reload and removal of `.tua`, `.luau` and Dialogue
  artifacts with both source maps. Evidence is under `native-build-cutover`
  in `retired-cli-replay.log` and `retired-cli-verified-replay.log`.
- `41c69cb4` extends the retained shader worker to stock Lua loader facts.
  It caches the bounded lexical scan by effective VFS source version and
  uses the existing indexed shader and include bytes with editor overlays.
  Shader qualification runs on the idle worker and merges references from
  checked Luau and stock Lua to the same GLSL request. The nine shader
  editor tests passed, including the mixed importer and stock Lua loader,
  unsaved error and recovery, unchanged result reuse, inline source maps,
  trust and hover responsiveness. `stock-shader-editor-replay.log` SHA
  `eb641c2c7ce8118d4a3637acada00668a48defe9932923d2db2dba15bfdb5721`.
- The LSP and core retirement, stock Lua hot-reload dependency replay,
  and full release and timing matrix remain open.
- Native editor admission now rejects unmarked `.tua`, `.luau` and
  formerly typed `.lua` files before they enter source indexing or
  semantic work. A loose `.tua` file can explicitly select Luau with its
  LSP language ID or VS Code’s **Tua (Standalone Luau)** mode. That choice
  cannot override an owning configuration. All 47 adopted editor protocol
  tests passed, including mixed workspace isolation, stock Lua formatting,
  explicit loose selection, and parser/type diagnostics on current overlays.
  `lsp-adoption-current-replay.log` SHA
  `4a7c217ad901798bc65be9e3638c091a8d12aab19b6fc73289763799d7ca7f44`.
  This evidence covers protocol and manifest behavior. Installed VS Code
  and release requalification still follow the remaining retirement.
- The stock Lua dev signal now shares the VFS-versioned literal loader facts.
  With shader compilation disabled, the retained watch session wrote both the
  typed and stock Lua loader paths for the changed shader. The CLI's remaining
  direct legacy emitter tests now use native lowering and check erasure,
  nullable parameters, import locations, LuaCATS anchors and UTF-8 source
  offsets. All 121 CLI unit tests and 197 workflow tests passed for this
  slice, with two host-dependent validation tests skipped. The same replay
  exposed the old implicit `.tua` stdio fixture, which must be ported to the
  explicit editor policy. Evidence is in `stock-shader-hot-reload-source-maps.log`
  SHA `cefec4638db210f218bf47ca030f78f133d0ba1df77776bcc5aac1b00fd23e3f`.
- The executable stdio fixture now uses a portable file URI and an explicit
  standalone `.luau` document. It waits for the original `TL1100` publication,
  then verifies diagnostic clearing and checked hover after the edit. The
  actual process test passed in `native-cli-stdio-replay.log` SHA
  `1d144eb8066b46063bec04263454b65c39a360c8a3fbe0245c396525d4db40b7`.
- The pinned upstream `TableOperations` rule supplies `TL4047` by default.
  The retained authored AST supplies two bounded cases upstream missed.
  One covers the operand grouping in `#(items)`. The other proves a named
  record literal stays without an array part when its only uses are length
  and built-in `ipairs`. Possible mutation, escape, and replacement disable
  the extra finding. Facts are cached with the source preflight and published
  after projection remapping. No upstream patch was needed. CLI, LSP, API
  and MCP reported the same five authored source lines, with negative array,
  metatable, shadow and suppression checks. `table-lints-transports.json` SHA
  `bdb872c198c2ccb535b2cc070f5c772e07e0126d25073ce38e1e1f1e64fdfdb3`.
  The same executable passed all 52 canonical projects again, report SHA
  `1c2d8bad660db42cea82b12fda344aca8f1af4359e4f31be853ec68122bcfd7d`.
- The native broad LSP inventory is open. It passed 177 tests and recorded
  418 failures after the editor admission change. The 47 adopted editor
  controls and nine shader tests passed. Fixture expectations for implicit
  typed files, retained stock and Dialogue behavior, and remaining native
  defects must be reconciled by ownership before core retirement. The raw
  inventory is `native-lsp-retirement-inventory.log` SHA
  `36f7a7f6bfcc491809ec972c254084d2bb0a0d662022da3c175388ded7a6ac79`.
- The linked shader worker now uses the same retained capture in marker-free
  Lua-only folders and adopted folders. It no longer constructs a legacy
  semantic snapshot for a mixed workspace's shader pass. The nine passing
  editor checks include the marker-free Lua loader, a mixed native import,
  dirty GLSL and inline mapping, validator reuse, shutdown, trust, and hover
  during active GLSL validation.
- Three adopted file-move replays passed after applying the same migration
  fence to typed rename candidates. Marker-free stock Lua still receives
  its static import edit. The mixed case refuses an opaque paired runtime
  and a move across adopted project ownership. Evidence is in
  `native-file-rename-after-adoption.log`.
- Level and cached audio importers now have one typed producer format.
  Both generate standard Luau, and the audio data table remains stock Lua
  with its shared producer-generated LuaCATS contract. The audio and level
  integration controls passed, including cache reuse, regeneration,
  generated nullable members, and last-known-good outputs after a bad edit.
  The replay passed 198 workflows, 16 cache tests, four output-scope tests,
  the generated-data control and the executable LSP test. Six mock shader
  tests hit process timeouts in the parallel unit run. All nine mock
  validator tests passed in isolation with the same unit-test executable.
  `standard-producer-workflow-retry.log` SHA
  `31fa389753d5c0f54c45339b80ab7d07a0c00f80be747d7d805846611df8c31f` and
  `standard-producer-shader-mock-isolated.log` SHA
  `e583131723d16471b8cd54fc66795d33ee85d2f3173d17af4877f8a7ab4d29f8`.
- Legacy general-purpose Lua emission is now compiled only in Core unit
  tests. The packaged compiler uses the previously qualified source-backed
  Luau lowering. Dialogue compilation, line provenance, exact debugger
  maps, optional LuaCATS metadata and shared runtime support remain in the
  production emitter. All 106 historical emission controls passed in
  `legacy-emitter-test-only-retry.log` SHA
  `28c0d62601a7b32be3b8c79f90796ed352248852a398b04c741412095bb7497f`.
  The remaining legacy parser and editor paths and final-package gates
  stay open. Preserving the frozen emission controls lets the rest of
  retirement compare against the qualified production entry points.
- Native localization now scopes authored Dialogue IDs to the same
  workspace owner that resolves project modules. A nested project using
  the same ID no longer blocks the parent’s rename or joins its edits.
  The native source catalog excludes modules owned by the nested project
  before analysis. All six localization protocol controls passed, including
  the standalone stock-Lua catalog, the unquoted Dialogue edit, the
  conflict after an unsaved catalog edit, and a cross-file translation
  wrapper and checked string return in signature help. The intermediate
  broad run passed 190 tests and recorded 405 failures. It is stored in
  `domain-editor-signatures-retry.log` SHA
  `c62706876dac07dd2d921b760ab82d6568183849991f728b92845aabba8806a0`.
- Audio Workbench now uses a Signal source map only when that projection
  was applied. Its earlier candidate map could suppress each correctly
  checked authored span in the request entry module. Direct native replay
  proves the fix at the Audio entry with no Signal source changes. Both
  linked Audio controls passed, including the closed importer, stock
  asset loader source, dynamic property, authored musical timing,
  astral-character ranges, and overlay replacement. The linked replay
  also passed all three Save, three ECS, two asset inventory and one
  Object Pool controls. `domain-editor-parity-lsp.log` SHA
  `89cae7928fd7f5db2299984862ecb3120093be0bbb4cd04378616f3566a1d0f2`.
  Its full inventory remains open at 194 passing and 401 failing tests.
- Localization Explorer in the linked editor now reads the same retained
  source catalog for stock Lua projects and adopted projects. An explicit
  URI selects the owning project before any catalog is presented. The
  stock two-workspace replay returned the second project's translation
  and source URI. All seven localization protocol tests passed, including
  the unsaved stock Dialogue preview. The whole replay is
  `domain-editor-transports-lsp.log` SHA
  `97a76e959e01f5e652c16143782eb128fd7bcfd30cbfcf989e82bae722d263c6`.
  At this checkpoint the broad inventory is 210 passing and 386 failing.
- The adopted LSP advertises its standard inline completion provider when
  the client has no combined provider of its own. The standard request
  returned current-file recall through the same production query. The
  project-corpus fixture also passed after native dependency qualification
  and a background corpus build. Only the imported pattern supplied the
  suggested suffix, while unrelated and nearby patterns stayed out of the
  result. Both controls are in `domain-editor-transports-lsp.log`.
- Save constructor signature and hover now display the concrete result
  pack from the retained Luau check. Translation signature help uses
  the same mechanism for a checked catalog-dependent return. Hover on
  a local declaration reads the exact upstream lexical binding. The
  checked Save literal, imported defaults with documentation, declaration
  type, and untagged shadow passed through LSP, API and MCP. The three
  Save protocol fixtures also passed, including the unannotated historical
  migration callback and unsaved Save-to-Store changes. No upstream patch
  was added. `domain-editor-save-transports.json` SHA
  `b275847e57f979399463874ca0f74621e4a43578e941d35364605e58d85e7df7`.
  Native M2 contract report SHA
  `df0dc6c9f871182839cdb8b9e55cc0603c5bfcde061aa76a10e8279401abc1c0`.
- The retained graph and inventory fixtures explicitly adopt Luau. The
  linked replay passed Module Explorer edges, cycles, reverse counts,
  returned-field locations and projected Dialogue exports. It also passed
  ECS reader and writer source locations, Object Pool lifetime insights,
  mixed stock Lua and typed asset attribution, and configured output
  exclusions. These are the checked fixtures in
  `domain-editor-transports-lsp.log`.
- The CLI's test fixtures use the same native dependency path with
  `--no-default-features`. Both former feature-selected Unix tests are
  included. The quiet replay passed 121 CLI unit tests and all 198
  workflows. The two real shader host tests are qualified separately.
  Earlier overlapping builds caused mock validator timeouts, so the
  recorded replay ran the compiled tests serially. The workflow replay
  used the linked CLI SHA
  `6a1dbbca8b733b88f1faebd695037ebc0749156b797da3e2e15e1b213f9b0792`.
  `cli-defaultless-unit-quiet.log` SHA
  `0196e7ab306c7e940b05579e945119b670a11fcf25ed75d7a4944619bba7463e` and
  `cli-defaultless-workflow-quiet.log` SHA
  `30b084b57171dcbc3f4915129ba9beb62a460ac3dc45e06bae6b83d01a88d1c5`.
- All 14 inline completion protocol tests now use adopted projects and
  passed. This includes selected-completion ranges with UTF-16 positions,
  disabled and stale requests, current-file recall, snippets, project and
  statistical corpus refresh, and revision-sensitive health counters.
  `stock-signature-documentation-lsp.log` SHA
  `20422099c225709b2f799391f071a1c02fe8fb14e1a5b6428ce126c0a015cdc2`.
  The broad inventory from the same replay is open at 225 passing and
  371 failing tests.
- LÖVE namespace signature help now uses trusted function identities to
  recover documentation from the pinned catalog. Luau still supplies the
  parameter and result types, overload order, and active signature.
  `love.graphics.print` retained all six exact signatures, descriptions and
  parameter defaults through a typed alias. The local shadow returned
  only its authored signature. Native replay
  `stock-signature-documentation-abi.json` SHA
  `f1337dc91b06bc201c7a81d2774b21ec511cd924fbdeb66f3dba59a713dd30e5`.
  The linked replay also passed the standard signature trigger, retrigger
  and nested-call overload controls in `stock-signature-documentation-lsp.log`.
- Linked formatting no longer enters the legacy typed parser. Standard
  Luau uses the validated layout path, ordinary Lua and LuaJIT retain the
  stock parser, and Dialogue keeps its authored formatter. All 17 editor
  formatting tests, 116 Core formatter controls, and 11 actual CLI
  formatter workflows passed, including the conversion diagnostic for
  formerly typed `.lua` sources. The historical formatter controls still
  run in Core unit tests. `test-only-legacy-formatting-core.log` SHA
  `dccdf9a85c42c7e648c2f94173f529a7d86bcbd34d0edc82487111192fc804a0` and
  `native-format-cli-replay.log` SHA
  `49144f7029aef171d805c69b10a120fd9d9c0b1113a03d1e96ea1bd383b6d665`.
- Type Explanation now links a dynamic member receiver to the authored
  annotation when Luau has resolved both that annotation and the receiver
  to `any`. The source span comes from the checked lexical binding.
  The migrated explanation and imported structural-contract inlay tests
  passed. The direct native report `checked-type-explanation-abi.json`
  SHA `3f7ea62c2145d147d03f71a024f3b77ecaa23333a5656158fdba88d304801851`
  verifies the exact annotation bytes. The linked run is
  `checked-type-explanation-lsp.log`. Its broader Unicode graph fixture
  still used an unmarked config at compile time. Re-run the ported fixture
  with the Unicode and protocol controls.
- Removed the no-op CLI feature selector from current build, CI and
  release commands. Cargo still resolves the pinned native Core and LSP
  features through their unconditional CLI dependency edges. The bare
  offline CLI check and all ten release archive unit tests passed. Locked
  target-filtered dependency and SBOM checks passed for both macOS
  architectures and Windows x64 locally, and Linux x64 in the isolated
  Docker guest with networking disabled. Linux metadata SHA
  `6bd62201d9fe53916b35ba772bec3d3c20e6f85d5dd555c3624653c97c6f5dde`
  and the compiled Rust inventory SHA
  `840b193a537d94de5c6859f947dcd4bdb8b1fa071860ebd2ea6555e27dae6a94`.
  Core-only and LSP-only build switches remain for the pending retirement.
- Member completion now supplies the exact authored identifier edit from
  Luau's active index node. The linked replay passed all seven Unicode
  controls for completion and diagnostics, semantic token ranges and
  deltas, graphs, Type Explanation, and cross-file navigation and rename.
  All eleven protocol controls passed, including native completion and
  definition tracing under a changed buffer. The old parser-cache fixture
  was retired after the retained native health fixture verified warmed
  cursor reuse and current-revision invalidation. The broad inventory in
  `native-completion-prefix-lsp.log` passed 233 tests and failed 362.
  SHA `7e7e56cda8b0f8aad1df85fddd3ba14316b1b0136bb254f6e4babc57c215d631`.
- During native recovery, publish a document-symbol child only when its
  authored range fits inside the enclosing symbol. Luau's recovered
  unfinished table can give a field a range that crosses the next line.
  The valid outline survives and the shared Rust boundary still validates
  the hierarchy. Three linked recovery controls passed, including cold
  completion, hover, and signature help following each of five malformed
  edits. The other six recovery fixtures still use the legacy language or
  unmarked typed sources and remain open in the test inventory.
  `recovered-symbol-qualified-ranges.json` SHA
  `f4072031366c9cb283a81df1bf60ac98e20e0cf966abb3da31c31a8fd49c3fce`.
  `recovered-editor-ranges-lsp.log` SHA
  `9e2e51e9acc82a30c19f9d41e3e816f82937a856029d139918ff2a7d7be71ccb`.
- The linked Asset Inventory reads adopted projects through the retained
  Luau frontend, and marker-free Lua projects through versioned stock
  loader facts from the same VFS and asset index as ShaderScan. The request
  no longer takes a legacy semantic snapshot in either case. All three
  linked inventory controls passed, covering mixed typed and Lua references,
  configured outputs, and marker-free LuaJIT literal syntax, UTF-16
  locations, local `love` shadows and unsaved edits. An unfinished loader
  withholds unused-asset hints until coverage is restored. All nine shader
  controls passed on the same binary. `retained-stock-asset-inventory-replay.log`
  SHA `07a839a5c2d407492bffa1586cc51e1b3adf27b32ed3fb5a52285ac8066c69da`
  and `retained-stock-asset-shader-replay.log` SHA
  `6cc35d75fd2eaa9217b2259689f3a210d46af98ae7bc9202f0326422b29ff3ed`.
- All nine linked document feature controls and the retained workspace
  symbol cache control passed. Outlines preserve authored annotation
  details and group returned table exports under the exact return token.
  Adjacent standalone comments fold even while a nearby expression is
  unfinished. The adopted reference lens now includes local type aliases
  inside return type packs, follows the checked alias identity when another
  module declares the same name, and omits non-exported functions.
  `document-return-pack-graph-replay.log` SHA
  `3dc4df932f1d6dd95687b4d597e3914e719723f058780743bf23d6781fd2987b`
  and `document-return-pack-alias-abi.json` SHA
  `3bc3d41fb3889df2108a5637764ef567e025ba907798d635c0e8399cb232e33c`.
  The direct ABI replay also passed checked cross-module alias references,
  rename and reverse dependency checks.
- Linked Module Explorer now uses the retained native workspace graph for
  both adopted and marker-free projects. The four linked graph fixtures
  passed, including cycles, inclusion paths, source-backed table exports,
  checked Dialogue exports, and a marker-free LuaJIT library whose LuaCATS
  return type changes through an overlay. The LuaCATS projector carries
  function prose on the corresponding authored property origin, so the
  graph keeps documentation alongside the exact symbol range. No legacy
  snapshot is needed for the request. `retained-stock-graph-symbol-replay.log`
  SHA `b111d32bfa6f7c89da80ff0db1e545bd6c599624f642fd375b8539097a7e7f73`.
  Two separate workspace-symbol fixtures from that replay are still being
  qualified.
- Workspace Symbol now reads the cached native AST and source-backed
  Dialogue/LuaCATS declaration origins for all workspace folders. It no
  longer merges a legacy snapshot for marker-free roots. Five linked
  symbol controls passed, covering fuzzy module/member lookup, mixed
  adopted and LuaJIT folders, folder addition and removal, unsaved
  declarations, and an empty workspace. All four Module Explorer controls
  also passed in the same replay. `retained-multiroot-symbol-replay.log`
  SHA `002eba5cd3c18c94e399dde0dae3511936194b3e5479b5a9a5a24fb144b22a8b`.
- The retained source annotation index now supplies authored hover prose
  from the exact checked function or property identity. The linked hover
  and checked guidance controls passed, including a function alias, a
  same-name local shadow, and an unsaved documentation edit. The native
  replay verified warm queries with zero checked modules and the absence
  of prose in the definition-only API operation. Prose has its own bounded
  wire field and does not enable the separate guidance diagnostics traversal.
  `linked-authored-hover-abi.json` SHA
  `b746ec613873f076dd2edb5572dec3fbebd0485825ca44b6e40e1d7ba55965e4`.
  `retained-authored-hover-rename-lsp.log` SHA
  `6bc259ed5fe339beb5a0186edaa32d54796b28028415f25457c0ec549651a692`.
  The stock file-move fixture in that same replay remains open.
- The linked file-move route now uses captured module and asset facts in
  both workspace modes. The marker-free LuaJIT body uses the stock AST
  with lexical binding and global-write checks for static requires that
  cannot appear in its projected interface. Asset moves share indexed
  loader metadata with Asset Inventory and preserve authored quote
  delimiters. The four move controls and three inventory controls passed.
  They cover a mixed-root refusal, configured aliases, declaration/runtime
  pairing, stock LuaJIT number suffixes, shadowed loaders and requires, and
  an exact UTF-16 edit after an astral character. The client preview leaves
  the source file unchanged. `retained-stock-file-moves-and-hover-retry.log`
  SHA `10580f0d7b6922e5f45f59f6616f9f2eceab4af913e44bfb88e4d0a088ed298c`.
- The same linked replay passed six ordinary hover controls in standard
  Luau, including generic binders, inferred returns, indexed assignments,
  negative-condition refinement and current authored prose. An unresolved
  expression with Luau's internal error type now returns an empty hover.
  An explicitly authored `any` still has its checked hover.
  `qualified-error-hover-abi.json` SHA
  `26475b6c09aeb015ec2e6920d89a2b399f0fe4b0e4067244d3ad2a94d40adca5`.
  The updated native adapter also passed the retained transaction,
  cross-module references and navigation/signature controls.
- A checked type alias hover now uses the actual authored declaration
  range, including its multiline type and indentation. The direct probe
  distinguished an imported declaration from a same-name local alias,
  qualified their exact source, and retained both across an unchanged
  query. Definition-only API requests do not receive the hover excerpt.
  Four linked hover and all nine document-feature tests passed.
  `authored-type-alias-hover-abi.json` SHA
  `df8382edaaa6489479ec4cc9be5a274081251070128643ddb90064b437923210`
  and `authored-type-alias-hover-lsp.log` SHA
  `24abc89130f354aad9329bb0ec92726d1471d54418aadba78dbe52374d4318ca`.
  The nine linked shader controls also passed with the stock-only lexical
  scope collector used by file moves and Asset Inventory.
  `stock-lexical-scope-shader-replay.log` SHA
  `9fbe6ed33ff03df00e01439695a4465a0588a018369f8a627887c02712135cce`.
- All nine linked recovery controls now pass with real Luau declarations
  and current source snapshots. The covered cases include a malformed
  provider across a multi-module require chain, continued argument
  checking for a source-backed method, unsaved numeric-to-string type
  changes, and inferred configuration fields under the LÖVE host contract.
  `native-table-type-recovery-lsp.log` SHA
  `a039c243b9ea0c9fd1e6d7ebaa240e5d1cfccc09aa28bb114a472358b979131c`.
  The pinned parser patch
  `upstream-54a2ea0-table-type-recovery.patch` has SHA
  `4ca8c696d3fcd3753a6827e15667da051cf9a04a0239b9a202fd9ee6253c76f4`.
  It leaves original pinned source and comparison builds intact. The
  production build verifies the original and patched bytes. Directly
  comparing the adapters across six incomplete records confirmed that
  the following local or exported type alias retains its exact callable
  signature and the original syntax diagnostic. The generated `unknown`
  recovery type and the spurious `Unknown type` diagnostic disappear.
  `native-table-type-recovery-comparison.json` SHA
  `1e51a61306ab64f2a05198fd3f4828fe2dc6d61dc5cb12ad04fb3d2ce1ab2ec2`.
  Valid contextual `type` and `export` fields retain checked `string`
  and `number` types in the native document replay
  `190ed42875f46249c8b5c74ae67906db03bd54d7d5d0a0c8cce27ca3e05d088f`.
  The integrated native and cross-module reference probes passed, along
  with 21 release tooling tests. Final installed platform runs remain open.
- The complete linked LSP replay at `a2133b80` finished with 250 passing
  and 347 failing tests. All 47 adopted-project controls, nine document
  feature controls and nine shader controls passed there. Remaining
  failures include historical unmarked typed snippets and legacy class,
  lint, and background-cache expectations. The replay also identifies
  cases that still need equivalent evidence for current Dialogue authoring
  and stock Lua editor behavior. Later focused recovery and hover runs are
  separate. `retained-project-queries-lsp-full.log` SHA
  `20b2a0d65b7112aee745bb84079f893251e73b3887dca489174e2623d1dac596`.
- Hover on a checked imported member can now display its authored module
  and LuaCATS prose, including parameter and return descriptions. The
  adapter qualifies one actual property declaration. Core maps that span
  through the current LuaCATS projection and revision before exposing the
  documentation. The probe verified exact declaration identity, a
  same-name local shadow, the absence of hover provenance in definition-only
  queries and zero module checks on the warm query.
  `authored-module-hover-abi.json` SHA
  `45a79d5aad61344793db4da3ebf7825e793fdf9922b20cfb400abe57505cdfaf`.
  Both linked authored hover controls and all nine recovery controls passed,
  including the unsaved LuaCATS prose edit.
  `authored-module-hover-lsp.log` SHA
  `5ce34bb8233ce501495eec1fd98518b5602751cde6b1c5894bb57c5b1190e30d`.
- Linked Core passed eight projection and source-range controls after the
  LuaCATS hover change. They covered actual Feel and Hump interfaces,
  stock LuaJIT bodies, overloads, generic contracts and cross-module
  source ownership. `authored-module-hover-core.log` SHA
  `a049afbb1984fba565034bbb1c0a191d5f9499aa93554515a8ddb904dcbfe04c`.
- Workspace-owned `.tdialogue` documents now use the retained Dialogue
  editor facts in both adopted and marker-free projects. The voice cue
  index uses the shared module ownership and ignore rules; opening a nested
  project keeps cue suggestions local to each root. Localization hover on
  an authored Dialogue ID reports its current prose and preserves navigation
  to the catalog. All 31 linked Dialogue, localization and module graph
  controls passed, including precise replacement spans, reflection of
  unsaved schema edits and preview character literals from an ordinary Lua
  module in a marker-free project. The feature project's formatter checked
  all 56 source files. `retained-dialogue-project-scope-lsp.log` SHA
  `89a8e0716f2f5d4076e59ba4a2d34ba56cada8fab190a12ae029f264757b3360`.
  Remaining shipping legacy cursor paths for ordinary Lua still need
  equivalent checked body and navigation coverage before removal.
- Stock Lua outline, folding and selection requests now reuse the current
  stock parse cache directly. The linked LuaJIT fixture uses a `1ULL`
  literal and an astral character before the selected field. It preserves
  exact UTF-16 ranges, export symbols and the unsaved function name. Cache
  counters confirm three parse lookups with reuse and no new type
  environment or require-edge work for those requests. All ten linked
  document feature tests passed in the 15-control replay
  `stock-structure-and-standard-grammar-lsp.log` SHA
  `ec762096fc1d413b4ecaa6599eb541b920c3c8105cc7e4132190133d92835b52`.
- The linked grammar controls now cover `continue` in both adopted
  suffixes, standard array annotations, the precise diagnostic range for
  a bad indexed assignment, and named typed varargs over a function alias.
  The unmarked-project refusal also passed in the same LSP replay. The
  direct grammar and checked range transcript
  `standard-grammar-diagnostics-abi.json` has SHA
  `1067974ebc3ad0004ae0e009735a7666cccd2277854818d7fbe4d0f5cb306b60`.
- The linked Core replay passed 2,355 tests with one ignored and one
  failing configuration fixture. That fixture still expected `.luaurc`
  parsing to enforce source admission. Its replacement runs the current
  Core project entry, verifies strict analysis of ordinary Lua in an
  unmarked workspace, and confirms that both typed suffixes receive the
  adoption diagnostic even with a valid `.luaurc`. The replacement passed.
  `stock-luajit-document-structure-core-full.log` SHA
  `d2ce56ea15efc8871360749e1b66119da10f7d73c3a48b169a0688e2b79c9551`.
  `stock-luaurc-admission-core.log` SHA
  `efc5c7ac0eeded4735be55af6d1555b747c38236c768708d75cdf1aa2e2059e3`.
- The complete linked Core replay at `d4c462ab` passed 2,356 tests
  with one ignored and no failures. The linked LSP suite and final
  installed platform qualification remain separate gates.
  `standard-grammar-admission-core-full.log` SHA
  `d62bdf8667b315df608a51ac03cad04fae92c8b14f1cd647ab1d1e92e39bacb1`.
- Workspace-owned stock Lua document links now use the authored LuaJIT
  AST and captured project module resolution. The link request shares
  lexical require-site detection with file moves and uses the same
  cancellation path in both workspace modes. The linked test verified the
  exact UTF-16 range of a long-bracket require after an astral character,
  a changed target in an unsaved buffer, exclusion of a lexical shadow and
  missing target, and link suppression when the global loader is replaced.
  All 16 document, native require-link and file-move controls passed.
  `stock-document-links-lsp-shared-route.log` SHA
  `9605c38df8fdcb50037f52ba5b3546606ae4164cdec32fa7e332545ca799b225`.
- Complete LuaCATS parameter and return contracts on supported local
  functions now inform upstream analysis of the original Lua body. The
  temporary type annotations are anchored to authored token boundaries.
  A direct native replay inferred the original parameter and local
  types, reported the precise changed argument, and rechecked only the
  provider after an overlay. The supported LuaCATS interface stays
  precise for a LuaJIT-only body or a body requiring an installed game
  runtime whose full module interface has yet to qualify. The latter
  preserves the established BrineVector-derived Vec2 behavior.
  `luacats-authored-body-insertion-probe.json` SHA
  `af5fd828772accf112b3f1211cfc66c7d6099d156e99177dd818845e7a90301d`.
- Both CLI body controls passed, including optional parameters, multiple
  return values, byte-for-byte Lua output and execution in stock LuaJIT.
  All five mock shader workflows that timed out under concurrent load
  passed in the quiet replay. All 199 workflows passed together on the
  final source in the serial linked CLI replay.
  `luacats-authored-body-runtime-quiet.log` SHA
  `465b33bfcceb53c3d00da978c80dbc4a482c4681488bb10800ff7b637015f26a`.
  `luacats-authored-body-cli-serial.log` SHA
  `e8762c22f7ed00b44c7791412784e138ad2442aff4ccc7c8eb02f78af61fcbc5`.
- All 50 linked adopted-editor, module graph and LuaCATS documentation
  controls passed after the BrineVector correction. The body replay
  verifies the authored `input` diagnostic on an unsaved edit, the
  updated local hover, the unchanged imported return type and the
  preserved contract after an unsaved LuaJIT-specific edit.
  `luacats-authored-body-lsp-serial.log` SHA
  `e324548eb3e29a371618d332df235e09bf8a00d88b14fb2c457f4afe3140ed2a`.
- The stock Lua parser now qualifies LuaCATS metadata against real
  line-comment tokens. Annotation-like contents inside long strings
  and block comments supply neither interfaces nor annotation diagnostics.
  The linked Core replay passed 127 parser and LuaCATS projection tests,
  including authored tags after line and block trivia in a LuaJIT module.
  `stock-luacats-real-comment-qualification-core.log` SHA
  `97406d96c428ae8e56061f33454b4fe952ce045d29cb5acab96195ff74e0649f`.
- Regenerated the VS Code manifest after the standalone Luau language
  contribution changed its formatting. The workspace and extension
  versions remain at 0.13.0. Version, configuration and model contract
  drift checks, the 21 release-tool tests, the feature index and strict
  JSON checks all passed.
  `stock-editor-manifest-drift-qualification.log` SHA
  `12033a6e8215a9bcf9385e9478417324cc8828ec7ea56a96313f2094a894fbe1`.
- The same authored-body path supports complete contracts with unbounded
  LuaCATS generics. The direct pinned replay checked the generic local,
  instantiated two importer calls to `number` and `string`, and reported
  an invalid field access at its authored range. The edit checked only
  the Lua provider and reused the frontend.
  `luacats-authored-generic-body-probe.json` SHA
  `5d9c9f932893f4362f89529c1d17390a84b56ac5c70f019e08e8819fd1cc7f9b`.
- Stock Lua generic navigation uses the current authored comment group.
  Definition, references, highlights and rename need no project type
  environment. The selection excludes qualified type names, field labels,
  quoted strings and prose. In the wire replay, an astral character
  precedes the type reference and the exact UTF-16 selection, reference
  and edit ranges agree in both workspace modes. The actual comment
  token check also runs before a LuaCATS interface or a generated data
  contract can replace the original Lua source.
  `stock-luacats-generic-utf16-wire-probe.json` SHA
  `3c885eda9cffb4f2dd909b04070ffcbe765f026728f79fc86dfcbb3d39a3224f`.
- The linked replay passed 11 Core, 15 LSP, two API/MCP and two CLI
  controls. It verifies precise generic local types and imported record
  members, an invalid generic field access after an unsaved edit, rename
  collision refusal, and refreshed source locations in the API and MCP.
  Stock LuaJIT ran the mixed CLI build with byte-identical authored Lua.
  `stock-luacats-generic-authoring-final-linked.log` SHA
  `cf0a42bb1bc50be8e2497c3df19af7211919b1abf453979f62b28455da3450d2`.
- The clean build replay formatted, checked and built all nine bundled
  Makefile example projects. The Zensical documentation build passed.
  `stock-luacats-generic-authoring-final-examples.log` SHA
  `b598b1b1a428b5639a5bba1e529bd46662e9f2959522d7e79322f1d77447fabb`.
  `stock-luacats-generic-final-docs.log` SHA
  `5f5c56412bf18a5386f16c2d1b9514b605874f8509c71a1ef2478af6ac194d5a`.
- Standard Luau generic editor queries use the retained frontend's checked
  type and type-pack identities and the owning upstream scope. The
  baseline sent some generic uses to a same-name alias or enclosing
  exported function. The candidate resolves scalar and pack binders
  inside functions and type aliases, keeps nested binders separate, and
  supplies exact definition, references, highlights and rename edits.
  A warm request checked zero modules. The same native build passed
  lexical rename safety, cancellation, Signal and Store controls.
  `standard-generic-navigation-native-probe.json` SHA
  `116ba3637fa0a3fdf00e2c036188f5e82435e017a2d2fe7ff0857ec438903928`.
  `standard-generic-navigation-final-lexical-controls.json` SHA
  `9ac0f20716f1c736792598453faa3b04be8fc9c79f0f14f486503a42ed21960e`.
  `standard-generic-navigation-final-editor-controls.json` SHA
  `d5f6234d2be9723d995c415d31e560f81d3726efa9964c1158b6fc8c340aa12e`.
- The linked native replay passed 69 LSP controls, the API/MCP origin
  control and the CLI stock LuaJIT runtime control. Both typed suffixes
  exercise shadowed scalar and variadic generic declarations. Two
  existing generic navigation fixtures now exercise standalone Luau in
  the linked suite. The static adapter, shared library and standalone
  worker built from the same upstream pin with no new upstream patch.
  `standard-generic-navigation-final-linked.log` SHA
  `5646f5539c20b78c96c98e97bd3bffb1f7e3c14d2e8d89f21f57aebcf4c462d5`.
  The documentation build passed
  (`standard-generic-navigation-docs.log` SHA
  `01a754e26b9d2ca697a8f04afadb9897fc7011c46fe3de0d82b27520c2ff85bd`).
- Checked Luau aliases now navigate to the declaration name in the authored
  scope, including imported aliases and aliases applied to a scalar
  generic. A generic argument keeps its own binder and an applied alias
  retains separate references and rename edits even inside an exported
  function. The direct warm replay checked zero modules. The same native
  build passed lexical rename scope safety and Signal and Store controls.
  `source-alias-name-navigation-final-control.json` SHA
  `decd2e4d2863dc5c5c7469429f21687fa1a45594c703ece4f05c3e0e73b08f95`.
  `source-alias-name-generic-application-probe.json` SHA
  `1f98ae8449f2e952da66589d95e43b2d88216fccaad89d2e2363800eb855e61e`.
  `source-alias-name-navigation-final-reference-controls.json` SHA
  `12e22f18d122df259789e454584f4270614c6ef8662af1c7ad720b0503bcf1f6`.
- The linked LSP replay passed all 64 selected cases, including twelve
  standalone navigation fixtures for shadowed locals and callbacks,
  aliases, fields, requires, highlights and rename. Property references
  include the authored record field, and highlights identify reads and
  writes at the exact existing selections. The static and shared adapter
  used the pinned dependency with no new upstream patch.
  `source-alias-name-navigation-final-linked.log` SHA
  `d72d86da290dc71a9c9550a8b6c112315c8f5027c3db10e7f899913f7f995d1a`.
- An incomplete member expression in adopted plain Lua now retains the
  original source and uses Luau's recovery AST for intact literal requires.
  The stdio baseline rejected the request. The candidate completed both
  fields from the checked provider and kept the stock parser diagnostic
  at the incomplete expression.
  `stock-lua-incomplete-member-baseline.json` SHA
  `1dbafc2fdf88fe54e4d555132318650e74dd13b908ff9823349b8bbaac76db6b`.
  `stock-lua-incomplete-member-candidate.json` SHA
  `31987fc75198066c38c0372182a66183b80087ad8c67dffa4e7a8db1fe7fce54`.
- A Lua-only project now validates stock Lua syntax before a build can
  publish its source files. The direct replay exercised both workspace
  modes on a LuaJIT integer literal, then introduced incomplete syntax.
  `check`, `build` and `build --emit-on-error` reported the original
  diagnostic and preserved the previous byte-identical output.
  `stock-lua-strict-publication-probe.json` SHA
  `4313163fc7a2a4eb305325ca068e5a7cbd943052c5f3fdea240dbdf047fbffba`.
- The current linked editor replay passed the incomplete stock member control,
  including a strict diagnostic request followed by recovery and a repaired
  hover. A separate build replay confirmed that a malformed disconnected
  authored output stays untouched. Importing that file reported the original
  syntax diagnostic and preserved both the source and the prior build.
  `stock-lua-recovered-output-ownership.json` SHA
  `98ee2cb14822e904c0d71278366d4b9f97d286090dd71c96add6367c659da2a7`.
- The next full canonical run passed 46 projects and surfaced a separate
  regression in six Scene3D projects from enabling LuaCATS body analysis.
  Their generated Lua modules have precise exported contracts and require
  bundled mesh or animation loaders without explicit analysis interfaces.
  Requalify all 52 after restoring the source-backed loader boundary.
  `stock-source-recovery-canonical/report.json` SHA
  `52a7255c93f699bb62b3c79fd51bd355a8e9dabc9b350046121d98ce00697474`.
- Adopted stock Lua document outlines, folding and selections now use
  the same current authored LuaJIT parse as ordinary Lua workspaces.
  Previously, a file with a valid LuaJIT integer literal was denied at
  the projected-module cursor boundary. The direct stdio replay checks
  all three structure responses, the exact UTF-16 field selection after
  an astral character, and the renamed export in an unsaved overlay in
  both workspace modes. The linked fixture also requires the structural
  requests to avoid a type-environment or require-edge rebuild.
  `stock-luajit-adopted-structure-baseline.json` SHA
  `73e3daa4e2e6a10a16798fc2b197717dcbbbfe8818b00c646dda70803eaefcf9`.
  `stock-luajit-adopted-structure-candidate.json` SHA
  `ca56b0b231b1e7a5999cbf38f4b2465854434dbebe19b066f49a8beac65333fb`.
- The Scene3D model and animation loaders now retain the originating
  LuaCATS contracts under the existing Scene3D target and feature gate.
  The frontend no longer has to infer the generated vertex and animation
  arrays just to expose the exported `load` function. An authored module
  with the same require key still resolves before selecting the bundled
  loader boundary. The typed Windward negative control rejected
  `SceneMeshPose` as `string`, and all 52 canonical projects passed
  formatting, checking, building and stock target syntax.
  `scene3d-generated-luacats-canonical/report.json` SHA
  `d30acfdffa565ebe8ecd7616dbaf32064b476fce72194baea5118663ff72dfd5`.
  `scene3d-generated-luacats-negative.log` SHA
  `cabbf22fbda922c640c1ddd1b1502c20ff738dcdabc489c8b1772a6aee1b0aeb`.
- The model packaging script passed in stock LuaJIT, including static
  placement, weighted animation, shared meshes and selective runtime
  inclusion. The same compiler build completed all 5,700 Windward frames
  at seed 71 on stock LÖVE 11.5 with the native desktop permission.
  The sandboxed launch aborted before rendering. The replay artifacts
  are for this qualification build, which also contained the independent
  editor annotation candidate.
  `scene3d-generated-luacats-package-stock.log` SHA
  `ee337fb01ac1b897f638b38e072e86af102df9a6b3d2611458f33fcbbd6fde99`.
  `scene3d-generated-luacats-love-desktop/provenance.json` SHA
  `34766b79a190b21d8484b80458a3a71b96aa26570700e47d8b21a04f2e722e75`.
  `scene3d-generated-luacats-love-desktop/runtime.log` SHA
  `418fe9cb4c4f9a83d249453c25d70fa35dc5591a2285307b826a556ec4953b7a`.
- LuaCATS tag completion and hover now use actual line-comment tokens.
  The wire replay exercised both typed suffixes and plain Lua with an
  incomplete function body, and verified the exact tag replacement and
  absence of tag help inside a long string. In an adopted Lua document,
  the same editor path completed `Player` and `SpritePlayer`, excluded
  `Planet` inside a block comment, then offered `Playable` from the
  current unsaved source. The focused Core catalog and tag controls
  passed. Test fixtures now wait for an individual editor response
  before replacing the document, so the scheduler never has to return a
  stale completion after a newer edit.
  `stock-lua-annotation-tag-native-wire.json` SHA
  `b4fa622759ec58e48340f74ecbb493ec18f709aa7a976232552022f286e3d75b`.
  `stock-lua-annotation-types-candidate.json` SHA
  `aba6d0bb3234fb63acf6c147cc83343dc50a8f25ef0ca1e05d1c3aeb8056abc5`.
- The linked strict-syntax and document structure replay passed both
  selected CLI workflows, the existing disconnected-output regression,
  the adopted incomplete-member query and the LuaJIT structure fixture
  in both modes. The structure requests reused the authored parse and
  changed neither the type environment nor the require edge counts.
  `stock-lua-check-structure-and-annotations-linked.log` SHA
  `b79d439275146a16cc1890f25781480f007a5df57b58aa6380b7c92c782a06b2`.
- LuaCATS contracts with top-level aliases can now check the original Lua
  body. A native alias declaration keeps its name on the original authored
  bytes, and checked type-definition navigation uses that exact name even
  when the type expression was inserted for analysis. The low-level
  comparison found the previously omitted definition target and then
  resolved `Point` at its original range with zero warm module checks.
  The linked controls passed the numeric Lua body hover, imported type,
  incorrect field access and source comment definition. Ten LuaCATS
  controls also passed for the Feel and Hump fixtures, generics,
  overloads, projection provenance and unsupported dynamic exports.
  The linked API and MCP replay resolved both alias and generic names
  before and after a source overlay without changing the disk file.
  `stock-luacats-authored-alias-native-baseline.json` SHA
  `0438c8c2a7e6828a91d7da9ac3d549bdcc49f27ffa8495a811a990e34e105eca`.
  `stock-luacats-authored-alias-native-candidate.json` SHA
  `174c74fa851fedd26b49f8bd71194eae228ce0fd6428c6aa9c8b8bb8198301b7`.
  `stock-luacats-alias-body-and-editor-retry-linked.log` SHA
  `be642d569aa3e695c1884818a44d0557e8e93a89cc076295a9b68e8f2a6d950f`.
  `stock-luacats-checked-alias-interface-controls.log` SHA
  `eb982dddcd6392bed5cb61391e6c20c4b933bf519fac56887799dd3aeb455d39`.
  The documentation build passed
  (`stock-luacats-annotation-and-origins-docs.log` SHA
  `056ba8fb54aaf2b3e2bde92d96be65b65f36cd2e68e9ccab0e74cace3536c04e`).
- The raw Lua editor comparison exposed two remaining stock boundaries:
  documented Lua scripts with no returned module can receive an interface
  diagnostic, and an original LuaJIT body with no static type contract can
  be denied ordinary navigation in an adopted workspace. Qualify both
  before removing the marker-free editor's legacy type and cache routes.
  The replay also confirms that adopted ordinary Lua already receives
  imported definition and signature information that is missing in the
  marker-free editor.
  `stock-editor-cursor-portfolio-baseline.json` SHA
  `5951787b8e6bebc6752238785f3fa7566149aa6f91d84819af55bc33661d964a`.
- The older serial full LSP replay was stopped in historical scheduler
  cases after logging 232 passes and 262 failures. It predates the
  adopted stock recovery, LuaJIT structure, native generic navigation and
  later test ports. It is partial evidence only. The last complete replay
  remains the baseline listed in the latest checkpoint.
- LÖVE hover now resolves catalog prose and the wiki link through the
  existing checked signature identity. Overloads share the documentation
  only when they all identify the same host function. The native replay
  verified the host call, an alias, the API definition query and a local
  shadow, with zero checked modules on a warm request. The Core boundary
  resolves the catalog reference and the API can expose that public
  documentation without an authored source excerpt.
  `checked-love-hover-native-probe.json` SHA
  `ce9c372d25a646670f798f419dcf69f53bebe437e430cd46fdb46633e97ff18b`.
  `checked-love-hover-native-editor-controls.json` SHA
  `58f9848ede36dc96d1b9c576946e5f6e7a5da451c10b96f3da4e19339ae0fb23`.
  `checked-love-hover-native-worker-build.log` SHA
  `0383a872b5f37f7520551b338caed3027138fa22cee57088d72ca7463876f720`.
- The linked catalog and LuaCATS replay passed three Core, three CLI
  and eight LSP controls. Those controls include source alias type
  definition, API/MCP definition, the existing Scene3D watch workflow,
  exact annotation edits, and checked LÖVE hover across an alias and a
  local shadow. The revised API renderer also keeps built-in catalog
  text independent of authored documentation. The focused API fixture
  passed with source context disabled and checked both the catalog prose
  and the wiki link.
  `stock-annotation-and-love-hover-combined-linked.log` SHA
  `73e63c93631b7b628e66bf4815d9d183ac5b5753f03e4463517eb1bc73d9dbc7`.
- A stock Lua script with a complete local LuaCATS contract can now
  check its authored body without declaring a module export. The source
  catalog caches those source-mapped insertions with the file version.
  The linked LSP fixture verified numeric hover and an exact `TL1100`
  after an unsaved edit. Ten Core LuaCATS controls passed, including the
  projected interfaces for external and dynamic module cases. The
  linked replay also exposed a separate hover cache assertion that queried
  the health request instead of the cache statistics request.
  `stock-luacats-no-module-native-probe.json` SHA
  `7e48f7a7e25cea90cc03a7294f8fbbd134e2565015053db7ba409150f4b1e8b2`.
  `stock-lua-origin-and-checked-hover-linked.log` SHA
  `d37b45c66ae541c1e00f18fd95c3fcdb27d3ca80f4ba3d0d9358e1ed2a0b9898`.
  The documentation build and Rust formatting check passed.
- Stock LuaJIT definition now uses original local scope identities when
  the upstream parser rejects the syntax and stock Lua accepts it. Both
  workspace modes passed the linked fixture with integer suffixes,
  shadowed locals, UTF-16 positions and a current unsaved overlay. The
  source-only path did not change the legacy type environment counters.
  The added Core cache control verified that a syntax lookup for another
  source preserves both existing require scans by identity, including
  after a newer overlay changes syntax admission. The full stock editor
  cutover still needs the remaining navigation operations and marker-free
  type and diagnostic routes.
- Ported two ordinary hover fixtures and four static inspector fixtures
  to their supported Luau project entry points. The mixed `.tua` and
  `.luau` fixture followed an unsaved two-hop provider change from
  `number` to `string` and back. The cold cursor checked only the active
  module, the warm cursor checked zero modules, and both left the legacy
  parse and type environment counters unchanged. The inspector fixtures
  retained exact BehaviorTree node links, Sprite metadata and source
  diagnostics, and State Machine links and opt-in breadth.
  `native-hover-active-file-budget-wire.json` SHA
  `64444ebee9f62408da17521f56b45f5534daa0d9cd5da8c3fad5b71ba3d2d88b`.
  `mixed-suffix-two-hop-type-hover.json` SHA
  `d2fe4fec9785b5ba43b73cb58d2b5f6dcc182ebcba61108c60c94412f402a3b7`.
  `adopted-static-inspector-port-controls.json` SHA
  `f457e88943c0d8fd8c57144b86f4cd4f5534b4050ebab7d73fc0dd8684deb04b`.
  The linked replay passed 11 Core, two CLI and ten LSP fixtures.
  `stock-lua-incremental-and-preview-final-linked.log` SHA
  `728d0589dcdf0eff4960ed98d8deaa4c807319a6ae7d77d65ae6228fe5f59040`.
  The original 347 failed fixture names and their current locations
  remain traceable in `m8-existing-editor-fixture-inventory.json` SHA
  `65300c4dd4673c71c42cba979ce909067dbfebe63ee4212ff9af350e776de340`.
- The linked historical rich Dialogue preview fixture passed on its
  existing marker-free entry point. A separate stdio replay verified the
  original expression portrait, the unsaved character edit, the unsaved
  dialogue edit, and literal mock text and pause markup in both marker-free
  and adopted projects.
  `dialogue-rich-preview-linked.log` SHA
  `cfadd59bbbcabf725240d2c4cf5427fb2cfed08baf670659574b9a6faf488945`.
  `marker-free-and-adopted-dialogue-rich-preview.json` SHA
  `702f486af21790cb80b5ac6e925246604fb6cbb5d17f9280579ce47f4ab17ed3`.
- The compiler with documented stock Lua script support and authored
  LuaJIT definition navigation passed formatting, checking, building,
  and applicable stock Lua 5.1 and LuaJIT target syntax for all 52
  canonical projects. `stock-lua-authoring-tua` SHA
  `3ec43fb6dceb3cc6d83ee609b79c2751f3e854d4cb77f592a1703948f2718037`.
  `stock-lua-authoring-canonical/report.json` SHA
  `c9ae58a2d18021cd7d08d83c0fd2bbc9ef0ab588fed4e6bec86c0473f971dbee`.
- A direct replay of four historical completion fixtures in adopted
  projects found the checked ECS `Velocity` fields in `if`, `elseif` and
  `while` guards, no fields in the negative branch, and an optional
  payload on hover. It also verified the two-hop Signal declaration and
  emitter-inferred callback against unsaved partial member access, and
  all four expected members of an unannotated stock Lua factory. The
  upstream factory completion also exposes `new` and `__index`, both
  reachable through the authored metatable. The linked replay passed all
  four ported completion fixtures and confirmed numeric hover after
  completing the unannotated Lua factory field expression.
  `domain-cursor-historical-adopted-portfolio.json` SHA
  `b45d8549b4b90bfd6e0f0917a9f182b519ad5938e65570e85e82f188e99940d8`.
  `stock-lexical-utf16-and-historical-completions-native.log` SHA
  `baff53fb7e92f53dfab16afb42f87016b053f7735b266c0593cc653c6b08d36d`.
- The historical signature replay returned checked arguments for an
  annotated Luau function, a Signal declared by a listener, and both
  LuaCATS overloads through a stock Lua module. Its remaining editor
  differences are missing authored parameter descriptions, unlabeled
  Signal payload parameters, and a shorter overload selected while
  entering the second argument. These fixtures still need resolution.
  `historical-checked-signature-portfolio.json` SHA
  `ab27eaa52d38b90dbf969148ccc9a2b868c68ed08c596494f36abf54a051ce36`.
- Authored LuaJIT lexical references now share the original stock AST
  with highlights, prepare rename and checked local edits in both
  workspace modes. The linked fixtures verified exact UTF-16 locations
  after an astral character, nested shadowing, exclusion of the
  declaration on request, rejection of global capture, and refresh on
  an unsaved edit. The API and MCP use the same source-owned references
  and kept the file on disk untouched. An earlier LSP assertion used
  byte offsets on the UTF-16 result and was replaced with exact protocol
  ranges.
  `checked-suppression-and-domain-completion-linked.log` SHA
  `639ccbce4d178abe4c58f5585f5309290fb550d3c687a1cb8d60036e20147e43`.
- Restored exact diagnostic suppression edits for checked Luau sources
  through the shared LSP and API code-action renderer. The native baseline
  emitted `TL4048` but offered neither suppression. The linked candidate
  passed the line and file edits, disabled policy, and a multiline literal
  that requires a next-line directive to preserve its value. The changes
  use actual comment tokens for the directive budget and keep the same
  protected diagnostic categories as check. All 32 retained Core
  code-action controls passed.
  `native-diagnostic-suppression-editor-baseline.json` SHA
  `cf6ffa4d26ad4ba89312493888432bb531ee04a365a18f6328be1e450e11c887`.
  `checked-suppression-shared-code-actions-core.log` SHA
  `b7384b7bbbaaf8721fc17c54adf7da873df26c8573cb189fe4522dfdccead396`.
- The complete broad LSP inventory for the hover and inspector checkpoint
  finished with 308 passes and 303 failures across 611 tests. It predates
  the stock LuaJIT reference work, native suppression actions and the
  four completion fixture ports. Historical implicit typed inputs, old
  class and protocol syntax, obsolete warm-path assertions, and remaining
  supported editor behaviors all still require individual reconciliation.
  This run provides fixture coverage and no latency qualification.
  `m8-current-full-lsp-inventory.log` SHA
  `411169ded55500447c7b3658b2577aa6c11b8adcebb7ac57a5ad0946bad1afdb`.
- Literal `require` hover now uses the same resolved source location as
  document links. Cursor lookup searches the active importer’s slice of
  retained requirements. LSP keeps the authored literal range and omits
  the module label for a locally shadowed loader. The API retains the
  checked string type and reports the module location within its source
  capability. Three Core, two CLI and four LSP controls passed, including
  the existing stock LuaJIT and adopted document links.
  `current-module-literal-hover-linked.log` SHA
  `2216204f13b0f5f10652ff850e400aa1a5a706eb0e839b469dcf705c8807c527`.
- The stock editor comparison verified an ordinary Lua field type and an
  actual syntax error in both workspace modes. A regular LuaJIT script
  with a long-long literal still has an interface error in the adopted
  editor and lacks useful type hover. The legacy editor calls that
  value `number`, although the stock interpreter represents it as cdata.
  A compatibility slice must preserve real source-only diagnostics and
  available type facts for LuaJIT syntax before the marker-free editor
  changes authority. Numeric string coercion and side-effect module
  globals also still have different diagnostic presentations.
  `stock-lua-editor-dialect-diagnostic-parity.json` SHA
  `a8975cdd468976011fe705bc824e2e8fdae61043e0641c85769d103097f3adb2`.
- Signature help now prefers a compatible overload with the recovered
  argument slot after a comma. This covers an unfinished call and the
  pinned parser's missing-argument diagnostic at an editor-inserted
  closing parenthesis. The existing prefix type check and earlier
  selection still apply when no overload has the new slot. Native probes
  passed the two cursor forms, completed overloads, the excess-argument
  case, and zero warm rechecks. The linked historical LuaCATS fixture
  keeps both source-library overloads and follows the second argument.
  No upstream patch or dependency revision changed.
  `trailing-comma-overload-native-build.log` SHA
  `5b51022e53c500fbf509e0b726f7b6e65d86e7921e40c77ad770cd2ae107892d`.
  `trailing-comma-overload-native-probe.json` SHA
  `588138a91a83197354d652cc814697fb7f6cfcb546a5e6a58a8d219c69730c73`.
  `trailing-comma-overload-native-intelligence.json` SHA
  `9fa953909f23ea0a4a35b2c229f071b85341d9bcf8186f1620f1fa6f0c32d924`.
  The linked run passed one CLI and 13 LSP fixtures, including Signal,
  LÖVE catalog signatures, navigation and stock runtime diagnostics.
  `trailing-overload-module-navigation-and-stock-diagnostics-linked.log`
  SHA `dea3c0d5e8a033eada29478aeab2b16fdcfeec5b781b97746635f9629a90a933`.
- Ported the historical mixed-module, closed-provider, call hierarchy and
  document-link fixtures. The require literal jumps to the actual module
  entry, member navigation selects the exported name, and closing a
  module buffer preserves navigation through its disk-backed source. The
  checked call hierarchy kept exact same-file and cross-file call sites.
  The document links still resolve the typed and stock Lua providers and
  omit the missing module. All four linked fixtures passed in the same
  replay.
  `historical-adopted-call-hierarchy-and-module-navigation.json` SHA
  `ce3ea197919bbae0c4976df16a3444f98a7ae658084d5ce7920ca4d5d169bf99`.
- A valid stock LuaJIT script no longer needs an export contract to get
  editor or API document diagnostics. The checked typed import still
  reports the missing contract, and a malformed Lua source still reports
  its syntax error. Statically known long-long and imaginary literal
  exports now retain the exact target-owned `TuaLuaJitCdata` type and
  original range. A LuaCATS declaration cannot replace that host type.
  The watched-manifest replay switched from LuaJIT to Lua 5.1 and back
  against the same open consumer. The stock LuaJIT executable ran the
  emitted modules, and the original runtime module stayed byte-identical.
  Checking rejected an assignment to `number` and a Lua 5.1 import of the
  LuaJIT provider. The compiler used for this replay passed formatting,
  check, build and stock syntax for all 52 canonical projects. Source
  checking inside an incompatible LuaJIT body still needs qualification.
  `stock-luajit-cdata-emitted-runtime.log` SHA
  `83572537b4fe8fb230c944982834ab34d5f133a58a4aa718b819d70484e4d00f`.
  `stock-luajit-cdata-target-watch-wire.json` SHA
  `51215167c1b6cb0759d259521e880c9f5d4be91ac14a16e7c92c1d6a4d5c7375`.
  `stock-luajit-cdata-canonical/report.json` SHA
  `06ed8ff7db439e2b320fe3786e5c7f44a2a5cbc9410ba6db296ec15bb3035c05`.
- The linked cdata and runtime-diagnostics rerun passed the two relevant
  Core fixtures and both LSP fixtures. The first target-switch fixture
  used an unsaved `tua.toml` overlay. It now replays the editor's saved
  manifest watcher event, which is the existing manifest authority.
  Signature help uses the retained function-definition identity to attach
  LuaCATS parameter descriptions, with the pinned lexer's comment ranges
  excluding strings and block comments. The native overlay replay kept
  the imported function identity and refreshed its parameter description
  with zero warm checks. A preliminary dispatch missed the Signal-mode
  fallback. The shared dispatch correction passed the native ordinary,
  Signal and Store intelligence, cancellation and warm controls.
  `signature-parameter-docs-native-probe.json` SHA
  `9e05f9522faa86896f40448a45191d4b460db28f95c9c2d6ee8251c1e43661a8`.
  `signature-parameter-docs-shared-intelligence.json` SHA
  `53d01160e49f06665a7cfb373283258c7c710533b943a01ad3ee8e0b6dc0c7b3`.
- Native Signal emit signatures now take agreed parameter names from the
  retained event callback facts while preserving the checked payload type
  pack. The native replay covers an explicitly typed captured record
  payload, a cross-module annotation-free listener, a conflicting name in
  one slot, and unsaved callback parameter renaming. It returned zero warm
  rechecks. A separate probe found that an incomplete additional emitter
  still obscures an otherwise qualified inferred payload. The current
  fixture covers an inferred complete call and an incomplete call backed
  by an explicit listener schema.
  `signal-authored-emit-names-probe.json` SHA
  `50f3f2c8a1394bba4f746294e60aa196e8abffb5db8c34803be9f54934a55c71`.
- Restored the LSP empty result shapes for absent document symbols,
  highlights, references, inlay hints and semantic tokens before selecting
  a semantic route. The focused 14-fixture replay passed the missing
  document controls, ranged and delta semantic tokens, property-chain
  modifiers and inlay hints during incomplete edits. Native parameter
  hints now send protocol padding separately from the label. The wider
  replay also passed both imported-module parameter fixtures and retained
  useful hints above an incomplete line after a module-backed edit.
  `historical-native-token-and-inlay-probes.json` SHA
  `6ff2e4a60aa376cb89962e44071604b916b4d9af9a9c92979e5d203ea019ba07`.
  `m8-native-presentation-and-unknown-document-linked.log` SHA
  `3498ab774532d3be0dee368cac529201f44d8f8430bf61d964f2882d99ae93ef`.
  `m8-signature-luacats-and-presentation-final-linked.log` SHA
  `52a9a46cbe59f8c741817835545878e8e0f69c8d29fe148264b1a57877a1b4cb`.
  The wider run's one failed assertion came from batching the Signal name
  requests alongside newer overlays. The test now waits for each
  signature before changing the provider. The separate parsed-structure
  recovery fixture still needs an exact `damage` token on its malformed
  function declaration.
- The final signature and imported-hint replay passed all nine focused
  LSP fixtures, including the exact imported `Player.Player` type,
  authored parameter documentation across edits, stock LuaCATS and LÖVE
  overloads, and all three Signal name revisions. The native signature
  metadata validator passed its fabricated-index controls.
  `m8-authored-signature-and-imported-hints-exact.log` SHA
  `986b627cf0538490cfbad5330a3ff4379914bfd7effd69044f4ee4418f52839a`.
- A replay of the historical Scene3D placement fixture preserved the
  camera, collider, instance and character completions, the exact
  optional hit fields, the sweep radius and the raycast distance slot.
  It still lacks the world factory hover guidance and authored
  placement, ray and distance parameter documentation.
  `scene3d-native-editor-parity-probe.json` SHA
  `58dd50212e5ff4917057cfb3a0889e023d456a87c9c6a2fa3e9adbed39fe6483`.
- The marker-free and adopted ordinary-Lua comparison exposed a false
  interface rejection for a named table function with a documented
  parameter and an inferred record result. The authored-body projection
  now applies the documented parameter and leaves the result to the
  retained upstream checker when the static interface cannot qualify it.
  The linked fixture passed diagnostics, precise field hover, parameter
  documentation, exact definition and an unsaved change from numeric to
  string payload. The complete stdio comparison also passed field
  completion, inlay hints, module links and checked renaming of the
  lexical local while preserving its exported table key.
  The stock LuaJIT and Lua 5.1 runtime replay verified byte-identical
  authored Lua, successful execution and type rejection for both a wrong
  argument and an incompatible inferred result.
  `stock-luacats-partial-return-native-feasibility.json` SHA
  `f339bcff233a85df30a99a030356cd7c5d627ea9a3de905c5a895def4766527a`.
  `stock-luacats-partial-return-linked.log` SHA
  `faa13844b3322191c1882aa7cad66ccc39d1f163455bd826e034a105aa05f601`.
  `stock-luacats-partial-export-runtime.log` SHA
  `9dde6ab3c1f782ee14f6944f15b0eeee030c911143756dfda9266c2c590aadca`.
  `ordinary-stock-editor-partial-luacats-parity.json` SHA
  `d93ad9160037e2ac3d39455a8a0ddf2844093a17327d1a24e29c78c568e0cc17`.
  The compiler with these changes also passed all 52 canonical projects
  and their applicable stock target syntax.
  `partial-luacats-canonical/report.json` SHA
  `e6ccfb740575ab126e2f208e73977b59b4ee69a84f9a9c5304df17b74f63acdd`.
- Recovered Signal emit arguments remain checked against the existing
  event contract during editing. Only a complete emitter can establish
  an inferred payload. The replay checked unfinished and auto-closed
  calls with literal payloads, computed payloads and captured callback
  context. The completed arity conflict retained its previous behavior.
  With no complete producer or explicit schema, the ordinary dynamic
  signature applies. Both linked Signal fixtures passed, including the
  current names from the unsaved cross-module listener. The native
  cursor replay again checked zero modules when warm.
  `signal-incomplete-emitter-probe.json` SHA
  `47ea71c665841bb621af805feaa4075974dff71a15d2672794e5009dcc595e87`.
  `signal-incomplete-emitter-linked.log` SHA
  `65d65abe07ee8823009cc9aa164bdbe0ee30fd4f26a14c9f357ddc736f1bc3d1`.
- The adopted Scene3D fixture now passes the world hover, placement
  guidance, collision and camera method completion, guarded hit fields,
  and exact raycast and sweep parameter slots. The retained host module
  and callable identities carry the bundled documentation through
  aliases, while a same-named authored method receives its own checked
  signature with no bundled guidance. Parameter descriptions come from
  the existing runtime contract. The native warm cursor checked zero
  modules and the linked portfolio passed all ten focused fixtures.
  `scene3d-native-module-and-method-doc-identities.json` SHA
  `347d8dd0fd748a3c097bbf53513cc5a137034dac3c0a1e8eb66f20b9e433606f`.
  `m8-domain-cursor-and-scene3d-final-linked.log` SHA
  `a6f0419afa12596a962a5d78cadfe8e3565ae4e38f3cf0a620952575b8392071`.
- Ported the historical Signal Graph, conflict, bus-scoped rename,
  cross-module event navigation and Store initializer navigation fixtures.
  The linked replay kept exact source ranges and insertion anchors,
  checked payload types, separate same-name buses, and unsaved state-field
  navigation. The historical generated-node inlay control now exercises
  real Signal projections and keeps the callback and local hints on
  their exact authored positions. Raw literal arguments use the native
  graph's `arg1` and `arg2` placeholder labels. Authored declaration
  and listener names remain intact.
  `adopted-historical-domain-navigation.json` SHA
  `9c78d7665223d5a23c4685ae728346b3d0d7642c441a9685dcfabffe43ac0c4b`.
  `projected-signal-inlays-exact-authored-positions.json` SHA
  `00388675e782adc55176d739f70b1ceafa3e1b5153814e4c35a89559ce09bbea`.
- The full LSP inventory at the explicit-runtime baseline finished with
  342 passes and 276 failures across 618 tests in 1323.79 seconds. Its
  binary preceded the final Scene3D documentation, the retained Signal
  and Store fixture ports, and explicit Lua Signal imports. The remaining
  historical dialect, scheduler and editor controls still require
  individual reconciliation. This run is functional inventory evidence.
  `m8-lsp-native-hint-and-signature-inventory.log` SHA
  `1194937820fcabf056f6e4eeeaee1ec5232beed3826cb64961b4275da9026132`.
- The pinned checker qualified the explicit bundled Signal callable table
  and its `new` method. Both forms executed on stock LuaJIT and Lua 5.1,
  with independent runtime buses. A native replay followed the exact
  bundled identity through a relay module and proved the numeric and string
  listener contexts, exact emit signature and zero warm rechecks. The
  same-shaped authored module stayed on its own ordinary callable
  interface. All seven linked fixtures passed, including a Lua-only
  adopted graph and an authored runtime override. The package smoke kept
  the Lua provider byte-identical and executed on both stock runtimes.
  Check rejected an assignment of the inferred numeric payload to a
  string. The API and MCP returned the same payload type, and an API
  producer overlay refreshed the type without changing the disk source.
  `explicit-signal-runtime-callable-table-feasibility.json` SHA
  `8157dfbfbaa18d04c2b80214a9d261f443119fc66c8e56e66dc187bf602ae2d6`.
  `explicit-signal-runtime-contextual-probe.json` SHA
  `2dda165ca3e5ad7d91156efe2e95fcf2881d4f194a798ffb9c2de1046f4bffef`.
  `explicit-signal-runtime-linked.log` SHA
  `bcb32352686cf1041528bcd360db1c54257a4e62203b3d91148cddbe9f640be6`.
  `explicit-signal-runtime-emitted-smoke.log` SHA
  `834ebabd18946b33f370eb1d3fd08cc97a3bdcf4f5577dc64c3b3dbb3532954c`.
  `explicit-signal-runtime-api-mcp.log` SHA
  `8624c0d50c588d863e14c767ea38b3a7baad18863d42a06a8984439c30359378`.
- Ported three historical scheduler controls to standard typed inputs.
  A 3,000-binding inlay batch lets menu completion respond first, and a
  900-statement held-open block returns its inlay response without a
  worker failure. The adopted mixed-suffix document-symbol and semantic-
  token queries leave the legacy parse, HIR and type-environment counters
  untouched and check only the active module. All three linked fixtures
  passed. These are scheduling and work-count controls.
  `m8-retained-scheduler-fixture-ports.log` SHA
  `d8cf247d393fabbbc3bd8bfc892281fb5c159a25e4c4602402e0c255df3e6fab`.
- The compiler with explicit Signal imports passed all 52 canonical
  projects and the applicable stock target syntax checks.
  `explicit-signal-runtime-canonical/report.json` SHA
  `2e8525bfa0606a3b8387c57cecae0d96ff8bd2d7bdefb87298f4a6f5ef62b0c2`.
- Qualified the stock Lua decimal-string arithmetic slice in the retained
  frontend. Primitive literal operands keep their stock numeric result
  through an analysis-only edit. The original Lua stays byte-identical
  and ran on both stock Lua 5.1 and LuaJIT. The native comparison retained
  the current diagnostics for typed Luau, nonnumeric strings and
  potentially overloaded operand combinations. The linked replay passed
  this Lua-versus-Luau control for both target configurations, and two
  explicit-runtime Signal controls also passed. This slice covers
  primitive literal operands.
  `stock-numeric-string-operand-probe.log` SHA
  `e3726d2b4f7caf4f083a4005fc6108093ceaec3f857b2980b2bb78772bc32148`.
  `stock-numeric-string-native-probe.json` SHA
  `a05e03d5d038c8c4daee039591d91da284da6a1c46f8c8992ab986c9bf2e6aa5`.
  `stock-numeric-string-literals-linked.log` SHA
  `08c72aee8f09b36f17bbe650f357bd874d8ec4c9e6381061a9ad5b4d60ee14ac`.
  `stock-numeric-literals-emitted-runtime.log` SHA
  `c794a0c73232b5034d6bc2fefeff8afbd292f809e338aa932b49ba119b0098b2`.
- Ported the historical push-diagnostic fixture for an adopted source
  changed on disk while closed. The native background worker publishes
  the checked diagnostic and clears it on deletion. A separate fixture
  verifies that a disk update rejects an older in-flight answer and that
  the latest answer may clear the diagnostic. Four linked controls also
  passed, covering stale open-document results, inlay cancellation and
  target arithmetic. The worker reuses the adopted snapshot and the
  existing diagnostic scheduling lane.
  `closed-adopted-watch-diagnostics-worker-linked.log` SHA
  `b33c7349ca75fd04b269ac8c25ec6425157d9c22a3277a2c0b9372fb93588415`.
- The watched mixed-suffix module fixtures now check one source-range
  `TL4002` when the provider is missing, and recover typed completion,
  hover and exact navigation when it appears. Deletion clears those facts.
  The shared diagnostic boundary removes the redundant native
  `UnknownRequire` covered by the same authored literal. Hover discards
  a member result recovered from a checked error receiver and preserves
  explicitly dynamic members. The open file deletion fixture preserves the
  overlay's checked hover and diagnostic. Seven focused linked fixtures
  passed. The broader comparison also reproduced the pre-existing
  parameter-label padding assertion in the document-structure fixture.
  `watched-require-final-linked.log` SHA
  `9ab6e843ac47271c43823c0315db694d3a828bae1b0a8d93d80cb795e7029dc9`.
- Ported four historical completion controls to the retained frontend.
  Colon completion follows the pinned Luau-LSP policy using the native
  receiver flag and callable type facts. The same record still offers
  both members after a dot. The replay also retained all 1,000 known
  fields, kept dynamic and unresolved receivers quiet, and removed a
  mixed-suffix module from completion when its unsaved buffer closed.
  The inlay fixture now verifies the parameter label, protocol padding
  and exact UTF-16 position. Eight linked fixtures and three additional
  ECS, Signal and Scene3D controls passed.
  `retained-completion-controls-final-linked.log` SHA
  `91dd8282cf6031415a6c21d6b865393dd0a81ebdb58386cfc42c450412b2f94f`.
  `colon-completion-domain-controls.log` SHA
  `257ebb10342409c830ca445d86f058a6d40ecac3c2128d4aa1145bfe9a228cae`.
- Replayed a local routing trial for ordinary Lua workspaces without a
  language marker. The linked baseline and candidate each passed 17 of
  18 focused tests. Both failed the existing unconverted `.tua` fixture
  for LuaCATS namespace navigation. On stdio, the native trial retained
  LuaCATS method names and types, exact module navigation, completion,
  unsaved type propagation and lexical renames. The compatibility replay
  identified an error response for hover in valid LuaJIT-only syntax,
  an upstream `UnknownRequire` for a dynamic path, missing output-root
  module admission, and extra errors for imports performed for side
  effects. The stock runtime replay runs that last pattern under both
  LuaJIT and Lua 5.1. The trial routing was reverted pending parity.
  `marker-free-stock-editor-routing-trial-linked.log` SHA
  `b18f7519e5ec65f96736fe34d067519ee0b32f9bbacaec0706539d491b73d3ef`.
  `marker-free-stock-editor-routing-trial-stdio.log` SHA
  `70fca06d9e93fcbfac8ca66459733b05536c0bf1df3eba05e283a88b718651e0`.
  `marker-free-stock-editor-routing-trial-compatibility.log` SHA
  `975779a5b97c11b761bab5a1aecd419d21023981e45807e3276d7eb569e58c58`.
- Qualified computed stock `require` through the existing native magic
  attachment point. The actual stock builtin accepts computed string and
  numeric paths, with `unknown` as the checked value. Ordinary Luau narrows
  that value after a guard. A table path still receives a checked argument
  error. Literal requires retain exact exports and unresolved diagnostics,
  including erased imports. A same-named local function keeps its own
  signature. The native probe observed zero warm module checks. Five
  focused fixtures and all 61 adopted-editor and file-rename controls
  passed. API and MCP reported the same inferred values. The formatter,
  check and build passed, and the emitted computed call ran on stock
  LuaJIT and Lua 5.1 with its provider left byte-identical. Both runtimes
  also confirmed numeric require coercion. All 52 canonical projects
  passed with the applicable stock target syntax.
  `stock-dynamic-require-native-probe.log` SHA
  `2d5e91119390da3f02b9735ddc289af3de39491a0b2df05813c1e8c075aa7482`.
  `stock-dynamic-require-first-linked.log` SHA
  `96648463053bb28c7967bcad7badd58ac343b8e633a1715e503690d73d9ac45a`.
  `stock-dynamic-require-adopted-editor.log` SHA
  `95e4405b996bbaaaad9b82ae287f00b7713d10d43e870167d11bad4ce5fe81c7`.
  `stock-dynamic-require-api-mcp.log` SHA
  `f2ade30fe635dbd2da1b119e9abce6205f721eea3d524363ad014911b71dc529`.
  `stock-dynamic-require-emitted-runtime.log` SHA
  `24590a53388d9e486e449d329854f23291b81fa4a2cf37e25eb56c7bb860b4aa`.
  `stock-dynamic-require-canonical/report.json` SHA
  `1518d26def610798cc9a5d7462eb7630af694582a6a533d6c6136b3f798dd27d`.
- Ported five standard workspace resolver controls. A typed source can
  complete an authored stock Lua module in the configured output root in
  both runtime and type-only requires. Creating or deleting that module
  refreshes completion. Nested project files and loose editor windows
  find the nearest manifest and infer the provider's field through the
  exact `.luau` or `.lua` dependency. A watched relative dependency in a
  nested folder clears the missing diagnostic and supplies a typed hover.
  All five linked controls passed on the adopted path.
  `retained-workspace-and-output-first-linked.log` SHA
  `1948b43ef87abd4383e1b276a6791d908b65a9d133a613bb5d0fd3a59ce41b42`.
- A bare literal require can execute a checked stock Lua script for its
  side effects when the script has no returned value. The native hook uses
  the exact resolver edge, actual checked return pack and source statement
  identity. The earlier native frontend raised three errors in a transitive
  replay. The candidate accepts that replay and still diagnoses the call
  when its result is consumed without a contract. The missing-module and
  typed-export controls passed. Six linked fixtures passed, and the native
  warm replay checked zero modules. The emitted mixed-suffix game ran on
  LuaJIT and Lua 5.1. Both plain Lua files stayed byte-identical and the
  startup side effect ran exactly once under each interpreter.
  `discarded-stock-require-native-probe.log` SHA
  `b47ab6b3b47a93830d32b1f9bfba8f7f2fea49172d5d838a846db85541b489b9`.
  `discarded-stock-require-first-linked.log` SHA
  `1a3945434b9e32ae1d1bba908aad481ed52ed9b29e735807ff1c94759affb92f`.
  `discarded-stock-require-emitted-runtime.log` SHA
  `7ec8ed25fbef2021233cf9f6c2f566cf0d618eac8b86bafd5d96f5ed07a9ae09`.
- The full linked editor inventory at the computed-require snapshot
  finished with 367 passes and 257 failures across 624 tests in 884.65
  seconds. Compared with the previous inventory, 18 existing fixtures
  recovered and seven newly named cases passed. No previously passing case
  failed in this replay. The generated-class inlay fixture was replaced
  by the authored Signal projection control recorded above. This binary
  preceded the five workspace ports and the side-effect require fix.
  The remaining historical fixtures still need source-backed reconciliation
  and a complete final replay.
  `m8-lsp-stock-dynamic-require-inventory.log` SHA
  `460a3238078b380ba6bb8ca6e2496f8898cd050404693ddc3781ee9c1d01e9d5`.
  `m8-lsp-stock-dynamic-require-inventory-delta.json` SHA
  `b477e225a635fdd97f1dc61651cebc2125e05eed4e4fe80ebb162c84cf538023`.
- In authored LuaJIT source that needs the stock parser, editor hover
  can now report the scalar literal type of an unreassigned local. The
  stock lexical walk identifies the actual binding and excludes assigned
  bindings. The LuaCATS module projection shares the same stock literal
  classification. Seven linked controls passed, including cdata, exact
  UTF-16 selections, shadowing, mutation and an unsaved type change.
  API and MCP returned the same types and authored declaration locations.
  The plain Lua source passed explicit format verification, stayed
  byte-identical in built output and ran on stock LuaJIT. All 52 canonical
  projects passed. Computed body types in LuaJIT-only syntax and broader
  marker-free routing remain open.
  `stock-luajit-literal-hover-checked-linked.log` SHA
  `9ebd05c97f6c2e0e503f73d3665669fbcbd06e35194253aa46ec5fd3e391fc29`.
  `stock-luajit-literal-hover-api-mcp-final.log` SHA
  `8c9a509559cbbd4d7b7a5ffde76310d9f5a93608e7a6879f84cd7c2a78bb96d4`.
  `stock-luajit-literal-hover-emitted-runtime.log` SHA
  `e5d82a6f713dd8b768045ad3d781223c8fdf77201b44a2451e7188418d3bf172`.
  `stock-luajit-literal-hover-canonical/report.json` SHA
  `b53a1e6e1b7a32b6bfff144952a846bc63b8a012a1412352787113dceba3e037`.
- The frozen CLI accepted a named runtime-provided module when
  `missing_requires = false`. The earlier native check and build failed
  the same case. The restored policy uses a shared analysis-only
  interface with a checked `unknown` value. Default missing-module
  diagnostics, workspace confinement, unavailable host modules, aliases
  and type-only requires stay enforced. The native warm replay checked
  zero modules. Six linked fixtures passed, including toggles from both
  the manifest and editor settings, and re-resolution when a typed
  provider appears. API and MCP report `unknown`, and a consumer overlay
  assigning that value to `number` reports its actual type error. The
  formatted build retained the authored require and ran with a stock
  runtime-supplied module under LuaJIT and Lua 5.1. Its Lua output consists
  of the authored entry alone. All 52 canonical projects passed.
  `optional-runtime-import-contract.log` SHA
  `25a358fd0dd7e2f557eadf6bbdeb14d007eaaf3991d3cf05939c5592b64d7171`.
  `optional-runtime-import-final-linked.log` SHA
  `7abbcc1a219eedb5949d2e75a49c814aaad4ba1c1502bd5f0ab1213b1277e285`.
  `optional-runtime-import-negatives.log` SHA
  `fccc67a10228581d2063764b5a3a54ddd0b06f92356329dbf30781646bce899b`.
  `optional-runtime-import-api-mcp.log` SHA
  `5afa5cf25aba97e2239d0bd869e05429181f33d175b0e16cbabb1d9eb0a0fe91`.
  `optional-runtime-import-emitted-runtime.log` SHA
  `a155cbaf3b197c4a1787bfb4b9fdf987ea4adbd67bd52a62df8e4ba83f4bb879`.
  `optional-runtime-import-canonical/report.json` SHA
  `c090eb50002a6b5eb9a51902d1b965deedb736f63ade24109eb2630eb589233c`.
- Retained completion tests now exercise cross-suffix factory exports,
  incomplete member edits, annotation-free imported Signal callbacks,
  numeric LÖVE callback members and current unsaved module exports. A
  checked LuaCATS property carries its unique projected declaration token
  through the native boundary. Core reads documentation from the captured
  authored provenance in one pass per interface. Completion resolve
  preserves the exact callable type, deprecation guidance, parameter and
  return descriptions. The tests follow edits in the provider and keep
  unrelated same-name fields free of its documentation. All eight linked
  controls passed, including the thousand-field completion and existing
  upstream metadata tests. Documentation, model contract, schema and
  version generation checks passed.
  `stock-export-completion-provenance-final-linked.log` SHA
  `3e536ac6fa65a60144d83b6d47cb4b70659f46cd9c54227bd6abb0baa65e965e`.
  `m8-continued-docs-and-generated-checks.log` SHA
  `193df99db91126b6d86c835710567a4b6a7b1fc139d6e1fb802ea02d1bfd8486`.
- Workspace Clippy passed with warnings denied after removing needless Rust
  borrows in CLI and editor verification. Local extension checks passed
  with loopback available for the runtime inspector. The activation smoke
  now checks the production Luau language selector alongside both suffix
  patterns, Dialogue and configuration files. All 331 extension unit
  tests, the activation smoke, feature-example checks and all 101 strict
  JSON files passed.
  `m8-stock-continuation-workspace-clippy.log` SHA
  `9753c23d6a56e8050f73fcf18bbd55c2d0eb1a7936d47f222c85dcb9ee7f4863`.
  `m8-continued-loopback-and-schema-final.log` SHA
  `0b583d8f6c595fdea05d3dfad09924e1e68719927fd84d7c66420959b6f909ba`.
- Qualified names in LuaCATS parameter and return annotations now reach
  the checked Luau declarations when Core projects their authored function
  body. The native transport validates byte-identical type names and
  resolves the associated upstream type reference, including return type
  packs. Four linked editor controls passed. They cover definitions, the
  exact qualified hover label, both open-buffer edits, removal of a
  provider type and partial tag assistance. The direct adapter replay
  verifies the combined type and definition query and zero warm checks.
  The transaction suite rejects mismatched source bytes and caller-supplied
  internal selection fields. This covers the supported authored-body
  contracts. Whole-module LuaCATS projections with imported type names
  still need separate qualification.
  `stock-luacats-qualified-navigation-final-linked.log` SHA
  `2ebb63e9559ca7c7add1b593c63784dee6fadacb34c7ddd685b0611f50769b76`.
  `stock-luacats-qualified-navigation-final-native-direct.json` SHA
  `5fc14ea4fb9c8530fa557ff76848745a0e9c91ea8879b61a19b7d76d417d496f`.
  `stock-luacats-qualified-navigation-boundary` SHA
  `9cb9edab2242b35cc18f681eef67c6bafbf95e31eb2f7deb8a3a39535c6525ee`.
- Ordinary `.lua` now uses the retained editor frontend in a workspace
  without a Luau marker. The typed-source adoption fence stays active.
  Workspace discovery captures authored stock Lua modules in configured
  require roots and exact output-root paths. Matching build-owned output
  stays excluded and a changed fingerprint is visible on the next watch
  event. A nested configless open captures its admitted sibling sources
  without a recursive directory scan. A group of 55 previously passing
  Lua interop fixtures and four additional marker-free and LuaCATS tests
  passed. Stdio results verify the same type, definitions, signatures,
  rename edits and unsaved dependency types in both workspace modes.
  The runtime-only LuaJIT replay retains exact literal hover. The dynamic
  require probe reports `unknown` and diagnoses a nullable argument that
  can fail at runtime. The unresolved side-effect-imported global and
  nonstandard source associations still need parity work. The earlier
  candidate passed all 52 canonical projects. The full fixture inventory
  is still running.
  `m8-marker-free-native-stock-retained.log` SHA
  `86dc0a2e331ff684fb2fca1b9d254f0369b358b25d81b9d690ff8beedbae6561`.
  `m8-marker-free-stock-revised-routing-stdio.json` SHA
  `a6eb81712139208c86a96b483b41057c1c8732b8a6a46b3f37b1bded47dd2f86`.
  `m8-marker-free-stock-revised-routing-compatibility.json` SHA
  `a0f300be42ac790a727ccde2e3fce567d2e9fcd64cfc3103445b5bcf92c0229c`.
  `m8-marker-free-stock-revised-routing-canonical/report.json` SHA
  `469f83651eb3d24e0e41741078db56fd38192bbeac8ceff59eb02665c07969f1`.
- The real API and MCP binaries returned the qualified LuaCATS type and
  exact provider locations, with API overlays updating and restoring the
  declaration. The executable formatted both authored Lua files explicitly,
  preserved them byte-for-byte in the output and ran them with and without
  the marker on stock Lua 5.1 and LuaJIT.
  `stock-luacats-qualified-type-api-mcp.log` SHA
  `cfa61eb04e0b413088b4303a605e4632ace58e73c1d77c2f64a685dc45d7bfe5`.
  `stock-luacats-qualified-type-runtime.log` SHA
  `0cc8cafcb2ada02102eec3b46b8ede8f7f44ae0c900f0de1efc4bd8663ed6c8a`.
- A typed `.tua` entry consumes the checked return of a LuaCATS function
  whose annotation imports another Lua module. The CLI rejects a string
  annotation on its numeric field and the valid output runs on Lua 5.1
  and LuaJIT. Both authored Lua modules keep their original bytes.
  `stock-qualified-type-cross-module-check.log` SHA
  `090c3c5c5a6b76fb47ab88c2f933fb8891c454d46fc9ef7392e25681e00cbc17`.
- The retained Luau editor now offers the existing source action for
  missing core LÖVE callbacks, using authored AST assignments and the
  shared LÖVE signatures. The first replay ran on stock LÖVE and exposed
  an order warning when it appended `love.load`. The qualified revision
  inserts declarations in runtime order, preserves adjacent comments,
  recognizes literal bracket assignments and leaves authored shadowed or
  computed callback targets alone. Five linked editor checks and the CLI
  callback-order policy test passed. Read-only API and MCP showed identical
  edits without changing files. After applying the preview locally, the
  project formatted, checked and emitted one Lua file. Stock LÖVE ran the
  authored update loop and exited successfully. The check and build emitted
  no callback-order warning.
  `native-ordered-love-callback-source-actions-linked.log` SHA
  `d0b0653a72f2912f375daea71de13786dae7603daa0f6324b91b17e52e4a1f60`.
  `native-ordered-love-callback-order-linked.log` SHA
  `6a325912066d80cd67fee136dd8d36bf9733c853137506bfa643224e4548a717`.
  `native-ordered-love-callback-source-actions-runtime.log` SHA
  `8c92ebb3eaf414d80d83bd7470c823ad1e437317b849db6013c6359825c33f85`.
- A real LÖVE enum completion previously invoked an empty platform
  callback. The adapter now supplies a callable so Luau reaches its
  checked expected-type string candidates. When a mistyped LÖVE literal
  matches none of those candidates, the filter retains the choices and
  the editor replaces the exact original quoted token. Checked LÖVE
  library identity also restores the catalog signature, argument snippet
  and resolved documentation. Six linked controls passed, including
  shadowed fields, existing call arguments, Signal callbacks and a
  thousand-field table. The stdio run checked zero additional modules for
  a varied warm cursor. API and MCP reported the same library docs. After
  accepting the literal edit, the project passed format, check and Lua
  emission.
  `native-love-completion-catalog-final-linked.log` SHA
  `aa5361924e57013e85dd68e001e4d0e2964c5d7cdbd807ae0b29bcc2bca58b77`.
  `native-love-completion-catalog-proof/report.json` SHA
  `115bcdfb4d42b49b8c30e64f1b59347d7cb7761b6763f05b3e56254e446df763`.
  The workspace Clippy command also passed with `-D warnings`.
  `native-love-completion-catalog-clippy.log` SHA
  `0e331c17b4f298c2da04aa9bd067fa9c92c6bb6eba398aeaaa701dba5baa017a`.
- The complete editor inventory of the marker-free stock routing candidate
  finished with 382 passing and 245 failing fixtures. Twelve previously
  failing fixtures and all three new fixtures passed. Every previously
  passing fixture still passed. The remaining failures include legacy
  syntax fixtures, scheduler assertions tied to the legacy engine, and
  editorial parity gaps still under investigation. This snapshot predates
  checked LuaCATS tag navigation, LÖVE completion and callback source
  actions. M8 retirement and final verification remain open.
  `m8-marker-free-stock-revised-routing-inventory.log` SHA
  `72738cece5210e0413aa98b455caebec990ffe161cb0e1399012329b82e2c510`.
  `m8-marker-free-stock-revised-routing-inventory.json` SHA
  `11e0504a15ed35dc99c17ae7bfe99cb0d15e2c4aa5c7438f295e3632bbbe6053`.
- Restored the optional local annotation quick fix from the checked Luau
  binding and its authored insertion range. The action respects selection,
  leaves ordinary Lua alone, and preserves the type namespace created by a
  require. Six linked editor checks passed, including a qualified alias
  inferred across `.tua` and `.luau`. A repeated native request checked
  zero modules. LSP, read-only API and MCP agreed on the exact edit. The
  updated fixture formatted, checked and built. The annotation erased to
  one additional space in the emitted statement, and both emitted versions
  passed the same assertion in stock Lua 5.1 and LuaJIT.
  `native-local-annotations-linked-final.log` SHA
  `cbdbd4efc92eed7ad6464bdae49d53b068bbc96599652fdf4e5afbf5b2d2b72f`.
  `native-local-annotations-native.json` SHA
  `de975afef5ccb9254b5646986b0a907cb62682f1d05e66bc01ad84f8bacafc8e`.
  `native-local-annotations-proof/report.json` SHA
  `d7ca72fe4d744b6e4af3926c7d918f04f802c2067e322383d1c4cd89a1475006`.
- The retained editor now completes LÖVE callback declarations using the
  checked host table and exact authored name range. A missing declaration
  gets the catalog body snippet. A declaration with authored arguments,
  including an incomplete argument list, gets a name edit. Native checks
  covered a bare dot, a shadowed host and comments, and the warm request
  checked zero modules. Six linked editor controls passed, including the
  existing `love.conf` field inference, callback diagnostics and a
  mistyped enum argument. Stdio LSP resolved the callback parameter docs.
  The API and MCP shared the same checked candidate and parameter docs.
  Applying the update snippet produced a project that formatted, checked,
  built and ran its update callback in installed stock LÖVE.
  `native-love-callback-completion-linked-final.log` SHA
  `13740238aeb7a92fcbe641766d0551757e90a623d9af141bdd500a99760e5100`.
  `native-love-callback-completion-proof/native.json` SHA
  `4ce440122d1ab5d91e17869230fa96df474f5024579bf4ef6ec56442109ba594`.
  `native-love-callback-completion-proof/report.json` SHA
  `303603542dfe7ceec24d717268f221a19bd350b5513b887afed130fef221b0f1`.
  `native-love-callback-completion-proof/love.log` SHA
  `2d43e0e41ccc4a8bd9f134fd306f0bba580e3308fdaf260597b84eb027567f13`.
  Both existing Core callback presentation checks passed after sharing the
  parameter documentation renderer.
  `native-love-callback-completion-core.log` SHA
  `ed4a5a49dee23c9e92984e4164f0cbe9de0d1b1b4d88d7b4037f035c2f819873`.
- The retained require resolver now supplies create-module quick fixes from
  the exact unresolved literal and its enabled diagnostic. Typed paths use
  the same confined relative module identity as analysis. Ordinary stock
  requires propose a Lua source. Five linked editor controls passed,
  including a competing source with the same module identity, a newly
  opened unsaved provider and a directory symlink outside the workspace.
  The edit requests file creation before inserting the stub and fails if
  the file already exists. Stdio LSP and read-only API and MCP agreed on
  the typed preview. The local replay applied both typed and stock
  previews, formatted, checked, built and ran the result on Lua 5.1 and
  LuaJIT. The ordinary Lua source remained byte-identical in the output.
  `native-missing-module-actions-linked-final.log` SHA
  `d3ce007c45c90add885da597d0817283ba29781d47364b9ef8fab96e09bd707d`.
  `native-missing-module-actions-proof/report.json` SHA
  `548a90eeb3c68843d0120b67c70f4b857292fa366405e1dffd61b0b148f1cb5d`.
  All 36 focused Core checks passed. The same CLI passed formatting,
  checking, building and applicable stock target syntax for all 52
  canonical projects.
  `native-missing-module-actions-core.log` SHA
  `5d5784a5c28b173040569ceb277ccd0232d0c10494e9134029e898e8400bc04a`.
  `native-missing-module-actions-canonical/report.json` SHA
  `3c2a2f2ba4f2ef6f8371ae9d5273012d9c6cfb9da20e543d1a5636dd254a2df6`.
  Workspace Clippy passed with `-D warnings`.
  `native-missing-module-actions-clippy.log` SHA
  `b1a85768428a6fd14331c8b72d5ac41059632c24e31cb805a8a5df4ec94c7225`.
- The stdio baseline reproduced an unclassified `.script` document after
  a `*.script` Lua file association was enabled. Both completion requests
  in the importing Luau source returned no fields. This gap remains open.
  `native-file-association-baseline/report.json` SHA
  `867f9a0562ced7d090eee0afea4ee5aa08311114d067d8a6253ce80ea5e6dd52`.
- Editor file associations now use the project classifier and retained
  module index. The wire records stock Lua associations with the changed
  source. A reclassification invalidates that module and its dependents.
  Six linked editor checks passed, including completion, navigation,
  typed Signal callback inference and original stock controls. Native
  replay checked zero modules for an unchanged query and qualified stock
  numeric coercion and a discarded side-effect require. Stdio editor
  queries passed before and after changing the association. A separate
  configured typed suffix passed API and MCP hover, CLI format, check
  and build, and both the emitted typed fixture and associated stock
  fixture ran under Lua 5.1 and LuaJIT. The docs build passed.
  `native-file-associations-linked-qualified.log` SHA
  `9cb65b2ac4038bf9dcff23da8d5e96ff48c748002c3678c42e28da37b37845ae`.
  `native-file-associations-proof/native.json` SHA
  `321ba729ee4e081df35b6c9b267dc542b4ea2fefaebe5db8548b6b417c7fe082`.
  `native-file-associations-proof/report.json` SHA
  `4dd057053d2889d306894a8adc441593798313c27be3e4df00c854d011c70877`.
  `native-file-associations-docs.log` SHA
  `ce56014ee8e3e0e3abb8a5df8efe680e9705cfece26ecc04308068c2c4d13207`.
  Seventeen project-model and resolver checks passed. The same CLI
  passed format, check, build and applicable stock target syntax for all
  52 canonical projects.
  `native-file-associations-core.log` SHA
  `cb9e3907180efddf98d285a326978c483a63a1164f7f20b8baa06bd03a09eddc`.
  `native-file-associations-canonical/report.json` SHA
  `d64187ec916268fa410aedfc8289261a31ab3cfc90cfe42aa52bcd7f16aa4c51`.
- A pinned-upstream feasibility probe confirmed that
  `Frontend::prepareModuleScope` can use the checked function type of a
  transitive required module. The same consumer rejected a string
  annotation when the provider returned a number and rejected a number
  annotation after an unsaved provider edit changed the result to a
  string. An unchanged request did not prepare the consumer again.
  Source-order eligibility, authored documentation and navigation,
  conflicts, writes, and stock runtime replay still need qualification
  before this can replace legacy side-effect global assistance.
  `native-global-side-effects-feasibility/report.log` SHA
  `e520e06ec650fe08afe5b09b518ab1869e48514b30920da7ac5345f7f0e66158`.
- Bare requires of checked `.tua` and `.luau` modules can now discard an
  empty result on stock Lua targets. The shared resolver qualifies the
  authored runtime edge. Consuming the same result still reports a type
  error, and a declaration-only target still reports an error. Four
  linked tests passed. Changing only the runtime edge qualification
  checked the importer without rebuilding the frontend. The warm query
  checked zero modules. API and MCP remained read-only and used the
  same checker. The formatted and emitted game ran its initialization
  modules in source order under Lua 5.1 and LuaJIT, and both spellings of
  a require shared one runtime load.
  `native-typed-side-effects-linked.log` SHA
  `a753a995224a4bcfda8d3d77c6e8fddc01d95e0c701bd246e4eb78a5c4127131`.
  `native-typed-side-effects-proof/native.json` SHA
  `b9cc8ba26c6d397bbaa86ee929e9a9b3e867fc3726e7398f318989a86351252c`.
  `native-typed-side-effects-proof/report.json` SHA
  `5f96d0fdd89f9e69ae351c62fb89d733a6518e991fa7729c2966ce8e4c95a5f4`.
- The retained Luau scope now supplies a checked function type from a
  uniquely defined global initialized by a literal top-level require.
  Cached source facts qualify the transitive paths, source order and
  competing writes. Five linked controls passed, including an unsaved
  dependency, re-exports, conflicting declarations, a consumer override
  and replacement of the stock loader cache. Hover used the authored
  provider docs and definition used the exact function name range. The
  native warm query checked zero modules. An unsaved provider edit
  changed the consumer's checked field type in API and native queries
  and dirtied the dependency closure. MCP agreed on the disk snapshot.
  The CLI formatted, checked and emitted a project that ran in stock
  Lua 5.1 and LuaJIT.
  `native-runtime-global-scope-linked-qualified.log` SHA
  `450e64e82a3709ecd72ecb6470ee34102cf144bd0cb3ba01436a7bdc38fe92bb`.
  `native-runtime-global-scope-proof/native.json` SHA
  `4849d5ae14d39e3416432370d6f87eb4bbab86213b68d7ed14d7eebc2226b45e`.
  `native-runtime-global-scope-proof/report.json` SHA
  `097cb4e290123f1bd369c4306442dea069514978bcfbd711444ae3820e9d861b`.
- A pinned native scope probe checked the imported type before a
  consumer's direct assignment and the consumer type afterward. The
  production native replay reported `boolean` before reassignment and
  `string` afterward with no diagnostics. The unchanged query checked
  zero modules.
  `native-global-side-effects-feasibility/mixed-scope.log` SHA
  `d754102afa0c4f3ae8ffeb4b28bd39c73961fb762061b5ec208e502ec759b714`.
  `native-runtime-global-mixed-proof/native.json` SHA
  `7d2500ba03dc59fddee663fef55abfb2c280660d68875ee5697ea5e870f3c96b`.
- The linked definition request now uses the checked global expression and
  the replacement function's authored range. Before the write, definition
  and hover retained the imported function and its authored docs. After
  the write, definition linked to the replacement function. Stdio LSP, API
  and MCP agreed on the before and after types. The CLI passed format,
  check and build, and both stock Lua hosts printed `true` and `override`.
  `native-runtime-global-mixed-proof/report.json` SHA
  `b625a2884a5b38c11bacbf02d41e5cc8b73667ca8eedb3fe7525229a4f2e4de6`.
  The pinned native static adapter, shared adapter and worker all built.
  `native-checked-global-navigation/native-replay.log` SHA
  `a18861762420f2154ebfdd6a09560034e75512ac62dff569f53ac26b300178e5`.
- The current CLI resolves `Types.Payload` in an authored LuaCATS body.
  A LuaJIT-only `1ULL` literal forces an analysis interface and exposes
  the missing checked namespace. The baseline recorded `TL1100` at
  the annotation. The interface dependency repair is in progress.
  `native-luacats-interface-qualified-types-baseline/report.json` SHA
  `fcaba654becd5c996db8931b0ac9372e0a3806e45982fa2b09a3ad8d21cb2dc4`.
- The serial inventory of the earlier linked runtime-global candidate
  was interrupted to prioritize the current linked verification. It
  recorded 108 passes and 28 failures before interruption. The complete
  627-fixture inventory above remains the latest complete comparison.
  `m8-runtime-global-routing-inventory.log` SHA
  `a78cab561c6e30d9c355dff19c67f0efa7c4200c4f5e44080b2d7f3474d0b30d`.
- Two asset completion fixtures now exercise adopted projects. The stdio
  replay passed metadata hover, documentation resolve, full and shortened
  replacement ranges, the empty literal, trigger completion, and exclusion
  of the generated output root. The filename-only test now places the cursor
  in the shortened string on its own assignment.
  `native-adopted-asset-completion/report.json` SHA
  `f11aa6b653ae2902a18fbdee8d2a29f37b90dcea65513fe3a3fdee44049004ec`.
  `native-adopted-asset-completion/metadata/report.json` SHA
  `064b67b38d87e8eebfaec8a35d194a6ad9238ce6a6ccc6f877f7a195e2c0257a`.
- The optimized native LuaCATS interface probe passed a checked imported
  generic type, reported an unsaved dependency's missing required field,
  checked zero modules for the unchanged cursor, and rejected an attempted
  runtime edge from the interface while retaining the accepted revision.
  `native-luacats-qualified-interface-proof/native.json` SHA
  `c6a165453ff1459a0b69f7d880a7ac4d610dee373bf24bf070f690c4164841fc`.
- The Rust-linked replay passed all 24 focused Core tests and the editor
  checks for checked imported and exported LuaCATS types. Stdio LSP, API
  and MCP returned the same authored contract. An API provider overlay
  invalidated the importer. The CLI passed format, format check, check
  and build. The emitted stock module remained byte-identical and ran
  under LuaJIT with its authored `1ULL` literal. A separate check rejected
  a declaration-only file as the target of an authored runtime require.
  The documentation build passed.
  `native-luacats-qualified-interface-proof/linked.log` SHA
  `d5c630aef71f5071036b2b4667b856994946530c0ed1cb43582a0e97cc0c2059`.
  `native-luacats-qualified-interface-proof/report.json` SHA
  `c8fadd6aef3ad98e3e39fb9b8c0a89209b7f23fa7c9b8a46860e5c8822ee6d67`.
- A missing LuaCATS interface import previously exposed the generated
  namespace and a secondary project-level error. The interface now maps
  the generated require to the authored call and reports unknown types
  with their authored namespace. The linked test checks the unresolved
  literal and the missing exported type at their original ranges. The
  same slice keeps the structural LuaCATS code usable when the internal
  Luau Cargo feature is disabled.
  `native-luacats-qualified-interface-missing/check.log` SHA
  `804922faef1a5d0643abc64d7ec110a36a6e9c4ae454f21724f9c74c68b71093`.
  `native-checked-global-navigation/focused-tests.log` SHA
  `4abd0ed9acf893b5587c8b9844663e964096b36b7ea68d5ac20968cacfa03dbc`.
  `native-luacats-qualified-interface-proof/featureless-check.log` SHA
  `510dba265f6159fce02f690412276772abb90671a068f2aa21011115c1189e0b`.
- The marker-free stock Lua ObjectPool graph timed out in the retained
  inventory candidate with both 30- and 180-second stdio request limits.
  The workspace graph route still used a legacy snapshot for that project.
  `native-stock-game-graph-baseline/probe.log` SHA
  `17ce48c64feb14c63393a8517fba3e844f2de58b67d070aa44b156030eddd925`.
- ECS, ObjectPool, Audio and Signal graph requests now share the retained
  workspace route. The linked tests passed for marker-free and adopted
  Lua-only projects with explicit stock runtime imports and an unsaved
  pool rename. Twelve stdio graph requests passed across marker-free,
  adopted Lua-only and mixed-suffix projects. The responses retain the
  checked pool item and ECS field types, access mode, audio cue and
  checked Signal payload.
  `native-stock-game-graph-qualified/partial-report.json` SHA
  `007bfbef1231778b32ab2b9f59ea8797052cc2c955854df0bca0d2da946345cb`.
- A focused stdio replay confirmed that `Pla` in a Luau type annotation
  omits the checked exported `Player` completion. The exact `Player`
  diagnostic offers the erased `index<typeof(require(...)), "Player">`
  quick fix from the same declaration module. The old type-completion
  fixtures therefore include a real parity gap. Completion needs to use
  upstream type context and the existing checked contract qualifier.
  `native-type-import-completion-baseline/report.json` SHA
  `8b312a40f00fbf56636577370d32a12c752a14ffe0a30b984203bf4e4dbe55d0`.
- The pinned upstream autocomplete probe identified authored unqualified,
  qualified, and nested type references precisely. An existing imported
  namespace already returned its type through ordinary upstream completion.
  A value expression and a quoted string produced no type context.
  `native-type-import-completion-feasibility/report.log` SHA
  `90794708e238b594aba0a5059d5a66f45a84bd77fa0559a4c4217aeea68d8a78`.
- Type completion now uses upstream type context and the same checked
  qualifier as the erased import quick fix. Candidate qualification is
  bounded and uses the retained frontend and shared module resolver. The
  linked test accepted a re-export and excluded a mismatched returned type
  and a same-prefix runtime value. It also checked CRLF edits and stale
  resolve. The stdio edit passed format, check and build. The emitted
  program ran under Lua 5.1 and LuaJIT with the declaration module absent.
  `native-editor-completion-candidate/linked-featured.log` SHA
  `b7df8fc9956d206215ce82bfddbe622c5ba5a3a7d965b9a96fc3a96179139e8e`.
  `native-type-import-completion-feasibility/erasure/report.json` SHA
  `e175d2daf4641d128ed576773e75ea70f7c51ccd54a121185bfd6d953cc64d67`.
- The isolated Linux guest became reachable after its first startup
  readiness timeout. The focused LuaCATS and graph checks use the existing
  Linux x64 image with container networking disabled. The tracked-source
  snapshot SHA is
  `6890c44896273a5f80152011ab46c12d8ac0933450daedd90b2c45d5f0025060`.
  The guest received the graph cancellation correction before its Rust
  checks. `m7/docker-host/m8-local-graph-and-luacats/graph-request-cancellation.patch`
  SHA `03573197dcacbfd3196870ba22164f527704d7ea564a9e6ab1402d115952ff4a`.
  The local guest passed the Core and LSP compile check, 24 focused Core
  tests and 12 focused LSP tests. This replay covers the graph and
  LuaCATS fixes. Final host qualification remains open.
  `m8-local-graph-and-luacats/reports/core-lsp-check.log` SHA
  `e702769025e71132e151aa12f25206217bbc7e4dd62c0df8e8885977789e750b`.
  `m8-local-graph-and-luacats/reports/linked.log` SHA
  `587080b1770bf0582ebca3954b1ebeb3a2723f419ab80ceb9110524cb8876fc0`.
- The adopted LÖVE snippet fixture passed initial completion and resolve
  with snippet support absent, disabled, and enabled. The enabled result
  included the `fill` and `line` choices and the typed rectangle arguments.
  `native-completion-metadata-fixtures/graphics-only/tri-state-report.json`
  SHA `8ee1d82b65a892d3e717690632eeb3ff1c8abe51bfa2711cfabb0d2fc96a6cf0`.
- The pinned preflight blocked a named stock library prefix such as
  `math.si` before editor completion. The diagnostic and strict rejection
  are required. Editor recovery now admits named prefixes that match an
  actual stock catalog member. It retains the target diagnostic, and
  strict requests still reject the incomplete source. The native test
  checked zero modules for a repeated warm cursor. Unsupported computed
  fields, unavailable globals, unavailable full members and user type
  functions still reject. Stdio completion resolved `sin` with the exact
  `si` replacement. After applying it, format, check and build passed and
  the result ran on Lua 5.1 and LuaJIT.
  `native-stock-member-prefix-baseline/report.json` SHA
  `c37883b48fcef248fb2a51f2d79f3e28c813a74c1f0dd00c68d01a9cbe926898`.
  `native-editor-completion-candidate/report.json` SHA
  `75dd610997ed538db5a9d96318d3de99df4e9b2c27dea6ced7a302a26ad4cbbf`.
  `native-editor-completion-candidate/stdio-report.json` SHA
  `3d63ba746b3d8a28e21483f711717868f080e771c2aecc8c8dd9fa65ca0fbd7b`.
- Four existing editor diagnostic fixtures now use adopted projects.
  Stdio and linked checks cover the closed AudioSnapshot field, the two
  conflicting Signal declarations, the unreleased pool acquisition and
  the annotation-free ECS handoff. The domain findings preserved their
  codes and authored ranges. The closed AudioSnapshot field used the
  upstream `TL1100`, which is documented. All four fixture copies passed
  Tua format and format check, and the documentation build passed.
  `native-domain-diagnostic-fixtures/report.json` SHA
  `2ee7f73ee24041a6a5ec1278a2188e2761c1574dee36413d5d8a55d14233690f`.
  `native-domain-diagnostic-fixtures/linked.log` SHA
  `f940f5207b7c8d3965bfba21ee9fd00314ed532825e0ff96b7dfcb775e917649`.
- The linked candidate with the LuaCATS diagnostic and checked global
  navigation repairs passed clean-copy formatting, type checking, build
  and applicable Lua 5.1 and LuaJIT syntax checks for all 52 canonical
  projects. The report recorded `1b2fc9d1` while the navigation change was
  still uncommitted. This is an interim compiler qualification.
  `native-checked-global-navigation/canonical-replay/report.json` SHA
  `5a3b38301293370e0fd7538c81b01501399d4c6b72f7f17e9d8be2df505ecf9f`.
- A 636-fixture editor inventory ran each fixture in isolation with a
  15-second per-case cutoff. It recorded 364 passes, 169 assertion or
  process failures and 103 timeouts. Compared with the earlier serial
  inventory, 22 prior failures and all nine new fixtures passed. Every
  prior pass that completed passed again, and 49 prior passes reached
  the cutoff. At lower concurrency with a 35-second limit, 35 of those
  49 passed and 14 reached the cutoff again. The broad editor gate remains
  open.
  `native-checked-global-navigation/isolated-lsp.jsonl` SHA
  `360eed30524f0468c8f42b5854ed082363cfc6d7fdef5bc081e8cdc2797a2ba3`.
  `native-checked-global-navigation/isolated-lsp-summary.json` SHA
  `f68f03edf75297c4a5f73a452ddb25aaa4b056524167deb028590b3712f55d2c`.
  `native-checked-global-navigation/prior-passes-retry.jsonl` SHA
  `543816aab6ffa73ab205d7babbd7ff9fe1c84959b7ba01f37dcd07b7d5936432`.
- The stdio baseline returned `Player` after `Shared.Pla`, while the
  unqualified prefix and unknown-type quick fix omitted the already
  checked namespace. The pinned upstream probe found the exact exported
  type in each scope and followed a nested namespace binding to a
  different provider. The linked completion and quick-fix controls now
  pass using that scope fact. Stdio completion selected the corresponding
  providers in both scopes, and the quick fix replaced only the unknown
  type token. Format, check and build passed after the editors' changes.
  The emitted source kept the two authored requires and both Lua hosts
  produced the expected result.
  `native-existing-type-namespace/baseline.json` SHA
  `162020a61aa14c622b8affd9ea071b0c5bc65cea04e414a01e065845364a1a51`.
  `native-existing-type-namespace/scope.log` SHA
  `53e7500d628aaf05582884fe0097bcb74e566a2e0d0da1c6d5f2c9a6e6968d01`.
  `native-existing-type-namespace/linked.log` SHA
  `68854714d9aa95be0fbef22d42f149ba4c7c847bb24ba0d97ea2dfbf4a00f02a`.
  `native-existing-type-namespace/report.json` SHA
  `d134d3fb0f0c9ab0c901cf43b4c08c2d8825f094f7f73ec9234bc07aa8f71eba`.
- The complete linked Core suite passed 2,360 active tests with one
  existing optional test ignored. Rust formatting, version and schema
  drift, strict JSON, the embedded language contract and docs passed.
  `native-existing-type-namespace/full-core.log` SHA
  `f3d54db9b2d8dd1640048a2ef2353c886046413fcf28b34c8d2efe7ce07bcd97`.
  `native-existing-type-namespace/static-checks.log` SHA
  `1978e02831c9b4d814d1e26af7fbfca50dcb803a2146ee743649851fedefb3ac`.
- Workspace Clippy passed with warnings denied. The extension suite passed
  all 331 tests, its grammar scopes and theme contrast in the local
  loopback replay. The first extension attempt could not bind loopback
  under the filesystem sandbox. Feature guide validation passed 20 guides
  against 22 feature-tour source files.
  `native-existing-type-namespace/clippy.log` SHA
  `7d4f6cae75b02a0ae6fbaa52481886a4a1ba5ab5f24a64d7d7bd28f6e4aef072`.
  `native-existing-type-namespace/extension-loopback.log` SHA
  `113736ebc169eb43d274678b2d4355f900650bf403e3b1b100faed61bb94f4d4`.
- Five editor fixtures now exercise the adopted identifier, initial
  diagnostic, incremental edit, save and diagnostic-clear routes. The
  adopted test harness drains each published version, and the real
  stdio replay waited for each publication before applying the next
  edit. The original tokens, type severity and clean revision were
  preserved in both push and pull modes. The source copies passed format
  and format check.
  `native-ordinary-diagnostic-fixtures/push.json` SHA
  `b602f3dfce5a8071cce494ce0cab73780ccede5dbf96446b6dfb2472e1df9c47`.
  `native-ordinary-diagnostic-fixtures/operations.json` SHA
  `cd5b417a2187c3db121525191618fc75bfda88491d6b25ed01d395f426e210ce`.
  `native-ordinary-diagnostic-fixtures/linked-replay.log` SHA
  `23a534dfa0f5537cc05eaf5175263abf363c010bef05a0db9cdf851e409b53f7`.
- Three previously timeboxed editor fixtures now open isolated loose Luau
  files and exercise the current query and diagnostics paths. The nine-test
  linked recovery suite passed. A real stdio session preserved diagnostics,
  completion, hover and signature help across 20 malformed sources.
  A separate 20-case batched input replay returned every requested response
  and exited on EOF. The broader scheduler fixture audit remains open.
  `native-loose-recovery-replay/linked.log` SHA
  `adb9053cc024db9de8fa0fba3621a77a8fd76accc6e274aa8fc63ef90c030743`.
  `native-loose-recovery-replay/report.json` SHA
  `0d4c9ed6280d0a78b8feb0dbdf08bcab354f91db35644ca3df0a9242ad449889`.
  `native-loose-recovery-replay/batch-eof.json` SHA
  `16dfa2f438c65ac46a67d85bbd673d408372894f3ae949123205d51c0f3c364b`.
- The complete CLI library suite exposed a transport error when an
  unrelated file was queried while an imported stock Lua file was
  syntactically invalid. The native delta had kept a runtime flag for
  an edge whose target was excluded from upstream analysis. Native
  runtime qualification now uses the admitted edge. The project resolver
  continues to own the source error and importer locations. The local
  CLI library replay passed 126 active tests, including the Lua overlay
  and shader controls, with two existing optional tests ignored. The
  stdio LSP, API and MCP replay returned the source error, importer
  warning and clean independent module. After recovery, the formatted
  project checked and built, and the unchanged stock module ran under
  Lua 5.1 and LuaJIT.
  `native-existing-type-namespace/cli-tests.log` SHA
  `a9a8b76e6f7106c77fba0178640b9dbda5dd9ba72a66e943c590c89bef927e34`.
  `native-rejected-runtime-edge/report.json` SHA
  `a619d8bbe975c4c528f97b01dd83394037c02d57f0114e522a85170662d01380`.
- A further full CLI replay passed 282 integration tests across all 27
  integration targets, including the 200-case main CLI workflow suite.
  Two shader subprocess fixtures timed out in the library target. Both
  passed the separate serial replay of that same binary. The library
  also has the earlier complete passing result above.
  `native-rejected-runtime-edge/cli-tests-replay.log` SHA
  `0268a8616c345db7e76cb045f1f0e99b33f5bcae6affb47874e35060ea9bf8c8`.
  `native-rejected-runtime-edge/shader-library-replay.log` SHA
  `d2e37521b9850700af104126ca0245062d6813f984c69be5886be3fc860bd3ea`.
- The current compiler passed all 43 offline model reference tasks and
  their 43 mutation controls. These use the embedded language contract
  and no model service.
  `native-existing-type-namespace/llm-reference.json` SHA
  `b25b60570c3e6517a49b35a0b167c1f8bba4d3643ee9f132ebd83e4ecf92146f`.
  `native-existing-type-namespace/llm-mutants.json` SHA
  `5c8acb1940cfa125ea756514dba1f286eaa17b6585870f07cf6d99748d96392b`.
- The adopted value-completion baseline omits `makePlayer` when the
  author types an unqualified `make` prefix, including a document that
  already requires the provider. `Factory.make` returned the checked
  export through ordinary native completion. Runtime value auto-import
  and reuse of an existing value namespace still need parity evidence
  before retiring the old value-import adapter. Candidate discovery must
  stay bounded, and emitted imports must use the shared runtime resolver.
  `native-value-import-baseline/report.json` SHA
  `e00a25112e8b9152897238b2185c849fdafc06544e543d0f17add2f244a4fb10`.
- Three original exported-type completion and quick-fix fixtures now
  exercise standard Luau declaration contracts. The linked run passed
  exact edits, completion labels, re-exports and resolve with the current
  adopted route. All eight fixture source copies already matched Tua's
  formatter and passed the second format check.
  `native-adopted-type-import-fixtures/linked.log` SHA
  `2d5d7ce3ddbcb361e3e40d04ea5a08cdc1447f376848aa0e546341a855de3f16`.
  `native-adopted-type-import-fixtures/format.json` SHA
  `3561e0bea25ab4ead0000941e2f61c6a0b011e47017ea718cb87ae74920a90b1`.
- Seven scheduler fixtures that previously reached the longer cutoff
  passed with isolated adopted projects. The controls cover cancellation
  across both inline request protocols, document revision changes,
  bounded queues, panic recovery, result delivery with a saturated event
  queue, the priority cutoff and completion during a large inlay batch.
  The UTF-16 fixture also passed. Its separate stdio replay checked exact
  hover, definition, rename and semantic-token positions after ASCII,
  Japanese text and non-BMP emoji in CRLF sources. Three earlier passing
  fixtures still need follow-up on the reported timeouts.
  `native-scheduler-and-unicode/linked.log` SHA
  `a698a8b33c648b28ec569eb11eeab690fdd46d057e3cb6f66d61a3bbced1f176`.
  `native-utf16-replay/report.json` SHA
  `7df2aa584ccc6f1696b718e4da2b53843a53cf0d67164ac450f78139bc264fc2`.
- The final three prior-pass timeouts passed in isolated adopted-project
  fixtures. Those controls cover the CodeLens lane, stale diagnostic work
  discarded after `didChange`, and interactive capacity during a queued
  inlay burst. All 49 cases that had passed the earlier inventory and
  timed out in the short replay have separate passing evidence now.
  The remaining failed fixtures still need reconciliation.
  `native-scheduler-followup/linked.log` SHA
  `e63d3dc774b89a38b1bdbd418103dd49c674cd0475b8f56d8a30bdffd4abd8a8`.
- The pinned native value-import probe distinguished an authored
  unqualified expression from a type position, verified the exact
  checked function behind a renamed export and excluded the private
  function. A provider edit removed the old checked export and
  invalidated the strict consumer.
  `native-value-import-baseline/value-context-strict.log` SHA
  `767440b085e0e5cd30214dcccbe8df2d67db1bb14d298af69f62f98c9d87bc88`.
- The native completion query now reuses the exact visible local that
  owns a resolved runtime require. It intersects the checked provider's
  exports with the local's checked readable type and invalidates cached
  AST identities when Luau checks a changed source. The native replay
  passed shadowed, reassigned and narrowed aliases, provider overlays
  and a warm request with zero checked modules. Four linked editor
  fixtures passed, including completion resolve and the existing
  erased-import quick-fix and completion controls. Stdio replay passed
  exact completion edits and resolve, then formatted, checked and built
  the edited project. Emission kept one authored require and printed
  `Ada` under both Lua 5.1 and LuaJIT. Docs built cleanly.
  `native-checked-value-namespace/native-cases.json` SHA
  `3020c30bca62b43ce16bd81279c8974216cb5ab61d55ca5509dce48dd9096b7a`.
  `native-checked-value-namespace/linked.log` SHA
  `d491e11216b3ef61ddd43622f08a16dae4574a9e9699c85ddb7583d1e4dd5057`.
  `native-checked-value-namespace/report.json` SHA
  `aa923ede8b14ee32c3da4ccc8e7a11418713428df41ec1098b460f7466625650`.
- The shared resolver now selects bounded candidates for new runtime value
  imports. The existing cached upstream AST scan records names in
  returned table literals and directly authored local export tables.
  The retained frontend checks the actual readable export and its type.
  It checked only requested candidate modules in the native replay,
  checked zero modules on repetition and refreshed the edited provider
  alone. The actual function documentation followed its checked
  declaration even when the export had a different name. The existing
  native erased-type contract replay also passed on the same binary.
  `native-new-value-import/native-cases.json` SHA
  `f0c9ebe0c8f29421b14ece116d5d09ce6824c7a9cf9c0b17217559a2425a2386`.
  `native-new-value-import/erased-import-abi.json` SHA
  `ac05d49c4a2dc55321831c5afc04f09dd60fc866a6ebda217008aafeef7b4d67`.
- The linked run passed eight editor fixtures and one Core fixture.
  Actual stdio completion passed alias collision, exact CRLF edits,
  require order, private exports, cyclic candidate exclusion, short and
  type-position prefixes, and unsaved provider rename controls. The
  edited project passed format, format check, check and build. The
  emitted program ran both authored startup calls in order and then
  printed `Ada` and `true` under stock Lua 5.1 and LuaJIT.
  `native-new-value-import/linked.log` SHA
  `8641bd436418aa503f2c842e72beb2b70aba1e53fdcaf26a5450e1aeb898c57a`.
  `native-new-value-import/report.json` SHA
  `0fdfa35d84f2d45d5e6829d90f8899b21017a38a197edb18a1fee8c7c88c635c`.
- The next stdio baseline confirms that adopted projects report duplicate
  keys and self-assignments and offer suppression, but omit the original
  targeted fixes. Fix All currently prefixes unused locals. Qualify the
  duplicate key and self-assignment edits with the authored upstream
  AST and active diagnostic policy before retiring the corresponding
  legacy actions.
  `native-checked-lint-actions/baseline.json` SHA
  `de1a3456baa16892b8a516dc9e1f873afeb988bd0893fb71378dbb8ba0f61af3`.
- The duplicate record key fix now uses Luau's table-literal diagnostic
  and the recorded key's AST location. It finds a free suffix in the same
  table and stays out of Fix All. The local self-assignment fix uses the
  same authored binding identity as the lint. It removes the complete
  isolated statement, including its line ending, and participates in
  Fix All. Explicit diagnostic options work with standard rules
  disabled. The native replay passed exact CRLF ranges, disabled policy
  and warm checks. The existing native code-action suite passed again.
  The linked editor passed eight focused fixtures and all 62 cases in
  the adopted Luau editor suite. The stdio replay verified that the edits
  clear the diagnostics, preserve excluded statements and respect source
  suppression. The edited project passed format, format check, check and
  build. Lua 5.1 and LuaJIT printed `10 30 20` for the three table fields.
  `native-checked-lint-actions/native-cases.json` SHA
  `5da85b3aa082396ea3545391047b41d20f0a511406280fd3155f77113b205fae`.
  `native-checked-lint-actions/previous-native-actions.json` SHA
  `d0f64a87294dd04b879f8b96f1e9cc4a580cca94af9db15f4976efa3fd06f3e8`.
  `native-checked-lint-actions/adopted-editor.log` SHA
  `01ec2f861fbdc0167229c5ec3146787f0dc155939bd911db7922d7cde326f4db`.
  `native-checked-lint-actions/linked.log` SHA
  `710fecbe63aab2ea5d4fe91db5bfc207e0a32081e62e0d32813c3e6a4491ad70`.
  `native-checked-lint-actions/report.json` SHA
  `0186bab469aa3d217d3ddeec58865f2ad3dfb19705d8f6a96252f0bb62a8d3f0`.
- Seven original file-move fixtures now exercise adopted projects.
  Previously the shared resolver rejected a move away from an ambiguous
  runtime key. A move can now resolve an ambiguity among authored
  runtime files when the proposed target uniquely names the same
  moved file. Only qualified requires in the batch receive edits.
  New collisions and changes to declaration/runtime pairing still
  report errors. The linked run passed all eleven editor move fixtures
  and the Core asset edit fixture. The stdio replay covered seven cases,
  including the project separator setting, workspace isolation, and
  exclusions for ignored and dynamic inputs. Applying the edits and
  moves passed formatting, checking and builds for five projects,
  including the copied sprite. Both stock interpreters ran each of
  the four Lua module cases.
  `native-file-rename-fixtures/linked.log` SHA
  `7e43d7fe76dc75d6baa48035b254b9069e9ef54e1616bf3e20938925ea6bd`.
  `native-file-rename-fixtures/baseline.json` SHA
  `98376b3de88ab11be67998c5b1f6ae84a1ff65ae02b75db16d99c33c3c080788`.
  `native-file-rename-fixtures/report.json` SHA
  `8376fb513fc2ab16244db760417daa8c182c4411ab707eb3861baab1e8d7f123`.
- The workspace configuration baseline confirms unused-local overrides,
  default lint disabling, inline ignore disabling, null inheritance and
  JIT guidance activate in the retained editor. The ECS override still
  leaves the built-in ECS schema diagnostic active in adopted workspaces.
  Match the existing on-disk ECS setting by applying the editor value
  before generating host definitions and selecting domain extensions.
  `native-workspace-configuration/probe.json` SHA
  `41ea728413ef1d1f5e8067a6629413cc0d6cac9002a2599ba6336af1c15dc9ae`.
- The adopted project model now applies the editor's ECS setting before
  preparing the upstream environment. The same open file reports the
  component schema mismatch with ECS enabled, loses the built-in and
  its schema diagnostic when disabled, and recovers the original check
  when enabled again. The explicit project ECS replacement still has
  checked member types. The eight linked workspace and regression
  fixtures passed, as did the stdio configuration replay. The explicit
  replacement project passed format, format check, check and build.
  It bundled no ECS runtime and printed `42` under Lua 5.1 and LuaJIT.
  `native-workspace-configuration/linked-final.log` SHA
  `9954eb92723ae61706ebf779a4d0285ed68edec11a0faa0021590677e9fc985c`.
  `native-workspace-configuration/report.json` SHA
  `ccedbb76e6efe7186b26ee54a350f024a062edf38ddf97dced432d849529f0fe`.
- The optional-lint stdio baseline retained upstream arithmetic and
  record-write errors and reported two assignment warnings after an
  editor override. Local declaration and assignment warnings both
  used `TL4027`. Opted-in complexity, literal-zero division, failed
  swap and mixed-table diagnostics were absent. Qualify the source-only
  rules on the cached upstream AST and keep the existing upstream types.
  `native-optional-lint-parity/probe.json` SHA
  `f4716415b886c19017b81a519591067efcdb972624df320661b5cf6bf4000b8c`.
- Optional complexity, literal-zero division, failed swap and mixed-table
  diagnostics now derive from the retained preflight AST of changed
  authored modules. The actual native replay passed the disabled,
  enabled, exact range, single-module edit, warm zero-check and explicit
  per-file limit controls. Three linked editor fixtures passed. The same
  four diagnostic IDs appeared through CLI, stdio LSP, API and MCP.
  Format, format check and build passed. Both stock interpreters printed
  `true 2 2 10` for the fixture.
  `native-optional-lint-parity/native-cases.json` SHA
  `8921202b79eada4d531504d4ee659e31dadee3b63fa1aa1c4b887d3d961f2730`.
  `native-optional-lint-parity/linked.log` SHA
  `4a9e1caa5976661d2a5ff28912ef8a5b85c06148f36271755301fd869ff576b8`.
  `native-optional-lint-parity/report.json` SHA
  `6c7c8a91b09b02e4993e9b8fde071c68be1a3c7edb0b5ea3144a4648aa365363`.
  Continue with independent local declaration and assignment warning
  selection and the remaining editor fixture inventory.
- Assignment arity now preserves `TL4027` for assignments and
  `TL4028` for local declarations. Both use the pinned Luau warning,
  classified by its exact AST span. The two options work independently.
  The native replay kept unchanged sources validated and reported zero
  checked modules on a warm repeat. Four focused editor tests passed.
  CLI, LSP, API and MCP agreed on both codes, and the LSP control verified
  Luau's warning suppression. The formatted source checked, built and
  printed `2 nil 4 5` using Lua 5.1 and LuaJIT.
  `native-assignment-lint-parity/native-cases.json` SHA
  `1e07c34b3cc25900c35fe783c7e6a885edc454488f0fbbce55031794db973bc2`.
  `native-assignment-lint-parity/linked.log` SHA
  `f1abb32cf685e9e9b1fce99d1b029c030bd71d31a218717b086c340d91d1d482`.
  `native-assignment-lint-parity/report.json` SHA
  `3e76c31a2b5a3d8789129cc676da96a0c68bd851b0bccba70c97939f2c894b38`.
  Two superseded debug CLI copies for the value-import replays were
  removed to reclaim 314 MiB for native builds. Their commits, native
  archives and recorded test results are available for reproduction.
- The independently selected uncalled-local-function lint now checks
  lexical binding use against the types Luau inferred at each module
  return. The native replay covered direct, nested and assigned
  exports, different return shapes, a directly invoked local and a
  private callback. It reported no checked or validated modules on the
  warm repeats. A rejected return withheld the warning, while an
  unrelated type error preserved it. Four linked editor tests and the
  docs build passed. CLI, LSP, API and MCP all reported only the private
  callback. The fixture passed formatting, checking and building, and
  Lua 5.1 and LuaJIT called all three exported functions.
  `native-uncalled-function-lint/native-cases.json` SHA
  `e71c94481b75c14f813318f1926da0ddcee0f821ffcdb154c48127bca21f190a`.
  `native-uncalled-function-lint/native-export-errors.json` SHA
  `473af285cb44912c1af2b5ee2b91e3d947a291db4ef9812de77368212eee20d1`.
  `native-uncalled-function-lint/linked-final.log` SHA
  `a50cd7ff1b590855358d51bc87cd27d3a1db8fe4ff8a72049177feaf9cf9f1c2`.
  `native-uncalled-function-lint/report.json` SHA
  `3a94f4d0b2cffb2ffa41ef6d8bdac21c40cec2e5e77bd8429462a56634b337d4`.
- Unused assignment warnings now follow bindings on Luau's parsed
  source. The six baseline warnings include dead initial values,
  overwritten parameters and reassignments, and a final write. The
  controls covered conditional reads, captured locals, a loop transfer
  and parallel assignments. The native replay kept warm checks at zero,
  validated only the edited module, and verified the shared warning
  limit. Four focused editor tests and all 70 adopted editor cases
  passed. CLI, LSP, API and MCP returned the same six warnings, and the
  editor honored the exact inline ignore. The fixture passed formatting,
  checking and building. Both stock interpreters produced the expected
  prints and preserved the parallel assignment's indexed write. The docs
  build passed. A superseded debug CLI from the uncalled-lint experiment
  was removed to reclaim 157 MiB. The qualified CLI and reports remain
  available.
  `native-unused-assignments/native-cases.json` SHA
  `6676b194ec8ac6915823ade96274a47620cdba614287a9b8c2ef5a040f550611`.
  `native-unused-assignments/native-limit.json` SHA
  `5e5f334aaa02d5b90e0d9164860d8e7fcdd4616fe1ca8b689428835e5887bd53`.
  `native-unused-assignments/linked.log` SHA
  `ba491b85032f1f2000653a7002ed07b9090c51772471c62c5a44e584502d46bb`.
  `native-unused-assignments/adopted-editor.log` SHA
  `57d056676e08f1bae24153718f526f8b7e8cdb7437774a9686b1e3226ef9f565`.
  `native-unused-assignments/report.json` SHA
  `2dde442105a42ae5456c2e0c55f95fc692b58ebfa0ed02b3e136682e462524a7`.
- Seven original workspace fixtures now use adopted source. The mixed
  suffix contract checks keep same-named types independent, with exact
  definition ranges in each root. The stdio replay verified diagnostic
  clearing and recovery on root removal and re-addition in push and
  pull modes. Configured output assets resolved, watched creation and
  deletion updated diagnostics and completions, and an ordinary edit
  reused the warmed asset index. The asset project passed formatting,
  checking and building. Installed stock LÖVE loaded the 902 × 902
  image from the configured output directory. The lint configuration
  fixture preserved eight optional warnings while Luau reported the
  arithmetic and closed-record errors at the same ranges and severity
  before and after changing settings. The docs build passed.
  `native-workspace-ownership/linked.log` SHA
  `500873ef61efd8f6f8a39cbbf24eb8a538ff5013c007f73e0409d44f72b5927e`.
  `native-workspace-ownership/disk-refresh.json` SHA
  `b8faabd7c82985506c9b3bff5979d4335f5ca8b6fdf3499623d35af1d4640044`.
  `native-watched-assets/baseline.json` SHA
  `787e32b0476cd8d61068d1e6ac45be2cfef4ef667437639505941b46a54825d2`.
  `native-watched-assets/stock-love.log` SHA
  `7c0187545c30e6c637b914849e1cb7b689d8ec7b926de2bbba6c7c2dea66f786`.
  `native-unused-assignments/legacy-settings-adopted-native.json` SHA
  `c550e4a8b8ae6dd3f005f7c01e494d7fef67b37b841f924923df98ab4620daf4`.
- The stock `assert` binding preserves the forwarded argument pack
  and uses Luau's truthiness refinement for its first result. The
  native controls verified resolved aliases, typed table members,
  missing arguments and lexical shadowing. The protected-call replay,
  four linked editor tests and 83 adopted editor tests passed. The
  two stock targets agreed through CLI, LSP, API and MCP. Both stock
  interpreters produced the expected seven values. The asset fixture
  also passed format, check, build and stock LÖVE with the original
  `assert(io.open(...))` idiom. The explicitly generic pack forwarding
  control still needs investigation. The pinned checker also lost
  call-site precision for the direct generic identity function in
  that control.
  `native-stock-assert/native-cases.json` SHA
  `8ac1c60ae894f633d514ba94566114730fef0d4098c7b6be7082a0bd9545e8c4`.
  `native-stock-assert/linked.log` SHA
  `351a9870aef78572586c0f3fdad80d1ca271fa4684f73ca32bfd34756419e406`.
  `native-stock-assert/adopted-editor.log` SHA
  `77199321d0f1645b33e2216c91b2c50fc98e3795f7312db2ad248a3c041288c5`.
  `native-stock-assert/report.json` SHA
  `b6298b352cde6f8d6f1b16c9f310d2410a0866e817fa3c982522f422a35b0026`.
  `native-stock-assert/stock-love.log` SHA
  `7c0187545c30e6c637b914849e1cb7b689d8ec7b926de2bbba6c7c2dea66f786`.
  `native-stock-assert/upstream-generic-control.json` SHA
  `e67826e9096917aaa88bbfff7a760faa48d757333e5683fc5b32b661c6520c87`.
- Six more workspace fixtures now use adopted source. Exact declaration
  fields and their completions survive typed and plain Lua forwarding,
  an unsaved facade edit with unchanged dependencies, and same-named
  local contracts. Reversing the workspace root order preserved
  same-named runtime modules and distinct generic alias types. The
  linked replay passed seven cases and covered both declaration
  suffixes. Stdio LSP returned the original field ranges and kept the
  unsaved facade edit separate from disk. The fixtures formatted, checked and
  built. Lua 5.1 and LuaJIT ran the forwarded and local project
  controls. The plain Lua facade files were byte-identical, and the
  declaration modules and their type-only requires did not emit.
  `native-declaration-facades/linked-final.log` SHA
  `c08aae3bc9ea1ae44610d50fafc0c4e1186fe85d82d7900a98d69ed76df4fe2a`.
  `native-declaration-facades/baseline.json` SHA
  `1ef753131e0744417a36b286440661e87b25cdf3d708fbe3064b875c01a2cbcc`.
  `native-declaration-facades/overlay.json` SHA
  `c56e021c736ae56a94ce70ad25521ce8fa64c92f8c8aa3bc69972843d15755f2`.
  `native-declaration-facades/workspace-isolation.json` SHA
  `8e1998dbea4dc7affce6d398bd506dba2ca17bed756ef226eb2a252a62725388`.
- The frozen baseline accepted recursive LuaCATS configuration sequences
  that the pinned Luau build rejected. The new digest-checked
  `upstream-54a2ea0-sequence-literal-context.patch` selects the sole array
  alternative for a numeric literal when each record alternative has a
  required named field. Luau checks the elements against that alternative.
  The positive controls include recursive sequences, a choice of two array
  types, and a tagged record. The negatives include an invalid element
  field and a sequence that matches neither array alternative.
- Constructor completion now reads the checked record variants, including
  their exact field types, narrows proposals after an authored tag, and
  replaces the precise authored key prefix. Ordinary union member reads
  retain their existing common properties. The final replay also passed
  the State Machine callback snippet fixture. Four focused and 83 adopted
  editor tests passed. The native completion repeats checked and validated
  zero modules. LSP, API and MCP returned the same configurable fields.
  Both completed fixtures formatted, checked, built and ran on Lua 5.1 and
  LuaJIT, including the original nested recursive array form. The docs
  build passed, and the local notice stage recorded the new patch digest.
  Five superseded debug CLI copies were removed to reclaim about 787 MiB.
  Their source commits and verification reports remain available.
  `native-configured-type-libraries/sequence-qualified/native-cases.json` SHA
  `c5ebd66a6da1109debd0367bcfc28a7cafd0c3285a76755b47c190bb0124843a`.
  `native-configured-type-libraries/sequence-native/type-controls.json` SHA
  `a0cc4b07cf54d0a27248b2449b7e530fe407bc0b857356e1982fc4bea7bf2573`.
  `native-configured-type-libraries/sequence-qualified/linked.log` SHA
  `2dd97dcb42b7cf54daff66272b0be5c870245090bb3d8a5cf2376ad8dbc727ea`.
  `native-configured-type-libraries/sequence-qualified/adopted-editor.log` SHA
  `c1429db254031bc2a220a951cbe8476c988f53f6490ea6dd7d0e3df9c20466cb`.
  `native-configured-type-libraries/report.json` SHA
  `695af7e83bc6165cbf0d94194145a1eddc766218aefad99bdd8512fdb9040781`.
  `native-configured-type-libraries/sequence-native/notices/third-party/luau/components.json` SHA
  `40de620cb908e0a3cafe45303fd8812fb650be98c10ba08b4592a015633fcbf5`.
- The generic pack control reproduced Tua's result in the pinned
  upstream command with Tua's analysis flags. Of 62 flags tested in
  isolation, `LuauUnifier2HandleMismatchedPacks` restored the call-site
  types. The native prototype also restored the five exact results from
  the cross-module identity and assertion calls. Qualify this upstream
  setting in the retained frontend next.
  `native-upstream-pack-inference/native-cross-module-prototype.json` SHA
  `8dce9cb8f6fb9b4139f87f8730ad6de1ff86b27c187f947ef79b22dfcd78d9c1`.
- The linked frontend now enables that existing flag on the pinned Luau
  revision. Mixed `.tua` and `.luau` calls infer `number, string, boolean`
  through generic identity and `number, string` through generic assertion
  forwarding. The negative edit requires `number` from the inferred
  `string` and the checker rejects it. Native repetition checked and
  validated zero modules. Only the edited module was checked and
  validated for the negative. Three focused editor tests, all 84 adopted
  editor tests, and the native protected-call replay passed.
  `native-upstream-pack-inference/native-final.json` SHA
  `96063a74e263f779b381c28c7f83ee931a818f1b2601d45c1eaf775b4f9bfa57`.
  `native-upstream-pack-inference/linked.log` SHA
  `aeed64fce9e00e3235c597a5d381f1541af9a22e3b7c45a08c60bdeae6e0aa8f`.
  `native-upstream-pack-inference/adopted-editor.log` SHA
  `fa970654fc939d152572f23bbc0ad11f3695ecfaba83bd945370c0b68fd291b3`.
- The corpus replay after precise stock `assert` inference stopped first
  on a local disk write error. Removing six superseded reproducible debug
  executable copies reclaimed about 944 MiB while keeping the pinned
  artifacts and their reports. The full retry qualified 50 of 52
  projects. `authored-level` and `scene3d-relay-room` failed `tua check` in
  functions that returned the full assertion pack where a single result
  is expected. A corrected corpus replay remains pending.
- The corrected build keeps `level:path` and Relay Room's fallback at a
  single result and preserves their error behavior. The same Authored
  Level project regenerated a previously cached path facade using the
  existing generator source key. The focused path test passed with both
  Lua 5.1 and LuaJIT and checks result arity, unknown-name failure and
  path sampling. The examples formatted, checked with warnings denied,
  built and ran their behavioral checks on both interpreters. Stock
  macOS LÖVE 11.5 passed all 2,400 frames of the Relay Room replay, with
  camera orbit, alarm/reset, stealth/extraction and the next dungeon.
- All 52 tracked canonical projects passed the corrected corpus replay
  with 971 emitted Lua files and stock target syntax validation. Stdio
  LSP, API and MCP each returned the five exact generic pack types. The
  emitted mixed-suffix control ran unchanged on both stock interpreters.
  This is a debug build of the in-progress migration with the tested
  generator and example changes present before their commit. The exact
  post-retirement release matrix remains open.
  `native-upstream-pack-inference/canonical/report.json` SHA
  `b5fbbcc5c331db0206cf851d3059706022aa127f01ede0a10641309b49e2905b`.
  `native-upstream-pack-inference/authored-level-cache.json` SHA
  `fdd76a768c9359ebab5b0bcb6014805cee705849a2a0972b21f98d03cf9f8ebc`.
  `native-upstream-pack-inference/relay-love-replay/provenance.json` SHA
  `f10ce3e47ac03511c79ba97674497cf53a3e8a3bc529a46a8def37521849e26f`.
  `native-upstream-pack-inference/lsp-pack.json` SHA
  `7df8d6f10a473af7322fa1cdc89569564416eacacdec8fd04d0e1fe672abe842`.
- Six workspace fixtures now use adopted `.tua` and `.luau` sources. A
  watched dependency creates, clears and restores diagnostics with the
  consumer overlay still in effect. Changing diagnostics settings triggers
  pull refresh. An ignored open module now receives a successful empty
  report and disappears from require completion. Removing the setting
  restores both. The retained frontend resolves imported record fields
  from a nested project opened through the outer workspace. Recursive
  generic aliases with the same arguments retain checked, symbolic types
  in hover and completion. The previous language accepted recursion with
  changing arguments. Standard Luau rejects that form and the editor
  reports the exact error and recovers on correction. Six focused and
  84 adopted editor cases passed. Stdio confirmed ignored-path changes and
  nested record navigation. The fixture formatted, checked and built, and
  both stock interpreters printed `42`.
  `native-upstream-pack-inference/workspace-qualification-retry.log` SHA
  `9b8212abfe72f0893b7b4ea26fe567de1f0f7b6f69a42a55b5ff0441660f02ad`.
  `native-adopted-workspace-refresh/adopted-editor.log` SHA
  `3f86088929f55a17cc6881b5dac297d1bc553875aafd07802b2e62feba615315`.
  `native-adopted-workspace-refresh/stdio-project-refresh.json` SHA
  `c99384dc9d21d02c9573452294c8894e7c7ca5f291b73d46dc341efb233a67b3`.
- The distinct imported generic record control found a cross-module
  declaration provenance error. Its checked `number` field carried the
  authored range and the consumer module name. The pinned solver sets the
  instantiated table's location and module to the use site and preserves
  each property location. Qualify retaining the cross-module declaration
  origin in the existing upstream solver before closing this editor gate.
  `native-generic-alias-origins/baseline.json` SHA
  `89cec216f8587c47507d585f9720a6b5fb9782a88e13189ad0460b5b6e90feb8`.
- The production `upstream-54a2ea0-generic-alias-definition-origin.patch`
  preserves the foreign table's upstream declaration module and range
  during generic instantiation. Its verified input is the qualified
  contextual solver. Existing local instantiation and type substitution
  are unchanged. Native replay now resolves the exact `value` key in
  `src/schema.luau` and verifies its `number` type. Repeating the request
  checked and validated zero modules. Two separate editor consumers see
  `number` and `string`, navigate to the same declaration and produce
  precisely three reference locations, excluding an unrelated same-named
  field. Four focused and 85 adopted editor tests passed. A second native
  build did no work. The docs build passed and the local notice stage
  includes the verified patch digest.
  `native-generic-alias-origins/native-qualified.json` SHA
  `bd03cf79b3e787b5423e2384e9a546fc2396cd7ef267c8aa6757481b6a07c549`.
  `native-generic-alias-origins/linked.log` SHA
  `c2dcf6aac51dd1769655dec87bd6e1ce226e2994d902e056735251a8a2b2938a`.
  `native-generic-alias-origins/adopted-editor.log` SHA
  `c15972994d67e4c11b140918d79f1f4369679dd8252fecebc57c9b1c20e3cc8c`.
  `native-generic-alias-origins/notices/third-party/luau/components.json` SHA
  `bceb69109ef4930e2ffe82d0488dd10f5015c96fb88fcd9954e97f80ce3e055b`.
- The linked CLI replay corroborated generic record provenance across
  stdio LSP, API and MCP. Both stock interpreters printed `42` from the
  formatted, checked and emitted source.
  `native-generic-alias-origins/stdio-and-runtime.json` SHA
  `d7eae2c4994ba0db43ede9e5c5e45d684de25e13ea551be5191fcb61252faa30`.
- An unmarked workspace containing stock Lua and fenced typed source
  previously queued a work item for the TOML document when opened. Stdio
  recorded one failed warm input and a legacy snapshot after zero eligible
  source files were discovered. The scheduler now requires an eligible
  indexed source before queueing the individual warm job or idle snapshot.
  The linked controls kept native stock Lua hover and `TL3001` for the
  unconverted file, including a live config edit. Stdio reports zero
  queued or failed jobs, zero old parser activity and no snapshot after
  opening the same files. The superseded workspace-refresh debug CLI
  copy was removed to recover about 157 MiB. Its source commit and reports
  remain available.
  `native-legacy-idle-warm-retirement/baseline-open.json` SHA
  `57a1ed16cbeba23917cd47cf76693034d7632dca3b2da302b6b952b350ccb9a3`.
  `native-legacy-idle-warm-retirement/fixed-open.json` SHA
  `5dccb268d898c3e0628608aa40570704c75a8776bdfdf7c050b7d27e6a29c7c1`.
  `native-legacy-idle-warm-retirement/linked.log` SHA
  `5ec50af264f1fd00bf69136245ffda57bf903e2a4e821ff6c650c2c96bdadc3e`.
- Two more workspace fixtures now exercise the retained frontend. A
  watched provider edit and unsaved consumer edit preserve hover,
  completion and resolve, signatures, definition, links, highlights,
  symbols, references, rename, inlay hints and semantic tokens. The mixed
  factory and service fixture keeps the fresh inferred Agent members and
  their exact origins while its provider has a syntax error. Restoring the
  original overlay removes the diagnostic and restores the original
  members. Stdio reproduces the same recovery without changing disk.
  Both valid source revisions formatted, checked and built. Lua 5.1 and
  LuaJIT printed `98` from the initial state and `49` after the member
  change. The two linked fixtures and all 85 adopted editor cases passed.
  The subsequent debug CLI corpus replay passed all 52 tracked projects
  and the 971 stock-target Lua files.
  `native-malformed-provider/linked.log` SHA
  `8aa660b0638b273faf5b7090e1ac31b4e402ed8fc0c9e0386ba86bd039a2c5b0`.
  `native-malformed-provider/qualified.json` SHA
  `b35b413207adc9859dd0abd5bb152eacc540aed18565a3640da6f61f84ea7303`.
  `native-generic-alias-origins/canonical/report.json` SHA
  `10cdbfe4828402e25e358713059dead9d2b6502041dd209a214b05041a55684c`.
- Three legacy hover fixtures now exercise adopted cross-module ECS and
  Signal inference without annotations. An exported world, entity and
  component retain the numeric fields and checked nullable `get` result.
  The imported Signal listener receives `Vec2` from a separate emitter
  module, sees `x: number`, and reports an invalid field in the callback.
  The linked tests and stdio LSP, API and MCP returned the same types.
  Both fixture projects formatted, checked and built. Lua 5.1 and LuaJIT
  observed the expected component and event payload values.
  `native-domain-hover-replay/transports-and-runtime.json` SHA
  `6679cb5b4bd8acd5fc94fb81d63ab075751e330239d8cf4d46649c1acd87fd32`.
  `native-model-editor-qualification/linked-retry.log` SHA
  `7d5361de80ef21d2885513351c658c18092d2bad169f558ecf2d1e0a12c2d647`.
- Four offline model editor fixtures now exercise standalone `.luau`
  documents. The same Core context and detached upstream candidate
  validation used for adopted projects serves the standalone VFS. The
  editor revision invalidates candidates after either a buffer edit or a
  `.luaurc` overlay change. Stdio verified local and function scopes,
  acceptance of a ten-statement body, exact UTF-16 positions, rejection of
  a type mismatch and an adjacent file outside the standalone VFS, and
  validation without modifying the source or config on disk. Configured
  LSP, API and MCP replay passed source-context and validation controls.
  All 85 adopted editor tests, 43 reference cards, 43 negative controls,
  seven offline harness tests and the docs build passed. No model request
  was sent during qualification.
  `native-model-editor-qualification/standalone-stdio.json` SHA
  `4b53dd94cc3dda1701948ab0f442bf6d06a58cd57a5085074d1c93f7ad935eef`.
  `native-model-editor-qualification/transports-final/report.json` SHA
  `0940273afe9a37a7b62668d96fc5ceeb5106831ea2c4be0398e60af0cd9060de`.
  `native-model-editor-qualification/reference-report.json` SHA
  `b25b60570c3e6517a49b35a0b167c1f8bba4d3643ee9f132ebd83e4ecf92146f`.
  `native-model-editor-qualification/mutant-report.json` SHA
  `85a5c7a323fbd92313f64dc95cf7287929b8094924d6367f763ce08df0a24760`.
- A targeted editor inventory repeated 297 cases with three isolated
  workers and a 15-second per-case cutoff. All 51 workspace cases in that
  replay passed. Overall, 120 passed, 144 failed and 33 timed out. The
  passes included 45 previously failed cases and 44 previous timeouts.
  This inventory predates the standalone model and imported hover fixture
  fixes above. The remaining results still need source-level verification
  against the existing editor capabilities before final retirement.
  `native-editor-parity-recheck/report.jsonl` SHA
  `1f8577f9b645272aefe1b35dc9483162d8e0aa45f3b55cc89ba863fd8865337a`.
- Resolved require completions again present as modules, with description
  `module` for clients that enabled label details. The inserted text
  replaces the complete authored literal. An adopted game and unmarked
  Lua workspace expose only their own require matches. Invoked completion
  and re-triggered completion preserve the exact value edit and the one
  standard relative require inserted on resolve. Four linked cases and
  the real LSP/API/MCP require replay passed. The applied value auto-import
  formatted, checked and built, and printed `7` on Lua 5.1 and LuaJIT.
  The completed targeted editor audit's reproducible test executable was
  removed to reclaim about 145 MiB. Its digest and report remain local.
  `native-module-completion-metadata/require-transports/report.json` SHA
  `cb9562613df4cae279385d2a1ab03f247d744133bee48f2d5cb1a6eca4afc9c4`.
  `native-module-completion-metadata/stdio-and-runtime.json` SHA
  `e17b975b1448a15feb7931b9de9468907456ea0e9786322cbfea6d2cf38f4311`.
  `native-module-completion-metadata/linked-retry.log` SHA
  `1e7ac1a66184a473ce775cd0554673342ed170bcd7c66dcfd28213e9d4962764`.
- The linked LÖVE diagnostics fixtures preserve `TL2004` for a missing
  image and `TL2008` for incorrect casing, with exact authored literal
  ranges. A numeric image-filter argument produces upstream `TL1100` on
  the offending token. Valid emitted Lua loaded the real image and checked
  its `nearest` filter in stock LÖVE 11.5.
- Go to Definition for the qualified LÖVE constructor and object method
  opens the corresponding virtual builtin declaration. Native class method
  identities carry catalog metadata from the same declarations used for
  checking. The editor keeps an authored same-named method in its own
  file. The C ABI control checked and validated zero modules on the warm
  repeat. Five focused and all 85 adopted editor tests passed. An older
  debug CLI from the generic pack replay was removed to reclaim about
  157 MiB while preserving its source commits, native archives and reports.
  `native-love-diagnostic-navigation/native-catalog-targets.json` SHA
  `c5030a9c5021077ac8fd9f11a47bc5223c2ade6076a87bc83566f8ba285daa1c`.
  `native-love-diagnostic-navigation/linked-retry.log` SHA
  `814d04461e4542f9b2506960c2e8c1dfb5327bef50768e5a63e724c27dfe56bc`.
  `native-love-diagnostic-navigation/adopted-editor.log` SHA
  `17e41633525fb2f8b22f5e9d3c94e4a81ee4059b7bf28f60c723a049f33bb59e`.
  `native-love-diagnostic-navigation/stock-image-runtime.log` SHA
  `44a25b933703928a4f83278ad268d6a4c591c6ab5678e05d3f48f7bb03d3dba0`.
- Stdio LSP confirmed the exact virtual LÖVE declaration ranges and
  showed the asset diagnostics disappear after correcting the overlay.
  API and MCP returned the same checked object-method documentation.
  Four more diagnostic editor fixtures passed with adopted source. The
  explicit lint policy selects `TL4001` and `TL4004` in the existing
  `--!nocheck` mode. Checked LÖVE input callbacks report the misspelled
  receiver as an upstream `TL1100` at the authored identifier. Editing the
  callback republishes the diagnostic, restoring it clears the report,
  and push and pull clients see the same diagnostic payload. Stdio LSP,
  API and MCP agreed on the callback finding. The valid source formatted,
  checked and built. The linter doc now specifies the two upstream modes.
  `native-love-diagnostic-navigation/stdio-catalog-and-assets.json` SHA
  `f1b8002651eee2b484061b03a51092c331135254f3dd8972e824064966ae0c1b`.
  `native-callback-diagnostic-parity/linked.log` SHA
  `2c74688e7329b86f17adf773a24caa458271e4548f512568a9232e8dbc92cc2c`.
  `native-callback-diagnostic-parity/stdio-qualified.json` SHA
  `4cf6ae784647eea87b9e886587109bd458aa6e3c30821e7bacc3852fab37f313`.
- Deterministic inline completion now prepares its ordinary source-only
  query from the retained standalone Luau buffer. The previous stdio
  request returned no candidate there. The linked fixture verifies both
  protocol methods, current-file recall after an unsaved edit, and stale
  version rejection with an adjacent file outside the analysis. All 21
  inline and model completion cases passed, including the existing
  workspace corpus and statistical refresh checks. The superseded debug
  executable for the earlier standalone model fix was removed to reclaim
  about 157 MiB. Its reports and source remain available.
  `native-standalone-deterministic-inline/baseline.json` SHA
  `9c54b1d744373113df4e733ee4d4e11823505ab2aab90a680092a6be0e890341`.
  `native-standalone-deterministic-inline/linked.log` SHA
  `be9e0178e04486dc94da679fd4d16926eec7a3b9a4cd834e12d69c9ca0dee9c9`.
- A plain Lua buffer uses the retained project frontend when the server's
  current directory supplies its workspace. The same unconfigured file
  outside both an explicit workspace and the server's current directory
  still scheduled a legacy file and snapshot. Its LuaCATS hover, authored
  definition and type change after an unsaved edit establish the behavior
  to replay after moving that remaining route.
  `native-loose-stock-lua/outside-cwd-baseline.json` SHA
  `58bff53d97ae75083af6c9310a96c24043e718731bb6a5fbc72a5caf8a63affa`.
- The retained single-buffer frontend now admits stock `.lua` outside
  the workspace. It preserves authored LuaCATS and the Lua source kind
  across edits, and applies diagnostic and ignored-path settings to the
  open overlay. The linked replay uses a separate empty workspace and
  passed 92 selected cases. Stdio reproduced the exact `double`
  declaration, the change from `result: number` to `result: string`,
  and zero discovered or warmed legacy files or snapshots. The existing
  standalone boundary excludes adjacent modules in both stdio binaries,
  including after opening the second file independently. The plain Lua
  fixture formatted and printed `8` under Lua 5.1 and LuaJIT. The same
  binary passed all 52 canonical projects and 971 emitted Lua files.
  Stdio also confirmed both deterministic inline protocols recall
  `score`, update to `lives`, and reject a stale buffer revision.
  `native-loose-stock-lua/linked-final.log` SHA
  `e1ba69b9231be450708285996fa1a9b8d40bae758e408835b0d63d86fd26730b`.
  `native-loose-stock-lua/fixed.json` SHA
  `0fb23f671c25ad4e900f27c604601b60b0410e6edc12903e49a3ac6a7fefe87d`.
  `native-loose-stock-lua/adjacent-control.json` SHA
  `66dad72531a1e9e53419d02aa63a732353e6604d8398754436fcd171a1a9565d`.
  `native-loose-stock-lua/runtime.log` SHA
  `674a30f7d2078f8a8cf8993a5b36a2a34c9aeb140e3cdd4524eae0cfabcbb166`.
  `native-loose-stock-lua/canonical/report.json` SHA
  `d8d45422e8fa6229a659ca51bea905fa44630f94f1acf7a334a963d98cb37c90`.
  `native-standalone-deterministic-inline/qualified.json` SHA
  `165828bbca0bd2e92033bb6fbe3b0eb0dfc8d01932431c390821f34826b695cd`.
- The shipping language server now uses the checked Core import queries
  for value and type completions and import fixes. Its snapshots no longer
  copy workspace state for the old auto-import adapter. Seventeen native
  editor cases passed, including completion and resolve for an existing
  runtime alias and re-exported types, a new import, exact type quick fixes,
  and the separate TOML and Dialogue routes. The two historical fixtures
  for `import` and `final class` stay in the featureless reference suite.
  The standard Luau controls use `require` to reuse a namespace and a
  checked export contract for the equivalent erased type import. The
  featureless tests type-checked. Linking their debug build hit the local
  disk limit. Stdio applied the new and existing namespace edits and
  the type-only fix. Both projects formatted, checked and built, and
  Lua 5.1 and LuaJIT each observed `7`. The type-only project emits no
  require for its declaration module. Two superseded debug executables
  were removed after preserving their digests and qualification reports.
  `native-auto-import-retirement/linked-retry.log` SHA
  `b88b0b629717503c58993455d05d982fc27758f10e4f95725bcc445da60e23b6`.
  `native-auto-import-retirement/qualified/stdio-and-runtime.json` SHA
  `5a5996d71ec0e88db075def23defb22fec75dd2389f97ca27f20b56f59e370f3`.
  `native-auto-import-retirement/historical-check.log` SHA
  `b40d3785076710425c2e90b2d32331d4248730238fbcc8e88d95433216283f02`.
- The imported LuaCATS generic editor fixture now has a standard Luau
  stdio control. Generic function hover, the instantiated `string` local,
  source navigation into the Lua provider and `label: string` completion
  after an unsaved incomplete edit all pass. Signature help still shows
  the general `<T>(value: T) -> T` declaration at the concrete call. The
  historical signature fixture expects the checked call's string
  instantiation, which needs a separate qualification.
  `native-imported-luacats-generic/baseline.json` SHA
  `ee1eb30c5cf59d092eaa622edf07e85eedb735526cba284264644e079a082752`.
- Standalone Dialogue now uses the same Core authored flow and preview
  facts as configured projects. The previous stdio binary warmed a legacy
  file and semantic snapshot. The retained replay scheduled neither and
  kept the exact definition and reference ranges, two rename edits,
  UTF-16 rich-text selection, authored preview and `TL5012` target range.
  The next unsaved revision cleared the diagnostic and refreshed the route
  and preview text without changing the source on disk. An external
  declaration library claimed by two adopted workspaces remains unowned
  and cannot enter the standalone Lua route. All 89 selected editor tests
  passed. A configured copy formatted, checked and built, and its generated
  player displayed `All done.` after choosing the route on both Lua 5.1
  and LuaJIT.
  `native-loose-dialogue/baseline-qualified.json` SHA
  `69b85aca00f133ae6226d435556cf5a4bcd27056da9d19e9e75dd59df12b4628`.
  `native-loose-dialogue/retained.json` SHA
  `35c02772162cda3f9dfcc5b90864b94c8df5ed69fe222c2f187ea806f71b43c7`.
  `native-loose-dialogue/linked-final.log` SHA
  `6d913564397458ddb44fe22457bdb18b371b32b38c12da72734bc9f28e5089e5`.
  `native-loose-dialogue/runtime.log` SHA
  `67db5e16bc820d7905d952bd3a89a3d5323b73c39fddfca1b38257fb9ba15dd9`.
- The shipping editor no longer compiles or schedules the legacy
  workspace warming worker. Existing health and cache-stat fields report
  the disabled state. The runtime and tool routes for an unmarked stock
  workspace, its migration fence, standalone Lua and standalone Dialogue
  passed stdio replay through the rebuilt executable. The legacy worker
  message is absent from that executable. All 91 linked native cases
  passed, including shutdown during retained corpus work and deferral of
  background adoption during speculative edits. The separately linked
  historical profile passed all nine focused tests, including file warm
  priority, batches, stale results, snapshot failure, shutdown and the two
  retired auto-import fixtures. Two superseded debug CLI copies were
  removed after preserving their digests and replay evidence.
  `native-workspace-warm-retirement/linked-final.log` SHA
  `f98dfc48964945d21b3fe54f3d071094ba53376a6762ad4d8ee2233dc58eebfe`.
  `native-workspace-warm-retirement/historical.log` SHA
  `8c8e4703b6af36f218154669efdf3c8402a66d8036cae9cab9bd51dc7e57b025`.
  `native-workspace-warm-retirement/after.json` SHA
  `e91116ce81fab068d2185e61617f7cd431095468acf45f31a50b7b49f001cc0e`.
  `native-workspace-warm-retirement/stock-standalone/retained.json` SHA
  `5b29f9ab7b2e4a00ec3d50ae4ca73a7f97c33c843c10bcf5bee126686d483e04`.
  `native-workspace-warm-retirement/dialogue-standalone/retained.json` SHA
  `acf46a530f27b4ea2ed824dadfcf06aee5d8c87cf1171c0e4b1285a2ef7e3c69`.
- The shipping server now handles hover, completion, completion resolve,
  and signature help through the retained language route and the separate
  TOML editor. The obsolete general-purpose cursor handlers stay in the
  historical reference build. All 97 selected native cases passed,
  including the migrated Signal event edit, an unsaved incomplete nested
  record receiver with `speed: number`, and configured file associations.
  Stdio responses matched byte for byte before and after the removal for
  checked callback hover, signature help, Signal string completion,
  configuration hover and configuration completion. The native query
  controls and API/MCP replay passed. The Signal fixture formatted,
  checked and built, and printed `7` on both stock interpreters. The
  historical test profile type-checked. The local debug executable
  decreased from 164,358,056 to 159,126,952 bytes.
  `native-cursor-fallback-retirement/linked-final.log` SHA
  `7c5b2e60a21862103fe85e2797e69ced3b4ad705c171d842cf0b2c526ee70758`.
  `native-cursor-fallback-retirement/after.json` SHA
  `78dd3162a208ecff6c815a16f78818d92e11b7bfaff141248095ae7223d64ae8`.
  `native-cursor-fallback-retirement/native-editor.json` SHA
  `4729a44a30e94a1b306a2da98adc54e1e71980cd997c47df121c023dfa501b42`.
  `native-cursor-fallback-retirement/transports/report.json` SHA
  `da7d665959273462e86dab4fbce193c2d8e444d6fc48c19304b309f39c205452`.
  `native-cursor-fallback-retirement/runtime.log` SHA
  `4c36f1a0da3581a735970c949e83c04bda2eb420b555298713dd78de6ea58ba3`.
  `native-cursor-fallback-retirement/historical-check.log` SHA
  `6db0ffa561a7676381a1a2aebf4903b301e9c54081fae1e8aa5b8d0d1e7239e6`.
- Generic signature help now uses the checked call and Luau's own
  instantiation routines in a bounded scratch arena. The full declared
  parameter list retains its names and optional slots. The checked pack
  supplies exact results. Before the supplied arguments are complete and
  when a call exceeds the type graph limit, the authored declaration
  remains visible. The native controls passed record and heterogeneous
  pack instantiations, invalid input, overloads, domain signatures and
  warm reuse with zero checked modules. The upstream pin remains the same.
  All 92 selected linked tests passed, including the migrated LuaCATS
  editor and ordinary generic call fixtures. Stdio reproduced the
  concrete `(value: string) -> string` help, original declaration source
  and `label: string` completion after an incomplete edit. API and MCP
  reported the same string field. The fixture formatted, checked and built
  and ran under Lua 5.1 and LuaJIT. The docs build and all 52 canonical
  projects passed, with 971 emitted Lua files parsed on the stock targets.
  Two superseded local debug executables were removed with digests kept.
  `native-generic-signature-instantiation/linked-final.log` SHA
  `4b8fae521ff46a69b0f20997074ff2cc2710b88075cf51bdf37446690749df2b`.
  `native-generic-signature-instantiation/native-editor-comment-final.json` SHA
  `70a8f6056d88f3fdf9c90238ed9fafbafd4153b3c258ddc622ab2408929ec780`.
  `native-generic-signature-instantiation/stdio-and-runtime.json` SHA
  `5fb4e1e4f09cf7b1e191f1c42e05820e0a91284a575c4b62e1b440363824c8fb`.
  `native-generic-signature-instantiation/canonical/report.json` SHA
  `4e1ba82286338411fed4262842de9d05f514172a2af774fe2cd4ecccb3db0c4c`.
- The newly linked LSP inventory ran from the crate directory, with four
  isolated workers and a 15-second cutoff. All 638 cases completed and
  497 passed. The 141 failed cases include 38 diagnostics, 27 navigation,
  26 completion, 26 scheduling, 10 code actions, eight hover, three
  semantic token, two signature and one server integration case. These
  still need source-level reconciliation with the frozen behavior. The
  inventory uses the retained library containing the signature change.
  `native-generic-signature-instantiation/inventory.jsonl` SHA
  `eb8f1cf5368a2e76a8278b3a2147d486c636df9c96c11757f8dbf32fe3cfa4c8`.
  `native-generic-signature-instantiation/inventory-summary.json` SHA
  `0ae29f1f0bc4baf8a12ef43c69c2ece7129ff740c902f87694ef050b13e9ca89`.
- Six hover and signature fixtures now exercise standard syntax across
  `.tua`, `.luau`, declaration-only, and stock Lua modules. All 95 selected
  tests passed. The fixtures check the exact Signal payload, contextual
  ObjectPool callback, nullable State Machine union, generic instantiation,
  and LuaCATS field types. Stdio followed the State Machine's unsaved
  provider edit and targeted the original state literal for navigation.
  The imported LuaCATS union produced `TL1100` at the incompatible
  operand in an unsaved edit and cleared on restore. All six projects
  formatted, checked, built and ran under Lua 5.1 and LuaJIT. Plain Lua
  fixture files passed explicit formatting checks. The configuration
  guide describes `require` for declaration overlays and the docs build
  passed. Evidence under `native-checked-domain-export-fixtures`:
  `linked-final.log` SHA
  `d98d4d8afc29136241fb42583216ec07fc9c4e2f1d7d0b200aba77e4b5336b70`.
  `state-overlays.json` SHA
  `1a223a5210369dd519e8c17931e906c19806b6eb4339a2e26c3f5a93641cd93b`.
  `declared-types-diagnostics.json` SHA
  `4f2811ab483eed95849b23a5f841afff435c2ab1ebb366a9f39747455dea675a`.
  `mixed-fixture-runtime.json` SHA
  `659d7624ddb4b77e62ef9cdf221d235815d84f79b0dff00a3384cfa44b493189`.
- The shipping code-action dispatcher uses retained language queries and
  direct TOML fixes. The TOML path uses the reported diagnostic's UTF-16
  coordinates and no longer creates a legacy semantic snapshot. The old
  general code-action handler remains in the historical reference build.
  All 97 selected editor tests passed. The rebuilt executable reproduced
  the original `TL3001` diagnostic and exact edit after an emoji, honored
  the requested action kind, and cleared the diagnostic on an unsaved
  correction. The stdio report matched the baseline byte for byte. The
  historical profile type-checked. Two superseded local debug copies were
  reclaimed after recording their digests. Evidence under
  `native-config-code-actions`:
  `linked-final.log` SHA
  `0687b5b9e1752fe49abfd6f593848f20d77fe3b1487cb48ab64c937cc55601aa`.
  `retained.json` SHA
  `57923c30839d6bcd9e936ff25b86001ecfdf329302aedfa8d682fce2b632ca8b`.
  `historical-check.log` SHA
  `014b6c56931b86275c61d04e72c0aa236be132c110b2a30a92cfcf9720a42cd2`.
  `reclaimed-debug-artifacts.sha256` SHA
  `9ab5c2194b534a62a8df3a5556607a5097d216a253087f1c5eea5f2e65ca26cf`.
- Standalone LuaCATS and LuaJIT cursor operations now read the same
  source-owned facts as configured stock Lua. The single-buffer host
  serves annotation hover and completion, scoped binder references and
  rename, and LuaJIT lexical definitions and `TuaLuaJitCdata` hover.
  Valid and malformed LuaJIT buffers now return diagnostic reports. The
  stdio replay changed from request errors to exact original LuaCATS
  ranges, three rename edits, current overlay positions, no diagnostic for
  valid `1ULL`, and `TL0001` for an incomplete call. The runtime fixtures
  formatted and built, and stock Lua 5.1 and LuaJIT ran their respective
  sources with byte-identical output files.
- Four navigation fixtures now cover native inferred table references,
  metatable method and state-field declarations, recovery through an
  unrelated incomplete edit, and cross-module references after watched
  file changes. Their runtime controls passed both stock interpreters.
  Stdio returned the same navigation ranges and callers before and after
  the standalone fix. The incomplete member edit also exposes upstream's
  `%error-id%` operand in a secondary diagnostic. The navigation range is
  stable, and the diagnostic display still needs reconciliation.
- The updated full LSP inventory completed all 638 cases. It recorded 509
  passes, 129 failures and no timeouts, following the earlier 497 passes.
  All 106 selected editor tests passed. Remaining production gaps include
  untitled buffers in the installed editor and structural requests on a
  standalone LuaJIT document. Resume these before retiring legacy
  navigation. The complete final host and package matrix is still open.
  Evidence under `native-loose-luacats-navigation`:
  `linked-final.log` SHA
  `05a2d2eb932e8fcdc9a40431765d33d0d224bc49c0dff6fc9f5cc301f352754f`.
  `retained.json` SHA
  `67806ce03edf44468ccb2816d7e3c47f6d830783fbc5bb04e1543409cd7ea8bd`.
  `runtime.json` SHA
  `3c8866290866b71a2516e2ca24f39d72b5ad6942503e1cf6758dbc50d04772b3`.
  `inventory-summary.json` SHA
  `4befa316fd23badc0d1e7529ed05bdbf764c9759a252c21861bf1d33d8855156`.
  `inventory.jsonl` SHA
  `484d8945e1b34de14d9d18d1e807aaedd3456f183eea413f723b7f70867f2758`.
  `native-checked-navigation-fixtures/retained.json` SHA
  `f617ee8e8dff0c05f0b85d22c802b529fa692b9dd2b8eb6f95e32e9e1535134e`.
  `native-checked-navigation-fixtures/runtime.json` SHA
  `f78440790403f6aac8ee1c0e828a9367f973113ead2de36eda6859cc14f24c4d`.
- Standalone stock Lua now uses the shared structural parser for document
  symbols, folding and selection ranges, and the captured module graph for
  links. All 104 selected editor tests passed. The rebuilt stdio server
  returned the exact UTF-16 word and field-chain selections after an emoji,
  recognized the comment fold and renamed function in its unsaved overlay,
  and kept an existing sibling out of the single-buffer link scope. The
  authored file was unchanged. The plain Lua files passed explicit
  formatting checks and the build preserved both files byte for byte.
  LuaJIT confirmed the record result, `1ULL` and runtime sibling require.
  The first debug relink exhausted local disk space. The retry succeeded
  after reclaiming superseded qualification binaries and retaining their
  digests. Evidence under `native-loose-stock-structure`:
  `linked.log` SHA
  `61e6d3479fc2f8c11e124bc4419e691c014c96175e767d262171bfe5d369a032`.
  `retained.json` SHA
  `e28a941918d5308d6e6c64c063b29bc3ff4a3d4ce7c7697b74cc39600e8a2d35`.
  `runtime.log` SHA
  `76ae6edaf8265ba16962d8367df7d4c961847dfdb874d140d54a94a8885536d8`.
  `reclaimed-debug-artifacts.sha256` SHA
  `bc07405aae6b5741d715fe2bebf037ea30fd9371077a97494c3a7030661e106a`.
- Native hover accepts the exact end of a checked AST name for a local
  declaration or reference. The owning module supplies the type and the
  selected name retains its authored span. The pinned native build and
  full editor-query replay passed with unchanged upstream sources. The
  boundary controls returned `number` at both a declaration after emoji
  and a later read. Existing re-export, lexical shadow, Signature Help,
  warm reuse, cancellation, Signal and Store controls passed as well.
  `native-untitled-editor/native-editor-boundaries.json` SHA
  `c76ac91da14126870ad07334756b00acc9cc4a1b9cfd50d09733bfd91b1f85c3`.
- Untitled Tua buffers use isolated retained Luau sessions. Reversible
  virtual source identities preserve original LSP URIs and skip disk
  configuration discovery. Stdio confirmed exact UTF-16 hover, definition
  and rename, independent types in two open buffers, and an unsaved type
  refresh. All 94 selected LSP tests passed. The complete editor inventory
  ran 640 tests with 511 passes, the same 129 named failures, and zero
  timeouts. Docs built and all 331 extension tests passed with loopback
  available. The isolated Apple silicon installed VSIX passed untitled
  hover and definition, the adopted editor and game preview controls, and
  stock LÖVE Run, Restart, Stop and mapped console output. This VSIX uses
  the local debug server for behavior qualification. The final release
  package, performance and host matrix remain open. Evidence under
  `native-untitled-editor`:
  `linked-boundaries.log` SHA
  `d6dcd1afde816371f64350e20f82e0623531599a9c9b6b3088f68758bf881e48`.
  `retained.json` SHA
  `9c7b64f8b283537208072632233663b02276559367521b244e30eb84289b3bb3`.
  `inventory-summary.json` SHA
  `d00ced59f801bbb9417014c36798476bf34bf53a097fc0ae252d59e57a44323c`.
  `inventory-comparison.json` SHA
  `cc369b3fe9f30a5eb0dce27430fd92fde13951794e39361c969e0a76d14ab3d9`.
  `installed.log` SHA
  `7cae14f4641c3db7fe0d3ac6ea9a4035f5dd7b0577dac6030d5a8267bf55e6bf`.
  The installed VSIX SHA is
  `4e18490a09bd2f49e1344cbc979d51bacc22d553208a48d492ebb14568c6fa32`.
- Exact `5a8e60cd` passed `make lsp-features-smoke` with the optimized
  server. All 52 canonical projects also passed with the locally staged
  debug server and both stock syntax hosts.
  `native-untitled-editor/lsp-features.log` SHA
  `09c9c9f48a24688ccff360a4293172a59394af6cdcd2e8712d13338abd1429ee`.
  `native-untitled-editor/canonical/report.json` SHA
  `62a2d6c58692a3681e549aad41961d291bc2d7abe8099bde98a25f07bbb38794`.
- The shipping server now uses the retained route for definition, type
  definition, implementation, references, rename, highlights, links and
  reference code lenses. The old handlers remain in the historical build.
  All 102 selected tests passed. Mixed-suffix, stock LuaCATS and untitled
  stdio navigation and code-lens responses matched the baseline byte for
  byte. Standalone Dialogue preserved navigation, rename, refactoring,
  preview and unsaved diagnostics after normalizing the fixture root.
  The stock mixed-source fixture formatted, checked, built and printed
  `7 Ada` under Lua 5.1 and LuaJIT. The historical profile type-checked.
  Five former semantic snapshot profile markers are absent from the
  rebuilt CLI. The local debug executable decreased from 157,123,208 to
  155,420,248 bytes. Evidence under `native-navigation-retirement`:
  `linked.log` SHA
  `4dd4961c60e7308f1959c54d89344960119324dbeeb73964f44fba31ddbc393a`.
  `retained.json` SHA
  `aea611c230e676e18c5640cc0464b97f41bced7edc9b4c2fed4615e0c67d1a2a`.
  `dialogue-retained.json` SHA
  `acd4a1c2deb320e862781bdbfc839295ae22de83146dd8380e581d96d1d03e31`.
  `binary.json` SHA
  `e416596afbb0e6a373f10888031d15d0a6b7ebe7d01757a599a078dd1f8e1f31`.
  `runtime.log` SHA
  `9b8bd17317c28dc951820154c02a9201db0f1ef1d143164eadc5f052cbdfbe0b`.
- Go to Type Definition follows transparent Luau aliases through checked
  scopes to their authored source name. Go to Definition keeps the
  immediate declaration. The native test reaches the original record
  and primitive aliases through 256 forwarding modules, with zero
  checked modules on the repeated query. All 100 selected LSP tests
  passed. The rebuilt server preserved field completion and hover and
  reached the original definition at depths 1, 16, 64, 65 and 256. The
  ordinary source fixture checked all 408 files. A parallel fixture with
  erased `typeof(require(...))` references formatted and checked all 408
  files and emitted only `main.lua`. Both stock interpreters printed the
  five expected values. Three superseded debug copies were reclaimed
  with digests recorded. Evidence under `native-deep-runtime-type-reexports`:
  `native-editor.json` SHA
  `20ed882994c8ba21d5331b6c65099a44c1d24604b963e812f9a7ce87b3b052d5`.
  `linked.log` SHA
  `f968c71bef407cd1a7d4eb68dff9283798d72a7a8dbe03889aee343b98255747`.
  `report.json` SHA
  `4f92d5e554f9e995b6e72759274f890f97bfc36b108f46162f4a37fecd5ff0b4`.
  `erased-exact.log` SHA
  `322cdbd405116b747e42b82b82529e91e9c3a7363f17389925aff86ee30db6ac`.
- The editor now suppresses the secondary unknown-property diagnostic
  for the exact Luau parser recovery node produced by an unfinished member
  access. The syntax diagnostic and an actual bracketed key with the same
  spelling remain visible. All 97 selected tests passed. The linked stdio
  replay retained the same definition, semantic tokens and restored
  diagnostics. Only the recovery-node diagnostic changed. The pinned
  native editor controls also passed. Evidence under
  `native-recovered-property-diagnostics`:
  `native-editor.json` SHA
  `a7df93d362f9f3303d6f9faa7ab93f85ac6873b9f12c808fecdb3bd2813103ec`.
  `linked.log` SHA
  `fda047802340b58a40c502e0d1802ff71c96f37d48db0899946faf641cfec4da`.
  `stdio-baseline.json` SHA
  `906a7175be0e899484f5b92c931027a16bd5ca40b505a4a4ceaa452d5ee11bf3`.
  `stdio-retained.json` SHA
  `78162bed8a825b24cdbafaf4d5726d50033ea85e073cca42c34ccb44f1967c68`.
- Signal, ECS, Object Pool and Audio project explorers now use the retained
  graph owners for every shipping request. The historical build still
  supports its original graph handlers. All 101 selected tests passed,
  including graph refresh from current stock Lua source. The stdio reports
  matched byte for byte for the canonical feature project, an unmarked
  stock Lua project and a rootless session. The unmarked project kept both
  traced Signal construction forms and the rootless session returned the
  existing empty graph shapes. The historical profile type-checked.
  Evidence under `native-project-graph-retirement`:
  `baseline.json` and `retained.json` SHA
  `48054e85c56e2d1d2b80bb94ca4464ccf5b1c63082a359be3bca3b099a3a0009`.
  `linked-tests.log` SHA
  `deff9aee1f8515376a746372018379d0f6fb18d5d45fdb036d18c13d370f6800`.
  `historical-check.log` SHA
  `dd614b49fb60065d0e3c582421afb91e63deba927fe7e5fc90c66a6805db1d5c`.
- The shipping editor now uses checked Luau function identities for
  call hierarchy. An item from a closed standalone buffer returns the
  stale-item error. The migrated fixtures keep exact known-receiver
  method ranges, exclude the deliberately dynamic receiver from the
  call graph, and return an empty list for an unresolved symbol.
  All 104 selected tests passed. Stdio call hierarchy matched the
  baseline byte for byte for adopted, stock Lua, standalone Luau,
  unresolved-symbol and non-code cases. The prototype replay formatted,
  checked and built, and both stock interpreters printed `8`.
  The historical profile type-checked. The full editor inventory ran
  640 cases with 515 passes and 125 failures, with zero new failures
  or timeouts compared with the navigation-retirement inventory.
  Evidence under `native-call-hierarchy-retirement`:
  `baseline.json` and `retained.json` SHA
  `985205ee7af2e221bdcb03c8aef416bc42bae12791a1523512586f8317a5ac24`.
  `linked-tests.log` SHA
  `3d3d4a057cb5304f4e8c425674b853450b408c549d2b839e7dca2257d823ee2d`.
  `inventory-summary.json` SHA
  `58230b01ee1b9f0f43bb2205a56775c65f94bef22f6217331120f5c4b74e1556`.
  `inventory-comparison.json` SHA
  `e160af35eec1103abd841b61088e0260fff16955310363b5c4ba2e69643c4b80`.
  `runtime.log` SHA
  `c70c3ebf169a55a4fb60121d3aae8002dc819e73ed3a742dd6e77abc3feab147`.
- Core no longer compiles or populates the legacy call hierarchy
  index in the shipping build. Its historical tests and featureless
  build still compile the reference implementation. The five Core
  call hierarchy tests, immutable snapshot cache test and all 104
  selected linked editor tests passed. The five-scope stdio report
  stayed byte-identical to the preceding cutover. The old
  `analysis.index.call_hierarchy` marker is absent from the rebuilt
  debug executable, which decreased from 153,752,008 to 153,164,664
  bytes. Evidence under `native-core-call-hierarchy-retirement`:
  `core-tests.log` SHA
  `58f3dea779ec88c908c88ab382b8c11fd8566831d3f24ff1c4f72d19b784b89f`.
  `snapshot-cache.log` SHA
  `9b5f305a56b9021b491c2b9d154b1095feb29bfb35950a0197f3375867e5b789`.
  `linked-tests.log` SHA
  `a3b054b6c7db6926625868dbbb72c5b4aa53bf14c47a80afe999b1d143fbd680`.
  `binary.json` SHA
  `10f80904d68a70b0399a52dbce00e682a0efd2be32879f500c23b28f5686f94f`.
- The adopted domain navigation audit reproduced two open gaps. Asset
  paths reached the indexed file through Go to Definition, but Find All
  References reported an unqualified lexical identity. Sprite options
  supplied the correct contextual loop callback type, but the static
  `image` and `frame.width` keys lacked their schema hover and
  navigation. The same replay confirmed Store key hover and definition,
  AudioDesign global completion, and the exact stock LÖVE configuration
  assignment diagnostic. Preserve the qualified behavior when resolving
  the two gaps. Evidence under `native-stock-domain-navigation`:
  `baseline.json` SHA
  `f81f330de9c58537a0d62c7cb893aec448266370760bae5ed87ac518c6cfe606`.
- Native hover now includes the imported method's authored `@param`
  lines alongside prose. Signature Help keeps the existing parameter
  documentation. The checked prototype replay migrates the three old
  class fixtures and preserves the caller's inferred nested receiver,
  the exact completion replacement, the empty return pack, the two
  `number` results and navigation to the authored method. A warm
  native query checked zero modules, a parameter-only overlay stayed
  current, and an oversized doc tag preserved the bounded prose.
  All 105 selected tests passed. The linked editor verified overlay
  restoration and no authored-source change. The fixture formatted,
  checked and built, and both stock Lua interpreters printed `5` and
  `8`. The full inventory completed 638 cases with 516 passes,
  122 failures, zero new failures and zero timeouts. The earlier
  generated navigation inventory binary was reclaimed after checking
  its recorded digest. Evidence under `native-prototype-method-fixtures`:
  `native-editor.json` SHA
  `f1cc803188308d85cac7a42ae878ed656308c3756e670537b6449bdd509bd92b`.
  `native-prototype-docs.json` SHA
  `a12abf08633108f217055c2b52d2e0ab50ddfafcf644c5417eec26af6a264a23`.
  `linked-tests.log` SHA
  `0cd544c01f5c52a70413857eab736e047c2af413359f3b2900b30d8b80d933c3`.
  `retained-prototype.json` SHA
  `cc2f104a3440caf4fc32df72c3aceb794ee7b3363a6c3c8b64fd3cba4f78b11c`.
  `runtime.log` SHA
  `59fbd3377b33fd3b9528b8c04fcdda771871486e8013ee5cac693e7648e248d9`.
  `inventory-comparison.json` SHA
  `c6ac868f2ab4f555c9d2b64f0df15a05877b659594f3aabf53406e0e68a636ce`.
- Find All References for a checked asset literal now uses the retained
  project's asset loader facts and captured asset index. The adopted
  stdio replay reaches the exact Sprite config, typed helper and stock
  LÖVE caller spans. It preserves every other response in the domain
  audit. The unmarked stock Lua control also reaches the unopened
  caller. A repeat request checked zero modules. The linked coverage
  excludes a shadowed helper and follows a plain Lua overlay through
  edit and close. All 102 selected tests, focused Clippy and the docs
  build passed. Asset navigation from a stock LuaJIT module containing
  an opaque `1ULL` literal still needs its structural route. Sprite
  field schema navigation also remains open.
  Evidence under `native-stock-domain-navigation`:
  `retained-assets.json` SHA
  `9a184fddebab6bdec637e78130654ba06743d2d5bbd4a8a5618b8a5db9a82143`.
  `unmarked-stock-references.json` SHA
  `5e5d0379fb3a8f71113c2a6ac40fc19ffa0b6544a09caf3b5eed71b0ee11208e`.
  `warm-references.json` SHA
  `f5c6bc3b27bd800ffdc7a6d4707545787dd5c1cfe562792ec241171ee8286e96`.
  `linked-tests.log` SHA
  `4ff9ad26a2a51a6990729b30abd144b6d22f01273dda0f24f5c3b08bd58c39a9`.
  `luajit-asset-navigation-open.json` SHA
  `4942f6002b2422b86756f4547e0a97329e90e8cc0c644f14579b548bdd3214e6`.
- Sprite field hover and Go to Definition now follow the retained
  constructor's actual source keys and the checked types in the bundled
  Luau declaration. The native replay verifies an independently declared
  frame, compact origin declaration, nested marker and unannotated
  `onLoop` callback, and excludes an unrelated table. The repeated
  native queries checked zero modules. Stdio LSP, API and MCP agree on
  exact field types and their schema links. The fixture formatted,
  checked and built, its emitted Lua parsed in both stock interpreters,
  and stock LÖVE printed `SPRITE_SCHEMA_STOCK_OK` with dimensions
  `16` and `16`. Docs and 102 selected linked tests passed. The
  isolated editor inventory completed 638 cases with 518 passes and
  120 failures, with zero new failures or timeouts. The remaining stock
  LuaJIT asset navigation control is still open.
  Evidence under `native-sprite-schema-navigation`:
  `native-schema.json` SHA
  `7f36b91d4a2ed5db4e0f6f024aa0dabe04b55d066938aee89be4d6f8782fdd67`.
  `schema-report.json` SHA
  `95ee4da97c0f4ce0821882cff0c219fca85cc4a1f6b6d8f384f1d7bb9ac27c1e`.
  `linked-tests.log` SHA
  `a2f6233d988c566d23d1fbc93d814a3386f0813af227d34ec975f4eb0ab5ffba`.
  `stock-love.log` SHA
  `b38940567b62e983a475d7a1b8b0e0a58cec3c4d74f5e3f6c3cb5acb4d9a15c6`.
  `inventory-summary.json` SHA
  `fb8c6cbf8191a6f2c3323ea2c7da453368ac7645717c157f5fa772c6da662204`.
- The local API and MCP now use the same Core asset reference query as
  LSP. The three exact source ranges agree across transports, the API
  sees the unsaved plain Lua edit and its restoration, and the sources
  stay byte-identical on disk. All 22 focused CLI bridge tests, the
  linked LSP asset navigation test, and the full actual stdio freshness,
  source capability and confinement replay passed. The docs build and
  model contract drift checks passed. The LuaJIT-only mixed control
  still misses the plain Lua caller from the typed file and rejects the
  query from the plain Lua caller. Its baseline remains under
  `native-stock-domain-navigation/mixed-luajit-asset-navigation-open.json`
  with SHA `377912be88d6c36d8acf8654901e268ec7837662201a0be0d55f9b9bfff77453`.
  Evidence under `native-api-asset-references`:
  `references.json` SHA
  `4cb8aa9ed28cca06e1482e1efa821a3ed2bc48a88d5196584f4c7ba7a3490fda`.
  `api-tests.log` SHA
  `e365fbf43250aff4e01a8adf61faf85ecdd1a484da0f96c0aa278cec64217881`.
  `lsp-tests.log` SHA
  `f1b4a083858a962a8d708827ce0e024a34bed0666ef09e1657606ac46bb25d5f`.
  `full-stdio/report.json` SHA
  `ebe3905da2cc96f484c4f2bc16a34459cac30b82e08261f38a97e8dd5eeda4a2`.
- The LuaJIT-only asset navigation gap is closed. Runtime-only Lua
  modules use the captured stock loader facts, and mixed-project
  references merge them with checked Luau facts. The asset query
  chooses a compatible native entry when a stock-only file sorts
  first. Both ways of querying the path reach both callers in the
  marked and unmarked projects, and the API follows an unsaved
  LuaJIT edit and restoration. LSP, API and MCP passed the stdio
  replay, all 103 focused LSP tests and 22 API tests passed, and
  Clippy and docs build passed. The two authored stock Lua files were
  copied byte for byte, parsed in LuaJIT and ran in stock LÖVE, which
  printed `STOCK_ASSET_LUAJIT_OK` and `1ULL`. The Tua formatting
  check covered zero files in that plain Lua fixture. The isolated
  editor inventory ran 639 cases with 519 passes, 120 failures,
  zero new failures and zero timeouts. A superseded local call-index
  debug baseline was reclaimed after matching its recorded digest.
  Evidence under `native-stock-luajit-asset-navigation`:
  `stock-luajit-asset-report.json` SHA
  `d7802541e60190290dbb296df9fab9982f393c4423335dd511de253aec74e058`.
  `lsp-tests.log` SHA
  `3f322491347aff6d40f844061bb90dba9c06d48db42deb29610b9d5f4b92413c`.
  `api-tests.log` SHA
  `747b16c06952420ad4ee79be4ab2e83844761e81adb74dacdc3daec0818b6699`.
  `stock-love.log` SHA
  `e9ef1bd6829dfa15b461c87ce1b6225b8d47cebc0e1f083d6b1aded7dfa54605`.
  `inventory-summary.json` SHA
  `6cd601d5761fac541e9bb1a127d37e9f61906ff86b0bdef217e54a6799147b2e`.
- Four former editor fixtures now exercise the equivalent standard Luau
  sources. AudioDesign completes `render` and reports its checked
  `Source` return without a user-written import. The stock LÖVE
  configuration check points at the rejected string for `window.msaa`
  with upstream `TL1100`. The exact standalone global declaration and
  the inferred nested timer receiver retain navigation, completion and
  the active callback parameter after an unsaved edit. The timer
  fixture formatted, checked and built. Both stock interpreters
  skipped the cancelled callback and printed `timer-ready` once.
  All 106 selected linked tests passed. The full 639-case inventory
  recovered four fixture intents with zero new failures and zero
  timeouts. The artifacts are in `native-ordinary-editor-fixtures`.
  `linked-tests.log` SHA
  `8866205a43b392e1fb9658a8d9c7258c89fbe383609b83b77dc4cfbfec6bc438`.
  `timer-runtime.log` SHA
  `72dcd76d6b6c2d4ffc3bfeca1cdd96d8d293c1d2d68768fe2a49e83c76c1f3d6`.
  `current.json` SHA
  `35c5c7aef2f313157e6e16a46a58b0c8be81fbd4164656ca675ee2479804f761`.
  `inventory-comparison.json` SHA
  `13810e49873dfa412f014707a090f87e85bb636909bbbc10f1329dcef3bc35f3`.
- Native semantic tokens now identify actual annotation comments,
  deprecated aliases and their checked uses, direct builtin
  `require` literals, and checked colon calls. The two migrated
  fixtures preserve exact authored ranges, readonly properties,
  modification and default-library modifiers, and structural type
  declarations. The native replay excludes annotation lookalikes
  inside a string or block comment, ignores a shadowed `require`,
  and checks zero modules on repeat. All 109 selected linked tests,
  the pinned editor controls, docs build, and formatting of the
  three typed replay sources passed. The 639-case inventory now
  has 525 passes and 114 failures with zero new failures or
  timeouts. Source highlighting for stock LuaCATS interface
  projections remains open and the ordinary Lua replay preserves
  its exact prior error. The artifacts are in
  `native-semantic-token-parity`.
  `native-semantic-cases.json` SHA
  `5ef5ea336626f1f95362cd4bcb87f43fc0c3a15be280c8a536019999082458c1`.
  `linked-tests.log` SHA
  `e7b968466d9e396cb8a2aaf349fd1668e1a677c1074d7d66a02ad866687b8d0a`.
  `retained.json` SHA
  `171f2152f63264f00a40345a047d4e3dcc4d6c0a4f36b00e45c86b711607be92`.
  `stock-baseline.json` SHA
  `be12c6c94e4a6b333a135516cf58a9b6baeaf399c190d221c153bbd2e6ef2d90`.
  `inventory-comparison.json` SHA
  `769c3b43c84364ae2275eb7c3d2a48b61cb89defb4a3ccf973284317d39a1700`.
- Stock Lua highlighting now uses the authored lexical bindings and LuaCATS
  tokens when the checker uses a projected interface or a paired declaration.
  The actual stdio server passed full, range and delta requests in standalone,
  adopted, unmarked stock and paired scopes. It preserved exact comments,
  deprecation, function and parameter ranges through unsaved edits and kept
  disk bytes intact. The earlier mixed-project replay now highlights its
  stock document and returns byte-identical typed token data. The focused
  110-test replay, Clippy and docs build passed. The `tua fmt` check covered
  the one typed control. Both stock interpreters ran the ordinary Lua source.
  The 640-case editor inventory passed 526 with the same 114 outstanding
  cases and zero timeouts. Evidence under
  `native-stock-luacats-semantic-tokens`:
  `retained.json` SHA
  `7a87776445a5143decc645d3ef94334c15fc4596b3659121276c72fb0b79c6ef`.
  `mixed.json` SHA
  `71453537ad9664d6024edcc2c9937b41a61ebd0d2ac786726735fc186fd6aac2`.
  `linked-tests.log` SHA
  `ec3ff961e4d782880b10432e451208e448b8590caf7b4b0ad772e9e0667b7ab6`.
  `source-verification.log` SHA
  `4ea1e1bdb47fc2552333bffb02a0c44f5ff86e7b68455563ec47becf05880122`.
  `inventory-comparison.json` SHA
  `c59c10e024881189fea0f036a39813b4ecd007bcdc087de15fce6fcc4fc539d3`.
- The shipping Core now omits the historical Signal, ECS, Object Pool and
  Audio editor graph queries. The shared graph records remain available to
  the retained analyzer. Historical graph tests and per-file Object Pool
  diagnostics retain their original coverage. Actual stdio output matched
  byte for byte across the canonical adopted, unmarked stock and rootless
  controls, including both stock Signal construction forms. The ECS graph
  index profile marker is absent from the rebuilt CLI. Its debug executable
  decreased from 154,198,232 to 153,642,312 bytes. All 110 selected linked
  LSP tests and 35 Core graph tests passed. The featureless build also
  checked with its existing unused-item warnings. Evidence under
  `native-core-game-graph-retirement`:
  `retained.json` SHA
  `48054e85c56e2d1d2b80bb94ca4464ccf5b1c63082a359be3bca3b099a3a0009`.
  `linked-tests.log` SHA
  `9c3ae8b7c8bef9a699076e49efc3626692619e4aeada670c1cac4db1a87386d3`.
  `core-tests.log` SHA
  `1a6f6f163906a5e53062a2374d3b51b8a760e45f606867bb3639247439af33f3`.
  `historical-check.log` SHA
  `06e063aa6b7d14db0e16c536fdf8c237463db59ae9fec54717fdaec318fa7423`.
- The shipping editor and Core omit the legacy semantic-token query paths.
  The retained typed and authored stock Lua routes share range filtering and
  delta encoding. Actual stdio responses matched for mixed typed sources,
  four stock Lua scopes, a missing buffer, unrelated text, both configuration
  formats and a typed file awaiting adoption. All 112 focused LSP tests,
  including property coloring and UTF-16 deltas, and 15 Core semantic-token
  tests passed. Clippy and the historical check passed. The 640-case isolated
  inventory matched the previous result for every test. The debug executable
  decreased from 153,642,312 to 152,837,800 bytes. Evidence under
  `native-legacy-semantic-route-retirement`:
  `retained.json` SHA
  `c822b1cc2a8fd4b342dec2788f9018fbccd4a8f0fcbbde6d95636f266276a9b5`.
  `linked-tests.log` SHA
  `0f0d0d5ceeb71ab1f1a109c5e5bb704727c8219e5ebf3e0a73bbf3b8e2213ddf`.
  `core-tests.log` SHA
  `65c4a5f5ecca85f0707475a740de060a895b4ef922da458dc390fe1969420651`.
  `inventory-comparison.json` SHA
  `e7a7e6da2cca5185a3dad7e62492538f70d98b10ff9ebbb62d9a256f5b2b2af9`.
- Sort Imports and Organize Imports now use the retained single-file import
  identities. Sort applies to adjacent plain static bindings. Organize
  sorts eligible groups and keeps unused runtime `require` calls in their
  original locations as standalone calls. The source edits preserve inline
  comments and CRLF, and the fixture verifies that long comments and shadowed
  calls keep their ranges. Stdio LSP, API and MCP returned identical edits.
  The applied fixture copies formatted, checked and built. Lua 5.1 and LuaJIT
  agreed on initialization order and return values for all three source
  actions. All 114 selected LSP tests and 22 API tests passed, along with
  Clippy, the docs build and the AI tooling check. Two editor cases moved from
  fail to pass in the 640-case isolated inventory, with zero new failures or
  timeouts. Evidence under `native-standard-code-action-parity`:
  `import-qualification.json` SHA
  `cd55bcd16d481966d46f948a7d36befec6b873f09251f74e8fa947ac927f2874`.
  `import-linked-tests.log` SHA
  `ed05d1ddf1b5459353808233b748fdf42b88f879886a05fb3d6b3bba615244e0`.
  `import-api-tests.log` SHA
  `9101e84509d30599af2395cf5eb535396ff14261024985eedc99346dbb0b6dc0`.
  `import-inventory-comparison.json` SHA
  `a7b8706fc7497112d0214ef4081078971f529ab336e3286f3a1b8fab35e1a9c8`.
  The earlier stdio fixture also established two positive controls, the
  Object Pool constructor assist and the LÖVE colon-call fix. It identified
  open LÖVE constructor rewrites, named table type generation, expression
  extraction and inlining of stable bindings. `baseline.json` SHA
  `087c2c8bfeead6ee032b3183f63dedab5deae86f92d7a4284ea0ce6856fbc96f`.
- Checked stock LÖVE image and audio constructor calls now have shared
  `image`, `sound` and `music` assists in typed source. The native adapter
  qualifies the actual constructor and helper identities, the mode literal
  and copied source ranges. The shadowing and comment controls passed, and
  the repeated native code-action request checked zero modules. LSP, API
  and MCP returned identical authored edits. Both formatted fixture copies
  checked, built and parsed under Lua 5.1 and LuaJIT. Stock LÖVE printed
  `LOVE_HELPER_REWRITE_OK` with `902`, `902`, `static` and `stream` for the
  original calls and the generated helpers. The runtime fixture uses the
  playable WAV and Ogg files from `examples/love-full`. The feature tour's
  documented static audio placeholders could not be decoded by stock LÖVE.
  All 115 selected LSP tests and 22 API tests passed, along with Clippy,
  the pinned native code-action control and the docs build. The 640-case
  inventory recovered the constructor-assist fixture with zero new failures
  or timeouts. Evidence under `native-love-asset-helper-actions`:
  `native-asset-actions.json` SHA
  `670f52b1d3ccbbc851311df2a0ebaf7637abde962b4eb87bf56e2be4d11285e5`.
  `love-helper-report.json` SHA
  `a8fd9bf082d78408e592a73df61ab59e40b92132daf9ddd560fa25aaa0b06840`.
  `stock-love.json` SHA
  `5c3db70a743ca8a8cab25fc48ef158a8268ed5be45fdcf9020946d857853938d`.
  `love-linked-tests.log` SHA
  `4e7b12f19e6a9b955a5776dfd5e63d24dfab51c48d29509b374ff6345738dcd6`.
  `inventory-comparison.json` SHA
  `7a8ee922a0fe6e06dbc608ea361811e398ab7e61ae7ff586e2babc57795ffea1`.
- Standard Luau fixtures now exercise relative module destinations,
  prototype methods, an explicit exported type, the Object Pool constructor
  assist and cross-module value navigation. Find All References includes
  exact authored table keys whose values resolve to the selected exported
  function. Complete checked queries return an empty reference list for an
  unresolved symbol and report a refusal when a field has multiple or
  incomplete known declarations. The replay covers Signal bus identity and
  the rename capture and invalid-name diagnostics. A public-member rename
  edits its export key and callers. A local-function rename edits the local
  declaration and lexical uses. Both edit sets formatted, checked, built and
  returned `Ada` and `Bea` in stock Lua 5.1 and LuaJIT. The pooled version of
  the constructor fixture printed `100` twice in both hosts and bundled only
  `tuaobjectpool.lua` as a helper. The 121 selected LSP tests and pinned
  function and cross-module reference replays passed, including a warm
  reference query with zero checked modules. Eight cases moved from fail to
  pass in the isolated 640-case inventory, with zero new failures or
  timeouts. Evidence under `native-standard-navigation-fixtures`:
  `navigation-result.json` SHA
  `2ee8aa6b0fe30d2ff204464ec7eb9ed8fd5bc9f0138083e38b7b7ff2a8086545`.
  `rename-runtime.json` SHA
  `cc6064848b1b16e89b4190545b766cd91d4b28caadd79eff95848b5fb1478e6d`.
  `pool-runtime.json` SHA
  `f8bb69c9a65dc039bc78b986ba9ad62ef96ac0bee06b8ea37e3047b849f132dc`.
  `linked-tests.log` SHA
  `07136dd32879476de646a1f6dcb3f07798f3f857706b38bc18d5683a6b33918c`.
  `inventory-comparison.json` SHA
  `e4d02594514b16e02da84ad865d351f018c33b14a72149c660e236d56130258f`.
- Generate Type from Table Literal now takes primitive and nested record
  fields from the checked Luau binding in authored order. It chooses an
  available type name in the checked scope. The overlay control changed
  `Player` to `Player2` after adding a visible alias and reported no assist
  for a computed key. A repeat native request checked zero modules. Actual
  LSP, API and MCP returned the same two edits, and each fixture formatted,
  checked and built. Both stock Lua interpreters printed `Ada`, `100`,
  `true`, `4` and `6` for each fixture. The emitted Lua differed only by
  whitespace at the erased alias and annotation sites. All 115 selected
  LSP tests and Clippy passed. The isolated inventory recovered one case
  with zero new failures or timeouts. After the debug link ran out of disk
  space, the two superseded `discarded-stock-require-tua` and
  `marker-free-stock-editor-routing-trial-tua` executables were reclaimed
  after recording their hashes. The debug build then linked. Evidence under
  `native-named-table-type-actions`:
  `named-table-result.json` SHA
  `9b6aa5c2bbcde5af5bf4e6570f4989f2cab23db44f13c2752175502a557c31b8`.
  `native-record.json` SHA
  `6fbbc180678aef4be1a9c80d7ca7e938e9af614bb4394d13717fc97b752ad260`.
  `linked-tests.log` SHA
  `62fe80e34a6ee93e47189393b20b0f5770bdcb0921eaff24f4324a5b31b812a8`.
  `inventory-comparison.json` SHA
  `7603d0afed8d83138043a1865ad4cd0eb3af7ec8904ae865a7a46b2ff25a93bc`.
  `reclaimed-trial-binaries.sha256` SHA
  `6d2b397149734d2260039f0b88688839d1d70ff5938bb126b53a05a5508cbc08`.
- Expression extraction and stable local inlining now use the retained
  Luau AST, exact authored selections, checked scalar operators and
  lexical binding identities. Extract Local handles a complete single
  initializer and stable subexpressions. Extract Function captures inputs
  as parameters. Inline Local checks every authored use and refuses writes
  and potentially shadowed inputs. The mutation overlay produced no inline
  preview, and a repeated native query checked zero modules. LSP, API and
  MCP returned identical read-only edits for all three actions. Each
  applied fixture formatted, checked and built, then printed `12` twice
  in stock Lua 5.1 and LuaJIT, matching the original. The 117 selected LSP
  tests, 22 API tests, Clippy, docs build and AI tooling check passed. Two
  cases moved to pass in the 640-case inventory, with zero new failures or
  timeouts.
  Evidence under `native-expression-refactors`:
  `expression-result.json` SHA
  `e6e56cb5cd48ef397db48cdcd847ca2cd019d32d92ddc3a72c7e1bbda394c953`.
  `native-expression.json` SHA
  `1912b7c0fa3f3692c9b918d4cf37acbe56444011b1c24eea84b6c3bd8054bbc0`.
  `linked-tests.log` SHA
  `24b359fec02edbe7ce062080fa1a225a47cbde5ca7b4e9aebe58c5b741a9ef83`.
  `api-tests.log` SHA
  `a7df7a64cf4561a78ea4c4f7a3aee1f298b359ac8bb891345a638ca77a83564e`.
  `inventory-comparison.json` SHA
  `f37c2dbe065bf6908f51c6bd4904eb5c789999b7a05964211f168fd0a9e48286`.
- Standard value, type and module candidates now use complete authored
  identifier replacements when the Luau AST owns a token at the cursor.
  Selecting inside a partially written name replaces the whole name.
  Field, string and auto-import edits retain their existing ownership.
  The repeat native query checked zero modules and returned identical
  replacements in both typed suffixes, including CRLF and a non-BMP
  character preceding the edited token. The existing completion metadata
  and shadowing controls passed. Nine standard completion fixtures
  now pass, including keyboard-source replacement, LÖVE member and enum
  insertion, overlay documentation resolve and incomplete syntax recovery.
  All 112 selected LSP tests and Clippy passed. The 640-case inventory had
  zero new failures or timeouts. A separate warm native microbenchmark (160
  candidates, 50 calls per library during a concurrent build) measured
  p95 of 0.63 ms before and 0.83 ms with the extra edit metadata. Repeat
  the final quiet native and installed-editor latency gates as planned.
  Stdio LSP used UTF-16 positions and API and MCP used Unicode-scalar
  positions for the same authored substitutions. The resulting sources
  formatted, checked and built, and stock Lua 5.1 and LuaJIT each
  printed the preceding multibyte character and both expected values.
  Evidence under `native-standard-completion-fixtures`:
  `native-identifier-result.json` SHA
  `f9dbc66b3390546877dcd3c48c89e32a9d83c06f60b8ef48f39dca79256cf9e9`.
  `native-completion-controls.json` SHA
  `164c70d84e0160a3d59a3832ca1c23018cff42a56ccb777c4642c74eb74a8d3d`.
  `native-warm-identifier.json` SHA
  `612f6b68734642d6136217a39236cf69b53af1001dc3ba4498df70ba5c6ac68e`.
  `linked-tests.log` SHA
  `3a6aa4ab6440be90cc7da0b8578293384410e6e0afa60a8fb9ea72773c7cb4ff`.
  `identifier-stdio-result.json` SHA
  `c539552565833012997821d17fd9012be4a4349200cadee23ac0d14d6b6759dd`.
  `inventory-comparison.json` SHA
  `738b77905d26fe7be41c52c8d5f35f27edc1970d23429395bbdd96c08a264f2e`.
- The Document Function completion now derives parameters and explicit
  return lists from the retained Luau function. It supports simple
  authored types, declared varargs, and inferred scalar parameters with
  checked types. The generic parameter control and the marker inside a
  long string produced no snippet. The native replay preserved CRLF and
  indentation and repeated with zero checked modules. Actual LSP, API
  and MCP agreed on the replacement and placeholders. The LSP client
  without snippet support received no template. Applying the plan in a
  copy with annotation diagnostics enabled passed formatting, check and
  build. Stock Lua 5.1 and LuaJIT both returned `6` and `damage` before
  and after applying the comment edit. All 104 selected LSP tests,
  Clippy, docs build and AI tooling passed, and the 640-case replay
  recovered one fixture with zero new failures or timeouts. Completion
  inside typed LuaDoc type expressions is still an open parity case.
  Evidence under `native-documentation-completion`:
  `native-documentation-result.json` SHA
  `15b30e050ec588cfb484f9de37bb7b70bfd389b89a60387c08993b8e1b5dcd72`.
  `native-documentation-variant-result.json` SHA
  `250c01e004cec655ce8ff8f4532e4d78a2171240c153b704bd3d81e944c9f02f`.
  `documentation-stdio-result.json` SHA
  `47ca58312d108374a5447ed13a54b1a0a171f1712f9a05591de23047aa4ecb59`.
  `linked-tests.log` SHA
  `711fc26c91ef64b144a9fb1ef766a773d680d1d1274b89b6c76fc5292664c5fc`.
  `inventory-comparison.json` SHA
  `1bda07fb3d66f0c2990d5899f2490b0df97e2bd0477fee500423d959673ed0c8`.
- Typed LuaDoc type completions reuse the existing annotation context
  reader, a Luau comment token and the checked lexical scope. Ordinary
  type names use the pinned static Analysis archive's existing
  `autocompleteTypeNames` function through a local declaration. Qualified
  names read the checked imported bindings. No upstream source patch was
  needed. The local and imported type edits preserved the authored CRLF
  coordinates, replaced the complete selected token, and ignored the
  matching spelling inside a long string. The warm request checked zero
  modules. Actual LSP, API and MCP agreed on both edits, and the applied
  fixture formatted, checked, built and ran under stock Lua 5.1 and LuaJIT.
  All 105 selected LSP tests, Clippy, the docs build and AI tooling passed.
  The 640-case inventory recovered the LuaDoc fixture with zero new
  failures or timeouts. Evidence under `native-luadoc-type-completion`:
  `native-comment-type-result.json` SHA
  `e610b6bdd1928409eac1fa503aa6043641e4d3b93b8752ae8454234fcac5c050`.
  `annotation-stdio-result.json` SHA
  `748a9899e878c93d622e9b32fd72b3bbd48b3ca6125afe6404f5e5854d172e9c`.
  `linked-tests.log` SHA
  `04d743921534e3a19c62039c702d5cd868ba5c72529498362acf13c6b9157139`.
  `inventory-comparison.json` SHA
  `d87f5d1d4a2f3b23ba21ea3096987236b1f877c7037a37855892e338b9b15e47`.
- The inlay route replay qualified range and unsaved-edit behavior for
  loose, adopted and marker-free Lua, as well as adopted typed source.
  In the paired runtime fixture, the frozen server returned a local
  result type and call parameter hint from the authored Lua body. The
  current server rejected hints on that body because its paired declaration
  owns the module contract. TOML also returned an unclassified-entry
  error in place of the frozen empty list. Keep these cases open and retain
  the legacy inlay infrastructure pending a qualified replacement.
  Evidence under `native-inlay-route-retirement`:
  `before.json` SHA
  `7d5ce93e90e1bf0f2c0de8c876d2bfddf093c8f0b821dffc56bdceeeef1791db`.
  `frozen.json` SHA
  `bccb23c677072e2c3e141a540c1e54828c6138a4580af2f47984f63bb0a594b4`.
- A portable Lua runtime opened next to its paired declaration can now
  request inlay hints through the same retained Frontend as its importers.
  The open body has its own source identity and follows its current
  overlay. Importers resolve to the declaration. Paired runtime syntax
  diagnostics still use the stock parser, and workspace module and symbol
  listings preserve their declaration-owned shape. TOML inlay requests
  return an empty list. Two scheduling fixtures now exercise standard
  Luau through typing backlog and background preemption, and a new
  regression checks the paired runtime's authored hint coordinates and
  the importer's unchanged contract after an unsaved edit. The stdio
  replay saw one Frontend session. It checked zero modules for a warm
  range request and only the paired runtime after its edit. Opening the
  body advanced the revision with identical module and symbol listings.
  The paired-body and TOML responses matched the frozen server, and
  the other eight document cases matched the previous native artifact.
  The runtime copied byte-for-byte and printed `6` in stock Lua 5.1 and
  LuaJIT. All 115 selected LSP tests, 22 API tests, Clippy and the docs
  build passed. The isolated inventory recovered both scheduling cases
  and passed the new case, with zero new failures or timeouts. A second
  frozen fixture with LuaJIT `goto` exposed a remaining stock-only gap
  for literal local hints. Hold retirement of the legacy inlay path until
  that case has been qualified.
  Evidence under `native-inlay-route-retirement`:
  `linked-tests.log` SHA
  `d8d577d49d60bb27fb12cbda6a21d534064819a06ef5d55722e1e982391db1b4`.
  `paired-inventory-comparison.json` SHA
  `aeb79e6872d27b0bf0754c3f86292e9e9b13edf893c5a5dd37711d45ff333679`.
  `paired-runtime-result.json` SHA
  `3a1e5e740bd4178f735169f759d1ba594651785350017310485325eb59862675`.
  `qualified-routes-comparison.json` SHA
  `d0bd68e861cdfb559bf0262d3ac34e5ac8450e9eec2e8797d14a199c848c6bd9`.
  `paired-listing-result.json` SHA
  `d47d55d33dab308c8df613d14dea8872eee2af7633cdef47acba5916cef2c26f`.
  `opaque-stock-runtime.json` SHA
  `838b740fb83dc71382c40d9ae5b0ce2849a03e2bffd96814f236743c93aafd82`.
- LuaJIT bodies outside Luau's grammar now use the cached stock syntax
  tree to display hints for proven scalar literal locals. The scope map
  excludes later writes, and the hint converter uses the exact authored
  CRLF and Unicode positions. The paired declaration and the generated
  interface both recovered frozen hint labels and ranges. A LuaJIT body
  with opaque top-level control flow still reports `TL1013` to its
  typed importer. The runtime qualification uses a paired fixture and
  a generated-interface fixture with the `goto` inside a function,
  where the returned shape remains statically qualified. Both builds
  copied the authored Lua, parsed their emitted entry with Lua 5.1
  and printed `5` under stock LuaJIT.
- Shipping Core and LSP now exclude the legacy inlay engine and its
  inferred-annotation edit. The retained Luau route supplies inferred
  annotation edits in typed files. The stock-only route supplies only
  source-backed literal hints. The shipped debug executable no longer
  contains the legacy snapshot or current-file inlay markers. Its size
  changed from 153,430,984 to 153,557,480 bytes in this local debug build.
  All ten portable and unsupported-document protocol cases matched the
  preceding native responses after retirement. The stock-only protocol
  and both runtime replays also matched their pre-retirement output.
  The 116 selected LSP tests, 25 historical Core inlay controls, historical
  LSP build, shipping Clippy and docs build passed. The inferred-annotation
  quick fix passed using the retained Luau facts.
  Evidence under `native-stock-luajit-inlay`:
  `stock-inlay-result.json` SHA
  `81fbae9496522297d6528c0add9822e8bc516f2e669ee690ceebee91ae22a075`.
  `retired-routes.json` SHA
  `7fb9d1bde93ff77b141c0abf5be7a9be61bbc4687d424092f5a1444976508be5`.
  `inventory-comparison.json` SHA
  `01b23b3603c00cb69877242413eff6560805911c9b41b919525ae7904e91bc9d`.
  `final-linked-tests.log` SHA
  `229b5413a25859b438a2468ce997ad41331679aa050c3cfa761ea017100e8af2`.
  `core-compatibility-tests.log` SHA
  `8a9c00b4730a5affd2283a0d764b841c35ac99d3f93ee869736bc7002b03500f`.
  The optimized `make editor-regression-smoke` also passed. The
  post-retirement inventory had 555 passes and 87 failures across 642
  isolated cases, with zero timeouts and no case changes from the
  pre-retirement inventory. `editor-regression-smoke.log` SHA
  `0c58e3070d1fb61107c724af2e9d50cb0f930ea8ceec1634013935ba42ac0428`
  and `retired-inventory/inventory-summary.json` SHA
  `168c69369694e39d6d8cbcb1022ab8d73c333777d2a56c87653ec6a723a45de0`.
- The ordinary diagnostic replay found native leaf ranges for nested
  record errors and prototype method assignments. It also found a missing
  checked multi-return assignment error. The pinned `TypeChecker2`
  visits only as many destinations as there are written expressions, so
  it misses the later checked values from a final function call. The typed
  destination repro returned no diagnostic. A proposed minimal correction
  uses the checker's resolved result pack and checks each extra destination
  at its own range. Qualification remains open. Evidence under
  `native-standard-diagnostics`:
  `before.json` SHA
  `3f05d28d5672a7bc5b61cae6c553a4c51ed169b07d9d0860af162253db19d5af`.
  `typed-slots.json` SHA
  `5bd22632cea298045f33a0610b042a5569053a02e4f71861cde0bf74acf5b625`.
- The pinned assignment checker correction passed the native replay and
  the linked LSP regression. It checks later slots from the final
  unparenthesized call or vararg with the upstream resolved pack and
  subtype checks. A finite exhausted pack supplies Lua's implicit nil.
  Parenthesized calls and discarded results retain their previous
  behavior. The direct replay covers finite and variadic packs, prefix
  expressions, valid nullable destinations and a warm request with zero
  checked modules. CLI, LSP, API and MCP all reported the string and nil
  mismatches at their two distinct authored targets. Valid code formatted,
  checked and built with both artifacts, emitted byte-identical Lua
  and printed `1 ready nil 1` in Lua 5.1 and LuaJIT, including the
  counter for a single call. All 52 canonical projects passed formatting,
  checking, building and stock target syntax validation with the candidate
  linked CLI. Its binary SHA was
  `7477a1100d52499ade9e93dbc821c852ccc67664af2fb62c52b42e70990ae81f`.
  The 105 selected LSP cases, shipping Clippy and docs build passed.
  The isolated inventory recovered the assignment regression alone,
  with 556 passes, 86 failures and zero timeouts out of 642.
  Evidence under `native-standard-diagnostics/assignment-packs`:
  `native-build-replay.log` SHA
  `bac4dd457ff1f2bccf706044ae0e9381dea2632d9b90fd88e010b8661690f4f5`.
  `assignment-pack-results.json` SHA
  `f682fc496b9e2c2932ab263315408c02fe68135ad1885ddb018c77af3d1dad93`.
  `assignment-stdio-result.json` SHA
  `a670cba6c3907e765216ce3cb49dddfbd13afe5482db4659a19119c80042056c`.
  `canonical/report.json` SHA
  `6788dd155f4f24610832c1ad7707a1579cbd822e7901e703b1683d8dea64e30e`.
  `linked-tests.log` SHA
  `8d7db14d59a21dafcde34a0dfe2b8312b4d17cd5f8e88184336f4b780e3af7cc`.
  `inventory-comparison.json` SHA
  `8b5e4cc4faf9291bc9856d6226044c00f9dedd270016130ed101607a2c3ab314`.
- Parser recovery now suppresses the unused-function lint on a zero-width
  recovery name and the indentation lint on an empty expression at the
  same parser-error range. The check uses retained AST nodes and the
  upstream parser sentinel. An actual unused function and an authored
  indentation warning still appeared in the stdio replay, including an
  unused function in a buffer awaiting an expression. Local and global
  reserved function names kept their authored keyword errors, and the
  EOF after a prototype kept the correct zero-width position. CLI, API
  and MCP agreed on the reserved name and EOF errors and both authored
  lints in valid source. Their strict invalid-source mode emitted the
  syntax error alone. The docs build passed. Seven
  standard Luau fixtures cover those locations, prototype methods,
  nested record leaves, the flow type of a reassigned local, unrelated
  comparisons and function contracts. These use upstream diagnostic
  wording and severity. The old nested breadcrumb and parameter-specific
  wording changed to upstream type messages, with the failing authored
  expression still selected. All 112 selected LSP tests passed. The
  isolated inventory recovered the seven cases with zero new failures
  or timeouts, for 563 passes and 79 failures across 642 cases.
  Evidence under `native-standard-diagnostics/recovery`:
  `editor-recovery-results.json` SHA
  `f8fa2756087c24c48c16b9457d914202409b74d5779a0ccd0c3d447384e05e2a`.
  `recovery-transports.json` SHA
  `0d918148f5d468e78e1a7ae1e4dbdcdc4addb281af1ae39e317e9a78b3bbc992`.
  `linked-focused.log` SHA
  `c7723a41e0460fd66bc5e0f6c322c534f035e824e2204f7b803f2301fd037264`.
  `inventory-comparison.json` SHA
  `b59e144054e0658e847509eac06a2c47362d82b180f93f83b95f43cb5a8ddb1f`.
  The all-target CLI and LSP Clippy pass completed after that commit.
  `clippy.log` SHA
  `652123d0374a040d6cdd787452622a82db55bc9e9c25b72f92c911238e895653`.
- The existing optional local sequence ranker runs over Luau's real
  binding and property candidates in the shared Core query. It preserves
  checked types and the upstream expected-type groups. The scorer uses
  the configured candidate and time limits and bounds its Unicode
  context at a UTF-8 boundary. The stdio replay switched ranking on
  and off in the same open buffer, kept exact candidate details and
  matched the default ordering with a zero candidate budget. This
  happened in one retained Frontend with no rebuilds, checked modules
  or recomputed module resolutions on the four queries. The medium
  fixture ranking smoke, targeted configuration regression, 105
  selected LSP tests and shipping Clippy passed. The 642-case inventory
  recovered the sequence-ranking case with zero other changes or
  timeouts. Evidence under `native-completion-preferences`:
  `baseline.json` SHA
  `c573a628bf20e0ee670e33ecad3a389fadabee183f9605b18acf8b819cd0aee4`.
  `candidate.json` SHA
  `195579d023bba5c9100ca2a92c9fdd44b2dde0a8c2e883c7862b19d689d6e05c`.
  `candidate-health.json` SHA
  `3d85f296b9c430b64b1176401d55532481bf09e48aa0b20557444aed6354f93e`.
  `sequence-related.log` SHA
  `93df44ef6551cfcafacf805bc1b03510d40e234670222db19c211423090310e4`.
  `inventory-comparison.json` SHA
  `c3009c6b7c61e38610c63bc019e5d4784d03b77362f8a083334a0620b67764a0`.
- Adopted workspaces again load file-scoped adaptive completion counts
  and apply them within Luau's checked candidate groups. Saving a file
  records receiver, access, call and assignment counts from upstream AST
  facts. It uses the matching retained scan when available and can parse
  the single saved source on a cache miss. An unsaved edit writes no
  statistics. The existing statistics file and reset command retain
  their formats. The reader has a two-MiB input bound, and existing
  expiration, workspace ownership and entry limits still apply.
  The native comparison found byte-identical ordinary scan facts after
  removing the new assignment flags. Its CRLF and Unicode fixture
  distinguishes authored accesses from comments, strings and type-only
  uses. Stdio confirmed seeded ranking and reset. An actual save,
  restart and watched deletion preserved then removed the expected
  statistics, and the formatted runtime printed `7 true` under Lua
  5.1 and LuaJIT. All 108 selected LSP tests, the medium ranking smoke
  and shipping Clippy passed. The 642-case inventory recovered the
  adaptive completion case, with no other changes or timeouts.
  All 52 canonical projects passed formatting, checking, building and
  stock target syntax validation with candidate CLI SHA
  `1cb1a6e3821fcbe3ce9fd3743eb95b5d0328f4d46f90f0ac1e7d6e5b5b825b40`.
  Evidence under `native-adaptive-usage-ranking`:
  `native-usage-replay.json` SHA
  `8d6d459ba1b6f1cba7813906d9cc5a0be908bb6437584bee92fbdb1a29f73f1d`.
  `candidate.json` SHA
  `a962776085c216f73fdfdae9bc7ff3f87fbc1fd6cd9eadf9df2b9a87c2c2b798`.
  `saved-observations.json` SHA
  `d6fad1b58c718238ebbe38ba2b3f9dc8e2628f5397156d4b2351a5d5830e2d85`.
  `canonical/report.json` SHA
  `463e27a3863f272cdd8cefa99d2e3e0d89c574a1d75b3245259a772ee8ac04df`.
  `linked-adaptive.log` SHA
  `cf06d83da9e10d57ddb01a39e3b6dbcf4c33ecf358d5291b1e8d11061768004e`.
  `inventory-comparison.json` SHA
  `382f6f5f2d2e8b927068d1f3e48597fceb719ab6c20cf6253649b8ee5e64beb3`.
- The optional multi-token menu again offers vector initializer,
  expression tail and method-chain edits on standard Luau. The existing
  local suggestions now validate edited bytes with the pinned upstream
  parser. They keep the authored insertion point and the existing
  configuration bounds, and use no project type check for candidate
  validation. The setting defaults to off.
  Actual stdio requests suppressed suggestions in a comment and a long
  string and rejected an edit that left incomplete syntax. A plain
  Lua buffer omitted the implicit vector helper. The three accepted
  edits formatted, checked and built, then printed the expected vector,
  nil or method output under Lua 5.1 and LuaJIT. All 107 selected LSP
  tests, seven Core controls, the medium ranking smoke and shipping
  Clippy passed. The
  642-case inventory recovered the multi-token case with zero other
  changes or timeouts. Evidence under `native-multi-token-suggestions`:
  `baseline.json` SHA
  `e217f4b2d9188879eb5fc2eca8ac710ef8306745169020bf2edbd1a9ac6346ef`.
  `candidate.json` SHA
  `f19ca76ad219812979fce7de36d1d7f3dcff65181f2350a61c6fdd76f299b5d7`.
  `linked.log` SHA
  `c1807fd1a21966efa59c0d7c08f43c38395370590614a0435e32dc2da09ff9bc`.
  `core-focused.log` SHA
  `dde47e76880f4299ac6c6c782a66a1653c01b159697d1407e91d093f99e54c85`.
  `inventory-comparison.json` SHA
  `5c631c1709a53c21f0e3e9fcc054934ae7748c4b8da307f2bb9b4dda8319c97b`.
- The uninitialized-local diagnostic remains open. The pinned
  linter detects locals that are never assigned. The frozen Tua
  diagnostic also detects reads before a later or conditional write.
  An offline probe against the pinned Luau dataflow graph recovered
  all eight expected reads, including a compound assignment,
  shadowing, conditional and loop writes, captures and grouped
  result packs. Complete branch assignments, a repeat-loop write
  and a local function assignment stayed clear. The probe supports
  an observer on the graph Luau already builds for each dirty module.
  A proposed pinned observer still needs production qualification.
  Evidence under `native-standard-diagnostics/uninitialized-dfg`.
  The probe's `result.txt` SHA is
  `b2e3fae1277e0b82add97bb53d7cffa0a7e9f957ec7443695fed4efce6b96289`.
- The pinned production Frontend now offers a read-only observer on its
  existing dirty-module dataflow graph. The retained analyzer publishes
  `TL4045` at the first authored read that can reach an implicitly nil
  declaration. Result-pack filling, explicit nil, full branch assignment,
  lexical shadowing and captures were covered by the probe and replays.
  CLI, LSP, API and MCP reported the same eight ranges in the Unicode
  and CRLF fixture. The warning, fatal and disabled policies passed,
  along with `--!nolint UninitializedLocal` and a subsequent unsaved fix.
  The warm replay checked zero modules. The unsaved fix checked only
  the changed module. The positive program emitted identical Lua and
  printed `7 nil` under Lua 5.1 and LuaJIT. All 105 selected LSP tests,
  shipping Clippy, the docs build and the auxiliary release, schema and
  model-contract drift checks passed. The inventory recovered this one
  case with zero other changes or timeouts.
  The 52 canonical projects passed formatting, checking, building and
  stock target syntax validation with candidate CLI SHA
  `58cb4cda476bf328c0cbc9b12242956fef6e35875bc2de3fcd71ce39741fc0c9`.
  Evidence under `native-standard-diagnostics/uninitialized-dfg`:
  `native-diagnostic-replay.json` SHA
  `bb3ce7c34f2196f95a46cb40dc1e243e115e1d44d5a890e5ea0b8c61f5ac7a38`.
  `diagnostic-replay.json` SHA
  `2b42c1043d2e8ae646ce4491dec6735e12674927d70124192ca773ef0fed9836`.
  `policy.json` SHA
  `1325c4a9b5fa75f3d9af1bba1b7223b1491d5f8816e3e06999ffae3e7ba45324`.
  `qualified-linked.log` SHA
  `77f254300903f521b63c5ae6d4d9ad2f6f15b73ac87d1acee3805b7dac6e5528`.
  `inventory-comparison.json` SHA
  `f4b65de8a00e99d3c2c3ddb89d606cc74e2a68096ac298bd399ea54b7e5a3770`.
  `canonical/report.json` SHA
  `a8dc8413fee476100160b3a3b14c84984331bd74009c7ace830b5a9be3a772f0`.
- The mixed-suffix contract replay confirmed that checked structural
  callbacks follow compatible and incompatible dependency edits,
  closing a buffer restores the saved contract, and watched deletion,
  creation and rename refresh resolution and types. An incomplete
  provider changed the consumer's checked signature and produced
  spurious return and require diagnostics. Keep the incomplete-contract
  parity case open until the retained frontend can preserve the last
  checked interface for importers and still diagnose the provider's
  current buffer. The recorded replay is
  `native-structural-contract-refresh/contract-refresh-before.json`, SHA
  `053b8c0150737abf5a0c4304be6df8e491e4287be0d14382ebac5c23fe45c864`.
- Four former protocol lifecycle fixtures now exercise a mixed-suffix
  structural contract with an annotation-free consumer callback. They
  verify authored diagnostic ranges, deletion, creation, repeated rename
  churn, and closing an incompatible overlay before or after diagnosis.
  All 108 selected LSP tests passed. Those four cases passed in the
  642-case inventory with zero other changes or timeouts. The actual
  stdio lifecycle replay matched the prior native artifact. The mixed
  fixture formatted, checked, built and printed `0` under Lua 5.1 and
  LuaJIT. Its ordinary require emitted under the canonical runtime key.
  Strict CLI checking and building rejected an incomplete provider,
  and the prior emitted entry kept its bytes.
  An independent pinned-resolver probe supplied the provider's last
  checked module to both value and type imports. The consumer retained
  its `number` return with zero diagnostics, while the current provider
  retained its syntax error. This verifies the interface strategy
  before integrating it with the retained Frontend and source lifetime.
  Evidence under `native-structural-contract-refresh`:
  `final-linked.log` SHA
  `4a75b1c6a3334f3053b4a391e3560a982ff4a02a952f4071bcbd3d74ccc6f011`.
  `inventory-comparison.json` SHA
  `acb4af4707e04394ec351b550782d0af70dba45cf9223d5ea7a516dcdd6db774`.
  `stock-contract.json` SHA
  `94eedb1bf062382069c80ca10428faa8df0b69fed797b7cec234c532f9a9dfc3`.
  `retain-interface-result.txt` SHA
  `606009a9b014110deccd82b95ffcba96d7c9bd887ea89beba3453ea8ddd6570e`.
- The pinned Frontend supports a host-selected import interface in the
  ordinary solver for value and type imports. The consumer module owns the
  borrowed checked module. The host only selects it when a dirty provider
  has a parser error and its checked public interface is incomplete. A
  bounded read of the returned type pack and exported type graph identifies
  recovery errors, including a broken nested alias with a valid return.
  The live provider keeps its parser diagnostics. A complete public shape
  recovered despite an unrelated syntax error immediately reaches
  consumers, and becomes the eligible interface for the next edit.
  A prototype initially retained older members on every syntax error.
  The factory and service regression now preserves the new members
  through all three import edges. The source range replay also verified
  that navigation omits an old property range moved onto a comment while
  still finding the current alias and unchanged property ranges.
  The two-edge native replay kept the annotation-free consumer type at
  `number` through an incomplete provider, with no separate Frontend and
  zero warm rechecks. A cold incomplete source had no earlier checked
  interface. Strict preflight still rejected it. The build preparation
  verifies the patch at SHA
  `8d5383260a9b72089228c2a369d28c24234711ee8e8394b09fb1396579a0d0d2`.
  An incremental rebuild initially mixed old and new native header
  layouts. The Analysis target now explicitly depends on both prepared
  ABI headers and the qualified rebuild recompiled 76 translation units.
  All 111 selected editor cases passed. The full inventory recovered
  the incomplete structural contract case, added a passing navigation
  case and recorded zero other changes or timeouts.
  The linked stdio server matched the native diagnosis and refresh
  results. In the mixed-suffix ECS replay, `query:each` inferred the
  imported component payload without parameter annotations, retained the
  numeric schema through a broken edit and picked up the string schema
  through an unrelated trailing parser error. Closing the provider
  restored its saved schema. The formatted and emitted ECS fixture
  printed `3` under Lua 5.1 and LuaJIT. The structural callback fixture
  printed `0` under both interpreters and preserved the previous build
  when strict checking rejected incomplete source. All 52 canonical
  projects formatted, checked, built and passed
  stock target syntax validation with CLI SHA
  `01f1bd813b68a7e72c95af1397b02e87b8b538e4bea4fac79ba57844a44ccb53`.
  Evidence under `native-structural-contract-refresh`:
  `native-retained-interfaces.json` SHA
  `a7b9b27e4c832759155fce3a35f978a1ffa5b8dbe978377c67c8bb12594d042c`.
  `recovered-public-types.json` SHA
  `acadd56334d9c4c3a259e8fc665ab331b8ff5f5a6e7249461376014cf0f6891c`.
  `incomplete-navigation-after.json` SHA
  `298ba72ade91e5cca51d91065ee365bca608a02e294116228034ae7255b51c0d`.
  `retained-public-linked.log` SHA
  `df1f899b24dfcd0bc296d46c2a552a4f3a0aff01655e7f973a5683f3d6520b14`.
  `retained-public-inventory-comparison.json` SHA
  `abae79f08fd50ad9a9fff425fb7bad3d3698d9eb2240c141ea2681c4befa9b2d`.
  `retained-public-ecs/ecs-retained-contract.json` SHA
  `00a1e6cdc38f3513531efe8400726b7fcad4a6c1975dc905dcbd89f2334a48d4`.
  `retained-public-stdio/contract-refresh-before.json` SHA
  `621049efb42210415d2c5a2dc4dd2997841d47368440a90994d570cc2f2a0d79`.
  `retained-public-stdio/stock-contract.json` SHA
  `5f2379eba367ab5f93f174d42df6722b7fa9f4c754a26a32a369d6ba7a9319ee`.
  `retained-public-canonical/report.json` SHA
  `311334535a9d25a53500d640554c03ae249aaedda22e3e9de53d7c70e72fbf26`.
  Shipping all-targets Clippy and the docs build passed.
  `retained-public-clippy.log` SHA
  `c0b617eae477b38ae4726bc457f4756b6ee4579a5ab4f10a4d8a6ff3d0d99d06`.
- Ten project pattern corpus fixtures now exercise adopted workspaces
  in the shipping editor suite. They preserve debounce and coalescing,
  generation and individual file freshness checks, cancellation,
  background consolidation, disposal, deletion tombstones and client
  request capacity. The actual stdio server started with the corpus
  disabled, discovered and merged 33 mixed-suffix files after opt-in,
  coalesced nine edits into one file build, removed a deleted stock Lua
  file, restored it on recreation and cleared the corpus when disabled.
  The typed fixtures passed formatting and checking. All 15 selected
  tests passed, and the full inventory recovered the ten cases with
  zero other changes or timeouts. Evidence under `adopted-pattern-corpus`:
  `linked.log` SHA
  `563eaa86e9d964f4bb2091eccaae8640dc911f10c593e429e3f4a4eaada1923c`.
  `stdio-pattern-corpus.json` SHA
  `457fc3fd31551df17ddb132089b685d8eef3efd7561beca179b82b061fcbcfc6`.
  `comparison.json` SHA
  `befe87b78038f1b4c5a9ac68423d0fc9c9cf8d01878d34ce82fc8aba74689728`.
- Six former protocol diagnostic fixtures now verify mixed-suffix
  structural callbacks, including annotation-free inference, a missing
  method at its authored table, watched dependency replacement and
  queued generations that replace a contract or rename its re-export.
  The actual stdio server discarded superseded edits, reported the newest
  callback mismatch on the function range and reported the missing method
  on the empty table. The earlier runtime replay checked for the absence
  of the original relative require spelling and recorded it as erasure.
  The emitted Lua retained the ordinary require under its canonical key.
  The corrected runtime control verifies that load and its side effect
  under Lua 5.1 and LuaJIT. A separate `index<typeof(require(...)), ...>`
  re-export over both declaration suffixes emitted no require and no
  declaration Lua. Its callback ran under both interpreters. All 11
  selected editor tests and focused Clippy passed. The full inventory
  recovered the six cases with zero other changes or timeouts.
  Evidence under `structural-diagnostic-generations`:
  `linked.log` SHA
  `ccb8bb851b4cc945de6a8345df4c314c8168343a5906c01d4e8d05a7ed9d0b06`.
  `stdio-generations.json` SHA
  `bdea376722c2fbc8cf37338b2b6041349f6ddf8b8b91957d31efb0c6b06e0918`.
  `comparison.json` SHA
  `65b798bd060a2e76e2ab91ab9b812ba989cc81fd51adf92e102c00736386c366`.
- Four in-flight diagnostic fixtures now withhold actual worker results
  from adopted mixed-suffix workspaces while the dependency changes. The
  tests confirm that each old worker saw the intended signature or
  missing import before the edit, close, deletion or creation. The
  coordinator discarded those results and the retry published the current
  authored range. The close scenario retried only the open consumer and
  creation checked the new disk provider and its consumer. All 15 selected
  tests passed. The full inventory recovered the four cases with zero
  other changes or timeouts. Evidence under `structural-diagnostic-workers`:
  `linked-final.log` SHA
  `497c3f08421553257341287b36a3fd1e64a6db2d05241b2d11d7b25fc414cf46`.
  `comparison.json` SHA
  `93424a6e3fa5d0920dff126aba3c25ba11817ff5e7413fab99c9e34714d6f1be`.
- A separate stdio probe over two declaration re-exports confirmed
  exact callback mismatch refresh, deletion errors at the first
  unresolved require, and clearing of errors after each recreation.
  A missing literal key in an `index` type expression produced cascading
  diagnostics through both forwarding modules, including spurious
  complexity diagnostics in the consumer. Keep this case open until
  the underlying error and its recovery propagate coherently. Exact
  pinned Luau rejects a dependency cycle even between type-only modules,
  consistent with the documented shared-declaration migration pattern.
  Evidence under `structural-dependency-churn`:
  `probe-reexports.json` SHA
  `6307ad29f20fb9ee81f8cdce99c62f00497ec9e0d4f2e5ab5c0e5c04b9c251b3`.
- Eight scheduler fixtures now exercise the retained Luau diagnostic
  lane. A large source published only current diagnostics, and a
  project over the previous asynchronous threshold still checked only
  its open entry on the worker. No retained check ran synchronously
  on open or save. The saved overlay returned the exact string range
  and a later edit invalidated an older save job. Diagnostics preserved
  client request capacity, and completion returned the current table
  member before the held background request. All 12 selected tests
  passed. The full inventory recovered all eight cases with zero other
  changes or timeouts. Evidence under `adopted-diagnostic-scheduling`:
  `linked.log` SHA
  `5e534c27cdb1dded53ea8c1b6e141af238124bc0a58ae0309665f803f7289c04`.
  `comparison.json` SHA
  `6164a78fd144a00a1f60cdc9988284fcc45749314ba2b227b2e994686ee28cee`.
- The pinned final checker now recovers a proven missing literal
  `index` key on a sealed record with Luau's existing error type. The
  original diagnostic retains its operands and authored range, and the
  built-in index operation preserves that error through subsequent
  projections. The candidate produced one primary diagnostic where
  the earlier native replay produced 14 across the relay, API and entry.
  CLI, LSP, API and MCP agreed on the diagnostic. The warm editor pass
  checked zero modules. Direct, generic and union positives retained
  `number`, `number`, and `number | string`, respectively. The nested
  invalid control retained the error type. An independent assignment
  mismatch remained visible. The two-edge fixture also verifies
  authored error ranges, callback inference and repeated declaration
  deletion and creation under both suffixes.
  The positive control emitted identical Lua with zero declaration
  files or runtime requires, and printed `0` under Lua 5.1 and LuaJIT.
  Strict checking and building rejected the broken export and preserved
  the previous Lua. The offline patch preparation verifies both sources.
  Patch SHA `10b647fcb4f011fdab12fe5d7b2ac3c11e8ca75a879175b75b7fac5f3a6c54b2`.
  All 119 selected editor tests passed and the inventory recovered the
  one re-export case with zero other changes or timeouts.
  The docs build passed. All 52 canonical projects formatted, checked,
  built and passed stock target syntax validation with CLI SHA
  `f64d5cce5c34e7fed16ab408d1d8c232a4ad848b64bb44acd3f81f1b05b9fff4`.
  Evidence under `structural-dependency-churn`:
  `index-recovery-probe/report.json` SHA
  `1944d186f47b6c58b11a029bb2311d8928a8d317ef7b8a3b98e32705a5f94331`.
  `index-controls.json` SHA
  `782ccf97b24f3a90f4c3ff4c8b35b73ddbaca7eb281fed6f96346a444cef9543`.
  `qualified-transports.json` SHA
  `05544d4bdfd4e5e4ee09f0121ba1d28a4dcaa7a2216c263072040a702d8cce53`.
  `qualified-linked.log` SHA
  `e39d0ba5dc9260126f83df197577140fbba44844ab57837e4218c19622487f47`.
  `comparison.json` SHA
  `4a625b8b7e7a4a762cd0c5a6510b6e5cc9ce0f9a3ffb425e21f83bca2d98eb08`.
  `qualified-canonical/report.json` SHA
  `ea83b6b2edd2596ecbe8822c93f8ab5f2900e8b923e4134b5bb76cd97aca4149`.
  Shipping all-targets Clippy passed. `qualified-clippy.log` SHA
  `746dc3b285b9373f9b8f4cbfc9d8f2dc90447c34e6e1163c9fc71a5a9b38b7be`.
- Nine older completion fixtures now cover standard Luau receivers,
  imported structural methods, generic constraints and type arguments,
  and checked LuaCATS fields in incomplete buffers. They assert authored
  replacement ranges, exact types and reuse of the current native snapshot.
  The actual stdio server completed inferred receiver methods, followed a
  factory result through three mixed-suffix edges, and picked up the new
  provider field from an unsaved edit. A separate warm hover checked zero
  modules. The formatted factory emitted Lua that printed `98` under
  Lua 5.1 and LuaJIT. The raw generic editor control checked both a
  structural intersection and a generic interface, including incomplete
  function bodies and initializers. All nine selected tests passed.
  The full inventory recovered those nine cases with zero other changes
  or timeouts. Evidence under `remaining-completion-parity`:
  `linked-final.log` SHA
  `a35353f3f0d2bf699e99b3baf723d28190d645b6ea1d8e16f85110ebc16c567a`.
  `qualified-completion.json` SHA
  `edcc18ec6689e9d6642941bf94aaa3566490a01fedb84553d1b91ba7fd82ce35`.
  `generic-completion-probe.json` SHA
  `ca2fead3dc72401ddccc51c28bd40cd1324ce2b3b836c8102ef42edf3556126e`.
  `comparison.json` SHA
  `58886ed4dd07054db5a5b32d65196dc594a0446b0a5ff75f26111aec0ab91dc9`.
- Native ordinary completion now uses the checked, visible scope binding
  and its authored range to break ties between equally ranked items.
  The source walk is bounded and the existing semantic groups and usage
  scores keep their priority. The Core order and LSP sort keys agree.
  Stdio placed the two matching number locals in nearest-first order,
  replaced only the authored prefix and preserved the native standard
  library call snippet. The warm request checked zero modules.
  All 115 selected editor cases passed, including local and game-domain
  completions. The medium completion ranking smoke passed. The full
  inventory recovered the ranking case with zero other changes or
  timeouts. Evidence under `native-local-completion-ranking`:
  `linked.log` SHA
  `69689bb253d691cc89c644fadfaaded38d87bdee4c32bf5d81b781c49a43b99a`.
  `stdio.json` SHA
  `7abca29ecdab7793a8e3b3fdcbfe4076c169385a953ea9b8e746aa4c81b7cdb6`.
  `ranking-smoke.log` SHA
  `4b5be9e876a69ddf30c9dcffd46f50de4d588d323375c08bbfae254cc7ce528f`.
  `comparison.json` SHA
  `d822f1eb8880528a663aad2b41a2496571afbf207e14d93284a0d578384efcef`.
- A separate native navigation probe confirmed imported structural
  method definitions, documentation, signature help and checked
  references through an authored type declaration. It exposed remaining
  gaps for type definition at local declarations and primitive member
  uses, implementation lookup across structural contracts and
  cross-module references to runtime globals loaded through a require.
  Keep those behaviors open before retiring the corresponding legacy
  fixtures. Evidence under `native-navigation-parity/navigation-probe.json`.
- Native type definition now resolves a local declaration's checked alias
  and the authored property declaration for a primitive member. Function
  references follow a global with a checked runtime import and an exact
  authored function body. The actual stdio server followed an unconditional
  loader, excluded local shadows and conditional loaders, and restored the
  saved reference set on close. The emitted loader ran under Lua 5.1
  and LuaJIT and printed `Ada`. The focused adopted suite also checked
  renamed record fields, inferred array receivers, imported method docs
  and signatures, and direct function implementation locations. All 113
  selected editor tests passed. The full inventory recovered eight cases
  with zero other changes or timeouts. Implementation lookup across a
  structural method declaration remains open.
  Evidence under `native-navigation-parity`:
  `native-navigation-probe.json` SHA
  `c4fe1128fc740a28d394462a927ea435e9e46ec9b35e8b6faed482cf43f3a190`.
  `qualified-navigation.json` SHA
  `2c9bc95d9cab847af1bde17b5154ccc65153490b26420afd08d09fa173837bbe`.
  `linked-final.log` SHA
  `aee802ed25b62232a098ea16f0f5f3177b6b9b86b37977d0d87e98ebcd4cc3fe`.
  `comparison.json` SHA
  `7a0d0cd413c1c5e922382b26d5a224546a4da7fc949130bf6aaf3718023c351f`.
- Seven adopted editor fixtures recovered diagnostic lifecycle coverage.
  Push diagnostics replace earlier syntax errors and coalesce rapid edits
  into the newest exact asset range. Pull diagnostics check the current
  snapshot before the background refresh and retain complete results under
  input backlog. The coordinator defers native checks to the worker and
  current document symbols stay responsive. Deleting one side of a cyclic
  type import clears the stale cycle and reports the missing authored
  require. Recreating the provider with an acyclic contract clears those
  diagnostics and restores the numeric result across both suffixes. The
  formatted fixture passed strict check and emitted one file with neither
  declaration modules nor runtime imports. It ran on Lua 5.1 and LuaJIT.
  The positive fixture uses an acyclic provider. The separate nested `index`
  control exposed delayed contextual inference, including an open return
  pack in intermediate callback hover and a cascading complexity error on
  a deliberately incompatible callback. Keep that precision case open.
  All eight selected cases passed. The full inventory moved to 627 passes
  and 16 failures out of 643 cases with zero timeouts or other changes.
  Evidence under `adopted-diagnostic-lifecycle`:
  `linked-final.log` SHA
  `2174e4ba98001826d57aff3cbd131d58bde5578d8187f0599fa199903be675d9`.
  `stdio.json` SHA
  `25ee451a041b42fdf0430fec79b76542a45cf85455cc56c4cbce0257808e8bbe`.
  `restored-type-provider.json` SHA
  `01a97ee298b26e7558f72e7681e04c960c54d2420dfbc99d6b128d3086b34cf4`.
  `incorrect-contract.log` SHA
  `07dd03f54067d421f0a772942a7392e0237583845ddc3959de8d93536aea1009`.
  `comparison.json` SHA
  `991557c9f231821c20d98d32d86ecd7d08a0dd0155a2a1756f15763402b831b3`.
- Go to Implementation now has a shared native operation. For an authored
  structural method it finds checked contextual constructors in the bounded
  reverse require closure and resolves their actual authored callbacks.
  Concrete function queries reuse the existing call hierarchy provenance.
  The fixture retained method docs, definitions, references and rename, and
  located an identifier key and a quoted key in separate source suffixes.
  A same-named untyped field was excluded. The raw probe checked only the
  two new dependents on first lookup, zero modules on repeat and one after
  editing an implementation. Lookup from the contract itself also passed.
  Actual stdio removed and restored the edited implementation across an
  unsaved overlay and close. The formatted fixture passed strict check and
  ran on Lua 5.1 and LuaJIT. All 69 selected navigation and call hierarchy
  tests passed. The full inventory moved to 628 passes and 15 failures out
  of 643 cases with zero other changes or timeouts.
  Evidence under `structural-implementation`:
  `linked.log` SHA
  `24c1a913a60926d832e0309e37c8cc244c2d6a2bbda9173b095234efb7f0d09f`.
  `native-implementation.json` SHA
  `cb46a48ce4408375535b70210e0ba4bb662a602c8c7dce4c601b491fcc6e5847`.
  `qualified-implementation.json` SHA
  `adb922e617f2634abf8037ae0246dcb757b2734239ab9b6fbc439b3947b60250`.
  `comparison.json` SHA
  `d9eab09ac7ce54b5a4ed430218af9b7b7f171ef6e24a5b2d9526ef3ee17043b6`.
- Adopted checks now cover single-document invalidation, lexical visibility
  of nested structural aliases, isolated invalid callable type declarations,
  declaration-only required fields and generic structural conformance across
  mixed-suffix imports and a re-export. A no-op overlay preserved the
  analysis revision. Editing one file checked and validated one module,
  with zero work on the untouched sibling. Generic invocation inferred the
  accepted receiver's numeric `hp` and rejected the inferred string callback
  at the exact caller argument. The diagnostic ranges were verified over
  actual stdio and the positive declaration-only and generic controls ran
  on Lua 5.1 and LuaJIT after formatting, strict checking and emission. The
  declaration-only control emitted neither the interface nor a runtime
  import. The full inventory moved to 633 passes and ten failures, with zero
  other changes or timeouts. Seven related diagnostic cases and three
  structural implementation quick fixes remain open.
  Evidence under `adopted-structural-diagnostics`:
  `linked-final.log` SHA
  `2dc5119ce0cf10a6a1e599beb2c836483029525468f15b524880daf75afa6`.
  `qualified-diagnostics.json` SHA
  `617118a988750ce10e7b812857a60a4f558b0914a6fd2d9fb6b2fa594bc5e659`.
  `qualified-generic.json` SHA
  `061fb9864aa4d600ba2a5c948ca1949e0af8823ed7dcbda3080d8bbac361213d`.
  `comparison.json` SHA
  `915935aede04b808611cc20f6106a40110669e9840588b37f64779217fb3b065`.
- Native structural diagnostics now link to exact authored required fields.
  The pinned checker retains the top-level field identities from its existing
  subtype reasoning. Core combines them with checked field locations and
  contextual callback assignments. The raw before-and-after probe preserved
  upstream messages and primary ranges. The editor fixtures cover parameter,
  arity, variadic, return and multi-return mismatches, two-part intersections,
  and authored UTF-16 ranges with same-line Unicode. A mixed-suffix fixture
  verified both links through LSP, API and MCP and revalidated the exact source
  range after a provider overlay and close. The positive version passed stock
  Lua 5.1 and LuaJIT. All 134 selected diagnostic and navigation cases and all
  52 canonical projects passed. The full inventory recovered seven cases,
  leaving 640 passes and three code-action cases open with zero timeouts.
  Evidence under `structural-diagnostic-origins`:
  `linked-final.log` SHA
  `48b0586cb5ea7afa48dfab6bc6fba9a33d686a1e81446fa060f166152b198cb0`.
  `native-related-origins.json` SHA
  `1ce5b52ad6d7bcd2965d2906437da96e67b6f8600458686ae6804ddc00d2f5bb`.
  `qualified-related-origins.json` SHA
  `41e36ad662f0a5e56ca30b49712aea6112ede618b2de6baa34ea44998cae1675`.
  `canonical/report.json` SHA
  `8f3f35438e6015703b7fbfdb9faa9e35f9ee9c2d4597eb2cb3c84671157e7b29`.
  `comparison.json` SHA
  `2918a880030b6f6ebff76cc2a6687ffc6661760c712538c3ebac66d0ade6d9ba`.
- The missing-record-method quick fix now restores the final three editor
  parity cases. It preserves existing callbacks and imported documentation,
  emits checked throwing stubs for the unambiguous missing fields, and keeps
  CRLF and intersection conflicts intact. The native warm query checked zero
  modules. LSP applied the exact edit and cleared the diagnostic. API and
  MCP returned the same preview and left the source untouched. The applied
  project passed formatting and strict checking and emitted only the runtime
  file. Both stock interpreters ran the existing callback and observed the
  generated stub's intended error. All 30 selected action and cache cases
  passed, along with the full 643-case adopted editor inventory. The focused
  shipping Clippy gate passed. Whole-repository verification and exact final
  packaged host qualification still apply after retirement.
  Evidence under `structural-method-stubs`:
  `linked.log` SHA
  `af2fac5493f5e9821cec0b6ea47962a0c8fd80dfba9104135515e806ce348213`.
  `native-record-stubs.json` SHA
  `367752a06741572f287f696038a68fd8d52fd3476024cf92e84341ec0b77b9a4`.
  `qualified-record-stubs.json` SHA
  `aba8a796ccc3504aae2fc86dfd966e11f50274dc478b6a66039f3d4cd8238c3f`.
  `comparison.json` SHA
  `41e5dd65e0d5b981a2f0522c9e99032a5cc70e681b05179cd651f6fcc70ecfb3`.

### Editor engine retirement

- The editor now always uses the native Luau build. Removed its Cargo
  selector and the inactive legacy request, scheduling, diagnostic and
  shader worker branches. Deleted the unused legacy type-import generator
  and routed model completion context through retained native facts.
  Marker-free stock Lua and migration diagnostics keep their existing
  routing. The fuzz workflow now uses the native source, project and
  protocol targets. All 643 editor cases ran without the retired switch
  and matched the previous passing inventory exactly. All three fuzz
  targets compiled offline. The shipping editor passed Clippy.
  Evidence under `retirement`:
  `lsp-cutover-test-final.log` SHA
  `23a1c40673cd40df72d9d5b6753e5c1aab8c9c91b6792487de7c14b05462ec98`.
  `lsp-cutover-comparison.json` SHA
  `7ce9f8df82381a8b04ee75945a0944ded9497f9af6da6f7c1cd4fa8ad3dd5a78`.
  `fuzz-cutover-check.log` SHA
  `171c6c95cafa4673228c22b1675166d320674d29b16d41970a758225c127df04`.
  `lsp-cutover-clippy-final.log` SHA
  `8832af099bcecef0d06bac641db24cf3f5eb1dc814d8989dbb04c122126c0a6b`.

### Core build selection

- Core, CLI and LSP build the pinned native dependency without a language
  feature switch. The internal project default represents an unmarked
  manifest. The `language = "luau"` marker and typed conversion diagnostic
  keep their existing contract. The workspace test binaries linked. All
  200 CLI integration cases and 126 active CLI library cases passed. All 3,443
  active workspace unit and integration tests passed, with three ignored.
  Rustdoc reused a shared artifact that had been rebuilt during the test run.
  The serialized workspace doc-test retry passed on the evaluator change.
  Evidence under `retirement`:
  `core-cutover-tests.log` SHA
  `dbbb4c5df1770802b9d0edecab8e227c444cf592200aff33d2e61036d8e152f3`.
  `core-cutover-doc-tests.log` SHA
  `6530f99473539c77cd70a43623958c4082bfbbd417573a6abe831f2c787249b5`.
  The legacy Core query, parser and emitter internals still require separate
  retirement slices.

### Remove the editor snapshot fallback

- Editor diagnostics, model validation, type explanation, static inspection
  and Dialogue preview now use their retained native routes. Removed the
  alternate Core snapshot from the editor. TOML configuration, shader
  diagnostics and explicitly stock Lua structural navigation remain available.
  All 643 editor tests and shipping Clippy passed. The exact native Core
  library and 52 canonical projects were qualified in the preceding slices.
  Evidence under `retirement`:
  `lsp-final-route-test.log` SHA
  `0034f9969e6587d5318ab359045245efc20e5a812696170c6c9731629466e9a6`.
  `lsp-final-route-clippy.log` SHA
  `f40d0c866dae004bb49082340e3b33b6fc32370b3af7c1fb858c2097e32d7408`.

### Move the inline evaluator onto the retained editor session

- The offline evaluator admits both typed suffixes and uses native syntax,
  source-backed symbols, dependency facts and the editor's completion rank.
  A regression checks a `.luau` consumer's inferred completion from a `.tua`
  provider and the current callback set after an overlay edit. Stock Lua
  parse timing uses its structural LuaJIT parser. Speculative inline parsing
  remains independent of the native semantic session's cache. The memory
  report measures Rust allocations after the first native request and labels
  that scope explicitly. The former `AnalysisSnapshot` is no longer used.
- All 72 evaluator tests, both committed smoke gates and shared completion
  ranking Clippy passed. The controlled sample kept the same eligibility and
  quality thresholds. The refreshed smoke expectation and its provenance
  record the changed menu and typed candidate validation. The no-menu
  control left stock Lua records identical and measured fewer correct typed
  suggestions with fewer incorrect characters. The fixed 40-position
  holdout sample fell short of the 100-suggestion gate in both executables
  (42 before, 38 after). Its four remaining quality and latency gates passed
  in both. The exhaustive sample and conversion of benchmark fixtures that
  still use legacy grammar remain open.
- Evidence under `retirement/inline-eval`:
  `linked.log` SHA
  `28f4149d7320fc62b08b5ff37dc70dd1a949f31c66edb51f112b5f61dc7fd62e`.
  `comparison.json` SHA
  `f8685d331de7f2fce175d8cc3e8b964ec2a182d13b652af1821a6282227265cb`.
  `smoke-verified.log` SHA
  `722a89b4f293799fff910c1aaffaeb50f7efd5c5ea3bd96d3926058fdfba1f55`.
  `phase3-smoke.log` SHA
  `cd5b493742b9d956c9a29649f83701d6bd0e5f47c20e023cce487c67c5547f44`.
  `clippy.log` SHA
  `d967453daf9856c44713604ff1f53d94481ce079a2b30eb07ce46c603fce8ed5`.
- To keep qualification builds within local disk capacity, preserved the
  hashes of eight superseded debug CLI copies before reclaiming their space.
  Exact source revisions, result logs, native artifacts and rollback packages
  remain available. `retirement/superseded-debug-cli.sha256` SHA
  `8822906c527995f974a01a26e9932f327ba73bba2819046105273e38d1c82e74`.

### Migrate the held-out inline fixtures

- Converted the three frozen fixture sources with legacy grammar to standard
  Luau. The Player prototype keeps its constructor defaults, movement,
  cooldown and draw behavior. The fixture remains held out. The original
  version remains available in the prior Git revision. The holdout target
  uses all eligible positions, since the previous 40 positions per file
  missed the existing minimum sample in both evaluators. The threshold file,
  production predictor policy and held-out project split are unchanged.
- The four fixture modules passed `tua fmt`, `tua fmt --check`, `tua check`,
  and a clean build. Lua 5.1 and LuaJIT executed the emitted movement, fire
  cooldown, enemy hit/removal, pause and draw path with identical output.
  The exhaustive run checked all 15 held-out files with zero parse failures.
  The typed gate passed with 1,285 suggestions, 0.783 correct-prefix
  precision, a 0.540 wrong-to-saved ratio, 0.141 characters saved per eligible
  scenario, and 0.404 ms backend p95 on the debug evaluator.
- Evidence under `retirement/inline-eval`:
  `native-holdout-exhaustive.log` before fixture conversion SHA
  `1f4201087e385a7fa6d6666234a2da47a959431ff69909737012b77d075bc22b`.
  `standard-holdout.log` SHA
  `8458ddd633d8f6636a478525a0908ea5be5bdacaa9c1baa9e31832dce8996143`.
  `standard-holdout.json` SHA
  `9586211eab0ad0d8723919820128e87b01b2081d0dbd12206fa56dd05890c8bd`.
  `holdout-format.log` SHA
  `9a23a791e5741edcc4d7f489aae602ea86cce336d44038381320cdb79bf237a4`.
  `holdout-stock-lua51.log` and `holdout-stock-luajit.log` SHA
  `b7f20d5e7226c163897820e1e5e932253fbf91eed144c5018f473373fb2a169f`.

### Qualify annotation-free callbacks from declaration-only imports

- Closed the nested literal `index` case from the diagnostic lifecycle
  slice. `value + 1` receives `number` from a named record field, and
  `value.f(1)` receives the concrete upstream parameter and return type
  through two declaration-only modules with mixed suffixes. Literal member
  selections inside `typeof`, including a quoted key, preserve the same
  context. A wrong argument produces one native mismatch on that argument.
  The lifecycle tests enforce precise spans for current string and boolean
  argument types through source edits, close, rename and dependency recovery.
- The pinned generator patch qualifies the literal builtin require identity,
  verifies the provider's checked sealed record, and supplies a concrete
  callable field's signature to Luau before checking the callback body.
  Luau still checks the call and structural compatibility. The raw probe
  checked zero modules on repeat and only the consumer on its overlay edit.
  The linked CLI passed strict check, formatted and built the positive case.
  Lua 5.1 and LuaJIT ran the one emitted file, returning `2`. Stdio API and
  MCP returned the same checked `(number) -> number` field. All 643 editor
  tests, shipping Clippy and 53 canonical projects passed.
- Evidence under `retirement/index-context`:
  `native-build.log` SHA
  `96f8311a4f93ad6b5f6dc78d1b87c76c69670b147a518198f5568e2a7b234474`.
  `linked-lsp-qualified.log` SHA
  `120a05265e708e3aebc135ead10cb25fb91bb6c8f54ba689c9971e7d891f471f`.
  `editor-intelligence-qualified.json` SHA
  `e40c422cbd0a5e133a914bd407a17bdd9c7029c0badd55e00144e37f5118b3ef`.
  `qualified.json` SHA
  `631d3d8cc0cd7313acc09fb57da6f628696dfec7a9125f908fa0e4342dec9a27`.
  `canonical/report.json` SHA
  `a9c84eb53fb391ec7f06b61dff185dde671050fd9dc86caa0247dbfcd2a26e79`.
  `clippy-final.log` SHA
  `0b8e1bf686a9aa6af2e7a6b68d50cf957b895140ff543095ec32455306fe5031`.
- Preserved digests for a further eight superseded debug CLI copies before
  reclaiming local build space. `retirement/superseded-debug-cli-dec14.sha256`
  SHA `2810770e957bb050a225b275b869360a60821d917072ec08210d94474b2a50d5`.

### Retire the legacy model context and validator

- Removed the obsolete Core snapshot prompt, custom language contract and
  validator. The native editor supplies the current checked types and function
  scope. The generated standard Luau contract supplies model guidance. The
  adopted validation tests cover UTF-8 budgets, source confinement, visible
  inferred types, comments and strings, FIM markers, suffix handling, and
  diagnostic ownership across insertions.
- The migrated validation regression found that an unfinished `{` at the end
  of an incomplete assignment could be accepted. Luau reported the same EOF
  syntax message one character later, which mapped to the baseline diagnostic.
  Validation now identifies an incomplete syntax error at the edited end of
  the document. Tests retain a valid multiline function body, a shifted
  pre-existing diagnostic and stable read-only context across validation.
- Seven Core tests and four editor model tests passed. The actual API, MCP
  and LSP verifier passed against the rebuilt CLI. Evidence under
  `retirement/model`:
  `core-qualified.log` SHA
  `5efa90f7856a3363455b9a88e9be0e654f1d2abd4185586c503f9e81d8583783`.
  `lsp.log` SHA
  `a4655a7fc625d923f48299502e5b5cb39b22db22bd80d3f366fa039c862ad7a2`.
  `transports/report.json` SHA
  `0940273afe9a37a7b62668d96fc5ceeb5106831ea2c4be0398e60af0cd9060de`.

### Remove legacy Core snapshots and project queries

- All typed editor, CLI and model transports now use retained native
  project sessions. Removed the unused `AnalysisSnapshot` entry point and its
  legacy project-wide query implementations. The remaining stock Lua editor
  structures, native domain queries and project model have their existing
  entry points. Three Dialogue rich-text selection controls move to their
  source-owned editor module.
- Retired fixtures exercise the former snapshot, including its independent
  require/type index, per-file solver cache and synthesized diagnostics. The
  pre-removal baseline and its named fixture inventory live under
  `retirement/core-cutover-tests.log` and `retirement/snapshot-draft`.
  The linked suites passed 1,954 Core tests with one ignored and all 643
  editor tests. The 11 Dialogue integration tests passed, including the
  emitted Lua comparisons. `cargo fmt` and `git diff --check` passed.
- Evidence under `retirement/snapshot-draft`:
  `linked.log` SHA
  `1f2b81d3c1a5666b1839e0586e19223ca716c92df6712349b53141dfcf248336`.
  `dialogue-runtime.log` SHA
  `b7d011d45805b882cbe04b39b91968dddc51fb83dd2ee156213c928bac10aa5d`.
  The following slice removes the remaining per-file legacy cache.

### Remove legacy per-file analysis from the host

- Typed VFS updates feed the retained Luau session. Removed the old
  per-file parse, type-environment, export, and recovery cache and its
  warm-up adoption API. The host still keeps a separate version-matched
  syntax cache for stock LuaJIT structure, including malformed documents
  and overlay transitions. Configured declaration libraries still enter
  the native session through the workspace resolver.
- Inline validation uses upstream parsing for typed source and stock Lua
  parsing for `.lua`. Native lexical facts supply statistical scopes in
  the existing bounded corpus. Larger training files can contribute token
  counts while active scopes stay within the validation cap. Stock Lua
  callback metadata now reads top-level authored function declarations
  directly. The three corpus-adoption tests whose sources use stock Lua
  now run through that route. Typed corpus and mixed-suffix tests still
  exercise the retained session.
- An initial replay found three Lua callback metadata assertions and three
  corpus fixtures configured for a retired route. With the stock declaration
  query and applicable fixtures corrected, 1,951 Core tests passed with one
  ignored and all 643 editor tests passed. The all-targets workspace build
  check passed during the slice. The architecture guide describes current
  revision ownership and native editor, build, and watch queries. The docs
  site build completed with no issues.
- Evidence under `retirement/stock-vfs-draft`:
  `linked-fixed.log` SHA
  `0ec0a02df19722c6ee5b23ae2e694c65ec63342222dcded00e492e2eef342148`.
  `docs.log` SHA
  `5feb17b9c9dad04d88bb38e7479c644428dd301eceecd490b94ccf78ab2015f6`.

### Qualify Rot RNG array argument parity

- GP.LIB.04. The archived checker rejects a named-field record passed to
  `rng:shuffle` with TL1015. The native baseline accepted that record
  because contextual table solving can supply a numeric indexer with an
  `unknown` value to a record literal. An explicit initialization of an
  array keeps its original element type across module imports.
- The trusted `RotRng.choice` and `RotRng.shuffle` functions now check the
  argument in the native inference callback before ordinary constraint
  solving completes. The hook recognizes named-only literals and checked
  record shapes, including grouped keys, methods stored in locals, and
  imports. Upstream Luau still infers the generic result and checks
  arity and subtype compatibility. The CLI control preserves boolean
  and record elements, an empty shuffle, and a separate local `choice`.
- The compared native probe checked zero modules on repeat and only the
  consumer on its overlay edit. It placed each record diagnostic on the
  authored operand. All five Rot CLI tests also passed with the emitted
  Lua on PUC Lua 5.1.5 and LuaJIT 2.1.1700008891. The native dependency
  pin, ABI and runtime contracts are the existing ones.
- Evidence under `retirement/rot-arrays`:
  `native-qualified.log` SHA
  `caa657c7e0ebe7f02c88a0b709a56beb02450a4d8c382bab73d21a02e59954fe`.
  `native-probe.json` SHA
  `e9b04e1222b170ba7cde2aab53b268424009453b0f6b4468d23fea580a4b61e7`.
  `linked-final.log` SHA
  `5885ccc0198442968fc68f53e25bc5642b1b825f4044cc037d9a213ebadb9f92`.
  `stock-lua51.log` and `stock-luajit.log` SHA
  `4eabd190694031ce5477c26b9f5dab02beeea5abb0c4872bf743fd6157ddb510`.

### Migrate the standalone lint example

- Adopted standard Luau in `examples/linter`, the configless negative fixture
  from the M0 inventory. Removed the example of four obsolete class grammar
  lints. The prior tree preserves that reference for migration. Deliberate
  whitespace-only examples remain test fixtures and the authored project
  follows the shared formatter. The comments identify the actual Luau-backed
  diagnostics, including the valid upstream rule-name suppression mechanism
  and the invalid-name control.
- Ran `tua fmt` and `tua fmt --check` on four files. `tua lint` exited 1 by
  design with 40 warnings and one intentional missing-module error. All 26
  per-file annotated code expectations passed. No syntax error occurred.
  `make docs-build diff-check` passed.
- Evidence under `retirement/linter-example`:
  `format.log` SHA
  `9a23a791e5741edcc4d7f489aae602ea86cce336d44038381320cdb79bf237a4`.
  `lint.log` SHA
  `e3ef054d5561664652e32f4e62b64e695952c2b6c129879778161ba012574125`.
  `docs.log` SHA
  `48925bbf854159eb05b8561a5254148d14b6396660dd98a2553373e6d072b682`.

### Retire the old completion engine and project type index

- Removed the legacy completion query, domain ranking adapters, require
  completion and symbol reconstruction, the parallel project type and usage
  indexes, and their obsolete public Rust query types. Native completion
  still supplies checked candidates, import resolution and usage ranking.
  Core keeps source-only snippets, LuaCATS metadata, string edit boundaries,
  generated catalog call snippets and protocol result types. Removed the
  old class templates from shared source snippet generation.
- Reused the annotation catalog coverage in the surviving source query.
  The inventory records 121 legacy completion fixtures, including the
  retained catalog test. The full current LSP suite covers the qualified
  native and stock editor routes, including matching imports, typed field
  and signature assistance, incomplete source, layout recovery, checked
  ranking, native snippets and incremental corpus refresh.
- The linked suite passed 1,829 Core tests with one ignored and all 643
  editor tests. Both Make inline smoke gates passed with the committed
  expectations and thresholds. `cargo fmt` and `git diff --check` passed.
- Evidence under `retirement/completion-draft`:
  `linked-fixed.log` SHA
  `f8748f21d5c76b508f568b188df0350424ae3864bc9f61941595acf76ae2a88b`.
  `smoke.log` SHA
  `408b76b76bab363e91801391c9f513ff6d26309dd7a2155c7f129e7dacb49c3f`.
  `obsolete-completion-tests.json` SHA
  `e939d17fbe6bf539e31539c23e7c66a8501698e7460ef47611e6c2f18d69a3b9`.

### Retire superseded editor queries and indexes

- Removed the legacy definition, hover, references, rename, highlights,
  signature help, semantic token, inlay hint, call hierarchy, code action,
  and symbol indexing implementations. The editor and supported transports
  already exercise their shared native queries. Kept the result types and
  the source helpers consumed by actual queries, including LuaCATS token
  spans for stock Lua, diagnostic suppression edits and confined module stub
  edits. The former Rust relative names and source identity exports are
  absent from the native path.
- The linked suites passed 1,556 active Core tests, with one ignored, and
  all 643 editor tests. The fixture inventory records 273 tests tied to the
  deleted editor implementations. Compiler fixtures that also checked
  old editor output retain their compiler assertions until the checker
  retirement. The stable editor suite exercises the replacement behaviors.
- Evidence under `retirement/editor-queries-draft`:
  `linked-fixed.log` SHA
  `8595be18eae9a2478f66a7cde359aee144305019a96b7644f1ee9f3a2936fdc0`.
  `fixture-inventory.json` SHA
  `c2f35a02ab71f348f19411263046a9a625146d9b458f86776a5879c06868d288`.

### Retire the formatter's custom Tua dialect

- The standard Luau formatter owns whole-file, range, and on-type formatting
  for typed source. Stock Lua uses structural LuaJIT parsing, with no typed
  source model in its formatting route. Full Luau formatting removes a leading
  byte order mark. Local edits leave it in the document and use its original
  coordinates. Both typed suffixes exercise the editor edit path.
- The 135-case formatter corpus now checks standard Luau, including its
  optional types, records, prototype methods, callable fields, and explicit
  default-value guards. It checks idempotence, the active layout lints and
  emitted Lua AST equivalence. Iterator cases resolve through the native
  project session before applying the stock target's lowering operations.
- The vendored full_moon and StyLua builds no longer contain the old Tua
  dialect. They retain the documented lexer fixes, portable layout,
  stock LuaJIT formatting, and output equivalence checks. The fork gate
  passed 75 tests across its three configurations. The linked formatter
  suite passed 107 tests and the editor suite passed all 643 tests.
- Evidence under `retirement/formatter-corpus-draft`:
  `linked-final.log` SHA
  `6a87d56b1f43d4ab10cb09d315ec19bbcb969da1838eb4b22b24821c8ef8268c`.
  `editor.log` SHA
  `a19757eb3b1bf31ce1f2dacc5786cd3ef7b2a58d1e5812d6401ceb831d0608d9`.
  `retirement/formatter-fork-draft/actual.log` SHA
  `58f5e3672e6c5dba566fc5a93852244d522b7df0bb5329536b7a0ae021207379`.

### Requalify the canonical set and formatter CLI

- The clean canonical replay now checks `examples/linter` against its
  annotated diagnostic codes and intentional missing-module error. The
  first replay exposed macOS's alternate spelling of the temporary root.
  The verifier now compares canonical paths when matching diagnostics to
  authored files. The other 53 tracked projects follow the existing clean
  format, check, build and stock syntax validation.
- The formatter CLI replay exercises explicit rejection without editing
  unadopted typed source, including stdin. This replaces the old fixture
  that expected the retired formatter to run. On `fadd295b`, all 11 Rust
  CLI formatter tests and all 39 replay checks passed. The canonical run
  passed 53 buildable projects and the lint project, covering 975 emitted
  files with the applicable Lua 5.1.5 and LuaJIT 2.1.1700008891 gates.
  The docs build and whitespace gate passed.
- Evidence under `retirement/formatter-corpus-draft`:
  `tua-fadd295b` SHA
  `b0b05e561cf1b2f24b7123192f7df80092306841f7b40624aa1cbb9d3dadbd9e`.
  `canonical-qualified/report.json` SHA
  `c89e821daec2ec2a7fbf0ce1d4384357e3b3b874000266a8a4ed973e4870bce0`.
  `cli-qualified-controls/report.json` SHA
  `423e7fd515ecdb17f6f33eebcf336912da120c3d8b29457cc19bbd42137d517c`.
  `cli-format.log` SHA
  `c4fe4fc1a315867363a3ee9408fddde2f2c4278a7f0b04007a1ce176d37c66a9`.

### Remove the superseded checker, linter, and emitter

- Deleted the separate Rust check and lint entry points and the emitter that
  remained reachable only from archived dialect tests. The production
  checker, diagnostics policy, native lowering, source maps, and independent
  Dialogue emission retain their existing entry points. Kept the frozen
  source and converter artifacts for legacy users.
- The inventory records 622 test or module names tied to the old engines.
  Former class and protocol fixtures that test the remaining normalizer
  keep their parser assertions until that normalizer retires. The standard
  comparisons and contextual identifier fixtures now use the actual native
  lowering plan and check the resulting Lua 5.1 syntax. The existing domain
  suite and the linked editor tests exercise contextual game callbacks,
  resolved libraries, and typed asset analysis.
- The linked suites passed 930 active Core tests with one ignored, and all
  643 editor tests. The all-targets, all-features workspace build check and
  the docs build passed. The linter and diagnostic-code references now
  describe the active Luau codes and identify historical codes for migration.
- Evidence under `retirement/obsolete-engines-draft`:
  `linked.log` SHA
  `d8af709156812dddfa07b31dd922aa3493dd84e8562adeb6d100613112a65ade`.
  `check-fixed.log` SHA
  `957830ef739c368431d029ace797fd44614c6a12cf9b091ea85282d1f8276901`.
  `fixture-inventory.json` SHA
  `304c99a8dd7d8aad347dda31ada07b0365a6f801263a1ef16b7e1811b3a5e11c`.

### Remove the superseded Rust module graph

- Moved the existing deepest-require-root lookup into `ProjectWorkspace`,
  its remaining caller. The native graph and module path resolver retain
  checked typed exports, LuaCATS exports, module identities, and provenance.
  The inventory records the 18 fixtures owned by the retired graph.
- All 21 focused project model tests and five editor graph tests passed.
  The exact linked CLI replay passed API, MCP and LSP graph and type
  explanations. It covered cycles, missing modules, forwarded exports,
  Sprite asset projections, and unsaved changes that propagate to a
  consumer and restore its previous type when closed.
- The previous checker retirement also passed all 10 focused CLI tests for
  the emission matrix, feature interactions, and domain diagnostic codes.
  The replay used the linked stock LuaJIT host. `retirement/obsolete-engines-draft/cli-parity.log`
  SHA `f33104de3ed88488bd57fccb6279463a1ab6e076113d38bbefae86e023064942`.
- Evidence under `retirement/module-graph-draft`:
  `project.log` SHA
  `b66316d536e7ea73791f834383b9520e52319e5d9cdd7a3c637585280be3db7a`.
  `editor.log` SHA
  `a3596436e612e55d772bb02939fa848a0ed35f6156655b21d6df7a5def450f11`.
  `transport/report.json` SHA
  `c4dca6c08c9186a312736db02b839c4b7b27b87a2abf7bc540e454de87589b77`.
  Linked CLI SHA
  `95e666e843b7226c6436018f9b3ba672bdd9bf136074cc66764f5b3b27e9d1c7`.

### Remove the superseded type solver and module export index

- Deleted the Rust assignability and generic inference engines, flow
  narrowing, expression semantic model, and module export inference path.
  Removed the game-domain collectors that consumed those engines. The
  checked native domain projections continue to supply graph, signature,
  inspector and diagnostic facts. Static records for generated definitions
  and source-only stock Lua documentation are still shared. Signal, Store
  and Object Pool declaration generation now builds the same static function
  signatures directly.
- The inventory records 168 tests owned by the removed implementations.
  The first replay found a stock-compatible fixture asserting the old HIR
  require index. The fixture now uses the stock Lua parser and still checks
  symbolic and computed return fields. Native module bindings and forwarded
  exports are covered by the prior graph and editor/transport replays.
- All 744 active Core tests and all 643 editor tests passed after the fixture
  migration. One existing optional Core test was ignored. A preliminary
  isolated all-targets Core check also passed.
- Evidence under `retirement/structure-draft`:
  `solver-linked-fixed.log` SHA
  `fc345ec5fabc8cbdd31e2e2f63a11033f496e96e50069989356f7258f97eb07f`.
  `solver-check.log` SHA
  `beacc8677cce4f2c53d6f647a62af467cd070df5ad404b8891f80f34ad069605`.
  `obsolete-solver-tests.json` SHA
  `bdb8dfd88b818796275bdd3015530e5384d1d1798cd8e205abcd383b62067948`.

### Retire the old grammar and source normalization

- Deleted the custom class, protocol and normalization parser, its dialect
  validator, and the old lowering implementation used by normalization.
  Typed files use the pinned upstream parser. Stock Lua retains a separate
  bounded structural parser for its LuaJIT syntax and LuaCATS declarations.
  LuaCATS extraction, source-owned stock navigation, test discovery, and
  the compiler's source-map result types remain on the supported paths.
- The first linked replay found a stock Lua lexer panic on a malformed
  backtick while running the input bound check. The bound check now reports
  the unsupported backtick token at its original location while preserving
  backticks inside stock strings and comments. Deterministic controls and
  the bounded Unicode property test passed. The bundled LÖVE completion
  sample now uses a standard Luau prototype and passes the formatter and
  the pinned parser. The stock annotation fixture uses LuaCATS callable
  declarations and still verifies optional, variadic, and multiple-return
  contracts.
- The linked replay passed 634 active Core tests, with one ignored, and all
  643 editor tests. The exact prior solver retirement passed 20 CLI and
  stock LuaJIT tests for Behavior Tree, Dialogue, feature composition, game
  diagnostics, and Rot. The parser CLI replay is a separate follow-up.
- Evidence under `retirement/structure-draft`:
  `parser-linked-fixed.log` SHA
  `bef22554043bfc0da74bbef73e6a58a5009f433d5d31b55e276e927b3c8a6f5f`.
  `obsolete-parser-tests.json` SHA
  `c36cd4f027625ff2cd8a55fb88f38bb01841a35ad2bb71a1c4ffcada0e2c1f78`.
  `corpus-format.log` SHA
  `671414b2b64bc6e6c4da318ea00a4d0a96125629b6d8888eb6c19768ed07b12e`.
  `solver-cli.log` SHA
  `a8d37017b6d763f5ba371eacc2bafa64e267817c3c43fe567d34f94f1aa0096b`.

### Regenerate the remaining runtime declarations from standard Luau

- The Dialogue declaration source uses standard Luau aliases. The generator
  combines those aliases with the native registry factory declarations and
  records the source digest. The drift check runs in `make verify` and
  `make ci-check` without the historical converter. The emitted runtime
  implementation is unchanged. BoundedQueue's verified analysis declaration
  is the contract for the stock Lua implementation, and its old duplicate
  dialect source has been removed.
- The Dialogue source passed `tua fmt` and `tua fmt --check`. Both native
  replays passed checked callback contracts, registry origins, and overlay
  propagation. The linked CLI passed all 11 Dialogue asset and contract
  tests and both BoundedQueue runtime and opt-in tests with stock LuaJIT.
- Evidence under `retirement/contracts-draft`:
  `checked-adapter.json` SHA
  `c6fc47f2f9ae594e9487458792d513d962385d47df964b660cf79bdd37de73a0`.
  `checked-registry.json` SHA
  `56c743190c63bd068799eee8821ef01e1a4ed4016754ca79a91e46ac74011052`.
  `cli-dialogue.log` SHA
  `62d5aeab82d6f04fdbc8ee11ff3d378464076f4846863dba473a0eb4dafb3858`.
  `cli-bounded-queue.log` SHA
  `625006a78a8ccf264dc6280d9be6121884223fc4553c4b597c4f94b3f9df6030`.

### Remove dormant language and game adapters

- Removed the inactive alternate Sprite, Save and I18n inference and the
  retired source scans, import grammar adapters, runtime type-test lowering
  and checker helpers. The retained routes use native Luau facts with the
  shared project module index, static catalogs, overlay-aware asset metadata,
  stock-Lua structural parsing and Dialogue metadata. Save's historical
  schema signatures still have targeted fixture coverage. Builtin schema
  documents render optional fields and arrays in standard Luau.
- Removed generated LÖVE completion-case fixtures for the old editor.
  All 1,154,275 bytes of the shipped signature table matched the previous
  table. A stock Lua 5.1 generator replay including an enum argument and
  object method also preserved the signature section byte for byte.
- The linked replay passed 622 Core tests with one ignored and all 643
  LSP tests. The retained tests exercise native game typing, historical Save
  schema navigation, stock Lua and adopted shader paths, unsaved overlays,
  module resolution and asset casing. Both pinned stock interpreters passed
  the bundled runtime suite.
- Under `retirement/structure-draft`, `retained-adapters-linked.log` SHA
  `a79620f88f4af53728ca98ef73c66b3bc031cf3a15558baf4c585a597c7ce485`,
  `retained-adapters-lua51-runtime.log` SHA
  `b0a0fdba4a1278cf5fb2764437098cf263ec72906707a029264da69ff237e2a7`,
  and `retained-adapters-luajit-runtime.log` SHA
  `0650c8c2d49067bf33df51883cbd675ffa18cb5ff4a7d38f69ecfe13623d8747`.

### Refresh the release dependency audit

- A fresh RustSec checkout at `65a1036c9f9dd0462391d097dc7c0933d33e7e65`
  flagged RUSTSEC-2026-0649, 0650 and 0659 in `serde_json` 1.0.154. The
  workspace and fuzz lockfiles now use 1.0.157, which addresses all three.
  Both lockfiles passed the refreshed vulnerability scan. The existing
  unmaintained `paste` warning remains. The scan used the current advisory
  snapshot with yanked-version checks disabled.
- The planned packages from `8adce642` are superseded. Rebuild the exact
  candidate from the updated clean revision. Under `retirement/final-8adce642`,
  `rustsec-audit.log` SHA
  `4edd09e8f8b5b8dce1d6c1db0d4cc7fab3332098a3ddee0eac5b6425dbf6d0aa`,
  `rustsec-updated.log` SHA
  `5a7791973445c811bf807e525ab6dab2addabed9561295c67d830643425d04f6`,
  and `rustsec-updated-fuzz.log` SHA
  `cbc0ad1513cca183885a472e67d858b13d2eeb064448b069f0f37f0b2e7db67f`.

### Qualify the release smoke against the retired engine

- Exact `631a2acf` passed all 53 buildable canonical projects and the
  diagnostic-only lint project. The release smoke harness exposed a stale
  `TL1003` expectation for a fresh project, which now selects Luau from
  `tua init`. Both distribution workflows now require native inventories
  and exercise the same standard-Luau paths.
- The corrected harness passed on the extracted Apple silicon standalone
  archive and VSIX from that revision. It checks the fresh Luau marker,
  native type errors, unmarked typed-source refusal, mixed-suffix build and
  formatting, stock Lua emission, module identity, and checked types from
  the required module. The release tooling tests, version drift, screenshot
  integrity and docs validation passed.
- Under `retirement/final-631a2acf`, `canonical/report.json` SHA
  `9f55a951eb8d66995e366923310aeeb7437b277ad656787f9baba1c8b11908fd`,
  and `apple-silicon/updated-package-smoke.log` SHA
  `d1b3e6a21303eb9657730d449a3caa5aedeb72a902ca658067ffd5f204b040b7`.

### Repeat packaged host, runtime and parser qualification

- Exact `664b8e769a2d2cdcbbfbd27d05533a801ab4726c` passed the extracted
  Apple silicon and offline Linux x64 packages. Both installed VSIX replays
  passed native completion, unsaved diagnostics, ECS callback types, and
  stock LÖVE Run, Restart and Stop. The Apple silicon archive passed
  standalone and fused execution with 15 frames, 39 samples and all three
  expected authored origins. The real debugger stopped at the mapped
  `main.luau:4`. The canonical set passed again.
- The separate native profiler fixture contained sparse, hand-written
  anchors against unrelated source text. The corrected fixture writes
  byte-identical source and runtime with exact line maps, plus a separate
  authored error fixture. Stock LÖVE passed the unchanged sample/trace
  assertions with 57 frames and 29 samples. The emitted-package profiler
  replay independently uses compiler-generated maps.
- All three fixed-seed AddressSanitizer campaigns passed. In separate
  61-second runs, source pipeline exercised 6,893 inputs, project config
  66,180 and protocol/path handling 4,690. The Rust target and FFI caller
  had sanitizer coverage. The statically linked C++ archives were the
  qualified optimized build.
- The translated Intel package's first-launch probe exceeded 15 seconds
  twice. A second extracted byte-identical copy with explicit x86_64
  selection reported the exact release revision in 11.629 seconds and
  passed stock x86_64 LÖVE standalone and fused execution with 15 frames
  and 40 samples. The original package smoke and installed Intel host
  checks remain separate.
- Under `retirement/final-664b8e76`, `canonical/report.json` SHA
  `768477f3fc2d0af7cf8ec7219510c5170286de5a389f11269d241bd5d074030a`,
  `apple-silicon/installed.log` SHA
  `fc238557e1d5801a0d421b92fe34ad652036d4f59bef877cef3a6345a1b408d4`,
  `linux-x64/installed.log` SHA
  `98cae813bf67ff569665582b592595bf47ab2b309b33d368fa88587459dfd7ff`,
  and `apple-silicon/love-profiler-mapped.log` SHA
  `24f57bee928a56ebbe3f9d879a4ef0048d9bf8e608bd460c57986deb95cee59c`.
- Continue with the full real-server suite. Its stock sidebar and installed
  document, range, on-type and save formatting passed after fixture
  conversion. The native hover for a misspelled member returned
  a recovered `any` with no definition. Correct the checked recovery at
  the source before rerunning the remaining editor cases and final matrix.

### Preserve hover actions through Luau error recovery

- The installed editor exposed a false navigation link on both a misspelled
  record property and a misspelled LÖVE object method. The retained query now
  uses upstream missing-property errors at the exact authored member to
  recognize recovery. Authored dynamic properties keep their checked hover.
  The editor still makes a single hover request.
- The native positive and negative control and the linked Rust test passed.
  The broader direct native gate also passed checked navigation, generic
  signatures, contextual callbacks, retained sessions, Signal and Store.
  Under `retirement/installed-hover-qualification`,
  `missing-member-native.json` SHA
  `2748a34647a642da395ea8fa11bfbabd6a6c84c64b4c05fe892265874132cd06`,
  `checked-editor-intelligence.json` SHA
  `36361fd9724cb2081533d2c8c055c4e00ad3b3a879a575a027abdaf32741c73c`,
  and `linked-hover.log` SHA
  `08811e7dc129f2b06e2009cf7af71f2f394d557af7c4a843d0e1bc35e2036d60`.

### Watch both adopted source suffixes in installed editors

- The LSP client, workspace sidebar, and Dialogue preview now watch
  `.luau` alongside `.tua` and the applicable stock Lua files. The installed
  VSIX sidebar replay confirmed a closed `.luau` module appeared in the
  project graph and then disappeared after an external deletion. It also
  passed the existing stock Lua and unsaved module update cases. Under
  `retirement/installed-hover-qualification`, `sidebar-luau-final-fixture.log`
  SHA `d091be2a03b29143b3a6a25d40f2731cdce3727b3443dffe5aa1db0af77d8cf4`.

### Replay the standard-Luau editor fixtures

- The installed real-server suite now exercises structural records, generic
  factories, and recursive declaration modules written in standard Luau.
  It verifies contextual completion, navigation, cross-file rename, source
  and range format commands, on-type safety, and actual format-on-save.
  The isolated workbench focuses its text input before commands that
  require editor focus. Dialogue toolbar edits then passed Undo and Redo.
- Dialogue authoring now uses a marked project and a closed `.luau`
  forwarding module. Actual deletion and recreation produced and cleared
  TL4002 at the authored import, and restored character completion.
  Overlay navigation, catalog rename conflicts, preview refresh, and
  the remaining real-server assertions passed. The mock host suite passed
  with the standardized fixtures.
- The CI profiler now validates the diagnostic-only lint example with its
  expected TL4002 while continuing the positive workload across the
  buildable examples. The complete example profile passed.
- Under `retirement/installed-hover-qualification`,
  `real-server-authored-span-dialogue.log` SHA
  `c0390d69ed18b5a5b665414c884ba0686a1e3798fe70e76bccb90f387271398c`,
  `mock-host-final-fixtures.log` SHA
  `52a3b4b87b4de35b41ff4812e6451ef0fee7c40a12c3b59dd1b2c23116cee7a0`,
  and `profile-examples.json` SHA
  `3991a76c4ca3e41f12ef8fcdee09c4acdfcaf3788614b689252c56c6db429005`.
- Under `retirement/final-664b8e76/intel`, explicit x64 selection passed
  the extracted package with the original smoke deadlines
  (`translated-package-smoke-explicit-arch.log`, SHA
  `d1b3e6a21303eb9657730d449a3caa5aedeb72a902ca658067ffd5f204b040b7`).
  The separate stock Intel runtime passed standalone and fused execution.
  The translated editor proved its x64 extension host and passed the
  semantic and preview cases through the untitled UTF-16 editor. It timed
  out waiting for the stock LÖVE Run marker. The installed runtime gate
  remains open for local Intel qualification.

### Exact 0.13.0 replays and Windows path corrections

- Clean `82554595f1acc595f51a46bae842d68ddfa6a824` passed the extracted
  Apple silicon and Rosetta x64 macOS package checks. Apple silicon passed
  all three installed editor suites, both stock Lua runtime suites, the
  mapped debugger, native profiler, API/MCP and Dialogue protocol. The
  53 buildable projects and diagnostic-only lint example passed again.
  Under `retirement/final-82554595`, `apple-silicon/canonical/report.json`
  SHA `2156c2d1dec60503b73c83d8fac5659d6ff9ef27502987f41a238a6859cf5f3a`.
- Stock LÖVE passed 520 Salvage Yard, 2,400 Relay Room, and 5,700
  Windward frames with the frozen settings. Relay and Windward also need
  their game-specific seed variables set to 71. The generic replay seed
  does not override the game's time-derived session seed. Watch and
  hot reload passed after waiting for the initial snapshot before editing.
  The invalid edit preserved emitted bytes and the live game; the repair
  advanced the reload signal and preserved the mutable counter.
- The exact web compiler reproduced the earlier mixed-suffix ECS archive
  SHA `766930a63f23505c2ece3934cfbd9d062f8be624e69ddf557c560d809853cc61`.
  Offline Firefox displayed the 480 × 320 game canvas and observed the
  verified background under cross-origin isolation.
  `stock-web/guest/report/browser-report.json` SHA
  `2c9553ca0b2d34757250d5786fc64a71aee8991fd6b856ab73e6d07e15c7ded8`.
- Source, config and protocol/path AddressSanitizer campaigns completed
  13,335, 61,713 and 7,279 runs respectively, with the exact binaries
  archived under `fuzz`. The 600-second resource-only editor replay
  passed. `editor-resource-soak/report.json` SHA
  `1f3a8b9259abe40c1c23490984bc6de6a87a979ce1f1f74013c2ea928284f630`.
  Quiet comparative timings remain separate. Five release screenshots
  were recaptured with 0.13.0 and inspected in the ignored review gallery.
- Linux x64 rebuilt the exact pinned native libraries offline. Its
  archives, canonical projects, stock LÖVE, watch and installed VSIX
  passed. The full host retry recovered from a retired webview context
  and passed all three suites. `linux-x64/installed-retry.log` SHA
  `1e0df109d9d73a39d4cd620853b395e8acd4c224a1f0623e09a882f062580874`.
  The separate Rust container retry needs its offline cached
  `serde_json` crate and index copied into the fresh container first.
- The approved [Windows run](https://github.com/Kyonru/tua-lang/actions/runs/49351309739)
  used public snapshot `6fcfee45`. It passed the native build, both
  extracted packages, installed adopted editor and stock LÖVE including
  standalone, fused, Run, Restart, Stop and console mapping. The broader
  editor suite compared differently capitalized drive letters. Rust found
  84 LSP, four CLI and one Core failure. The LSP failures used
  drive-less fixture URIs or compared rendered separator spelling. The
  Core failure showed equivalent Rust paths serialized as different
  native source identifiers for `.luaurc` strictness. The temporary
  deploy key `173214421` was revoked and its absence verified.
  `windows-preview/windows-job-151873062289.log` SHA
  `ad05e201dff0425ed5061ec29a9c7854003413cd380dda1309217761d8e9a7a3`.
- The retained session uses the admitted source spelling when serializing
  entry IDs, per-module strictness and diagnostic policies. The regression
  supplies an equal path with an extra dot segment and checks real
  analysis with the strictness setting. Windows fixture updates preserve
  the same diagnostics, source spans and semantic assertions. Rebuild
  the exact corrected commit, finish the Windows and local Intel replays,
  and repeat the full verification and quiet performance gates.

### Post-retirement host and timing checkpoint

The clean shipping candidate at this checkpoint was
`8728067d074d99eb06b8bfd00f15c523a5220667`. Evidence is under
`internal/luau-migration-evidence/m7/github-qualification/native-build-cutover/retirement/final-8728067d/`.
Subsequent changes to editor caching require their own exact requalification.

- Apple silicon passed `make -k verify ci-check` after reclaiming space
  from older migration build outputs. The workspace ran 1,708 Rust tests
  with zero failures and three ignored. The combined command also ran
  additional verification targets. The twelve installed, runtime and
  transport gates all passed. They cover the canonical 53 buildable projects
  and diagnostic-only lint example, stock Lua 5.1 and LuaJIT, shared API
  and MCP, Dialogue, watch and dev, stock LÖVE standalone and fused,
  mapped debugger and profiler, and all three real VS Code suites.
  `verify-ci-check-storage-retry.log` SHA
  `e4e7ab438f18b904f8d842bf9ab223c394b7da03988983c618a37f6729b90ccb`.
- [Native Linux x64](https://github.com/Kyonru/tua-lang/actions/runs/49360266109/job/151905117706)
  passed the offline build and packaged archives, the three installed
  VS Code suites, canonical examples, watch/dev, debugger, stock LÖVE and
  all 1,708 active Rust tests. Three were ignored. The public snapshot
  `dec52aea9b720eee7a05e9ef19d414fd43812d00` added only its qualification
  workflow to the previously reviewed tracked source. The native job
  supersedes the translated guest's two missing-executable discrepancies.
  Temporary deploy key `173219944` was revoked and absence verified.
  `linux-native/linux-job-151905117706.log` SHA
  `5b40f07bc67fa04fab2dc3437cae0eafff3755d83a9d947f1628f8b8fb7c5311`.
- [Native Windows x64](https://github.com/Kyonru/tua-lang/actions/runs/49361392408/job/151909162099)
  passed the offline MSVC build, archives, stock standalone and fused
  LÖVE, three installed editor suites, and all 1,669 active Rust tests.
  One was ignored. Approved public snapshot
  `5cb7665d599d01dfa793f0045952facddb3360b6` used the same shipping source
  and the test-only viewport correction later committed as `4599f196`.
  The test exposes the module group after collapsing Project files and
  verifies all eight filesystem, module and overlay transitions. The
  earlier job passed the other gates. The retry reused the approved
  branch and workflow without creating another deploy key.
  `windows/sidebar-job-151909162099.log` SHA
  `11199f8a86ddceac9abdc02fcad61fc0d0c5caa5b8cef7517d7f64c504e320cd`.
- Apple silicon and Intel CLI archives and VSIX packages carry clean
  compiler provenance. The Intel x64 executable passed stock standalone,
  fused LÖVE and the watch/dev assertions under Rosetta. The Apple silicon
  VS Code host exercised the same extension JavaScript with the exact
  Intel executable and passed adopted editor checks, including stock Run,
  Restart, Stop and mapped console. Full x64 VS Code attempts using the
  installed universal editor and a separately signature-verified x64-only
  Microsoft build timed out during translated Dialogue startup or stock Run.
  HOST.02 remains open. No Intel snapshot was uploaded.
  `intel/installed-arm-editor-with-intel-server.log` SHA
  `0256ef2860b66d1c7f119780494b6a7f3e8557e6755101753fcf91c9bfd9b009`.
- Exact stock LÖVE ran 520 Salvage Yard, 2,400 Relay Room and 5,700
  Windward frames. Offline Firefox reproduced the verified web archive.
  The pinned independent converter and rollback passed with both stock
  interpreters. The 600.11-second retained resource soak passed 120 edit
  cycles. The three fixed-seed AddressSanitizer campaigns ran 11,299
  source, 54,443 project-config and 6,665 protocol/path inputs in 61 seconds
  each. `independent-converter/report.json` SHA
  `ce641aef6d2d022d47a7a21613ec00526887a426c726a1d6e3497aa048e7fc33`
  and `editor-resource-soak/report.json` SHA
  `41f8fe40e4167810161e509fef706ad6a39837d3b3766ae20a86e8298dbe8eb3`.
- The initial local timing run was contended by tooling watching the
  workspace. The repeat used `/private/tmp` for fixtures and reports, and
  the identified C++ tooling process was paused with prior permission and
  resumed by the test trap. All real-game CLI and protocol comparisons,
  visible completion and hover, and the 1,000-module representative
  comparison passed. The 100-module case missed the unchanged +5% warm
  inlay and after-edit diagnostic p95 budgets (1.731 vs 1.297 ms and
  59.421 vs 24.057 ms). The release `65a55332` fix keeps the inlay response
  qualified when the only diagnostic origins are lints. It preserves type
  recovery, domain qualification and version gates. The linked regression
  verifies the lint still publishes, an exact repeated range hits the
  cache, and a dependency edit refreshes the inferred hint. The subsequent
  100-module run gave 0.25 ms inlay and 57.27 ms diagnostic p95.
  `quiet-retry-external-location.txt` and `timing-checkpoint/` locate the
  captures. Spans place the remaining delay inside retained requests;
  diagnostic worker queue delays stayed below 0.02 ms. A native analyzer
  experiment tests preserving a known clean checked entry when a
  read-only inlay request is cancelled. It must demonstrate the original
  cancellation and diagnostics gates before it is committed.
- The separate fixed-input stock `graphics.present` replay captured
  1,434 inter-present intervals and 1,437 present calls per engine after
  warm-up. The inter-present p95 was 9.254 ms on both engines. CPU present
  p95 was 7.777 ms on the frozen compiler output and 7.781 ms on the
  candidate output. These are software timestamps.
  `frame-presentation/report.json` SHA
  `8a60400b019e2f41d43bcf7d030e57c83593d5f81fcbf004244f69fd4ce84d75`.

### Final 0.13.0 qualification

The shipping source is clean `fa0bbe8f55bbfcc51629b53d880c71b9ca127412`
on `migration/luau`. The recorded 0.13.0 compiler provenance identifies
this revision. This ledger records the release engineering evidence locally.
The evidence root is
`internal/luau-migration-evidence/m7/github-qualification/native-build-cutover/retirement/final-fa0bbe8f/`.

- **Architecture and retirement.** Both `.tua` and `.luau` use the
  retained upstream Luau Frontend pinned at `54a2ea00831df4c791e6cfc896a98da75d1ae126`.
  Generated LÖVE and library definitions and the bounded contextual domain
  extensions share original project sources with CLI, LSP, API and MCP.
  The final installed editor covered annotation-free ordered ECS callbacks,
  Signal payloads, Store watchers, Save selectors, generated-data fields,
  shader uniform types, and checked edits across modules. The retired
  parser, semantic resolver, emitter and editor routes no longer ship.
  The build targets stock Lua 5.1 and LuaJIT. The mapped debugger, profiler,
  watch/dev, previews and installed editor all exercised the emitted
  sources and native stock LÖVE. The independent review converter and
  rollback passed on both stock interpreters.
- **Apple silicon.** `make -k verify ci-check` passed with locked offline
  Rust inputs and the preserved RustSec advisory snapshot. The workspace
  reported 1,708 passes, zero failures and three ignored. The remaining
  targets passed Clippy, extension and language-contract tests, clean
  examples, tutorial checks and offline model reference and negative
  controls. The exact archive and VSIX smoke passed, as did all twelve
  installed editor, runtime and transport gates. The canonical
  replay covered 53 buildable projects and the expected diagnostic-only
  lint project. `verify-ci-check.log` SHA
  `d4f49c8f1ea1334e50516fe47a4e08ca31d05598429d07fc6ab75e604d028b72`.
  `apple-silicon/canonical/report.json` SHA
  `5e00067202a9d705cc40bb17126e40bea5a37ac982391855a486a96060181641`.
- **Native Linux and Windows.** The approved existing test branches
  advanced to snapshots `857b474d3842d19570b0aaa0024704a7f03a7f45`
  and `cbd7bfed34d253388d98e4f5c5877a2f03e29eb6`. Each snapshot
  shares 4,091 tracked blobs with the local revision. The previous
  workflow and documentation exclusions appear in each `source-audit.json`.
  Both passed the offline native build, archives, three installed
  VS Code suites, and stock standalone and fused LÖVE.
  [Linux](https://github.com/Kyonru/tua-lang/actions/runs/49367985071/job/151932804232)
  passed 1,708 Rust tests with three ignored and zero failures.
  [Windows](https://github.com/Kyonru/tua-lang/actions/runs/49367983843/job/151932801732)
  passed 1,669 with one ignored and zero failures. The native runs cover
  installed Run, Restart, Stop and the mapped console. The Windows
  sidebar assertions cover external file changes and unsaved module edits.
  `linux-native/linux-job-151932804232.log` SHA
  `985f2c5b3b8d06118e2168c7b1f480e33b5dd61c2d7893e3fada8e09c28ab5ef`.
  `windows-native/windows-job-151932801732.log` SHA
  `d1717f0dbdf18cca966c25f9f33246e829c434b3f543775460b427d2aa6d8a5a`.
- **Intel evidence and accepted exception.** The clean x86_64 archive
  and bundled VSIX compiler passed package smoke under Rosetta.
  Stock x64 LÖVE ran the standalone and fused archives, and watch/dev
  preserved the last good runtime and live game state. The exact
  x64 compiler ran the entire adopted editor suite with the identical
  JavaScript bundle in Apple silicon VS Code. This covered mixed-suffix
  projects, source links, previews, the generated-data overlay, and x64
  stock Run/Restart/Stop and mapped console. Fully translated VS Code
  timed out at the generated-data update and, on the isolated retry, at
  Dialogue webview startup. The direct Intel compiler replay produced
  the exact generated-data `TL1100` at the authored numeric value and
  cleared it on restoration. The user confirmed there is no local Intel
  Mac, accepted the Rosetta evidence and directed skipping the remaining
  Intel editor gate. HOST.02 records that exception. Intel work stayed
  local. `intel/installed-arm-editor-with-intel-server.log` SHA
  `4ba195052d5adae401ecfde5a1f70172518f0aa40168ae333805b86b54347b47`.
- **Gameplay, recovery and bounded resource use.** Stock LÖVE replayed
  520 Salvage Yard, 2,400 Relay Room and 5,700 Windward frames using
  the frozen seed and actual scenario files. The final web package
  matched the complete previously Firefox-tested site byte for byte.
  The game archive SHA is
  `766930a63f23505c2ece3934cfbd9d062f8be624e69ddf557c560d809853cc61`.
  The retained editor passed 120 edit cycles in 600.073 seconds.
  The AddressSanitizer campaigns each ran 61 seconds, covering 6,626
  source, 63,240 config and 4,711 protocol/path inputs.
  `editor-resource-soak.json` SHA
  `de5a80b6a644ad7c04be25a437443f5c500b182e864b88a8c1eb8f80eb8631dc`.
  `fuzz/tested-binaries.tar.zst` SHA
  `f4bf2d032907dcf9e6d52bf0af3c66392640b8ff50a57aef514edb79c7e5bf1b`.
  `independent-converter/report.json` SHA
  `bfb841ecd8d2f46a8ee1d9a4e00937e3fd223a84d7db67ac72badbcd45fc085e`.
- **Quiet performance.** All three matched real-game CLI and protocol
  workloads and both representative sizes passed the frozen budgets.
  The 100-module diagnostic p95 fell from 24.057 to 14.070 ms. The
  1,000-module p95 fell from 5,802.371 to 178.433 ms. Warm inlay p95
  fell from 1.297 to 0.258 ms and from 27.686 to 17.201 ms. Peak sampled
  RSS fell from 248.875 to 97.906 MiB and from 900.656 to 298.516 MiB.
  Both runs returned zero stale results. Visible editor p95 completion
  was 123.984 ms (+1.87%) and hover was 13.874 ms (−5.91%), within the
  unchanged +5% threshold.
  `quiet/representative-comparison.json` SHA
  `2756e23857292140dca2f232af79b4a6979f1cbddd6a37d0bd6c749e2b397a09`.
  `quiet/real-games/report.json` SHA
  `d2be088bcdb2eed88f4eab720a59bd32dbfbfe14e4a2dc627893420d67f628d3`.
  `quiet/visible/report.json` SHA
  `afc48d2a13f371222c398b30f3c38d20ce388765c3c58be5811b253c5c2a187e`.
- **Stock frame submission.** The fixed-input Salvage Yard replay took
  three measured rounds per engine after discovery warm-up. The 1,434
  inter-present intervals per engine gave p95 values of 9.353 ms for the
  frozen output and 9.547 ms for the candidate (+2.07%). The 1,437 CPU
  present calls per engine gave p95 values of 7.840 and 8.058 ms (+2.78%).
  These are software timestamps measured around stock `graphics.present`.
  The approved C++ tooling process resumed when the timing script exited.
  `frame-presentation/report.json` SHA
  `ac6507cd601d2836e5a8fe051d0b816488392494773f8df979ded92a4746acdb`.
- **Performance regression proof.** The earlier frontend reset occurred
  when an edit cancelled a request that was reading an already checked
  entry. The new native regression first exercises actual in-flight
  inlay cancellation. The previous adapter rebuilt the frontend and
  checked the two modules again. The qualified adapter discards the
  cancelled reply and reuses both checked modules. Cancellations that
  interrupt a dirty check or Signal contract work keep their existing
  invalidation behavior.
  Ordinary lint findings still publish when they accompany a qualified
  cached inlay result, and the dependency-edit regression checks that
  imported hint types refresh.
- **Delivery record.** `migration-commits.txt` records the commits from
  the frozen baseline. The audit confirmed unsigned commits and zero
  attribution trailers. The one early email spelling issue is recorded
  under the baseline and resume point. The approved Windows and Linux
  qualification snapshots were the only final remote updates. The
  migration branch, tags, release and compiled artifacts stayed local.
  No additional deploy key was needed for these reruns.
