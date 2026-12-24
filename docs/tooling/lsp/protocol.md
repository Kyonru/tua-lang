---
icon: lucide/network
---

# LSP protocol reference

Connect another editor or tool to the language server and look up the standard and Tua-specific requests.

[← Language Server overview](index.md)

## Start the server

The standalone server runs over standard input and output:

```bash
tua lsp
```

`tua lsp --stdio` is also accepted for editor-client compatibility. The server
speaks JSON-RPC/LSP on stdout, so clients must not treat it as an interactive
terminal command.

Editor request bursts wait in a bounded queue when worker slots are occupied.
Interactive requests retain priority over background refreshes; cancelled or
outdated queued requests are discarded before analysis starts. Capacity errors
can still occur at the overall limit of 256 outstanding client requests.
The coordinator checks newly arrived input between queued-job dispatches so
background refreshes do not fill worker slots in one uninterrupted batch.

## Other LSP Clients {#other-lsp-clients}

Point an LSP client at `tua lsp` and use the workspace containing `tua.toml` as
the root. A client should send incremental document synchronization, workspace
folder changes, configuration changes, and watched-file events for `.tua`,
indexed `.lua`, assets, and `tua.toml` when supported.

### Standard Protocol Surface {#standard-protocol-surface}

| Area | Supported requests |
| --- | --- |
| Synchronization | Open, incremental change, save with text, and close |
| Diagnostics | Push diagnostics and pull diagnostics when the client advertises support |
| Writing | Completion with resolve, hover, and signature help |
| Navigation | Definition, type definition, implementation, references, document highlight, links, symbols, workspace symbols, and call hierarchy |
| Editing | Prepare rename, rename, quick fixes, source actions, code lenses, selection ranges, and folding ranges |
| Presentation | Inlay hints and full, range, and delta semantic tokens |
| Formatting | Full-document, range, and on-type formatting |
| Workspace | Workspace folders, watched files, and will-rename file edits |

Folding ranges include multiline functions, `if`/loop/`do` blocks, table
constructors, multiline type aliases, and adjacent comment blocks.
Semantic tokens for Luau derive from the upstream parser and checked bindings.
Type declarations and function calls are highlighted according to their
syntactic and semantic roles.

### Tua Extension Requests {#tua-extension-requests}

The bundled VS Code extension also uses version-matched Tua requests:

| Method | Result |
| --- | --- |
| `tua/explainType` | Source-linked type inference explanation |
| `tua/dialogueSetup` | Inspect dialogue authoring defaults, validate configuration proposals and generate starter source |
| `tua/dialoguePreview` | Static authored dialogue sections, text and routes with UTF-16 source ranges |
| `tua/localizationCatalog` | Paginated localization coverage, exact/fallback values, source context and progress |
| `tua/localizationEdit` | Conflict-checked literal catalog edit proposals |
| `tua/dialogueProduction` | Source-owned recording-sheet and graph export data |
| `tua/dialoguePlaytest` | Isolated runtime-backed dialogue simulation, mock effects and transcript |
| `tua/dialogueProject` | Project dialogue groups, public entries, resolved routes and typed contract inspection |
| `tua/dialogueGraphEdit` | Validated source edit proposal for a versioned dialogue graph |
| `tua/dialogueFormatDraft` | Compiler-validated rich-text or binding replacement for an unsaved writing draft |
| `tua/dialogueColors` | Authored speaker ranges and literal editor colors |
| `tua/dialogueColorEdit` | Source-owned character literal color edit proposal |
| `tua/inspect` | Structured document inspector data, including sprite sheets, static state machines, and static behavior trees |
| `tua/assetInventory` | Project assets, metadata, references, and hints |
| `tua/signalGraph` | Typed SignalBus project graph |
| `tua/moduleGraph` | Module dependency and export graph |
| `tua/ecsGraph` | ECS components, systems, queries, and insights |
| `tua/objectPoolGraph` | Object-pool declarations and lifecycle facts |
| `tua/audioGraph` | Static audio declarations with stable item IDs, ranges, source kinds, authored properties, and cue/scene/layer relationships; dynamic expressions stay unknown |
| `tua/builtinDocument` | Generated Lua and LOVE builtin stub source |
| `tua/cacheStats` | Analysis cache, workspace-warming, and experimental pattern-corpus counters |
| `tua/health` | Server revision, queues, cache, pattern-corpus, stale-result, and latency health |
| `tua/resetCompletionStats` | Clear local adaptive completion statistics |
| `tua/localInlineCompletion` | Return a version-bound deterministic inline-completion candidate from enabled local sources |

