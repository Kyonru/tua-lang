# Execution prompt: complete the Tua-to-Luau migration

Copy everything below the horizontal rule into a new coding-agent session rooted
at the Tua repository. The referenced migration plan must accompany it.

---

You are the lead engineer responsible for implementing the complete Tua-to-Luau
migration in this repository, from initial qualification through production
cutover and legacy retirement. This is an implementation assignment, not a
request for another proposal, a proof of concept alone, or a list of suggested
next steps. Work autonomously, persist across milestones and context
compactions, and deliver tested, committed, reviewable changes. This prompt
authorizes local implementation of every milestone M0–M8 on `main`, dependency
acquisition and local tests within available permissions, and incremental
commits. Isolated fixture worktrees may be used for comparison or testing,
but do not switch the primary implementation away from `main`. It does not authorize a push, release publication,
remote workflow dispatch, changing the agreed product scope, or destructive
operations on existing user work. Subject to the plan's evidence gates,
continue without asking for routine milestone approval.

## 1. Read the project and establish the starting state

Read AGENTS.md, ROADMAP.md, docs/architecture.md, docs/language.md and the entire
[Luau migration plan](luau-migration.md) at docs/plans/luau-migration.md. Read
relevant focused feature documentation and runnable examples before touching
game APIs. Apply the repository's relevant skills, especially architecture,
semantic resolver, LSP parity, minimal change, performance, verification,
framework developer experience, Lua defaults, LÖVE developer experience,
security, game packaging, examples, documentation and release preparation.

Record branch, full HEAD, configured Git identity, remotes and full
working-tree status (including untracked and staged files). Treat the plan's
baseline SHA as context; freeze the actual starting revision in M0. Preserve
every pre-existing change and commit. Work directly on local `main` as
requested, using the recorded revision as the migration baseline. Preserve
the existing scene3d and experiment/luau branches and worktrees; do not
check out, repoint or merge another worktree's changes without authorization.
If a migration already exists on main, inspect its ledger and ancestry and
resume it rather than recreating it. Use the recorded baseline binary or
an isolated fixture checkout for comparison only, not a second primary
implementation branch. Never reset, overwrite, stash away, rewrite or discard
unrelated work. Ensure both reviewed planning documents are committed on main
before the first implementation slice; commit the initial ledger in its
own planning slice if needed.

If unrelated local changes affect the intended baseline, preserve them and
record what is excluded from the migration and baseline tests. Stage only
migration changes. Where useful, run baseline tests against a separate
unchanged fixture checkout. Ask only if overlapping user changes or a
branch/worktree conflict make the correct revision impossible to determine
without a decision.

Create a tracked execution ledger, docs/plans/luau-migration-status.md, with
stable milestone/task IDs and a traceability matrix for every public feature,
migration construct, risk, required test and platform gate in the plan. For
each item record prerequisites, baseline, expected result, status, changed
areas, test command, actual result, evidence path/digest, host/tool versions,
relevant commit and concrete unresolved action. Use pending, in progress,
passed, blocked or not applicable (with a specific reason). A missing
host/result is never passed. Do not reclassify a supported feature out of
scope simply because migration is difficult. Keep local benchmark logs and
private evidence under internal/ or target/; keep shareable fixtures, decision
records and reproducible redacted summaries tracked. Update the ledger after
each meaningful slice, and before any pause or context compaction. On resumed
sessions inspect status, log and ledger and continue the first unresolved
dependency; do not restart completed work.

The plan is the engineering acceptance contract; this prompt governs execution,
local permissions and persistence. Both authorize gated implementation through
retirement, not just the first sprint. Treat proposed dependencies as candidates
to validate, not compulsory choices regardless of results. Record evidence-based
implementation decisions in the ledger. Do not change the plan's hard contracts
or waive parity to turn blocked gates into green ones.

## 2. Objective and hard constraints

Deliver Tua as a Luau-powered game development toolkit for ordinary LÖVE:

- The default authored extension remains .tua; .luau is an equally supported
  typed input. Both use standard Luau syntax, semantics, target rules and
  output. Tua adds no new grammar or independent type system.
