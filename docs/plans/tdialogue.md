---
icon: lucide/messages-square
---

# Tua dialogue: implementation plan

Status: M0–M10 complete. See the [M10 qualification](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/dialogue/M10.md)
for runnable examples, verification, videos, consuming-game integration and measured
limits. The original design baseline was `46a70a89` / `2e179341`; those historical
versions do not identify the current development compiler or an assigned release.

The [dialogue guide](../features/dialogue/index.md) documents current behavior. Historical
implementation and verification checkpoints are preserved at the end of this
file; their old “pending” and branch-status statements are not the current backlog.

## Dialogue authoring expansion

Status as of 2026-12-19: the redesigned Reader and branching React Flow map and
A1 text authoring, A2 setup and configuration, A3 visual authoring and A4 project
integration, A5 stateful playtesting, and A6 localization and production exports
are implemented and qualified.
The following six workstreams are the agreed scope, informed by
the comparison with Yarn Spinner's authoring workflow. Delivery is incremental;
only checked items are implemented and qualified. The current feature contract
remains in the [dialogue editor guide](../features/dialogue/editor.md).

### A1 — Text authoring

- [x] **Syntax highlighting.** Improve the existing TextMate grammar for light,
  dark and high-contrast themes. Distinguish prose, speakers, section names,
  text identities, choices, placeholders, directives, conditions, route tags,
  JSON and rich-text markup. Preserve literal and escaped prose.
- [x] **Autocomplete and snippets.** Add context-aware directive and argument
  completion and reusable conversation, branch, action, event and character
  templates. Preserve existing imported-type completion, incomplete-source
  recovery and whole-token replacement.
- [x] **Hover information.** Provide directive and argument help, examples,
  resolved character details and destination excerpts alongside typed hovers.
- [x] **Error checking and quick fixes.** Improve diagnostic explanations and
  offer validated source edits for common errors such as missing text IDs and
  mistyped targets. Check uniqueness and conflicts against unsaved project facts.

Acceptance: representative scripts remain readable across existing light/dark
themes. Complete and incomplete forms have grammar fixtures, protocol and native
editor coverage. Code actions preserve prose, identities, and unrelated edits.

**A1 verification (2026-12-19):** 767 core library tests passed (8 ignored),
652 LSP tests passed, 481 extension tests passed, the optimized examples/features
LSP smoke passed, and the native VS Code Dialogue formatting, authoring and
preview suite passed using the freshly built compiler. Native source captures
were reviewed in dark, light and high-contrast themes. The quick-fix tests include
unsaved project ID conflicts, CRLF preservation and target-only replacement.
Documentation and JSON/whitespace checks passed.

### A2 — Setup and configuration

- [x] **Dialogue Setup and visual configuration editor.** Discover the owning
  `tua.toml`, configure dialogue sources, shared modules, localization, preview
  defaults, export destinations and recommended extensions. Show inherited
  settings and validate edits using the existing configuration schema.