Rich `.tdialogue` selections also support standard `textDocument/codeAction`
requests with kind `refactor.rewrite.dialogueText` (or its `refactor` parents).
The compiler supplies source edits for emphasis and common named styles, only
within one prose field and without splitting placeholders, escapes or markup.
Plain scripts require explicit `@text rich` opt-in immediately after `@dialogue 1`.
The extension presents these edits through **Tua: Format Dialogue Text** and
persistent [title-bar icon toggles](../../features/dialogue/editor.md#format-rich-text-with-the-toolbar).
A `Remove …` action identifies a mark covering exactly the selected content,
including nested styles with the same content boundaries.

**Tua: Preview Dialogue**, available from the editor toolbar and Command Palette, opens a source-linked conversation reader for the active `.tdialogue`
file. It uses the experimental `tua.preview.enabled` setting. Text and outgoing
choice, fallback, wait, branch and action routes come from the compiler. Follow
destination buttons to navigate sections; source and line-number links open
the authored location, reusing existing source tabs and keeping the preview in
a separate editor group. The Read view uses aligned portraits, speaker accents,
numbered choices with collapsible route details and a collapsible section outline. Back,
the visited-section trail and Restart from section support inspecting branches. Conditions
can be tested with explicit mock JSON; named placeholders produce preview text with
compiler-owned rich runs. Authored
literal character names and expression portraits are included. The host loads only
bounded local raster portraits from the owning source directory, with optional
`tua.dialogue.preview.portraits` mappings for game IDs. No game handler executes.
Edits and workspace `.tdialogue` file changes refresh the visible view, while hidden
views catch up on reveal. Deletion clears clean-source previews and invalidates
navigation; recreation refreshes them. Dirty buffers remain authoritative until
closed or saved. Closed documents reopen before requesting analysis; obsolete
requests cannot restore cleared content. At the protocol level, a disk deletion
keeps an open document's text, diagnostics and version tracking until `didClose`;
further edits and recreation do not require a second `didOpen`. This also applies
to Luau and Lua buffers. Invalid
syntax clears the previous outline and points to Problems. Large views show at most
200 sections, 100 lines per section and 200 routes per section with an explicit notice.
Use **Apply mock context** to test each condition independently with explicit
`context` and `locals` JSON records. **Use authored view** clears evaluation. These
probes do not simulate conversation traversal. **Test conditions** is collapsed by
default and distinguishes unapplied drafts from applied JSON. The graph and selected dialogue panel open together by default. Project settings
or a restored layout may open the expanded dialogue panel. Reading and visual
writing share graph section selection; the map highlights incoming/outgoing routes and retains
keyboard zoom and pan controls. It draws up to 40 sections and 80 routes; missing,
ambiguous and undisplayed destinations are omitted with a notice. Panel visibility, size and
zoom survive same-file refresh. Reader history retains 100 visits, shows the latest
eight, and resets when section labels/order change. No additional parsing or
reachability analysis runs in the extension. Following a route changes only preview
navigation; it does not mutate context or execute the game.

`tua/dialogueSetup` accepts `{ "configText": "..." }` and returns
`values` with the effective `source`, `dialogue` and `i18n` settings, and
`explicitFields` listing the keys defined in the document. Supply the
complete edited `values` object to receive a validated `proposedText` TOML
document. An optional `starterId` returns `starterSource` with the current
authoring defaults. Both outputs are null when omitted. Invalid inputs return
JSON-RPC error `-32602`. The request has no filesystem side effects. The editor
applies configuration changes and creates files after explicit user actions.

`tua/dialogueProject` accepts `textDocument.uri` within the owning Tua project.
The response includes `analysisRevision`, `root`, `sourceRoot`, and
`documents` with URI, project-relative path, authored ID, section and route
counts, UTF-16 source ranges, imported contracts, resolved target URI/label,
and any route or syntax error. The response reports files beyond its display
limit of 256 files, up to 512 sections and 2,048 routes per file, and at most
4,096 sections and 8,192 routes across the project. With optional `inspectUri` selecting a valid dialogue in that project,
it returns the native checker’s character, context, action and event facts
and resolved import URIs instead.

With a captured dialogue `textDocument.uri`, `documentVersion` and
`characterLibrary: {offset}`, `tua/dialogueProject` returns a page of checked
cast candidates instead of the project map. Each candidate includes its
authored module name, existing import alias (if present), character count
and member, display-name and color summaries for the checked exports. The response
includes `analysisRevision`, `documentVersion`, `total`, `scanned`,
`nextOffset` (null at the end) and the count of unavailable modules in the
page. Each request checks at most 24 resolvable runtime modules from the
owning project using the retained native registry query.

With `textDocument.uri`, `documentVersion`, and
`voiceLibrary: {prefix, includeAudio}`, `tua/dialogueProject` returns up to
512 distinct authored cues and their source locales, the owning project root
and configured locales. The optional prefix filters cue names. When
`includeAudio` is true, the request also gathers bounded checked audio-system
cue facts from the owning project (up to 512 names). An audio item exposes a
local asset path only when its static mapping is unambiguous. Separate
truncation and audio-error fields describe incomplete results. The editor
reads locale recording associations from the project's existing metadata.

`tua/localizationCatalog` accepts project `uri`, `search`, `offset`, optional
`filter` (`all`, `missing`, `changed`), `locale`, `dialogueOnly` and a `reviewed`
map from text ID and locale to previously reviewed source text. Responses include
project `root`, `locales`, per-locale `progress`, and rows with `sourceChanged`,
dialogue context and exact/fallback cell values. `editable` and `exact` distinguish
literal entries from dynamic values and absent entries.

`tua/localizationEdit` accepts project `uri` and `changes`, each with `key`,
`locale`, `expectedSource` (authored text or null), `expected` (current literal or
null for missing), and `value` (string or plural-category object). The response
contains `files` with catalog `uri`, captured `source` and `proposedText`. The
compiler validates identities, existing values, placeholders, rich markup and
literal shapes. The editor checks captured buffers before applying the batch.

Dialogue text-ID renames use the standard `textDocument/rename` request and
include matching entries in `dialogue-localization.json` when present. An editor
with an open metadata buffer may add `dialogueMetadata` containing its `uri`,
`source` and `version`. The response includes versioned document edits for the
captured buffer and rejects conflicting destination metadata.

`tua/dialogueProduction` accepts project `uri`, optional `fileUri` and `locale`.
It returns `root` and `production` with `locales`, `rows` (stable text IDs, source,
voice metadata and translations), `nodes` and `edges` (authored sections and
resolved or unresolved routes). The editor serializes these facts to recording
sheets, interchange files and graph formats. The request is read-only and bounded.

`tua/dialoguePlaytest` accepts `textDocument.uri` and `documentVersion`. Set
`describe: true` to receive `description` with available entries, locales,
neutral starting mock JSON, warnings and the step limit. To evaluate a session,
supply `input` with optional `entry` and `locale`, a `mock` JSON string, and
`steps` (the ordered session commands). Each command has a `kind`:

| Kind | Additional fields |
| --- | --- |
| `advance`, `suspend`, `resume`, `cancel` | None |
| `choose` | `id` (choice text ID) |
| `tick` | `seconds`, `revealed` |
| `action` | `outcome` (`success`, `failure`, `pending`, `reject`, `cancel`) |
| `context`, `locals` | `value` (record) |
| `locale` | `locale` |

The response carries `documentVersion`, `analysisRevision`, `description`,
`playtest` (player snapshot, transcript, copied context and locals, event and
mock action logs), `activeSource` and `transcriptSources` with UTF-16 source
locations. Send the returned `analysisRevision` with subsequent evaluations;
this identifies the playtest's captured source and contract inputs. Opening an
unchanged overlay or changing an unrelated script preserves the session identity.
Relevant input changes require a new session. Each request replays up to 256 commands
in an independent, bounded VM. It uses the bundled player and static compiler
facts, with no project code execution. Requests support LSP cancellation.

`tua/dialogueGraphEdit` accepts the dialogue `textDocument.uri`, the current
`documentVersion` and an `edit` object with a `kind` of `addSection`,
`addControlSection`, `editControlSection`, `setDocumentId`, `setEntry`,
`importCast`, `addLocalSpeaker`, `enableRichText`,
`renameSection`, `duplicateSection`, `removeSection`, `editLine`, `addLine`, `writeLine`,
`moveLine`, `duplicateLine`, `removeLine`, `endSection`, `addChoice`,
`addConnectedChoice`, `editChoice`, `duplicateChoice`, `moveChoice`, `editRoute` or
`removeRoute`. Section operations identify sections by their authored labels,
line operations use text IDs, and route operations use zero-based indices
in `preview.routes`. `addLine` accepts `section`, a `before` text ID,
optional `speaker` (null for narration) and authored `text`. `writeLine` accepts
`section`, `id`, `speaker` and `text`. `moveLine` uses `section`, `id` and
`before`; `removeLine` uses `section` and `id`. Both keep the section's final
flow-owning utterance in place. `duplicateSection` accepts `section` and a
new `label`; it copies authored metadata and remaps self-routes.
`duplicateLine` accepts `section` and `id` and inserts a copy before the
original while retaining the original's flow. Copied text and event/action
identities are regenerated. `endSection` accepts `section` and replaces
the final utterance's choices and fallback with a terminal marker.
`addConnectedChoice` accepts `section`, a new section `label`, choice
`text` and `sectionText` for the new terminal narration. Both additions
are returned in one validated proposal. `duplicateChoice` accepts a choice
route index `route` and copies its authored conditions with fresh text and
reason identities. `moveChoice` accepts `route` and `before`, the ID of
another choice in the same utterance (null to move to the end).
`importCast` takes a project `module` and simple `alias`. It rechecks the
actual resolved module for compatible character exports and reuses an
existing cast alias by reporting it instead of adding a redundant import.
`addLocalSpeaker` takes `id` and display `name`. Both insert a validated
header declaration without changing the dialogue lines or text IDs.
The preview exposes `authoringCasts` with the declared module names and aliases
alongside `authoringSpeakers`.
Imported `authoringSpeakers` also include their static portrait, checked
`expressions` (name, portrait, animation) and optional `speechProfile`
(compatibility and literal sample/cadence when available).


`enableRichText` proposes the `@text rich` header after checking that existing
plain prose retains its template semantics.

`setDocumentId` takes an `id` and inserts a unique document identity into the
header. Existing identities are renamed through standard LSP Rename.
`setEntry` takes `section` and a boolean `public` to add or remove an explicit
entry declaration. The first section remains public. Proposals preserve
pre-existing unresolved routes while rejecting newly broken destinations.
Document header operations also accept the following fields:

| `kind` | Fields |
| --- | --- |
| `enableRichText`, `disableRichText` | No additional fields. Existing text must remain compatible with the selected mode. |
| `setContractModule` | `contract` (`context`, `actions`, or `events`), `module` (extensionless module name or null to remove) |
| `setCastModule` | Existing `alias`, `module` (module name or null) |
| `setLocalSpeaker` | Existing `id`, `name` (display name or null) |
| `setBinding` | `name`, `path` (scalar context/locals path or null to remove), optional `fallback` (scalar JSON value or null) |

Header proposals check the affected dialogue against the typed project
contracts and reject newly introduced errors. `authoringSettings` returns
authored module names and bindings, together with `defaults` from the project
starter configuration. An absent module means the file has no such import.
The preview exposes `documentIdRange`, section `entry`, `linked` and
`unreachable` facts, and `flowIssues` containing conservative reachability
diagnostics. Qualified routes include the resolved external URI, label and
range or a resolution error. If the source cannot be parsed, the response
includes its source diagnostics in `issues` and a null `preview`.
`editChoice` identifies a choice by `section` and stable text `id`. Supply
authored `text`, `target`, and nullable `visible`, `enabled`, `reason` and
`fallback` fields. Null removes the corresponding directive. Fallback is
owned by the utterance and shared by all its choices. Adding conditions and
their fallback is one transaction. A new reason receives a reserved text ID,
while a revised reason keeps its ID. The proposed source is checked against
the resolved context types before the editor can apply it. Choice preview
objects expose `visibleExpression`, `enabledExpression`, `reasonAuthored` and
`fallback` for visual editing, alongside the original presentation fields.
`addControlSection` takes a new `label` and a `step` object. `editControlSection`
identifies an existing standalone flow `section` and supplies the replacement
`step`. The accepted step variants are:

| `kind` | Fields |
| --- | --- |
| `wait` | `duration` (decimal seconds as a string), `target` |
| `branch` | `condition`, `yes`, `no` |
| `action` | `name`, optional `id`, `success`, `failure`, `payload` (JSON record or raw JSON record text) |

Action creation allocates an action ID when omitted. Editing an existing action
retains its ID unless an explicit replacement is supplied. `addSection` also
accepts an optional `speaker` to create a spoken opening line. Control proposals
use the same Luau checker on a detached source capture,
without mutating the live document. The preview exposes `sections[].control`
with the authored control properties, and `authoringContracts` with resolved
scalar context fields and registered action and event payload fields. Each
registry item exposes a checked type, field paths, optionality, scalar flags
and a source location when available.
The reply returns `documentVersion`,
`proposedText`, UTF-16 `edits` and `layoutChanges` for changed section layout
identities. The preview's `authoringSpeakers` lists resolved speaker candidates. The compiler validates the source proposal and reserved
project identities. The editor rechecks the proposal before applying it.

| `kind` | Fields |
| --- | --- |
| `pasteSections` | `source` (captured source), `labels` (up to 40), `sameDocument` (boolean) |
| `pasteLines` | `source` (captured source), `origin` section label, `ids` (up to 100), destination `section`, `before` text ID |

Clipboard source is limited to 1 MiB. The compiler remaps copied routes, checks
the compatible destination contracts and allocates new identities. Section
paste replies include `pastedSections` with new labels and layout keys. Text
identity allocation reserves existing catalog and metadata keys, and removal
of a protected identity is rejected. Text changes may return `reviewBaselines`
with the key, prior source and locales for existing translations, plus
`productionRoot`; clients preserve existing review records and apply any
missing baselines with the source edit. An open metadata buffer can be supplied
as `dialogueMetadata` with URI, version and captured source.
The preview includes current source-linked `diagnostics` for the dialogue.

Notification proposals identify their owning utterance by `section` and text
`id`. Existing notifications use their zero-based `index` within that line.

| `kind` | Additional fields |
| --- | --- |
| `addEvent` | `event` |
| `editEvent` | `index`, `event` |
| `removeEvent` | `index` |
| `moveEvent` | `index`, `direction` (`up` or `down`) |
| `duplicateEvent` | `index` |

The `event` record uses `kind: "typed"` or `"legacy"`, `name`, optional `id`,
`anchor` (`shown` or `revealed`), decimal `delay` as a string, and `payload`
(a JSON record or raw JSON record text for typed events, a string for legacy
events). Typed events receive a generated stable ID on creation when absent.
Editing a typed event without an ID preserves its existing one. Duplicating an
identified notification generates a fresh ID. The compiler checks the proposed
directive and its typed payload before returning edits. Raw JSON is checked for
duplicate keys and bounds before normalization.

Preview lines expose `eventCount` and `events` with authored name, kind, ID,
anchor, delay, payload and source range. Notification details share a 4 MiB
preview budget. When details are omitted, `events` is null and `eventCount`
remains available for source navigation.

`addLine` and `writeLine` optionally accept a `presentation` object with
`expression` (name or null for the default portrait) and `speech` (null,
`"character"`, `"off"`, or a bounded authored profile object). An optional
`voice` field accepts the validated voice JSON record (cue, sourceLocale,
fallback, optional mixSpeech), or null to clear it. The optional `timing` field
accepts finite nonnegative `hold` and `fade` durations in seconds, or null to
remove the timing directive. Omitting either field preserves the existing
directive for compatibility. The compiler
validates expression and shared-profile availability against the selected
speaker; absent presentation preserves the legacy editing behavior. Each
preview line includes its authored `presentation`. Use a complete presentation
object when changing these values.

`tua/dialogueFormatDraft` accepts `textDocument.uri`, `documentVersion`, an
authored single-line draft `text`, optional `field` (`line`, `choice` or `reason`,
defaulting to `line`), zero-based UTF-16 selection offsets
`start` and `end`, and a `format` of `emphasis`, `thought`, `underline`,
`strike`, `highlight` or `whisper`. Additional formats accept a string `value`:
`style` (style identifier), `speed` (graphemes per second), `pause` (seconds,
inserts at `start` even for a collapsed selection), and `pronounce` (hint).
Timing formats are utterance-only. The source must declare `@text rich` for
formatting. The `placeholder` format accepts a declared binding name as `value`
and inserts its placeholder at the selection in plain or rich scripts.
With `preview: true`, the same request returns `documentVersion`,
compiler-parsed presentation `runs` and `activeFormats` at the selection instead
of a replacement. It never evaluates host code.
The formatting result contains the current `documentVersion`, replacement offsets
`start` and `end` in the draft, and replacement `text`. The same token and
mark validation powers the source editor's formatting code actions. The
request only formats the draft. Source changes use `tua/dialogueGraphEdit`
when the author reviews and applies the draft.

`tua/dialogueColors` accepts `textDocument.uri` and returns `documentVersion`
and a list of `colors` with speaker ranges and literal hexadecimal color strings.
`tua/dialogueColorEdit` additionally accepts `documentVersion`, `speaker` and
`color`. It returns the character module URI, the captured source, and an
editable literal range or insertion. The editor checks the captured source
before applying the color change.

`tua/dialoguePreview` accepts `{ "textDocument": { "uri": "file:///..." } }` and
returns `analysisRevision`, `documentVersion`, `initialView` (`read` or `flow`), and `preview` (null when unavailable
or syntactically invalid). `preview.sections` carries authored text, speaker IDs,
action names and wait durations, a stable `layoutKey`, optional `character` literal
metadata (including `color` and `editableColor`) and `rich`
presentation runs (`text`, semantic `marks`, optional timing `annotation`);
choice fields also expose `id`, `reasonId`, `rich` and `richReason`. Absent rich metadata means plain
fallback. `preview.routes` carries section/line/choice
indices, route kinds, targets and their ranges. These are authored possibilities,
not reachability or observed execution. Semantic project diagnostics remain separate.
`preview.defaultMock` contains formatted JSON with checked context and local
fields, referenced fields, and unbound authored text arguments initialized to
null. It is a template for editing; the server does not apply it automatically.
An optional `mockContext` parameter contains **JSON text**, not a JSON object.
Omitting it leaves `preview.mock` null. Valid input returns `preview.mock.conditions`
with section/line/choice indices, kind (`branch`, `visibility`, `availability`), a
boolean `value` or `error` message, and source range. Results are independent and
never prune routes. `preview.mock.truncated` indicates the 4,096-condition cap.
Invalid mock input returns `mockError` and null mock results while preserving the
static outline.
`preview.mock.text` contains `texts` (section/line/choice indices, `kind` of `line`,
`choice` or `reason`, substituted `value` or `error`, optional `rich` runs, and source
range), an optional
`bindingError` for argument/binding resolution, and `truncated`. Authored section
text is never overwritten. The core formats up to 4,096 fields, 64 KiB per field,
and 1 MiB combined output. Rich runs use the shared parser and literal argument
substitution without localization
or game presentation effects; numbers use deterministic preview spelling. Older
compilers without mock text support show an update message rather than implied
success. Older responses without rich runs or character metadata retain plain
text and speaker identifiers.

For projects with configured catalogs, `preview.localization` carries `locales`,
the selected `locale`, `fields` keyed by authored text ID, and `truncated`.
Omit `locale` to use the project default or pass `""` for authored text. Each
literal field exposes `value`, optional `rich` runs, its resolved `locale`, and a
`plural` flag indicating the `other` form. Mock arguments substitute placeholders
in literal translations. Dynamic and unavailable values use authored fallback.
The original sections, authored text and ranges remain unchanged for graph editing.

See [mock input limits](../../features/dialogue/editor.md#preview-the-authored-conversation).


`tua/inspect` accepts an optional `kind` (`spriteSheet`, `stateMachine`, or
`behaviorTree`). With a position and `fallbackToAll: true`, it returns all
items of that kind when the position matches none and sets `fallbackApplied` in
the response. This lets previews keep cursor targeting with one request.

`tua/assetInventory` accepts `diagnosticsOnly: true` for hidden Assets views.
The response keeps unused-asset diagnostics current and returns an empty
`assets` list; opening the view requests the full inventory.

`tua/setTrace` updates runtime trace configuration. These requests are an
extension integration surface rather than a general stable external API; keep
custom clients matched to the server version. For versioned, read-only tooling
outside the editor protocol, use the shipped stdio JSON-RPC API or MCP adapter
documented in [External API And MCP](../external-api-bridge.md).