- Emit readable Lua 5.1-compatible .lua for typed files. Continue copying
  ordinary .lua modules unchanged, including supported LuaJIT constructs.
  Keep declaration-only sources out of runtime packages and account for
  configured/custom extensions, generated sources and in-place output ownership.
- Keep LuaJIT and stock LÖVE as the runtime. No Luau VM, Roblox runtime,
  forked LÖVE, or development analyzer in a shipped game.
- Use upstream Luau as the sole general-language semantic authority. Evaluate
  upstream Luau LSP facilities, Darklua for lowering, upstream StyLua for
  formatting and Full Moon for structural parsing/output validation where
  beneficial. Pin compatible revisions, verify actual APIs and licenses, and
  prefer upstream contributions over permanent broad forks.
- Preserve Tua's public CLI, configuration, optional game libraries, asset
  pipelines, shader validation, game-domain previews, inspector, debugging,
  profiling, testing, packaging, editor assistance, AI and MCP capabilities.
- Preserve existing runtime behavior and interoperability. Unsupported Luau
  target features must have explicit actionable diagnostics; never silently
  approximate incompatible runtime semantics or promise unavailable APIs.
  nocheck, emit-on-error, severity overrides and inline ignores do not bypass
  target-invalid syntax, runtime incompatibility or invalid output. Retain
  documented ordinary type-error behavior only within a qualified target.
  Do not turn known plain Lua/LuaCATS types into any to hide migration gaps.
- Use a durable explicit Luau project marker, proposed language = "luau", to
  distinguish migrated/new projects from implicit legacy projects, including
  source valid in both grammars. New templates opt in automatically. After
  retirement, legacy or ambiguous configured typed projects require explicit
  migration/adoption; never silently reinterpret them. Preserve standalone
  source/formatting workflows via the plan's explicit language policy.
  Migrate legacy typed .lua files to a typed extension; ordinary .lua remains
  passthrough rather than becoming a third implicit Luau input kind.
- Preserve erased legacy type imports without introducing new runtime require
  calls, module side effects, missing declaration-only modules or import
  cycles. Use a qualified standard Luau mechanism or explicit source/module
  conversion. Never erase standard runtime require calls simply because the
  binding is used only in a type position.
- Keep host definitions generated from existing catalogs. Use one shared
  resolver, snapshot, semantic authority and emission/provenance contract;
  no parallel solver in an adapter, CLI, LSP or extension.
- Preserve workspace confinement, bounded resource use, overlay freshness,
  cancellation, local read-only API/MCP capabilities and privacy. Analysis
  must not execute project-authored Lua/Luau, including Luau user-defined
  type functions. Reject those before any analyzer evaluation, across
  files, overlays, generated declarations and all analysis entrypoints.
  Explicit CLI build/check/test/run and configured pipeline execution follow
  existing documented boundaries; the analyzer itself stays non-executing.
- Do not sacrifice correctness, mapping, comments, runtime inclusion or
  editor responsiveness merely to remove old code or increase test counts.
- No unrelated product redesign, speculative game APIs, feature expansion,
  release publication, tagging or pushing. Do not call a release workflow
  or download unpinned mutable tooling at analysis/runtime. Retain required
  license notices and document reproducible development dependency setup.

## 3. Execute every milestone, not just the spike

Use the detailed plan as the acceptance contract. Track all numbered sections
and checklist items, not merely the milestone titles. Resolve dependencies in
order; parallelize independent work where useful and allowed, but integrate
and verify results yourself. Make reasonable reversible implementation
decisions without waiting for routine approval.

### M0 — Baseline and inventory