- [x] **Spell checking integration.** Recommend the optional VS Code Code Spell
  Checker extension (`streetsidesoftware.code-spell-checker`) and let authors
  choose supported language dictionary extensions. Enable `tdialogue` using
  compatible CSpell settings, scope checking to authored prose and translations,
  and support project vocabulary without overwriting existing dictionaries.
  Reuse the extension's
  [published language dictionary list](https://marketplace.visualstudio.com/items?itemName=streetsidesoftware.code-spell-checker)
  and [file-type and language configuration](https://cspell.org/configuration/language-settings/).
  Keep selected locales scoped to dialogue and translation files. Respect the
  precedence of existing CSpell configuration files and editor settings, and
  let the author install any additional dictionary from the extension catalog.

Acceptance: setup works in a fresh and adopted project, preserves existing
configurations, and lets authors select and remove language support. Test
workspace-scoped settings, dictionary coexistence and missing extensions.

Qualification: configuration round trips and starter generation run against the
shared TOML and dialogue parsers. The native VS Code `dialogue-setup` suite exercises
configuration preview and apply, fresh projects, locale catalog settings, CSpell
imports, locale removal, and vocabulary preservation. With the optional Code
Spell Checker and Spanish dictionary installed in the isolated host, it also
checks real spelling diagnostics for dialogue and translated prose.

### A3 — Visual authoring

- [x] **Graph editing and organization.** Extend the existing React Flow map
  with draggable sections, persistent positions, named groups, custom colors,
  reset/automatic layout and source-backed creation, editing and removal of
  sections and connections. Use previewed, validated source edits and undo/redo,
  preserve comments and stable IDs, and reconcile text and graph changes.
- [x] **Character colors.** Support author-defined colors in shared character
  modules, with a color picker and consistent accents across source highlighting,
  graph cards and previews. Preserve theme contrast and automatic fallbacks.

Acceptance: layout changes persist across refresh/reopen with no semantic
change; source and graph edits share one undoable document history. Conflicts,
invalid source, disconnected sections, cycles and large maps remain inspectable.

**A3 verification (2026-12-19):** Core and LSP tests cover graph proposals,
project-wide text identities, source versions, character color metadata and
owned character literal edits. The native VSCodium graph authoring suite
exercises pointer dragging, layout persistence across reopening, groups, card
colors, source proposals, undo/redo, character color editing and the actual
source decoration. The showcase passes formatting and type checking.

### A4 — Project integration

- [x] **Project-wide dialogue graph.** Offer expandable file groups, section
  search, source navigation, shared cast discovery and typed cross-file
  transitions. Define document and entry identity, target syntax, import/emit
  behavior, type compatibility, reachability, cross-file rename/references,
  runtime transitions and checkpoint compatibility before expanding the dialect.
- [x] **Typed contract tooling.** Improve discovery, creation commands and
  reusable templates for the existing character, context, action and event
  modules, using ordinary Tua declarations and shared type analysis.

Acceptance: multiple independently authored files work across CLI, LSP, graph
and emitted Lua, including dirty-buffer changes, duplicate local labels,
missing/ambiguous documents, cycles and compatible saved conversations.

**A4 verification (2026-12-19):** The linked dialogue example compiles and
runs under stock Lua and LÖVE LuaJIT. It checks duplicate local labels, a cycle,
shared typed facts/locals/actions/events, foreign event/action identity, and
checkpoint restoration in another document. Core and protocol tests cover
missing or ambiguous documents, private and incompatible entries, UTF-16
qualified rename, and incomplete/unsaved target changes. The installed VSCodium
VSIX exercises expandable groups, search, cast discovery, source navigation,
dirty-buffer refresh and closed-file creation/deletion. Contract creation uses
the shared source templates and refuses to replace an existing file.

### A5 — Stateful playtesting

- [x] **Interactive dialogue playtest.** Add a stateful session using the real
  dialogue runtime semantics, configurable starting context, mock host action
  outcomes, locale and voice-cue inspection, transcript/history and restart.
  Keep the existing static walkthrough available. Use isolated, explicitly
  simulated effects; authoring analysis must not execute game code.

Acceptance: playtest behavior agrees with deterministic emitted-runtime fixtures
for choices, conditions, locals, waits, actions, failure paths and localization.
Preview sessions are independent, bounded, cancelable and clearly identify mock
results and unimplemented host effects.

Qualification: the compiler-owned isolated VM replays bounded session commands
using the bundled player. Core tests cover cancellation and looping branches;
protocol tests cover typed contexts, choices, waits, localized text, mock action
settlement, linked entries and source locations. The harbor fixture passes in
emitted Lua and LÖVE LuaJIT. The installed VSCodium VSIX exercises the same
workflow, transcript, source invalidation and restart. Computed source metadata
and actual host effects remain outside the isolated simulation.

### A6 — Localization and production exports

- [x] **Localization workspace.** Extend the existing Localization Explorer with
  editable translations, missing/changed-text filters, progress, locale previews,
  voice-asset associations and source links. Reuse the catalog engine and
  preserve dynamic entries and translator edits.
- [x] **Exports.** Add CSV and XLSX recording sheets, localization interchange
  files, Mermaid and Graphviz DOT graphs, and SVG/PNG graph images. Reuse parsed
  source identities and authored graph facts, offer project/file/locale scope,
  and preserve source text, IDs and relevant voice metadata.

Acceptance: recording and interchange files preserve stable identities and
Unicode; export ordering is reproducible, spreadsheets safely encode authored
text, and graph exports represent the same routes as the editor. Import or edit
operations validate conflicts and preserve unrelated catalog entries.

Qualification: the shared catalog engine proposes literal edits against captured
source, exact values and placeholder contracts; tests exercise missing namespaces,
plural edits, dynamic neighbors and stale conflicts. Production facts come from the
same project route resolver and retain text IDs, source locations, locale values and
voice cues. Recording and interchange formats have deterministic, formula-safe tests;
the native editor verifies PNG rendering, translation creation, voice association
removal and reviewed-source changes. The installed VSCodium VSIX exercises the
localization workflow with real catalog buffers.

Post-audit hardening (2026-12-19) preserves edits made during a save, rejects
computed-key ambiguity, renames review and voice metadata atomically with text
IDs, and aligns interchange size limits. Playtest session identity follows
captured content and typed contracts, including authored text in projects
without localization. Project spelling imports use portable paths. The default
native test runner qualifies the authoring, setup, graph editing, linked project,
Reader, formatting, playtest and localization workflows in isolated profiles.

Each workstream updates its focused editor or feature guide and runnable examples
where behavior changes. Follow the existing shared verification gate below and
capture native editor evidence for visible workflows.

## Visual authoring expansion (A7–A12)

Status: A7 in progress; A8–A11 implemented; A12 planned. A1–A6 provide the foundation, including the section map,
source-edit proposals, shared project contracts, playtest and localization.
Flow is now the default opening view for a new preview. The project setting
and restored Read preference still apply.

### Design references

- [Yarn Spinner Editor](https://yarnspinner.dev/editor) uses readable section
  cards and a graph that follows the script. Retain Tua's section-level map
  and its source navigation for the same convenient overview.
- [articy:draft Flow](https://www.articy.com/en/adx_basics_flow2/) and
  [dialogue editing](https://www.articy.com/help/ad3/Documents_EditingDialog.html)
  make speaker selection and dialogue writing direct interactions. Use shared
  character portraits, names and colors in Tua's searchable selectors, with
  optional properties disclosed as needed.
- [Dialogic 2](https://docs.dialogic.pro/introduction.html) presents ordered
  events as editable blocks and supports editing the same timeline as text.
  Apply the ordered editing pattern inside a Tua section, using the existing
  dialect's attachment and flow rules.

### Proposed workspace

Use a single Flow workspace with an optional resizable section editor beside
the canvas. On narrow panes, open the editor below or in place of the map
with a clear return control.

| Area | Interaction |
| --- | --- |
| Top bar | New dialogue, add section, search, fit, Read, Source, Playtest and export |
| Flow canvas | Select a section, create a connected section from an output, connect or retarget routes, arrange and group cards |
| Section editor | Write in ordered utterance and narration rows; add choices, reorder compatible content, set speaker and expand per-line properties |
| Properties | Edit selected choices, conditions, waits, actions, events, media and dialogue settings with context-aware fields |
| Project resources | Search existing casts, expressions, voice cues, configured assets, typed context fields, actions, events and compatible entries |

Keep section cards compact. The selected section exposes full text, choices,
and a terminal or outgoing-flow control. Use labelled route ports and
different shapes or icons for wait, branch and action sections. Preserve the
existing character color system and theme-aware contrast. Support keyboard
creation, focus, navigation and reordering alongside pointer gestures.
Common writing actions should require only a few interactions, with source
diffs available and multi-file or destructive operations explicitly reviewed.

### A7 — Visual writing and dialogue creation

The unified workspace places the graph alongside a resizable section panel
with Read, Write and flow-edit controls. The panel can expand or collapse.
Native verification covers pointer and keyboard resizing, layout persistence,
line editing from the screenplay, narrow panes, graph editing, source navigation
and the project opening-layout preference.

Initial implementation: the Flow **Write** tab edits authored lines and speakers,
inserts lines, moves and removes non-final lines, retains drafts, and exposes
section operations. New dialogue creation reuses saved Dialogue Setup settings.
Section and line duplication use fresh text and event/action identities,
preserve authored metadata, and retain the original section's flow when
duplicating a line. **End here…** converts a choice-ending section to a
terminal section with reviewed source edits. The rich-text toolbar in Write
uses the same compiler formatting logic as the text editor. It formats
existing-line and new-line drafts, preserves placeholders and escapes,
and supports independently toggling nested styles. A native Flow creation
replay confirms the saved starter folder, shared cast and rich-text defaults,
and opens the newly created conversation map.
Manual connector routing is available in Flow, with draggable segments,
independent bend adjustment, keyboard controls and per-connection reset.

Verification of the initial implementation: 810 core library tests passed
(9 ignored), 662 LSP library tests passed, and 472 extension unit tests
passed. The native VS Code webview suite exercises the writing panel and
proposal review. The native VSCodium real-server graph suite adds a spoken
line using an imported character, changes the text, and undoes both source
edits. Dialogue-specific protocol tests also cover unused character discovery,
invalid imported speakers and migrated graph layout identities.

Duplication and ending edits were verified with 825 core library tests
(9 ignored), 663 LSP library tests, 31 dialogue extension unit tests, and
the native VSCodium graph suite. The native test applies section duplication,
line duplication and the ending edit, then undoes all three to recover the
original source. Core regressions cover CRLF, Unicode, rich markup, event and
action identities, condition metadata and self-routes.

Rich-text draft formatting passed 829 core library tests (9 ignored),
664 LSP library tests, 31 dialogue extension unit tests, and native webview
and real-server graph suites. The regressions cover partial placeholders,
UTF-16 selections, nested style toggles, stale formatting responses,
inserting formatted drafts, source review and undo.

- [x] From Flow, create a dialogue using the existing Dialogue Setup starter
  and project defaults, choose its name and destination, and open its map.
- [ ] Create, rename, select, duplicate and remove sections with direct canvas
  controls. Offer a complete valid starting section on creation and a clear
  resolution path for references when removing content.
- [x] Replace the source-operation dropdown as the primary writing interaction
  with the section editor. Insert, edit, duplicate, reorder and remove spoken
  lines and narration. Pick local speakers or already imported shared
  characters, edit text and set an ending. Retain each line's text identity
  and attached metadata when moving or editing it. Duplicates receive new
  identities where required, including attached event and choice IDs.
- [x] Support rich-text formatting and authored placeholders without losing
  existing markup or escapes. Keep raw source navigation available.

Acceptance: create and write a short multi-character conversation from an
empty project without typing directives. The same file remains editable in
the text editor, and source and visual operations share undo/redo.

### A8 — Choices and flow construction

Destination badges support dragging an existing route to another section
card, with a temporary wire, target highlighting and a validated source
proposal. Clicking the badge opens the existing connection editor, including
the destination picker. Reconnection retains the authored choice identity and
metadata and resets the changed route's manual layout.

The Write panel supports inline choice editing, duplicate and reorder
operations with condition metadata intact, and atomic creation of a new
connected terminal section. Choice formatting shares the rich-text toolbar.
Native VSCodium replay covers all of these operations, including reverting
the five source transactions to the original conversation. Core regressions
cover CRLF, stable choice and disabled-reason identities, conditions,
fallback ownership, and a combined insertion at the end of a file.

- [x] Add, edit, duplicate, reorder and remove choice rows under their owning
  utterances. Select existing destinations or create a connected section
  atomically. Draw, reconnect and remove graph edges using validated edits.
- [x] Create and edit terminal, wait, conditional branch and host-action
  sections, including both action outcomes and a branch's true/false routes.
  Use only combinations supported by the
  [flow dialect](../features/dialogue/syntax/flow.md). Write has a section composer and
  editable control forms. Proposals use the actual typed checker in an isolated
  analysis host and retain action identities and source comments.
- [x] Edit choice visibility, availability, disabled explanations and
  fallback routes. Build typed field comparisons, combine expressions and edit
  the authored expression directly. Validate the proposed source against the
  context, and keep disabled explanation identities stable for localization.
- [x] Connect compatible entries across files, declare external entries, and
  surface disconnected sections, missing targets and ambiguous references.
  Write can create document identities and public entries, qualified card
  routes open the destination in Flow, and linked renames reuse LSP Rename.
  Compiler flow diagnostics identify repairable destinations and invalid source.

Acceptance: visually construct a conversation with choices, a loop, a wait,
a conditional path, an action with both outcomes and a cross-file transition.
The shared parser, checker and emitted player agree with the authored map.
Invalid or incomplete drafts display their issues and remain editable.

### A9 — Shared characters, media and settings

- [x] Assign fonts in Flow by project, dialogue, shared or local character, and
  named rich-text style. Resolve font metadata for the game runtime and preview
  the actual project font in Flow, Read and Playtest. Support code-assigned
  document, node and player fonts. The showcase caches LÖVE font objects.
- [x] Discover compatible character exports across the owning project's
  indexed modules, including unsaved changes, and reuse existing cast aliases.
  Browse bounded pages of checked casts, import existing modules, declare local
  speakers and create shared character modules using the existing contract
  template. Import proposals recheck the resolved character registry.
- [x] Select expressions and inspect resolved portraits, display names,
  chatter profiles and character colors. The collapsible line inspector uses
  checked cast facts and supports new and existing lines. Speaker changes
  retain dependent values and surface incompatible expression or speech
  selections before applying a compiler-validated source proposal.
- [x] Select authored voice cue IDs, source locale, fallback policy and mix
  settings. The recording inspector discovers authored and checked audio
  cues on demand, accepts host-defined identifiers, shows and reuses locale
  recording associations from Localization Explorer, and loads bounded local
  audio for explicit audition. Cue and locale metadata remain source-owned.
- [x] Edit document identity, external entries, rich mode, shared module
  imports, typed bindings and other supported header settings. Expose project
  defaults through Dialogue Setup and distinguish inherited values from
  document overrides. The document inspector displays starter defaults
  independently of explicit script declarations and checks dependent contracts
  before applying changes. Existing font controls display inherited fonts.
- [x] Set utterance timing, speech mode, voice and expression from the
  selected line. Reuse existing character and audio definitions;
  see [characters and audio](../features/dialogue/characters-and-audio.md).

The native authoring replay edits two conversations using a shared cast and
voice cue, auditions recordings, reuses a locale-specific recording across
documents and checks custom chatter and timing edits. It also validates
document mode, typed module errors and binding changes. The core regression
checks cover metadata preservation and CRLF source, and the LSP tests check
typed header proposals against project contracts.

Acceptance: author two conversations using an existing cast and audio cues,
including locale-specific voice associations. Static metadata and actual
runtime playback responsibilities follow the existing host contracts.
Game-specific background music, sound effects and scene changes use declared
typed events or actions where available.

### A10 — Advanced steps, typed actions and events

- [x] Provide a searchable step menu with dialogue, narration, choice, wait,
  branch, action, and line-attached event controls. Explain which items can be
  inserted at the selected location and how they connect to the next step.
- [x] Select existing typed action/event definitions and edit supported payload
  values using their types, including nested JSON where representable.
  Provide validated JSON editing for advanced payloads.
- [x] Edit notification timing, anchors, stable event/action IDs, conditions,
  context/locals paths and binding defaults. Preserve timing and attachment
  semantics during reorder, duplicate, and delete.
- [x] Expose the currently supported rich-text presentation controls and
  advanced metadata with progressive disclosure. Open unsupported or dynamic
  properties at the relevant source location.

Acceptance: author the supported constructs used by the showcase without
hand-writing syntax, including asynchronous action routes and timed events.
Host behavior remains simulated in Playtest using its existing bounded player.

Qualification: the native control authoring replay creates wait and branch
sections, typed asynchronous action routes, spoken endings with inserted text
bindings, and legacy and typed timed notifications. It exercises nested payload
fields, advanced JSON validation, definition navigation, explicit identity changes,
event ordering, duplication, removal and undo. The shared compiler validates
payloads and attachment semantics, and native narrow-inspector checks cover the
step menu and typed forms. The existing presentation and binding-default editors
remain available in Write and Document settings.

### A11 — Authoring workflow and production integration

- [x] Reuse project search, layout, groups and colors; add keyboard shortcuts,
  accessible context menus, multi-selection and copy/paste of compatible
  section or line content. Remap internal copied routes and validate references.
- [x] Preview the authored or localized dialogue, start Playtest at the
  selected compatible entry, and surface current diagnostics and source
  navigation in the editor. Preserve draft text through refresh and conflicts.
- [x] Connect changed text to localization review, voice association and
  recording export through existing text identities and catalog workflows.
  Keep translations, review and recording metadata when text is edited;
  use explicit refactoring for identity changes.

Acceptance: complete a writing, branching, playtest and localization workflow
in one project, with no lost drafts, stale source navigation or orphaned
metadata created by visual edits.

Qualification: the native dialogue workflow replay uses the harbor playtest
project to select, drag and color a branching section group, preserve mixed card
colors when assigning a group, copy it with remapped
routes and fresh IDs, paste line content in the same and another compatible
script, preserve a draft across file changes, and start localized Playtest at
the chosen section. It edits translated text, checks the retained review
baseline and voice association, blocks removal of a protected translation
identity, opens the matching localization review, and exports a recording sheet. The
workflow also checks clipboard feedback, keyboard line selection, primary card
selection and light and high-contrast themes.
The shared clipboard proposal regression covers fresh identities, CRLF,
internal route remapping and incompatible external destinations.

### A12 — Qualification

- [ ] Cover every supported visual operation in a shared core and protocol
  regression matrix, including source ranges, project references, stable IDs,
  comments, rich text, Unicode, CRLF and malformed or conflicting drafts.
- [ ] Verify source-to-visual-to-source round trips, undo/redo, external edits
  during pending proposals, dirty multi-file buffers, and asset/config changes.
  Compare compiled behavior with the equivalent hand-authored scripts.
- [ ] Exercise the complete workflow in an installed VSIX using the dialogue
  showcase and a realistic large project. Measure editor-visible update and
  typing latency independently of LSP request time.
- [ ] Automate native editor screenshots for create, write, connect, resource
  selection, advanced properties and playtest in light/dark themes,
  narrow panes and high-contrast modes. Update the editor guide and runnable
  examples with current capabilities and review the rendered documentation.

### Implementation contract

The existing `.tdialogue` source and ordinary Tua modules remain the
authoritative game data. Extend the shared parser spans, typed queries and
`GraphEdit` proposals in `tua-core` and the existing versioned LSP adapter.
Use the current React Flow canvas and shared source-edit application path.
The resolved authoring model should include stable identities, supported edit
capabilities, source ranges and typed resource candidates. Keep layout in its
existing workspace storage. Text edits apply through ordinary undoable editor
transactions, with per-document versions and conflict checks for multi-file
changes. Preserve unrelated source and metadata; revalidate against the current
project before applying. Structural operations that temporarily need multiple
changes should propose one valid transaction. Retain a local draft when a
proposal cannot yet validate.

Build on the current reader, localization and playtest services. Any new
runtime syntax or semantic extension requires a separate dialect design and
runtime qualification. Asset discovery and audition must honor project
ownership, configured mappings, and the existing rule against executing
game code during authoring. Start with A7's end-to-end writing workflow and
deliver each subsequent phase with its own acceptance checks.

## Outcome

Support story conversations, NPC interactions, tutorials, radio dialogue and
short announcements through the same typed, renderer-independent player.

Authors should be able to share characters, translate dialogue, branch on typed
state, trigger declared actions, select expressions and voice, and resume safely.
Game authors retain rendering, input, assets, pause policy and persistent gameplay
state. The editor uses the same semantic facts as checking and compilation.

## What already exists

Do not implement these again:

- `.tdialogue` parsing, stable project-unique text IDs, labels, lines, choices and
  explicit endings; generated Lua data and source provenance.
- Typed `Dialogue` builtin, automatic runtime inclusion only when used, explicit
  imports and project runtime replacements.
- Independent players with explicit advance/choose, owned documents/snapshots,
  cancellation, disposal, generation and visit tokens.
- Shared typed character modules, name/portrait metadata, character completion,
  hover, navigation, unsaved overlays and dependency invalidation.
- Timed string-payload events with `shown` and `revealed` anchors, once-per-visit
  delivery, deterministic due-event ordering and pending-event cancellation.
- Optional per-line hold/fade hints; rendering, reveal and expiry remain host-owned.
- Headless examples and a production game integration with separate bounded
  conversation/message queues. `BoundedQueue` itself already exists.

## Consolidated scope

| Improvement or carried-forward item | Delivery milestone |
| --- | --- |
| Localization IDs/catalog integration, translation coverage and placeholders | M1; typed bindings in M2; styled placeholders in M6 |
| Typed dialogue context and serializable local variables | M2 |
| Conditions, conditional choices and branches | M3 |
| Typed event declarations and registered commands/actions | M4; waiting actions in M7 |
| Character expressions and portrait variants | M5 |
| Text emphasis, pauses, reveal speed and pronunciation metadata | M6 |
| Voice, waits, cancellation and asynchronous host actions | M7 |
| Save/resume, transcript and prevention of accidental effect replay | M8 |
| Label/target completion, rename, formatting, diagnostics and preview | M9, with semantic/editor support in each earlier milestone |
| Native examples: panel, speech bubble and non-pausing radio message | M10 |
| Deterministic execution limits and independent-session tests | M0, M3, M7 and the shared verification gate |
| Full upstream and consuming-game qualification | M10 |

The initial plan's portrait delivery and automatic builtin integration are
complete. “Dedicated script editing” is partially complete: highlighting and
character queries exist; the remaining capabilities are explicitly listed in M9.

## Design constraints

1. **One semantic implementation.** `tua-core` owns parsing, symbols, types,
   validation and source mapping. LSP/CLI/extension adapters consume those facts.
2. **No project execution during analysis.** Inspect declarations and literal
   metadata; never run handlers, predicates, catalogs or asset loaders for tooling.
3. **Ordinary typed APIs first.** Reuse `.tua` records, imports, existing generics,
   signals and helper contracts. Demonstrate compiler gaps with minimal imported
   fixtures before proposing general language changes.
4. **No arbitrary Lua inside dialogue files.** Conditions and value references
   form a small validated expression subset; effects go through declared host
   actions. Do not add an unrestricted interpreter or plugin registry.
5. **Host ownership stays explicit.** Core playback has no required LÖVE globals,
   filesystem, graphics, audio or wall clock. It does not decide to pause a game.
6. **Preserve compatibility.** Existing version-one scripts, string events,
   structured documents, `start/advance/choose`, runtime replacement and unused
   helper omission remain covered. Do not silently reinterpret existing prose.
7. **Bound new work.** Limit expression depth, automatic transitions, queued work,
   histories and input sizes. Report exhaustion without freezing an update.
8. **Use emitted Lua as evidence.** Preserve Lua 5.1/LuaJIT compatibility and verify
   the real bundled runtime, not only checker acceptance or disposable prototypes.
9. **Keep content portable.** Use original or appropriately licensed public example
   assets; never copy private game code, dialogue or artwork into Tua fixtures.

## Reuse existing Tua capabilities

| Existing feature | Reuse or integration work |
| --- | --- |
| [Localization](../features/localization.md) | Catalog index, `%{name}` placeholders, locale/fallback rules, diagnostics and Localization Explorer. Connect dialogue IDs; do not build another localization runtime. |
| [Signals](../features/signals.md) | Investigate existing declared-event schema and imported payload inference for dialogue event contracts. Do not force every host to use a signal bus. |
| [Audio](../features/audio/index.md) | Optional voice adapter over `audioSystem` or raw host audio. Keep subtitle and voice locale/fallback selection explicit. |
| [Sprites](../features/sprites.md) | Optional expression/animation adapter over `spriteSheet`, with per-player animation ownership. Core retains asset identifiers, not GPU objects. |
| [Typed saves](../features/save-contracts.md) | A JSON-shaped dialogue checkpoint and optional `Save` recipe. Core checkpoint export/import remains independent of LÖVE and disk. |
| Existing build/watch/editor infrastructure | Source maps, module invalidation, unsaved overlays, rename edits, diagnostics, cache and last-valid output. |

## Implementation sequence

| Order | Milestone | Dependencies | Reviewable result |
| --- | --- | --- | --- |
| 0 | M0 — Contracts and compatibility | Existing implementation | Documented data/API decisions, compatibility fixtures and baseline measurements |
| 1 | M1 — Localization | M0 | Localized lines/choices and coverage tooling |
| 2 | M2 — Context and locals | M0; integrates with M1 | Imported typed context and placeholder bindings |
| 3 | M3 — Conditions and choices | M2 | Deterministic branching and disabled/hidden replies |
| 4 | M4 — Typed events/actions | M0, M2 | Declared names, typed payloads and stable action identity |
| 5 | M5 — Expressions | M0 | Reusable character variants and editor assistance |
| 6 | M6 — Text presentation | M1, M2 | Renderer-neutral text spans and reveal metadata |
| 7 | M7 — Voice and waits | M4; integrates with M1/M6 | Cancellable host actions, voice references and waiting state |
| 8 | M8 — Checkpoints and history | M1–M7 contracts settled | Validated resume policy and bounded transcript |
| 9 | M9 — Authoring tools | Shared facts from M1–M8 | Formatter, rename, navigation, flow diagnostics and preview |
| 10 | M10 — Showcase and qualification | M1–M9 | Native examples, documentation and consuming-game evidence |

This is a delivery order, not permission to postpone basic typing/editor support
until M9. Every new reference or field needs diagnostics, completion, hover and
navigation where relevant in its own milestone. M9 adds tools that span the whole
format. Build the showcase skeleton early and extend it after each milestone.

## M0 — Settle contracts and preserve compatibility

- [x] Audit the parser model, emitted document, bundled contract, runtime,
  localization index, signals, saves and existing editor queries.
- [x] Record exact compiler/runtime revisions and current headless, rendered,
  allocation and editor workloads. Preserve representative version-one fixtures.
- [x] Define stable document, line/text, choice and action identities. Current
  generated node IDs and event-array positions must not become accidental save IDs.
- [x] Decide authored format versioning separately from emitted-document and
  checkpoint versions. Diagnose unsupported versions clearly; retain old readers
  or provide an explicit migration path for any incompatible syntax.
- [x] Define context, local-state, event and presentation ownership. Specify which
  snapshots are copied and which state may be shared immutably across players.
- [x] Define configurable limits and observable failure states for future
  automatic transitions, nesting and asynchronous work. Preserve the existing
  64-event-per-line validation unless an explicit compatible change is justified.
- [x] Write small imported-type probes before selecting new APIs. All illustrative
  syntax/API proposals in implementation reviews must be labeled as proposals
  until parser, runtime and editor tests establish them.

**Acceptance:** old scripts and structured inputs still check, build and execute;
independent players and caller-owned data remain isolated; unused runtimes stay
absent. A short decision record settles each milestone's public contract before
its implementation expands across compiler and runtime surfaces.

### M0 completion record

Completed with an audit/decision record and preserved compatibility evidence;
no production grammar or runtime behavior changed.

- [Contracts and integration audit](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/dialogue/CONTRACTS.md): stable identity, independent version boundaries,
  ownership, future work limits/faults, checkpoint consequences and the minimal M1 proposal.
- [Baseline guide and results](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/dialogue/README.md): exact compiler/runtime and fixture/harness provenance,
  separate CPU/allocation runs, native JIT-off/on reference rendering, and actual
  LSP completion/hover/definition/unsaved-edit workloads.
- `crates/tua-cli/tests/dialogue_contracts.rs`: old scripts and structured data,
  two players, mutable input/snapshot isolation, lifecycle, imported types, unused
  runtime omission, project replacement and unsupported authored versions.
- Probes establish two explicit integration gaps for M2/M4: unknown context-field
  reads pass checking, and a declared signal bus nested in a re-exported record
  accepts an invalid payload. Directly exported buses reject that payload.
  Reproductions are retained; M0 does not silently widen types or promise these
  gaps are fixed.

At the M0 checkpoint, identity/schema/options names and fault states in the
decision record were **design contracts**. M0 retained the existing version-one behavior. M1 below implements its
localization and emitted-schema contracts.

## M1 — Localization and translation coverage

- [x] Map stable line and choice text IDs to the existing catalog index. Decide
  how source prose supplies default text and how catalog extraction/updates work
  without overwriting translator edits.
- [x] Add placeholder parsing/validation using the existing `%{name}` convention
  where compatible. Do not conflate a translated dialogue line with the existing
  `I18n.t` string-array result used for other dialogue catalog entries.
- [x] Resolve line and choice translations with the established locale fallback
  chain. Provide per-player locale selection without mutating unrelated players.
- [x] Define behavior for switching locale during reveal or a choice: preserve
  stable selection/line IDs and define whether text is re-presented; never replay
  gameplay effects merely because a translation changes.
- [x] Validate missing/extra placeholders, entry shape, missing keys and source
  drift. Integrate dialogue coverage and source navigation into the existing
  Localization Explorer. Define warning/error policy for incomplete translations.
- [x] Cover character display-name localization without requiring every character
  name to be a catalog key. Plain string names remain valid.

**Acceptance:** two players can show different locales; fallback and missing-entry
behavior are deterministic; translated choices keep their stable IDs. Tests cover
plural values, escaping, Unicode text, missing/extra arguments, changed catalogs,
unsaved edits and runtime replacement. The example includes two locales and a
clearly incomplete translation to demonstrate coverage diagnostics.

### M1 completion record

Implemented in `e773bec4`, with measured allocation cleanup in `370d0725`.
The [dialogue guide](../features/dialogue/localization.md#localize-lines-choices-and-character-names)
and [English/French example](https://github.com/Kyonru/tua-lang/tree/main/examples/dialogue/localization)
cover source fallback, scalar/plural placeholders, shared character names,
independent locales, no-replay presentation refresh and schema compatibility.

The existing Localization Explorer now includes source coverage/navigation;
read-only extraction preserves translator edits. Watch and unsaved editor changes
use shared analysis. See the [M1 verification and measurements](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/dialogue/M1.md)
for exact clean compiler identities, validation, remaining costs and native captures.
Installed-editor UI and large-catalog performance remain unqualified; M2's typed
context/argument bindings and the M0 compiler probes are still pending.

## M2 — Typed context, placeholders and local variables

- [x] Bind a script to a declared/imported context shape using ordinary `.tua`
  types and values wherever practical. Carry the shape across imports/re-exports.
- [x] Expose a read-only view of host-owned facts such as player name, inventory,
  quest state and reputation. Reading context must not invoke arbitrary methods
  or mutate the supplied game state.
- [x] Add explicit per-player local variables with declared primitive/serializable
  types, defaults and scoped access. Choose a small assignment/update model; keep
  progression/inventory changes in host actions rather than hidden script writes.
- [x] Define when context is sampled/refreshed and when local updates become
  visible. Specify reset, restart, loop and dispose behavior separately.
- [x] Type placeholder arguments against the bound context/locals, including
  optional values and formatting. Reject wrong paths and incompatible values.
- [x] Define checkpoint eligibility: callbacks, userdata, entity objects and
  external service handles are not serializable dialogue locals.

**Acceptance:** a misspelled context field fails after cross-module import;
completion and hover show the correct fields; writes through read-only context
fail. Two players sharing a document cannot share mutable locals accidentally.
Defaults, nil handling, context replacement and restart behavior have runtime
regressions without introducing a module-wide `any` boundary.

### M2 completion record

Implemented `Save.shape` for headless validated copies, `Dialogue.context` for typed
fact/local definitions, and `@context` / `@bind` for imported scalar placeholders.
The supported API preserves concrete payloads through re-exports and checks readonly
writes. Each player owns its values; explicit replacements refresh presentation
without replaying events. Start resets locals, loops preserve them, cancellation
retains inspection state, and disposal clears retained data and validators.

Context-bound assets emit schema two; existing documents remain compatible.
Shared editor analysis supplies diagnostics, completion, hover and declaration
navigation. See the [context guide](../features/dialogue/conditions.md#typed-context-and-conversation-locals),
[runnable example](https://github.com/Kyonru/tua-lang/tree/main/examples/dialogue/context),
and [M2 validation record](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/dialogue/M2.md).
The record preserves a narrower nested-shape generic inference/formatter follow-up;
M2 uses concrete derived signatures and does not claim to repair arbitrary wrappers.
Installed-editor UI and rendered showcase qualification remain outside this slice.

## M3 — Conditions, branches and choice availability

- [x] Define a small typed condition language: literals, field reads, comparisons
  and boolean operations. Set precedence, optional-value rules, short-circuiting
  and depth limits; exclude arbitrary calls and side effects.
- [x] Add conditional branches and distinct visible/enabled choice states.
  Disabled replies can expose a localized reason, such as “Requires 20 coins.”
- [x] Specify choice reevaluation when host facts change. Selection by stable ID
  must revalidate eligibility against the current accepted context; stale UI must
  not authorize a purchase or other action. The host remains authoritative.
- [x] Define an explicit fallback for no available choices, rather than leaving a
  player stuck with an empty selection. Preserve explicit line acknowledgement.
- [x] Add a bounded automatic-transition loop for condition-only paths. Yield or
  enter a documented issue state on budget exhaustion instead of hanging.

**Acceptance:** tests cover short-circuiting, missing/nil fields, changed context
between display and selection, hidden versus disabled options, no-choice fallback,
loops, forward references, deterministic evaluation order and instruction limits.
The editor diagnoses wrong types and invalid targets at authored source locations.

### M3 completion record

Implemented typed, data-only conditions, branch-only labels, visible/enabled choice
metadata, localized disabled reasons and explicit no-choice fallback targets. Shared
context facts power diagnostics and editor path queries, including re-exports.
Choice submission rechecks accepted facts; ordinary refreshes preserve execution
identity and events, while fallback transitions create a new visit. Automatic loops
stop with an inspectable fault and require explicit recovery.

Conditional assets use schema three; legacy/schema-one/schema-two playback remains
supported. Limits and optional-value semantics are documented in the
[condition guide](../features/dialogue/conditions.md#conditions-branches-and-available-choices). The
[example](https://github.com/Kyonru/tua-lang/tree/main/examples/dialogue/conditions)
and [M3 validation record](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/dialogue/M3.md)
cover emitted Lua, imported typing, stale UI, failure atomicity and native LÖVE with
JIT off/on. Installed-editor UI and rendered showcase qualification remain M10 work.

The separately requested Animal Crossing-style speech blips are planned under M6
(reveal cues) and M7 (typed profiles and host audio adapter); M3 introduces no audio
dependency or automatic gameplay action.

## M4 — Typed events and registered host actions

**In progress — identity foundation:** timed notifications accept explicit
`[id:...]` with a required logical `@document` ID. Schema 4 validates document-wide
uniqueness, owns metadata, and returns `eventId`, `documentId`, and source coordinates.
Legacy records and schemas remain supported. Identity survives reordering and text
edits; delivery still uses per-player generation/visit tokens. This is not persistent
action execution or deduplication. See the [identity validation record](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/dialogue/M4-event-identity.md).
**Typed notifications implemented:** `Dialogue.events` reuses `Save.shape` runtime
validation and inferred payload facts. Registry imports and bounded `@emit` JSON
payloads have shared diagnostics, event/top-level argument completion, hover and
contract navigation. Typed readers preserve imported payload types; capture occurs
at player construction. Legacy notifications remain dynamic string events. Context
composition uses the same registry instance.

**Registered synchronous actions implemented:** `Dialogue.actions` captures typed
payload shapes and effect classifications. `@action` has stable identity and explicit
success/failure targets. `runAction()` dispatches one host handler; traversal never
executes it. Missing handlers, errors, invalid results and destination errors fault
with source identity. Cancellation/restart/disposal invalidate stale results.
Payloads and handler maps are captured at construction. Schema 6 composes actions,
context and timed notifications. Async handles remain M7; checkpoint/reconciliation
policy remains M8. There is no automatic retry or exactly-once guarantee. See the
[action validation record](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/dialogue/M4-actions.md).

Follow-up: general tagged-record sibling-field narrowing is not yet available;
use `events.read.name(notification)` for checked payload access. Nested JSON key
completion can be expanded later; nested payload types already validate. See the
[typed notification validation record](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/dialogue/M4-typed-events.md).

- [x] Reuse existing declared-event/schema facts where possible to expose a typed
  action/event contract from a `.tua` module. Keep signal buses optional adapters.
- [x] Add validated structured payloads and argument completion; retain existing
  undeclared string-payload events as a compatible, explicitly dynamic path.
- [x] Separate notification events from actions whose completion or outcome affects
  flow. Both remain requests to host code, never executable Lua in script text.
- [x] Give persistent actions stable authored identity. Name plus array position
  is insufficient: names may repeat and declarations may be reordered.
- [x] Preserve `shown`/`revealed` timing, ordering, limits and lifecycle tokens.
  Decide payload capture time so handlers do not observe accidental later mutations.
- [x] Define unknown-action, handler-error and invalid-result behavior. Include
  source identity in issues and distinguish presentation-only actions from
  consequential gameplay actions for resume policy.

**Acceptance:** wrong imported event names/payloads fail statically where declared;
legacy events still work. Emitted-runtime tests cover typed records, repeated
names, mutation isolation, reentrant handlers, handler failure, cancellation and
stable identity after harmless text edits. Completion/hover/definition use shared
core facts rather than an extension-only event index.

## M5 — Character expressions and portrait variants

Implemented: `@expression name` selects typed shared character metadata. Schema 7
snapshots expose expression/portrait/portraitAnimation; omission resets to the
character's default portrait. Constructors capture selected strings; hosts own all
sprite playback and image resources. Imported/re-exported expression diagnostics,
completion, hover and declaration navigation use shared core facts. Static-image
and spriteSheet adapter recipes live in the dialogue guide. Animation IDs are host
metadata; their existence is checked by the host's adapter, not by dialogue analysis.
See the [M5 validation record](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/dialogue/M5-expressions.md).


- [x] Extend shared character records with named expression metadata. Preserve the
  existing optional single `portrait` field as the simple/default case.
- [x] Allow an utterance to select a declared expression. Validate names across
  imported/re-exported character modules and support expression completion.
- [x] Carry the selected expression and resolved asset identifier to the renderer;
  define missing/default behavior and per-line reset versus explicit persistence.
- [x] Provide an optional static-image and `spriteSheet` adapter recipe. Keep
  animation playback state per presentation instance and GPU resources host-owned.

**Acceptance:** two speakers and two simultaneous players can show different
expressions without shared animation state; omitted/unknown expressions behave as
specified; old portrait-only characters still work. Asset navigation remains
static and does not load images during analysis.

## M6 — Text presentation and reveal metadata

**Complete on the feature branch:** optional typed `Dialogue.reveal` consumes resolved
snapshots, segments Unicode 15.1 extended graphemes, exposes inclusive UTF-8 cluster
ranges, and emits at most one eligible speech cue per update. Finish/clear/refresh
invalidate or suppress stale delivery; reduced motion reveals silently. The host owns
rendering, shaping and audio. The official 1,187-case grapheme corpus is exercised on
emitted-runtime tests. Schema-8 typed documents now support rich presentation runs,
pauses/rates, pronunciation hints and selected-template origin mappings. `.tdialogue`
rich authoring, schema-8 emission, catalog checks and mark-name editor queries
are implemented. See the [authoring qualification](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/dialogue/M6-authoring.md).
See the [reveal validation record](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/dialogue/M6-reveal.md).


**Styled-text contract and runtime:** the
[contract](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/dialogue/M6-text-contract.md)
defines explicit rich-text opt-in, renderer-neutral runs, source mappings, bounded
marks and reveal timing. A separate unexpanded template resolver preserves literal
placeholder insertion; existing string resolvers remain compatible. Typed runtime
usage and explicit `@text rich` authoring are available.

- [x] Define a renderer-neutral representation for styled text, emphasis, pauses,
  reveal speed and pronunciation hints, with a plain-text fallback.
- [x] Establish logical text ranges and source mappings through translation,
  placeholder expansion and escaping. Keep substituted values as text, not markup
  that can inject commands, events or styles.
- [x] Specify nesting, unknown marks, duration bounds and malformed-markup errors.
  Keep presentation hints separate from consequential events/actions.
- [x] Support grapheme-aware reveal in the example adapter. Specify the mapping
  from logical text spans to renderer/layout clusters; do not split combining
  sequences or assume byte offsets equal displayed characters.
- [x] Define finish-reveal, skip and reduced-motion behavior, including whether
  presentation pauses are skipped. Preserve an exact host report for `revealed`.
- [x] Expose optional speech-blip reveal cues for Animal Crossing-style character
  chatter. Derive them from actually revealed grapheme/word boundaries, not bytes
  or render frames. Include stable generation/visit/presentation identity so a host
  can reject stale cues. Whitespace is silent; punctuation may pause or suppress a
  cue. Locale changes, restored presentations and finish-reveal must not replay the
  whole line as a burst. Keep these presentation cues separate from gameplay events.
- [x] Document font coverage, shaping and bidirectional-layout responsibilities.
  Accepting Unicode strings is not proof of multilingual rendering support.

**Implemented on `feature/tdialogue-rich-text` (not merged):** the shared Rust
text-field parser and bounded Lua runtime agree on a shared parity corpus. The
runtime supports typed rich documents and localized template callbacks; the
`.tdialogue` directive emits schema 8 with shared diagnostics and editor queries.

**Implementation checklist:**

- [x] Implement and test bounded raw text-field tokenization and fallback templates.
- [x] Integrate the opt-in directive, versioned document emission and shared editor facts.
- [x] Add typed `I18n.dialogueTemplate` selection with locale/plural metadata.
- [x] Connect template resolution to dialogue players and build owned presentation
  runs and origin mappings for schema-8 typed documents.
- [x] Integrate typed-document rates/pauses with reveal and verify lifecycle semantics.
- [x] Qualify styled/localized examples and the acceptance matrix below.

**Acceptance:** tests cover combining marks, emoji sequences, non-Latin text,
escaped markup, expanded placeholders, localized span order, pause/skip and invalid
nesting. Plain renderers can ignore styles and still display correct text. Styled
text cannot execute host actions through a translated or substituted value.

## M7 — Voice and asynchronous actions

**Audio metadata foundation:** schema-10 voice descriptors and typed shared speech
profiles support explicit line selection, overrides and silence. Locale fallback and
mixing are declared policy; playback, cadence processing and lifecycle orchestration
remain host-adapter work. Existing rich runs supply pronunciation hints. See the
[audio metadata qualification](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/dialogue/M7-audio-metadata.md).

**Action-handle foundation implemented on the feature branch:** handlers may return
typed `Dialogue.actionHandle` values. Single settlement, one-visit ownership,
explicit result consumption and lifecycle invalidation preserve bounded execution.
Snapshots expose status and source identity. Host timeouts are explicit rejection;
schema-9 authored waits and explicit suspension are implemented. Audio and host
skip policy are implemented below. Wait updates complete at most one wait and discard
excess time; suspension preserves clocks and defers action consumption.
See the [action-handle qualification](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/dialogue/M7-action-handles.md)
and [wait/suspension qualification](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/dialogue/M7-waits-suspension.md).

- [x] Attach optional voice/cue identifiers and pronunciation metadata to lines,
  with explicit subtitle and voice locale/fallback policy. Reuse `audioSystem`
  or host audio through an adapter; do not create another audio engine.
- [x] Support optional typed character speech profiles shared across scripts, with
  a named voice/sample-set identifier, pitch range, variation, gain, minimum cue
  interval and character/word cadence. Allow a per-line override or silence. Keep
  audio asset loading, sample selection/synthesis, mixing and playback in the host
  adapter; the core stores data and emits cues without requiring audio or LÖVE.
- [x] Provide an optional LÖVE/`audioSystem` speech-blip adapter example with original
  or appropriately licensed samples. Demonstrate per-character voices, bounded
  polyphony/voices, source reuse, rate limiting and deterministic variation using
  a private seed (never consume gameplay RNG). Do not bundle proprietary sounds
  or assume a phoneme mapping transfers unchanged between spoken languages.
- [x] Define speech-blip ownership for concurrent players, pause, skip, line advance,
  cancellation and disposal. Coalesce/drop excess cues when a long frame reveals
  many units; never queue an unbounded catch-up burst. Offer independent chatter
  volume/mute controls, retain readable subtitles when silent, and suppress chatter
  during recorded voice by default unless explicitly mixed by the host.
- [x] Add host-managed asynchronous action handles with explicit completion,
  failure and cancellation. Define single settlement and handling of synchronous
  completion, immediate failure and late callbacks.
- [x] Add waiting flow for declared actions or authored durations. Determine which
  waits use dialogue time, how concurrent waits are bounded, and how completion
  resumes without recursive unbounded execution.
- [x] Specify line-advance and skip policy: finish text, stop/continue voice, cancel
  cancellable actions, and refuse or defer skipping non-cancellable actions.
- [x] Define suspension separately from cancellation. Menus or host suspension
  must not silently let paused dialogue timers finish; external work behavior is
  explicit and stale completions cannot resume a replaced player.
- [x] Expose pending-action status and source identity for diagnostics without
  coupling gameplay to inspector availability.

**Acceptance:** fake host handles test success, error, timeout policy, double
completion, cancel-before-complete, completion-after-reset and interleaved players.
Speech-blip tests also cover spaces/punctuation, combining marks and emoji, slow
and accelerated reveal, long-frame catch-up, finish-reveal, locale refresh, mute,
private-RNG reproducibility and concurrent character voices without duplicate cues.
A native voice example verifies ownership and cleanup, missing audio fallback,
muting, skipping and pause/resume. No required threads, coroutines, wall clock or
LÖVE dependency enters the core player.

**Host audio example implemented:** `examples/dialogue/audio` supplies typed controller
and LÖVE backend code, original synthetic samples, five owned Sources per player,
private RNG, coalesced cues, independent mute, recording locale fallback and explicit
pause/finish/navigation cleanup. Emitted Lua and native rendered JIT-on/off regressions
cover ownership and source reuse. Word cadence uses a replaceable ASCII boundary
callback, not a universal language segmenter. The recording fixture is synthetic;
real voice acting uses the same cue mapping. The bound host skip policy in
`examples/dialogue/actions` refuses pending
non-cancellable work and discarding settled results; accepted skip cancels the
conversation through existing lifecycle APIs. See the
[skip policy qualification](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/dialogue/M7-skip-policy.md)
and the
[audio adapter qualification](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/dialogue/M7-audio-adapter.md).

## M8 — Save/resume and bounded conversation history

**Initial plain-dialogue checkpoint slice:** version-1 export/restore supports line,
choice and wait boundaries, validates graph identity and timers, and preserves
fired events and suspension. It restores into a fresh player and silently completes
line reveal. Context/registry documents, branches and conditional choices are
rejected in version 1. Version 2 now supports typed locals, bindings, branches and
conditional choices while rebinding current facts. Restore rejects unavailable
choices without following fallback. V3 now supports action/event registry documents with explicit
`checkpointEffects = "settled"` opt-in. Only line/choice/wait boundaries with no
in-flight action can be saved; restore dispatches nothing. The default registry
exclusions and v1/v2 formats remain unchanged. A typed host recipe qualifies
single-writer durable action reconciliation; the ordinary-dialogue Save recipe
covers typed-local persistence and explicit host storage timing.
See the [typed checkpoint qualification](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/dialogue/M8-context-checkpoints.md).
See the [plain checkpoint qualification](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/dialogue/M8-plain-checkpoints.md).

- [x] Define a versioned, validated JSON-shaped checkpoint: document identity and
  compatible content version, stable position/choice IDs, locals, locale, logical
  timers, relevant event-delivery/action status, and deterministic execution state.
  V3 explicitly records settled action status and fingerprints compiled action
  contracts; opaque pending work is deliberately excluded. See the
  [v3 qualification](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/dialogue/M8-settled-checkpoints.md).
- [x] Specify what is deliberately not saved: closures, GPU/audio objects, opaque
  host handles, absolute wall-clock timestamps and the whole gameplay context.
  Rebind host context, handlers and presentation after restoring.
- [x] Define compatible text edits versus incompatible graph/schema changes.
  Reject incompatible checkpoints or require explicit migrations; never silently
  jump to a similarly numbered node. Reuse `Save` validation/migration concepts.
  V2 validates locals against the rebound Save shape and fingerprints conditions,
  bindings and defaults. The required host key owns incompatible schema/semantic
  changes not distinguishable from defaults; migration remains explicit.
- [x] Choose safe checkpoint boundaries for pending actions. Initially reject or
  defer checkpoints with non-resumable work; resumable actions need an explicit
  host policy and durable identity, not replay-on-load by default.
  Core rejects registry documents by default; v3 explicitly opts into settled
  line/choice/wait boundaries. Ready/pending/executing actions remain excluded.
  The host recipe stores
  a prepared intent/committed receipt and only dispatches after explicit recovery.
- [x] Provide durable idempotency keys or an acknowledgement protocol for
  consequential actions. Explain the crash window between an external effect and
  recording delivery: exactly-once rewards require host-side atomic persistence
  or idempotency, not merely an in-memory “fired” flag.
  The typed `dialogue-durable` example persists occurrence IDs, local gameplay
  counters and receipts atomically in one Save candidate, reopens uncertain writes,
  and requires acknowledgement. External authorities must implement their own
  idempotency/lookup contract. See the
  [reconciliation qualification](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/dialogue/M8-durable-actions.md).
- [x] Add an optional bounded transcript with text IDs, displayed text/locale,
  speaker identity and selected replies. Define capacity, eviction, redaction,
  save inclusion and whether history preserves original displayed translations.
  Implemented opt-in player history with count/string-byte limits, oldest eviction,
  oversized-record rejection, owned snapshots, redaction and clear/dispose cleanup.
  Checkpoints exclude history; restore does not replay it. Original displayed text
  and locale remain unchanged by refreshes. See the
  [history qualification](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/dialogue/M8-history.md).
- [x] Provide an optional `Save.contract` recipe; leave storage and write timing
  to the host. Keep dialogue restart, checkpoint restore and transcript browsing
  distinct operations. The typed checkpoint example qualifies native process
  restarts and injected Save failures; see the
  [Save recipe qualification](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/dialogue/M8-save-recipe.md).

**Acceptance:** checkpoint round-trips across line/choice/wait boundaries, schema
changes, changed documents, corrupt data and locale changes are deterministic.
Test crashes around an idempotent host action and show that restore does not
silently duplicate rewards. History remains bounded; records do not retain large
context objects. Core export/import works without a filesystem or LÖVE.

## M9 — Authoring, diagnostics and preview

**Complete.** The supported authoring/refactoring contract is qualified through
core, CLI, LSP and native VS Code checks, including an isolated installed development
VSIX. See the [M9 qualification](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/dialogue/M9-authoring.md)
for evidence, limits and reproduction. This is not a released-extension certification
or a perceived-latency measurement.

- [x] First authoring slice: file-local label/flow-target completion, hover and definition for
  choice, wait, branch, action and fallback references. Shared core recovery supports incomplete
  targets; LSP replaces whole dotted/hyphenated names with Unicode-correct ranges. Duplicate labels
  are excluded. Tests cover unsaved edits, deletion/recreation and prose/payload isolation. Native
  editor qualification is recorded below; no perceived-latency claim is made.

- [x] Placeholder authoring slice: completion, typed hover and binding navigation for plain/rich
  lines, choices and disabled reasons. Reuse the strict header parser for incomplete text, preserve
  Unicode/name-only ranges, and refresh imported context types and unsaved bindings. Ignore percent
  escapes, markup attributes, comments and payloads; suppress ambiguous headers. Native editor
  checks cover placeholder and imported-context queries.
- [x] Typed action/event authoring refinement: cursor-prefix filtering and shared whole-token
  replacement spans for names and top-level payload keys, preserving quotes and Unicode ranges.
  Exclude nested keys and escaped quoted values; verify forwarded import refresh and removal.
  Protocol and native qualification are recorded below.
- [x] Context-path authoring refinement: shared recovery for bindings and conditions, member-only
  replacement spans, Unicode-safe edits and incomplete paths. Exclude branch tags and
  quoted/default/payload text. Verify forwarded context refresh, deletion, hover and definition;
  native editor qualification is recorded below.
- [x] Character-expression authoring refinement: reuse parser metadata attachment rules instead of
  backward text scanning; preserve full dotted/hyphenated name edits. Reject duplicates and invalid
  ownership; verify forwarded imports and unsaved character refresh. Native editor qualification is
  recorded below.
- [x] Authored voice-cue completion, hover and project-scoped Find References use decoded IDs and
  JSON-aware ranges, with unsaved refresh and incomplete-string recovery. Exclude malformed
  candidate scripts, separately indexed project roots and unrelated text. Scope follows loaded
  configs; automatic discovery of unopened nested projects remains a workspace follow-up. Cue assets
  remain host-owned; file definition/rename is not inferred.
- [x] Source authoring queries cover labels, choice targets, context fields, placeholders, actions,
  expressions and authored voice references using shared facts. Native authoring qualification is
  recorded below; voice resource discovery would require an explicit host catalog contract, not
  guessed filesystem paths.
- [x] Text-identity refactor slice: explicit rename/reference queries connect authored
  line/choice/reason IDs, locale entries and recognized typed localization calls. Preserve namespace
  and unrelated prose/flow/action identities. Reject duplicate IDs, destination conflicts and
  malformed dialogue sources; keep edits within the owning project and use unsaved overlays. Dynamic
  host strings remain outside this static reference set. Native editor checks exercise cross-file
  references, rename and conflicts.
- [x] File-local flow-label references and rename: strict parser facts cover
  choice/wait/branch/action/fallback edges, with Unicode-safe source ranges and unsaved-buffer
  refresh. Reject invalid scripts and destination conflicts; preserve prose, text/action IDs and
  JSON. Host entry strings and saved checkpoints require separate migration. Native editor checks
  include declared-entry rename. Dynamic host strings remain manual.
- [x] Add project-wide rename/reference edits for supported symbols across `.tua`, `.tdialogue` and
  catalogs. Reject ambiguous/dynamic references and conflicts; preserve stable text/action identity
  unless that identity is deliberately renamed. Supported cross-file symbols are static text IDs:
  authored line/choice/reason IDs, configured catalog entries and recognized typed localization
  calls. Flow labels are file-local, including external-entry declarations. Arbitrary host keys,
  action identity migration and registry-member refactoring are not inferred.
- [x] Dedicated full-document dialogue formatter preserves prose whitespace, escapes, IDs, payloads,
  metadata attachment and meaning. Shared dispatch covers CLI project/explicit/stdin/check modes,
  LSP document formatting and read-only format preview, without Lua layout. Corpus tests verify
  idempotence and emitted semantic equivalence apart from source coordinates. Invalid scripts yield
  no edits; native document-formatting qualification passes. Range/on-type layout is not part of
  this full-document contract.
- [x] Diagnose dangling targets, duplicate identities, malformed conditions and provably unreachable
  paths. Distinguish proven impossibility from dynamic context; allow declared externally started
  entry points so they are not falsely marked unreachable. `@entry label` headers declare additional
  roots; warnings prune only context-free constant conditions and never remove emitted nodes.
  CLI/LSP parity tests cover warning severity/ranges and live declaration edits.
- [x] Static preview foundation: `AnalysisSnapshot::dialogue_preview` exposes the shared parsed
  document and source-located choice/fallback/wait/branch/action routes. Text, conditions, timing
  and presentation metadata remain authored data; no imports, handlers or assets execute, and no
  reachability is inferred. Missing or malformed overlays return no preview; deletion/recreation
  refresh is tested. This is a core query only, not an editor command or runtime simulation.
- [x] Editor outline slice: `tua/dialoguePreview` transports static section/text/ route facts with
  UTF-16 ranges and document versions. Preview Dialogue uses shared source navigation and
  hidden-view refresh, rejects stale navigation and responses, clears invalid source and bounds
  large views. No host handlers or assets execute. Mock evaluation and graphical layout are
  described below.
- [x] Mock-condition evaluation foundation: core parses explicit JSON `context` and `locals` records
  without imports or handlers. Strict boolean/nil rules, short-circuiting, scalar equality, ordered
  numeric comparisons and path errors match the emitted condition runtime. Missing fields/null mean
  nil; errors retain expression source spans. Input is limited to 64 KiB, 4,096 values, 32 nesting
  levels and finite numbers within ±2^53 for interpreter portability. Arrays are rejected. This does
  not validate imported context schemas or execute a dialogue. Transport/UI controls and text
  presentation are implemented below; route execution is intentionally not simulated.
- [x] Explicit mock input in the editor: drafts stay in memory and only apply on Apply mock context.
  Core probes branch/visibility/availability conditions independently (up to 4,096), preserving all
  routes and source-located errors. JSON validation errors clear mock results without discarding the
  static outline. Clear, refresh, document switching and in-flight response ordering are covered.
  The LSP accepts optional JSON text; no host code or imported schemas execute. This is not
  conversation traversal, fallback selection or action simulation.
- [x] Mock-text foundation: resolve explicit scalar `args` and all `@bind` paths once, with binding
  precedence, nil-only defaults and false preservation. Format the parser's plain templates with
  one-pass named substitution and percent escapes; replacement values never become markup or
  placeholders. Rich source uses the shared mark-free template. Missing/invalid bindings or
  arguments report source locations. Retained argument text and each output are capped at 64 KiB,
  including numeric expansion. Numeric previews use deterministic decimal formatting; Lua `tostring`
  spelling can differ by runtime. Editor integration is covered below; locale resolution is outside
  this authored/plain-text preview contract.
- [x] Mock-text presentation: the core formats lines, choices and disabled reasons once per explicit
  apply/refresh with 4,096-field and 1 MiB aggregate limits. LSP preserves authored fields and
  carries results/errors separately. The editor escapes substitutions, retains authored disclosures,
  links errors to source, distinguishes binding errors from per-field failures, and labels truncated
  fields. Apply mock context now evaluates conditions and text together; authored reset and
  stale-response protections apply to both. Rich styles and locale resolution remain outside this
  plain-text preview.
- [x] Static conversation graph/text preview with source navigation and explicit mock-context input.
  The bounded source-order map includes loops and disconnected sections, numbered source-linked
  routes, shared pan/zoom, keyboard navigation, and same-file expansion/zoom retention. Limits (40
  sections/80 routes) and omitted missing/ambiguous/undisplayed targets are explicit. Native
  development-host tests cover navigation, focus, zoom, narrow panes and refresh state. No handlers
  or loaders execute; runtime tracing remains separate. Installed development-VSIX qualification
  passes; richer localized/styled text is an optional follow-up.
- [x] Runtime diagnostic sampling foundation: the opt-in inspector wraps direct and typed player
  constructors, samples current state/node/action, wait timings, suspension and issue codes, and
  uses existing bounded transport/weak retention. It omits text, context, payloads, error messages
  and history, and calls no player methods or handlers. Current samples do not claim complete
  transition tracing.
- [x] Optional sampled diagnostic history: retain the latest 20 observed changes per player,
  including generation/visit, node/action, suspension and issue codes. It is off by default, caps
  strings at 240 bytes, coalesces unchanged samples, preserves weak ownership, and omits payloads.
  UI/settings distinguish sampled history from event tracing; brief transitions, settlements and
  fallback provenance still need explicit event instrumentation below.
- [x] Public action-handle diagnostics: show status, handle identity, ignored resolve/reject
  counters, attempts after cancellation and a redacted cancellation failure flag. Attached player
  data and sampled history carry the handle ID. Wrappers preserve validation/returns/reentrant
  cancellation; weak metadata avoids callback-cycle retention under Lua 5.1/LuaJIT. Runtime-internal
  deferred handles and full event chronology remain outside this slice.
- [x] Bounded current translation provenance: inspect rich line/choice/disabled-reason metadata
  without resolving again. Report requested/resolved locales, plural variant and direct built-in
  authored-source fallback; plain/custom missing provenance stays unknown. Cap at 64 fields and omit
  prose/arguments. Lua runtime and native LÖVE sampling regressions cover fallback, privacy and
  bounds. Historical fallback tracing and speaker-name provenance remain outside this slice.
- [x] Show actionable runtime issue data: current node/action, wait status, cancelled/stale
  completion, budget exhaustion and missing translation fallback. Keep tracing bounded and optional;
  omit sensitive payloads by default. Current issue details include node/action IDs and the
  configured automatic-transition budget. Existing handle counters and translation provenance cover
  the supported cancellation/fallback cases. Optional history is explicitly sampled, not complete
  event chronology; runtime-internal handles and legacy resolver provenance stay unknown.
- [x] Dialogue-preview file lifecycle: workspace disk changes, deletion/recreation and closed
  buffers invalidate source links and pending responses. Dirty overlays stay authoritative; hidden
  views refresh on reveal. Watchers are panel-scoped and disposed with the view. Provider
  regressions cover these transitions and pending reopen disposal. Native VS Code development-host
  qualification with the rebuilt server now covers source navigation, unsaved/invalid edits,
  external changes, deletion/recreation, dirty discard and hidden reveal. It exposed and fixed the
  shared LSP deletion handler dropping open overlays; incremental versions and diagnostics now
  remain live until client close. An isolated installed development VSIX now passes these same
  checks. Release-build packaging and showcase qualification remain in M10.
- [x] Preserve fresh results under incomplete edits, unsaved imports, catalog changes, branch edits,
  watch rebuilds and deleted/recreated modules. Native checks exposed and fixed missing Lua-buffer
  synchronization: workspace Lua catalogs/imports now send overlays without taking over Lua language
  providers. Existing CLI watch regressions cover last-valid output, duplicate IDs, catalog
  placeholder recovery and character dependency deletion. Forwarded character definitions now
  navigate to their originating module.

**Acceptance:** CLI/LSP/editor agree on the same fixtures. Tests cover cross-file
rename conflicts, unsaved buffers, formatter semantic stability and diagnostic
ranges. Installed-editor checks exercise actual completion/hover/rename/preview;
synthetic protocol timing is not presented as perceived UI latency.

## M10 — LÖVE showcase, documentation and consuming-game qualification

**Complete.** See the [M10 qualification](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/dialogue/M10.md)
for separate commits, headless/native outcomes, screenshots/video, provenance and
matching game update/allocation/retained-memory measurements. Inline images were
evaluated and deliberately left out of core syntax; accessibility and persistence
limits are documented rather than claimed as implemented.

- [x] Organize dialogue-related files in a dedicated cleanup change. Group internal
  runtime helpers under a dialogue directory (for example, `vendor/runtime/dialogue/`)
  and consolidate the dialogue examples under `examples/dialogue/`, with a shared
  README/index and focused, independently runnable scenarios plus the LÖVE showcase.
  Preserve public `Dialogue` APIs, explicit runtime imports and project runtime
  replacements; retain a compatibility entry module where needed. Update runtime
  bundling/dependency discovery, emitted paths, example configurations, test fixtures,
  build scripts and documentation links together. Verify opt-in helper inclusion,
  packaged output and module loading under Lua 5.1/LuaJIT and LÖVE, including hosts
  whose module search path omits `?/init.lua`. Keep file moves separate from gameplay
  or dialogue behavior changes; shared examples must not require unrelated features.
- [x] Use [SYSL-Text](https://github.com/sysl-dev/SYSL-Text) as presentation inspiration:
  demonstrate per-presenter defaults, named style mappings for font/color/shadow and
  optional wave/shake effects, plus layout metrics, wrapping/scrolling and character
  sound profiles. Keep resources and visual effects in the LÖVE adapter, honor reduced
  motion, and route gameplay through declared host actions rather than executable
  inline function tags. Evaluate inline icons/images separately with explicit layout,
  localization and accessible plain-text fallback rules before adding core syntax.
- [x] Add one runnable LÖVE showcase with interchangeable presentation adapters:
  conversation panel, NPC speech bubble, and non-pausing radio message.
- [x] Demonstrate shared characters/expressions, localized placeholders, conditional
  replies, typed actions, both timing anchors, styled reveal, voice/waits, save/resume
  and bounded history. Use the same player contracts rather than three engines.
- [x] Include explicit controls for instant reveal, text-speed adjustment, reduced
  motion, subtitles, voice mute and keyboard-only choice selection. Expose focus
  and scrolling clearly; do not claim screen-reader or full shaping support
  without a corresponding implementation and verification.
- [x] Demonstrate separate optional queues with existing `BoundedQueue`, including
  overflow, channel priority and interruption policy. Keep queue policy in the host.
- [x] Maintain a headless counterpart and explain small adoption paths, rather
  than requiring every game to adopt every showcase feature.
- [x] Update `docs/features/dialogue/index.md`, the example README and relevant existing feature
  pages. Update `docs/llms.txt` and regenerate the embedded contract when APIs change;
  add changelog entries and accurate feature-example/navigation links.
- [x] After upstream APIs pass, integrate the relevant adapters in the zombie game
  in separate changes. Read its instructions, preserve unrelated work, use the
  rebuilt compiler/runtime, and keep game-specific assets and gameplay out of Tua.
- [x] Run native replay coverage at small and large window sizes, multiple players,
  sustained gameplay announcements, menus, repeated resets and mode changes.
  Verify input ownership, pause policy, asset cleanup and no duplicate rewards.
- [x] Record compiler/revision identity, interpreter/LÖVE versions, JIT status,
  fixtures/seeds and screenshots/video. Compare update cost, allocation and retained
  memory on matching workloads; do not label simulation timing as rendered FPS.

**Acceptance:** all three presentations use the same documented engine API and
remain customizable. Headless and native checks agree on outcomes. The consuming
game retains conversation priority, bounded messages, reset/disposal and gameplay
behavior. Documentation examples are checked/built/executed, not just illustrative
unverified snippets. Record unavailable checks explicitly.

## Shared verification and delivery gate

For each milestone:

1. Add focused parser, semantic, imported-type and runtime regressions before
   widening the implementation. Inspect emitted Lua and source provenance.
2. Verify helper-present/helper-absent output, legacy syntax, project runtime
   replacement, nested/reentrant handlers and multiple independent players.
3. Exercise applicable CLI check/build/watch/cache invalidation and LSP unsaved
   overlays. New diagnostics must use the shared analysis path.
4. Format Tua, authored Lua and Rust separately. Run example checks/builds and
   native LÖVE tests when behavior depends on rendering/audio/input.
5. Follow `skills/tua-verification/SKILL.md`: focused checks during iteration,
   owning suites and `make verify` for cross-cutting work; docs build and relevant
   editor checks before completion. Report failures, reruns and skipped checks
   honestly rather than treating a partial gate as a clean full pass.
6. Record CPU/allocation/editor measurements when claiming an improvement, with
   warm-up, repetitions, JIT/GC policy and instrumentation status. Avoid absolute
   timing assertions and do not optimize away validation or lifecycle semantics.
7. Update this checklist and the owning public docs, then create coherent unsigned
   commits (`--no-gpg-sign`). Keep unrelated compiler fixes, upstream feature work
   and game integration separate. No push, publication or release bump is implied.

No milestone is complete with only a parser, a runtime-only API, or editor-only
behavior. Its typed contract, emitted execution, applicable authoring support,
compatibility checks, documentation and runnable example must agree.

## Current delivery

All planned milestones are qualified. The showcase remains optional and modular;
games retain their renderer, input, queue policy and persistent effect handling.
No release bump, push, publication or further branch merge is implied.

## Historical delivery checkpoints

<details markdown="1">
<summary>Initial workstream and its verification records (historical)</summary>

These records describe their original checkpoints. In particular, statements
about pending features, feature branches or unpublished work below are historical;
the baseline and milestone checklist above govern the remaining work.

The initial `feature/tdialogue` branches were merged with user approval: Tua
`4eae2033`, game `5f59118`. Follow-up development is on main for the release after
0.11.0. No release version changes, push or publication are authorized by this plan.
Initial base: `1a1a42cb`.

The engine is renderer-independent. `.tdialogue` is the proposed Tua-owned
format, inspired by Love-Dialogue, not a compatibility claim. Normal conversations
wait for explicit advance by default. Temporary messages are an explicit policy.
Game rendering, commands, input and pause ownership belong to the host.

## Progress

- [x] Isolated upstream and game worktrees/branches.
- [x] Initial headless runtime: validated owned documents, line/choice/end nodes,
  independent sessions, explicit start/advance/choose, cancellation/disposal and
  owned presentation snapshots. No required LÖVE globals.
- [x] Typed imported contract and opt-in emitted runtime integration; shared editor
  queries and emitted-Lua regressions.
- [x] Renderer seam in the game, persistent conversations, separate temporary
  policy, independent UI clock and lifecycle.
- [x] Shared `.tdialogue` parser/document validation and source locations.
- [x] Build/watch integration, dependency invalidation and mapped diagnostics.
- [x] Game demo authored as a compiled script with native renderer verification.
- [ ] Localization IDs/catalog integration and rich-text placeholder handling.
- [x] Editor grammar, diagnostics and shared-character completion/navigation.
- [ ] Translation coverage, cross-language rename and script formatting.
- [ ] Conditions, local variables, registered commands, waits/cancellation,
  deterministic instruction limits and independent-session integration tests.
- [ ] Native rendered examples and full cross-repository verification.

The feature-branch API accepts structured data through
`local Dialogue = require("tuadialogue")` and `Dialogue.new(document)`. This ordinary
import carries the shared compiler contract and opts into runtime emission; no
global builtin is required. The API is still under development for the next release. Each document has an entry ID and a node map. Lines
point to the next node; choices reference targets by stable option IDs. End nodes
complete playback. No reveal or expiry policy is hidden inside the core.

The first implementation deliberately returns owned snapshot copies. Do not claim
zero-allocation playback or call snapshot per glyph/frame without measurement.
Later compiler-owned immutable documents may be shared safely between sessions;
current sessions defensively own their input. Unknown document schema fields and
schema versioning must be finalized with the typed public contract.

Validation for the first slice: the bundled plain-Lua runtime suite passes on Lua
5.4.8; dialogue lifecycle tests pass in native LÖVE 11.5 / LuaJIT 2.1.1700008891
with JIT off and on. Explicit Lua formatting uses the shared release formatter
and checks one-pass stability. No emitted compiler integration or rendered game
behavior is claimed yet. Full `make verify` is required when those surfaces change.

## Typed integration

The shared contract checks line/choice/end input records and method arguments.
`start()` uses the entry node and `start("id")` selects a named node. Imported and
re-exported snapshots preserve completion/hover/signatures and reject invalid
assignments. Only the hidden colon receiver uses `any`, following existing runtime
contracts; document and presentation payloads remain typed.

Snapshots contain an optional presentation node. When present, `text` and `options`
are always available, defaulting to empty values; speaker and next remain optional.
This stable presentation shape is distinct from the validated input node union.
The constructor defensively copies documents, and snapshots remain owned copies.

The optional `start` argument derives from a function declaration, which preserves
arity metadata that callback-type annotations currently lack. General discriminated
record-union narrowing and nested optional-record syntax need separate compiler
follow-up probes; this API does not claim to fix those broader limitations.

Run `examples/dialogue` with the feature compiler for an executable headless host.
CLI regressions cover omission when unused, project replacements, valid emission,
wrong argument/field types and invalid node kinds. The emitted runtime runs the
lifecycle oracle; `.tdialogue` parsing and game renderer integration remain pending.

Typed integration validation: `make verify` passed (2,099 core tests, one existing
ignored test; 504 LSP tests; CLI suites, Clippy, language evaluations and extension
checks). The headless example builds and runs from its `build` directory. The
emitted runtime passes the lifecycle oracle in LÖVE 11.5 / LuaJIT 2.1.1700008891
with JIT off/on; standalone runtime tests pass on Lua 5.4.8. Explicit formatting
checks cover the runtime, declaration contract, test and example.

The first LSP feature smoke exceeded its 1,000 ms timing limit (1,042 ms) while
full verification was running. Repeating it after that workload finished passed.
This is not a latency benchmark or proof of installed-editor UI behavior. No game
renderer, `.tdialogue` parser, release installation, push or merge is included in
this slice.


## Game renderer integration

The isolated game feature branch now consumes the typed player through a small
session adapter. Normal conversations wait for explicit advance or choice;
temporary messages use a separate hold/fade clock and resume after a modal
conversation. The game retains its renderer, theme controls, shimmer, word entry,
shadows and elastic sizing. Pause-menu ownership remains independent from the
conversation's gameplay block. Reset and disposal release presentation resources.

The game integration passes its 46 emitted-Lua regressions, including persistence,
choice dispatch, independent clocks, temporary channel isolation, zero-hold timing,
resize, graphics state and owned/borrowed resource lifecycle. A 210-frame native
LÖVE 11.5 / LuaJIT 2.1.1700008891 replay (JIT disabled) exercises real input,
640×480 and 1280×720 rendering, pause/resume, blocked firing, mode replacement and
repeated reset. These are functional checks, not performance measurements.

This proves the renderer seam against the production emitted runtime. The fixture
still constructs structured data in Tua; the parser, localization, custom editor
language and richer execution nodes remain pending. The existing headless example
is unchanged, and no game source/assets have been copied into Tua fixtures. Both
feature branches remain unmerged pending the user's explicit approval.


## Shared authoring frontend

The version-one subset now has a shared `tua-core` parser and Lua-data emitter.
It supports version headers, speaker declarations, labels, explicit text IDs,
narration, consecutive lines, choices, forward references/cycles and terminal
lines. The typed source model retains declaration/reference/text spans; emitted
Lua has per-line source provenance. Unknown constructs and incomplete flow fail
with TL5012 rather than producing partial output. Input uses the shared source
size limit and parsing never evaluates project code.

`docs/features/dialogue/syntax/index.md` owns the subset contract, including whitespace and escaping.
`examples/dialogue/intro.tdialogue` and the Rust `dialogue_compile` development
harness exercise the frontend; `asset_host.lua` feeds its output into the existing
player. They do not claim automatic asset discovery. The example remains outside
`src` until project/build/watch integration is implemented. Translation IDs are
retained, but catalogs, interpolation and cross-document uniqueness are pending.

The next step is project integration: opt-in discovery, typed imported generated
modules, dependency invalidation, mapped diagnostics and last-valid development
output. That must reuse this parser through shared analysis; no second parser
belongs in the CLI or extension. Then connect catalogs and shared editor queries.

Final `make verify` passes: 2,107 core tests (one existing ignored test), 504 LSP
tests, CLI suites, Clippy, language evaluations and extension checks.
Frontend validation: eight parser regressions (including Unicode/property and
input-limit coverage) and four emitted-data regressions pass. The multi-line
fixture is parsed explicitly as Lua 5.1; the actual bundled player executes the
compiled asset on Lua 5.4.8 and native LÖVE 11.5 / LuaJIT 2.1.1700008891 with JIT
off and on. The authored example and the documentation's exact syntax example
compile successfully. The feature tour checks 52 files, builds 93 outputs and
executes its emitted dialogue module. Lua example formatting, Rust formatting,
documentation build, feature coverage and JSON/whitespace checks pass. These are
correctness checks, not performance measurements or installed-editor validation.

## Project integration

Dialogue scripts under the configured source root opt in through `.tdialogue`.
The shared source model, VFS and module graph preserve typed document exports,
including forwarding modules. The CLI checks and emits them through the existing
build/watch/cache/source-map paths. Invalid edits keep the prior valid output;
deletions clean up generated output and maps. Text IDs are unique per project.
Watch conservatively revalidates all dialogue assets after a dialogue change to
handle cross-file ID conflicts. Importing data alone does not bundle the player.

`examples/dialogue/basics/src/intro.tdialogue` now runs through ordinary project builds.
The language server indexes disk assets and preserves their kind in module graphs;
Tua imports support hover/completion. Dedicated script grammar, unsaved dialogue
editing, localization and richer execution remain pending. Contract field locations
anchor to the asset start because they have no authored Lua field declaration.

The game fixture migration is complete; see the verification checkpoint below.
Localization and dedicated dialogue editing are the next milestones.

Project integration validation: the workspace Rust suites pass (2,108 core tests,
one existing ignored test; 505 LSP tests; all CLI suites). The first `make verify`
reached Clippy with a needless borrow; after removing it, the affected watch test
and all remaining verification targets pass, including Clippy, contract/schema
checks, model-language evaluations, extension checks (289 tests), JSON and
whitespace checks. Documentation and the LSP feature smoke pass. The dialogue
example passes formatting, check/build and execution on Lua 5.4.8. Its
project-emitted data/player also complete 1,000 sessions each with JIT off/on in
LÖVE 11.5 / LuaJIT 2.1.1700008891. Native artifacts and compiler/output hashes are
recorded locally in `/tmp/tdialogue-project-native/provenance.json`. These are
correctness checks, not performance measurements. Installed-editor UI validation
remains pending.

## Game authored-script checkpoint

Game feature commit `5f59118` replaces the structured demo with a `.tdialogue`
asset loaded through a typed import. The session adapter and renderer are
unchanged. A short final utterance waits for acknowledgement before completing;
queued temporary text resumes afterward. No private game source was copied into
Tua fixtures.

The game passes check (166 sources), 202 typed specs, build (251 outputs), all
46 Lua regressions, and its required formatting gate. Native LÖVE 11.5.0 /
LuaJIT 2.1.1700008891 with JIT disabled passes a 210-frame dialogue replay and a
150-frame practice replay. Captured rendering at 640×480 and 1280×720 was inspected.
The clean release compiler is `abf6cab7`, SHA-256
`a996e7e160b8d452c5f2502d298f13ef587bd0fd60a1eafdecc68e1c25a98188`.
Game evidence lives in its `docs/audits/2026-11-23/dialogue-script-validation/`.
These are functional checks, not performance benchmarks. Both feature branches
remain unmerged, with no package version changes or publication.

## Automatic helpers and bounded game channels

`Dialogue` and `BoundedQueue` now use the shared builtin-module path: references
inject runtime imports, local bindings shadow them, and explicit imports remain
compatible. Both reuse their existing typed contracts, including generic queue
payloads and cross-module editor queries. No alternate runtime is introduced.

The game composes the existing bounded FIFO into separate conversation and message
channels, with eight and 32 waiting slots respectively, in addition to active
items. Overflow rejects the new item with `false`. Conversation priority, reveal
clocks, queue inspection and reset/disposal belong to the game adapter. The core
player's direct `start()` lifecycle remains unchanged. Localization and dedicated
script editing remain the next authoring milestones.

Validation for automatic helpers: final `make verify` and docs build pass (2,111
core tests, one existing ignored test; 506 LSP tests; 167 CLI integration tests;
289 extension checks). The first full run caught lost default-catalog sharing;
a shared lazy-module predicate and a regression now preserve sharing without
leaking optional helper types into unrelated files. Explicit imports and project
runtime replacements remain covered. The headless and feature-tour examples
check, build and execute without handwritten helper imports.

The game passes 202 typed specs, all 46 Lua regressions and a 210-frame native
LÖVE queue replay, including bounded overflow, FIFO ordering, suspended clocks,
queued farewell progression and reset/disposal. Its source/compiler evidence is
in `docs/audits/2026-11-23/dialogue-queue-validation/`. Installed-extension bundle
updates and releases are not part of this checkpoint.

## Shared character authoring

Ordinary `.tua` modules now export reusable character records. Scripts declare
`@characters Cast "dialogue.characters"` and reference `Cast.Guide`. Shared core
analysis resolves and checks exported members without executing project code;
emission uses ordinary runtime imports rather than baking in display names.
Module dependencies participate in build/watch invalidation. The VS Code
extension registers `.tdialogue` with a dedicated grammar and LSP selector;
completion, hover, definition navigation and unsaved overlays are implemented.
Lua formatting is suppressed for scripts. Cross-language rename, localization,
portrait delivery in snapshots and richer script execution remain follow-ups.

Shared-character validation: 2,115 core tests (one existing ignored), five emitted
asset tests, 507 LSP tests, 167 CLI integration tests and the other CLI suites pass.
Watch regressions cover changed character types, deletion and recreation; editor
regressions cover re-exports, import rebinding, unsaved buffers and completion edit
ranges. Clippy, model-contract/evaluation gates, 291 extension checks and activation
smoke, LSP feature smoke, documentation build, JSON and formatting checks pass.
The first `make verify` stopped at two existing Rot runtime tests with missing or
unexpected generated output; all four Rot tests pass on an isolated serial rerun.
The remaining verification stages were then completed separately. The activation
fixture was updated to expect dialogue selectors and its complete gate rerun.
No installed VS Code UI validation is claimed. The shared-character headless
example passes formatting, check/build and emitted Lua execution.

</details>