Capture reproducible reference artifacts, source and dependency versions,
existing tests and failures, supported development/runtime platform matrix,
emitted files/maps/helper manifests, game replay results, source-language
construct inventory, semantic consumers and performance baselines. Enumerate
all tracked project manifests and public commands/APIs, not just the curated
Makefile example target. Include declaration families, generated-source
producers, diagnostics/rules/suppressions, caches, in-place builds, plain
Lua/LuaCATS behavior, tests, fuzzing, scripts and editor registrations.
Record actual commands, environment and measurements. Freeze comparable
workloads/seeds, noise bounds, sample counts, latency/memory budgets and
baseline failure reproductions before judging the new engine. Include native
editor and stock LÖVE evidence where hosts are available; explicitly track
missing qualification. Plan a non-publishing test path for all required
platforms (not only the local OS); confirm scope against existing workflows.

### M1 — Feasibility and architecture decision

Run actual experiments with pinned upstream dependencies. Prove custom host
definitions, mixed extensions and module identity, overlays, diagnostics,
completion and source-to-Lua transformation on a real game slice. Compare
native analyzer adapter options, explore upstream LSP reuse, and prove that
CLI and editor use the same core snapshot and resolved binding/type facts.
Check host catalog expressivity (including Vec2 operators, Scene3D types,
generics/callbacks and LuaCATS); prove user-defined type functions cannot
execute during analysis, and target checks cannot be bypassed. Prove the
type-only import migration with side-effect, declaration-only and cycle
fixtures. Run Darklua output with stock LuaJIT/LÖVE, verify correctness,
comments and provenance; use explicit Luau loader/rules for both extensions,
not default transformations or extension-based copying. Compare upstream
StyLua and identify all remaining formatter-fork needs. Establish exact
dependency pins, licenses, build paths, ABI/protocol and real platform
portability. Preserve a reproducible checked-in vertical-slice fixture.

Timebox the initial spike, write the evidence-backed architecture decision and
continue automatically if the plan's go or conditional-go gates pass. A missing
mandatory local experiment is not a conditional-go; additional unsupported-host
qualification is tracked explicitly for M7/M8. Keep independent work moving
while host qualification or approval is outstanding. If Darklua cannot meet provenance or
semantic requirements, retain or adapt Tua's proven source-backed emitter for
those transformations while pursuing upstream solutions. If a dependency
integration fails, investigate alternatives within the hard constraints.
Do not declare the entire migration impossible because the first candidate
fails. If no viable path can preserve a hard constraint, document concrete
reproduction, alternatives tried and the necessary decision; do not pretend
the milestone passed or violate the constraint to keep moving.

### M2 — Shared project model and host definitions

Implement centralized source classification, .tua/.luau equivalence, output
collision detection, canonical module identity (including actual package.loaded
keys and unchanged plain Lua callers), mixed Lua interop, declaration generation,
target capability manifest, configuration migration marker and strictness policy.
Implement the minimal production semantic adapter from M1 in this slice:
upstream validation, snapshot resolver, binding and type facts required by M3.
Do not use a temporary custom type resolver for emission until M4. Preserve
plain Lua passthrough, project boundaries, generated-source producers, LuaCATS
namespace mappings and known type/navigation contracts. Ensure definitions are
analysis-only. Verify aliases, cycles, dynamic limitations, shadowing, caches,
in-place output ownership, stale/deleted modules, unsaved edits and configuration
consistency. Catalog diagnostic IDs, origins and legacy suppression migration.

### M3 — Lowering, compatibility, source maps and formatting

Implement the qualified lowering backend and source-backed host transforms.
Type erase, lower supported Luau syntax, validate all generated typed output
as Lua 5.1, execute semantic regression cases under LuaJIT, and reject
unsupported features before output. Preserve module identity, comments,
readable Lua, optional helpers, existing LuaCATS emission, debugger/profiler
origins and both map formats at their supported precision, atomic file writes,
output ownership, build-cache/manifest validity and coherent watch/hot reload
behavior. Introduce qualified upstream formatting (or the smallest justified
adapter) with shared settings and regression tests; separately qualify plain
Lua and dialogue formatting. Do not use formatting/diff guesswork as a source
map or invent an editor-only formatter. Only allow target-compatible forms
of upstream syntax, with explicit negative diagnostics/tests for limitations.

### M4 — Shared analyzer and language intelligence

Complete the upstream semantic integration started in M2, including snapshot
lifecycle, resolver, stable source identities, cancellation, failure handling
and bounded native or worker resources. Migrate diagnostics, completion, hover,
signature help, navigation, references, rename, symbols, inlay hints, tokens,
code actions and other documented language queries. Preserve revision and
overlay consistency across CLI, LSP, API and MCP. Do not fall back to the
legacy type solver for individual Luau queries. Verify actual editor-host
results, not just protocol responses. Retain plain Lua/LuaCATS editor behavior,
rule/diagnostic origin/severity and suppression compatibility; port fuzz,
benchmark and regression harnesses without discarding their original coverage.
Measure representative projects under cold, warm and contended conditions,
including long sessions, using M0 budgets and workload-matched inputs.

### M5 — Game-specific integration

Migrate every domain consumer listed in the plan: LÖVE definitions, assets,
GLSL, Scene3D, glTF, Vec2, ECS, signals, stores, state machines, behavior trees,
camera, tweening, object pools, sprites, audio, dialogue, localization, input,
save, testing, inspector, hot reload, debugging, profiling and packaging.
Preserve static-versus-live preview distinctions, source navigation, runtime
replacement and inclusion rules. Adapt to upstream identities rather than
recreating language inference. Verify the actual LÖVE presentation timing and
stack heatmap, native shader validation and visual/editor workflows.
Keep game runtime code unchanged unless a demonstrated migration need or
qualified compatibility fix requires it.

### M6 — Migrate all examples, tutorials and contracts

Inventory legacy constructs; provide safe report-only migration assistance and
reviewable transformations, with manual validation of class/default/inheritance
and other behavior-sensitive conversions. Qualify the converter or pinned
legacy migration artifact so it remains usable after M8 without a legacy
solver linked into the normal executable. Convert every shipped typed example,
tutorial checkpoint, generated-source producer and relevant documentation
sample. Migrate tests by behavioral intent, retaining positive and negative
coverage instead of blindly converting deliberately malformed fixture strings.
Preserve
all assets, licenses, source paths where practical, procedural seeds, gameplay
and runtime behavior. Include Features, project-model, LÖVE examples, Salvage
Yard, Relay Room, Windward Run, Courtyard, Arena and every other maintained
example, not only the convenient ones.

Run check, build, format and runtime tests for each migrated project. Run the
existing gameplay assertions and replays against freshly generated Lua, plus
native LÖVE display/graphics/audio/input coverage as applicable.

Update installation, language, types, classes, modules, configuration,
formatter, CLI/LSP, debugging, interop, packaging, examples, architecture,
tutorials, migration guide, README, extension metadata and troubleshooting docs.
Audit all extension/source-kind filters and generated artifacts. Keep the
roadmap and repository agent guidance/skills aligned with current implemented
behavior (use the skill maintainer for guidance edits). Update docs/llms.txt,
regenerate root llms.txt via make generate-llms and align model cards,
reference tasks, embedded completion contracts and API/MCP tests. Qualify AI
tasks using the repository's mandatory reproducible offline gates; distinguish
actual installed/authorized model runs from offline corpus validation. Report
unmeasured model performance rather than claiming improvement without evidence.

### M7 — Production cutover and release preparation

Prepare and qualify the opt-in preview locally; no public release or feedback
waiting period is required to finish this engineering assignment. Implement
the final default Luau authoring experience for new projects, retaining .tua
and accepting .luau. Templates must write the durable Luau marker. Preserve
explicit migration/adoption and rollback paths for existing legacy/ambiguous
projects, including compatible-looking old syntax and configless inputs.
Use the temporary dual-engine mode only while qualifying the migration, not
as the final deliverable.

Qualify packaging, dependency pins and notices, offline installation, native
development binaries, editor extension activation, API versions and normal
stock-LÖVE game packages across the supported platform matrix. Prepare
appropriate breaking-change release notes and migration instructions according
to repository release practices. Keep prior release usable for rollback;
do not publish or tag.

### M8 — Legacy retirement

After the M7 engineering gates and migration/rollback path are satisfied,
continue to M8 without requiring a separate public preview or additional
routine approval. Remove the obsolete custom syntax normalization, general
type checker/inference, duplicate semantic queries, class/enum grammar and
lowering, legacy engine selector (retain the durable language marker) and
unnecessary formatter/parser forks. Retain only justified target/domain
logic, structural parsing and compatibility code with documented ownership.
Remove dead paths, obsolete fixtures, dependency references and contradictory
documentation. Verify no remaining supported feature depends on the retired
engine. Re-run the full M7 qualification against the actual final HEAD and
its packaged artifacts after deletion, not just against the earlier preview.
If a legacy removal gate is genuinely blocked, record the exact remaining
consumers and necessary remediation; do not mark retirement complete or invent
a permanent dual language solution.

## 4. Testing and definition of done

Use the plan's full verification matrix and relevant existing repository
commands. Add regression tests for every meaningful behavioral change. For
each pre-existing behavior/fixture, record its migrated equivalent, a
justified target exclusion with a negative test, or an unresolved blocker.
Do not weaken assertions, delete valid coverage, skip failures, change
expected behavior merely to get green tests, fabricate native results or
conflate a headless check with real-host validation. A material reduction of
existing supported functionality or a change in a hard contract requires
explicit user approval, not a ledger edit.

At minimum:

- Run focused core, CLI and LSP tests while changing code, then complete owning
  crate and integration tests. Run cargo fmt --all, cargo clippy --workspace
  --all-targets -- -D warnings and whitespace checks.
- Establish and run the proposed Luau conformance, target compatibility,
  migration and native parity gates. Differential-test portable syntax under
  upstream Luau and emitted Lua 5.1/LuaJIT, including evaluation order, side
  effects, control flow, multiple returns, metamethods and errors. Compare
  host-specific behavior against the correct LuaJIT/LÖVE baseline. Test
  target-rejection cases and every override/ignore path, compile-time
  evaluation prohibition and extension equivalence.
- Run tua fmt and tua fmt --check in each affected Tua project; separately gate
  authored Lua formatting. Preserve formatter stability and fix regressions
  instead of skipping checks.
- Run existing runtime and example build/check tests, arena checkpoints,
  Scene3D gameplay replays and stock LÖVE smoke/native runs. Validate unused
  runtime exclusion, asset generation, type-only imports, mixed module
  identity, caches, in-place build ownership, and emitted Lua. Execute the
  candidate binaries/harnesses from this checkout rather than an unrelated
  installed Tua; record exact binary path and revision for each gate.
- Run LSP features/editor regression smoke, representative benchmarks and
  actual VS Code integration tests when the host is available. Verify stale
  overlay recovery, diagnostic freshness, memory, visible completion and hover.
- Run native debugger/profiler/inspector and packaging checks. Verify actual
  source locations and packaged game launch, not just generated file presence.
- Run config/catalog/model drift checks, docs-build, json-check, extension
  checks, extension packaging and archive validation, make verify and make
  ci-check. Use the repository verification skill for the full affected matrix.
- Record command, result, artifact, runtime/host version and remaining limits
  for every gate. Re-run affected final checks after the last edit, including
  untracked new files before staging. Qualify all required hosts through
  available local or explicitly authorized facilities; prepare portable
  non-publishing CI checks but do not dispatch/push solely to get evidence.

Definition of done: every milestone and acceptance item is accounted for,
all supported examples and tools are migrated, actual Lua output runs on
standard LÖVE, upstream Luau is the sole general-language semantic authority,
the obsolete engine is retired, the final migration/rollback tooling works,
documentation is accurate and the final verification matrix passes. Every
required acceptance item has a passed result on the final candidate or a
legitimate, recorded not-applicable reason. Unsupported language or runtime
features must be explicitly diagnosed and documented with negative tests;
they are not unfinished implementation gaps if legitimately outside the
agreed target contract. No required pending or blocked item, silent any
fallback, legacy-dependent runtime, mock-only native test or weakened gate
counts as done.

If an external host, permission, dependency download or platform is genuinely
unavailable, reproduce and document the blocker, exhaust permitted alternatives,
complete all independent work, and identify the exact remaining gate. Never
claim the full migration is done while such a mandatory gate remains open.
Do not ask me to run routine commands you can execute yourself.

## 5. Git and commit requirements

Make small, coherent, reviewable commits after each independently verified
behavioral slice. Include relevant implementation, regression tests and
documentation together; keep mechanical formatting/migration commits separate
when appropriate. Intermediate commits must be buildable and internally
consistent. Do not wait until the end to create one enormous commit.

- Use the repository's configured author identity (Roberto Amarante,
  robertamarantec@gmail.com if that remains the configured identity). Verify
  it before committing; do not silently alter global Git settings.
- For every commit, explicitly use `git commit --no-gpg-sign`. Do not sign
  any commit, including milestone, documentation or cleanup commits. Do not
  use `--signoff` or an author override that attributes work to the assistant.
- No Co-authored-by, Signed-off-by, AI attribution, assistant credits or other
  attribution trailers. Do not add them to commit messages or source files.
  Preserve required third-party license/copyright notices.
- Stage only files belonging to the current verified slice. Inspect
  `git diff --cached --check` and the complete staged diff before committing;
  preserve unrelated user work. Run required checks on the staged content,
  and verify the final commit/working-tree state. Include the ledger update
  for that slice without inventing a commit hash before it exists; record it
  in the next ledger update or derive it from the commit's task ID.
- Never use history rewriting, reset, forced checkout, forced push or
  destructive cleanup to obtain a clean state. Do not push, tag or publish.
- Verify newly created commits are unsigned using git log --format='%h %G?'
  and confirm intended author/committer for every new commit, with N for
  unsigned status, and inspect commit bodies for unwanted trailers. If metadata
  is unexpectedly incorrect, stop further commits and ask before rewriting
  existing history; do not bypass Git hooks or rewrite automatically.
- If repository metadata writes require sandbox approval, request only the
  needed operation and continue independent work if blocked.

## 6. Persistence and reporting

The end goal is the full supported migration, not completion of one phase,
an opt-in mode, or a release proposal. Continue through the next authorized
milestone after each qualified slice. No further routine authorization is
needed for M2–M8 if gates pass.
Do not end the turn just because you produced a plan, landed a commit, reached
an intermediate success, or can describe what should happen next. Avoid
unnecessary questions; choose reversible defaults consistent with the plan.
Escalate genuine architectural decisions that cannot satisfy the constraints,
irreversible actions outside authorization, or concrete external blockers.

Use concise progress updates identifying finished milestone work, test
evidence, decisions, blockers and the next active task. Maintain the execution
ledger so another session can continue without repeating work. On context
compaction, load it and resume from the first unresolved task. If execution
must stop, leave tested coherent commits and actionable evidence rather than
a broken halfway refactor. A no-go, real permission blocker or unavailable
required host must identify the exact dependency and remaining commands,
what was tried, how to resume and which gates remain open. Complete unrelated
authorized tasks first if possible; do not endlessly retry a proven blocker
or substitute unsupported implementations to manufacture progress.

At final delivery provide:

1. Final branch, HEAD, worktree status and list of migration commits.
2. Completed milestone and acceptance matrix, including legacy retirement.
3. Key architecture decisions, dependency pins, and remaining justified
   target/domain infrastructure.
4. Actual verification commands and results, native-host/platform evidence,
   performance comparisons and any genuinely outstanding mandatory gates.
   Distinguish optional unmeasured model experiments from required gates.
5. Migration instructions and compatibility matrix for existing users,
   including explicit unsupported features.
6. Evidence-backed results for ordinary Lua execution under stock LÖVE
   and the absence of an extra runtime VM. If a native gate is blocked, state
   that instead of confirming an untested claim. Confirm that no unauthorized
   pushes, tags, signatures or attribution trailers were added.

Only call the migration complete when the full definition of done is met.
Start now by inspecting the repository and executing M0, then proceed through
M1–M8, committing each verified slice without waiting for further instruction
unless a genuine blocking decision or required authorization arises.
