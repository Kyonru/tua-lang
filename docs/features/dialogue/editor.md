---
icon: lucide/panel-top
---

# Editor tools and previews

Author, navigate and refactor `.tdialogue` scripts in VS Code or VSCodium. Explore authored routes in the source preview, playtest with simulated game state, or observe a running player in the runtime inspector.

[Dialogue overview](index.md)

## Configure dialogue authoring

Run **Tua: Dialogue Setup** from the Command Palette or the Tua setup
walkthrough. The form opens the project owning your active file. Use **Choose
project** to select another `tua.toml`. In a fresh workspace, applying settings
creates the configuration.

| Section | Settings |
| --- | --- |
| Project & starter | Source root, starter folder, shared characters, character alias, context, actions, events and rich text |
| Localization | Enable localization, choose default and fallback locales, and add or remove catalog definitions |
| Preview and export | Opening graph and dialogue or expanded dialogue layout and the default JSON export destination |
| Writing tools | Optional Code Spell Checker, language packs and project vocabulary |

Switch sections without losing edits. Omitted configuration fields display
their effective defaults beside each field. The save bar remains accessible
while you work through sections. **Preview
changes** shows the proposed TOML. **Apply project settings** validates and
updates the existing configuration, retaining unrelated sections and comments.
Open the configuration directly to edit any other setting. See the
[configuration schema](../../getting-started/configuration/schema.md) for every field.

After saving settings, choose **New dialogue…** to enter a unique document ID
and create a starter under the source directory. It includes the configured
imports, rich mode and a starting narration. **Export saved dialogue JSON…**
runs the existing `tua dialogue-extract` command and prompts for an output file.
The extraction uses saved source text and leaves translation catalogs unchanged.
For recording sheets, localization interchange and graph exports, use
**Export…** in the dialogue preview or the
[Localization Explorer](localization.md#production-exports-and-interchange).
The graph and dialogue panel open together by default. Choose Expanded dialogue
in Dialogue Setup to change the opening layout. A restored workspace layout takes
precedence.

### Multilingual spelling

Choose **Install Code Spell Checker** to install the optional
[Code Spell Checker extension](https://marketplace.visualstudio.com/items?itemName=streetsidesoftware.code-spell-checker).
Use **Choose language dictionaries…** to install one or more published language
packs. **Browse all dictionaries** opens the extension catalog.

Enter the active dialogue dictionary locales, for example `en,es,pt-BR`, and
select **Configure project spelling**. Remove a locale and configure again to
stop using that dictionary for dialogue. Each configured translation catalog
uses its own locale. The rules target spoken and narrated lines, choices,
disabled-choice reasons, and translation string values, ignoring IDs, flow
syntax, placeholders and rich marks.

Tua imports `.vscode/tua-dialogue.cspell.json` into the project's CSpell
configuration. Existing JSON and JSONC configurations retain their other
settings, comments and dictionaries. For other configuration formats that Tua
cannot edit, it adds the fragment through the workspace's `cSpell.import`
setting using a portable workspace-relative path. The generated language and
dictionary overrides in this case apply to the project's source files.
Existing CSpell settings retain their normal precedence. The
**Open project vocabulary** action opens
`.vscode/tua-dialogue-words.txt`; add one custom word per line. Reconfiguring
spelling preserves that vocabulary. Save the project's configuration before
setting up spelling or exporting.

## Write a script in the editor

Dialogue source uses theme-aware highlighting for section names, speakers, text
IDs, placeholders, choice destinations, directive arguments, conditions and JSON
payloads. Spoken prose and disabled-choice reasons retain the normal reading
color. Rich marks receive syntax highlighting after the `@text rich` header;
escaped markup and literal percent placeholders remain distinguishable from
active syntax.

Type `@` at the start of a directive to see suggestions appropriate to the
header, section, utterance or choice. Hover on a directive to see its syntax
and an example. Fixed values such as `shown`, `revealed`, `hold`, `fade` and
the supported speech modes also have completion and hover help. Complete binding
and condition roots such as `context.` and `locals.` before selecting typed
fields. Completion also suggests the optional binding `default` keyword.

Use completion or **Insert Snippet** to find the `dialogue-` templates:

| Snippet | Creates |
| --- | --- |
| `dialogue-start` | A complete starter dialogue |
| `dialogue-section`, `dialogue-choice` | A section or a choice with a text ID |
| `dialogue-conditional-choice`, `dialogue-branch` | Typed conditional flow |
| `dialogue-wait`, `dialogue-action` | Wait and action sections |
| `dialogue-character`, `dialogue-cast`, `dialogue-bind` | Header declarations |
| `dialogue-event`, `dialogue-voice` | Utterance metadata |

Replace the template IDs and target names with unique values and actual
destination labels. Typed templates require the relevant imports and contracts.

## Fix common authoring errors

Use the editor's **Quick Fix** action on a missing text ID or unknown flow
target. Tua can insert a new text identity based on the document, section and
text role, using an unused suffix when necessary. It checks IDs in captured
project dialogue sources, including unsaved scripts, before offering the edit.
For a mistyped target, Tua suggests close, unique section names in the same
file and replaces only the target token. Review the proposed name before
applying the fix.

## Format rich text with the toolbar

!!! important "Enable rich mode first"
    The toolbar works only in rich-text dialogue files. Put `@text rich`
    immediately after `@dialogue 1`, before imports or labels:

    ```text
    @dialogue 1
    @text rich
    ```

    Select the spoken text, choice label or disabled reason itself, excluding
    the speaker name, `[target:…]` and `(end)` control syntax.

The `.tdialogue` editor has a persistent row of formatting icons at the top right
of its title bar: **B** (emphasis), *I* (thought), underline, strikethrough,
highlight and whisper. They stay visible and disabled until you select valid rich
text within one line, choice, or `@reason`. These are native editor buttons, not
hover actions. Narrow editor groups may place overflowing actions in **…**.

Click a button to apply its style; the formatted fragment stays selected so you
can combine styles. An outlined active icon means its mark covers exactly the selected
content. Click it again to remove that mark, keeping other styles and text.
For example, select `hello`, click **B**, then *I*: both styles become active.
Click **B** again to keep only the thought style. Partial or mixed selections add
a mark without removing existing marks outside the selected content. Each edit
supports a single undo step.

You can also right-click **Format Dialogue Text** or run **Tua: Format Dialogue
Text** from the command palette. The toolbar edits source markup, not Markdown
or a WYSIWYG document. Named styles such as `[style=thought]` need support from
your game's renderer; the editor preview provides its own presentation.
Selections must keep placeholders, escapes and existing markup intact.
Multi-cursor selections and malformed rich text are not formatted. Hide the
title-bar buttons with `tua.dialogue.formattingToolbar`; the formatting command
stays available. See the [named style vocabulary](syntax/rich-text.md#named-style-vocabulary)
for the tags each button inserts, and how the preview interprets them.

## Navigate conversation flow

In a `.tdialogue` file, request completion inside a target name to see labels in
that file and compatible project entries using `document#entry`. Hover explains the label and shows the destination's opening line or
flow role when the document parses successfully. Go to Definition jumps to its declaration.
This works for choice/wait `target` tags, branch `target`/`else` tags, action
`success`/`failure` tags, and `@fallback` names.

```text
-> Continue [target:shop.done]

[shop.done]
// @id shop.farewell
: See you next time. (end)
```

For example, completing `shop.` in the target replaces the whole target name,
including any existing suffix. It leaves the surrounding tag and prose intact.
Suggestions remain available while a target is unfinished and update from unsaved
label edits. Duplicate declarations are ambiguous: navigation and completion do
not choose between them. Text inside comments, spoken prose, and action JSON
payloads is not a flow reference.

These queries only inspect source. They never run conditions or action handlers.
Use **Find References** or **Rename Symbol** on a label or one of its targets to
update local and qualified cross-file references. Rename accepts the complete label, including dots and
hyphens (for example, `shop.done-end`). It updates all choice, wait, branch,
action and fallback targets without changing prose, text IDs or JSON payloads.
References include the label only when Include Declaration is enabled.

Refactoring requires valid project dialogue sources, unique identities and
valid targets. Existing destination labels and reserved names `else`/`endif`
are rejected. Place the cursor before `#` to rename a document identity, or
after it to rename a destination label. Unsaved edits participate in validation.
Host entry-point strings and saved checkpoints require explicit migration.
Use the [Flow preview](#preview-the-authored-conversation) to explore the authored routes visually.

## Find authored voice cues

Inside the JSON `cue` string of an `@voice` directive, request completion to reuse
cue IDs from valid dialogue scripts in the same project. For example, typing
`"cue":"guide.h|ello"` filters on `guide.h` and replaces the entire string content,
leaving the quotes intact. JSON escapes are preserved correctly. Suggestions also
work in an unfinished cue string, and update from unsaved script edits.

Hover identifies the logical cue. **Find References** finds other authored
`@voice` occurrences with the same decoded ID, including different source locales.
All occurrences are uses, so Include Declaration does not change the result.
Malformed scripts are excluded from reference results and suggestion candidates;
separately indexed project roots, comments, prose, event payloads and arbitrary
host strings are outside this reference set. Scope follows the analysis workspace:
open a nested project's file or add its root to the workspace to load its config;
unopened nested configs are not automatically discovered by this query.

These are source references, not an audio catalog. Tua does not infer audio file
paths, verify recordings, provide Go to Definition for a cue, or rename external
asset mappings. The host still resolves locale-specific audio and availability.

## Complete character expressions

After an imported character's utterance, type `@expression ` to see its declared
expressions. Hover shows the expression record, and Go to Definition follows the
character declaration. Forwarded imports and unsaved character edits participate
in these queries.

Completion uses the prefix before the cursor but replaces the whole expression
name, including dots and hyphens. For example, choosing `face.half` at
`@expression face.ha|ppy-id` produces `@expression face.half`.

Expression suggestions follow the same attachment rules as the parser. They are
unavailable after choices, duplicate expressions, invalid preceding directives,
or an utterance without an imported character. Valid timing/events and comments
between the utterance and expression preserve ownership. Unfinished later text
does not prevent queries on the current expression.

## Complete context fields

Use completion after `context.` or `locals.` in `@bind`, `@branch`, `@visible`,
and `@enabled` directives. Fields come from the imported `Dialogue.context`
definition. Hover shows the full path's type, including optionality; Go to Definition
follows its context declaration through forwarded imports.

For example, with the cursor at `context.player.n|ame`, selecting `nickname`
replaces only `name`, producing `context.player.nickname`. Parent paths, trailing
members, operators, defaults and branch tags are preserved. Suggestions remain
available on an incomplete path such as `context.player.` and refresh when the
imported context changes in an unsaved buffer.

Quoted literals, placeholder-binding names, default strings, payloads and branch
targets are not context-field query sites. A target such as `[target:context.name]`
is a flow label even if the context also has a `name` field.

## Complete typed actions and events

After declaring an `@actions` or `@events` module, completion on an `@action` or
`@emit` name uses that module's typed contract. Completion inside a top-level JSON
payload key suggests the selected action/event's fields. Hover shows the full
field type, and Go to Definition follows the imported contract declaration.

When editing `reward` as `re|ward` (where `|` represents the cursor), suggestions
match `re` and replace the entire existing name. Payload keys behave the same way:
`"co|ins"` can become `"count"` without leaving a suffix or replacing the quotes.
Dotted/hyphenated names retain their complete replacement range. Unsaved imported
contracts refresh these queries, including contracts forwarded through another module.

Payload-value strings, nested JSON keys, comments and ordinary prose are not
contract-field completion sites. This is top-level key assistance, not a general
JSON schema editor. These queries inspect types without executing handlers.

## Rename a text identity

With `[i18n] enabled = true`, use Rename Symbol on an authored text ID, its catalog
entry, or a recognized literal localization call. Enter the new final key segment:
renaming `hello` to `welcome` changes `shop.hello` to `shop.welcome` while retaining
its namespace. Find References includes the authored ID and locale entries when
Include Declaration is enabled, plus recognized typed uses.

The edit updates line, choice or disabled-reason IDs, configured locale keys,
`I18n.t` literals, supported typed localization-wrapper calls and matching
localization review and voice-association records in the same project. An authored
ID can be renamed before translations exist. Prose, ordinary
strings, flow labels, document IDs and action IDs are preserved, even when they
contain the same text.

This command deliberately changes the text's identity. Duplicate declarations,
existing destination keys and invalid new names are rejected. Finish malformed
dialogue edits first: a script that cannot be parsed could hide another declaration,
so localization rename is unavailable until it parses again. Unsaved script and
catalog edits participate in conflict checks. Computed keys and arbitrary host
strings are not rename targets or inferred references; maintain those mappings
explicitly. The command does not migrate saved checkpoints or external catalogs.

## Diagnose unreachable sections

The checker reports `TL5012` warnings for sections with no path from the first
section or a declared external entry. Declare labels started by game code in the
header, before the first section:

```text
@dialogue 1
@entry victory
[start]
// @id welcome
: Welcome. (end)
[victory]
// @id victory.message
: You did it! (end)
```

`@entry` is repeatable for different labels. Unknown labels, duplicate declarations
and declarations after the first section are errors. It does not change the default
entry, emitted gameplay data, or the host's ability to start another label. Label
completion, hover, definition, references and rename include these declarations.

Analysis follows waits, possible choices, fallback routes and both action outcomes.
It evaluates only context-free conditions using the shared condition rules. Dynamic
context, invalid/nonportable constant expressions and host outcomes remain unknown;
no imports or callbacks execute. A warning is evidence of disconnected authored
flow under these declared roots, not a prediction about arbitrary host calls.
It does not remove code or prevent a build. Dangling targets, duplicate identities
and malformed conditions remain errors. The CLI and editor use the same analysis.

## Format a script

```sh
tua fmt src/scene.tdialogue
tua fmt --check src/scene.tdialogue
```

Project-wide `tua fmt` includes dialogue scripts. Editor **Format Document** and
the read-only format preview use the same dedicated dialogue formatter.

The layout keeps declarations, labels and body lines at column zero, removes
outer blank lines, reduces repeated blank lines to one, and normalizes safe
structural whitespace. It preserves prose spacing (including trailing spaces),
quotes, escapes, JSON payloads, stable IDs, and the order of metadata and choices.
It does not wrap long text or reinterpret it as Lua. Source locations are rebuilt
from the resulting layout when the script is checked or built.

`line_ending` and `final_newline` follow the project's `[format]` configuration;
the defaults are LF and a final newline. Lua indentation, quote-style and width
options do not rewrite dialogue content. Invalid/incomplete scripts produce
syntax diagnostics and no formatting changes. Range and on-type dialogue
formatting remain disabled so partial edits cannot detach metadata.

For an unsaved buffer or tool integration, use
`tua fmt --stdin-filepath src/scene.tdialogue`; it returns formatted text without
writing the file. Add `--check` to test the layout without emitting text.

## Explore the dialogue project {#explore-the-dialogue-project}

Run **Tua: Show Dialogue Project** from the Command Palette or the dialogue
editor toolbar, or select **Dialogue** in the Tua workspace sidebar. The project map groups conversation files by authored document
identity and shows their cross-file routes. Expand a file to see its sections
and local routes, or collapse it to see the project structure. Search by file,
section, excerpt or imported module and use **Fit** to frame matching files.

- Select **Source** on a card or a connection to open the authored location.
- Select **Contracts** or a file in the sidebar to inspect characters, context
  fields, actions and events resolved by the shared type checker.
- Select an imported module to open its source. Shared casts and registry
  modules may be used by many conversations.
- Select **New contract**, or run **Tua: Create Dialogue Contract**, to create
  a character, context, action or event module within the project source root.
  The same templates are available as `dialogue-characters`,
  `dialogue-context`, `dialogue-actions` and `dialogue-events` snippets
  in Tua source. Existing files are preserved.

The map refreshes after dirty-buffer and disk edits. Invalid scripts remain
listed, unresolved routes appear in the map status, and the view reports its
display limits. Source references use the current project rather than filename
guesses. See [qualified targets](syntax/flow.md#connect-dialogue-files).

## Preview the authored conversation

Open a `.tdialogue` file and click the discussion icon in the editor's top
toolbar, or run **Tua: Preview Dialogue**. Enable experimental
previews when prompted. The graph and selected dialogue open in one workspace.
Select a graph section to read its dialogue in the adjacent panel, or select
**Write** to edit it. Drag the divider to resize the panel or use the arrow keys
when the divider is focused. **Expand** gives the dialogue panel the available
width, and **Restore split** brings back the graph. The **Dialogue** button
collapses or reopens the panel. On narrow screens, the panel appears below
the map.

The **Read** tab uses a screenplay layout with a searchable section outline. Portraits and initials share a consistent left gutter, with
color-coded speaker names, serif dialogue text and distinct narration and stage
directions. Numbered choices appear beneath their owning line. Select the choice
text itself to follow its destination. Open **Route details** or the condition
summary to inspect source references and conditions. **Sections** toggles the
searchable outline, with a section picker available when it is collapsed. Wide
and narrow panes remember their outline preferences independently.

![Screenplay reader showing characters, rich text and numbered choices](../../assets/editor/dialogue-reader.png)

Your game's renderer controls its own layout. Use the **Locale** selector to read
lines, choices and disabled reasons from configured catalogs. The project default
locale opens automatically. Missing entries use the configured fallback or authored
text, and fallback text is labelled. Choose **Authored text** to read the script
itself. Literal plural entries show their `other` form in Read; use Playtest for
actual runtime plural selection. Applying mock context substitutes placeholders in
literal translations and retains the original source under **Authored text**.

![Read view displaying French dialogue and choices alongside the source script](../../assets/editor/dialogue-reader-localized.png)

Choose a dialogue choice or route to follow a branch. **Back** and the visited-section
trail return to earlier sections, including loops. **Restart** clears
the trail and starts from the section you are reading. The section list (a dropdown
in narrow panels) also reaches disconnected sections. History retains up to 100
visits and displays the latest eight; selection survives same-file refresh while
the section labels and order remain unchanged. Structural edits reset the trail.
Cross-file destinations open the target entry source. Missing, ambiguous and
out-of-limit destinations stay visible with an explanation. The project map
shows connections across files.
**Open source**, line-number links and source links inside route details reuse
the source file’s existing tab, including
a hidden tab. If source and preview share a group, the preview moves aside so
both remain visible. If the source is closed, it opens in a separate group.

Use **Fonts…** to assign source-relative font assets to the project, current
dialogue, character, or a named rich-text style. Select **Inherit font** to remove
an override. The same assignments are available to game code through the
[typography metadata](presentation.md#assign-fonts).

Collapse the dialogue panel for a full-width conversation map. Sections branch into columns
from the first section and any disconnected roots. Cards show up to three authored dialogue excerpts, the
drawable outgoing choices and routes, and total line and route counts.
Excerpts and choice text display the authored rich-text styles inside their
compact rows. Open Read to see full text and timing annotations.
Choose a card's title to select it or a route row to follow its destination.
The dialogue panel follows graph selection. The section dropdown can jump
directly to another section.

The automatic layout ranks converging branches by their longest forward path.
Shortcut connections run above the cards, while returns to earlier columns
run below them. The editor orders neighboring cards and incoming ports to
reduce crossings, and separates overlapping connection lanes. The matching
route number near each destination and arrowhead helps trace the connection.
Where routes cross, the upper stroke interrupts the lower stroke visually.

The selected section highlights its incoming and outgoing routes. Route colors
and numbers match their source links under **Connection sources** below the
map. Select a numbered connection to open and focus its source link. Larger
maps open near the selected section at a readable scale. Use **Fit** to see
the entire map, **Locate** to center the selected section, the zoom buttons,
or drag empty space to pan.
With the map focused, `+`/`-` zoom and `0` resets zoom; Control/Command plus wheel also
zooms. Panel layout, divider width, pan position and zoom survive same-file refresh. The map draws up to 40
sections and 80 routes. Missing, ambiguous, cross-file or undisplayed destinations are omitted
with a notice; consult the reader and Problems for those routes.

### Write dialogue in Flow

Choose **New dialogue…** to create another script using the saved Dialogue
Setup settings. Select a section and open **Write** in the dialogue panel or
choose **Edit section** above the graph. Select **Edit** beside a line in Read
to focus that line for writing. The **Write** tab presents a compact script,
with formatted prose, speaker selectors and a separate list of outgoing choices.
Select a line to open its editor in place. Opening another line closes the
previous editor and keeps its draft.

Edit a line's text or speaker, choose **Review edit**, then apply the proposed
source change. **Close** keeps unreviewed edits as a marked draft. The colored
speaker initials match the conversation's character colors. Use **+ Line**
to open the new-line composer at the end of the Dialogue list, then **Review
line** to insert an utterance before a selected line. The **Choices** list
shows formatted replies and their destinations. Select a choice to edit its
text and destination inline. Use each choice's action menu to reorder it,
duplicate its text and conditions, or review its removal. A duplicate gets fresh choice and disabled-reason
identities. The fallback stays attached to its section when choices move.

Choose **+ Choice** to write a new reply. Select an existing local section
or compatible external entry, or choose **New section…** and enter a
label and opening line. **Review choice** proposes the reply and new
section together, so neither is created before you apply the source edit.
The line reorder and remove buttons operate on non-final lines. The last line owns the
section's ending or choices, so it stays in place. Choose compatible expression
and shared speech settings when changing a speaker that uses them.

The **+ Step**, **+ Line** and **+ Choice** actions stay accessible while
scrolling. **+ Step** opens a searchable menu with dialogue lines, narration,
choices, standalone dialogue sections, waits, branches, host actions and
notifications. The menu groups steps that modify the selected section and steps
that create a section. Use the search field, arrow keys, Enter and Escape.
Unavailable steps show the missing prerequisite.
Section operations are available under **More**. Open **Document**
from the panel header or **More → Entry & document…** to edit document and
entry settings. Select **Expand** to give the writer the full panel width.

Open **Character & delivery** in an existing or new line to inspect the
selected speaker, display color, portrait asset and available expressions.
Select an expression or choose **Default portrait**. The portrait preview
loads supported project-local raster assets through the existing portrait
mapping. The chatter picker offers no preference, silence, a compatible
shared character profile, or **Custom profile**. Expand **Chatter profile
parameters** to edit the sample set ID, pitch range, variation, gain, cue
interval and cadence.
Use the shared profile whenever several lines should use the same voice.

Enable **Set line timing hints** to author hold and fade durations in seconds.
Clear the checkbox to remove the timing directive. These are optional hints
for the game's presentation adapter.

Changing a speaker retains the chosen expression and chatter settings. If
the new speaker cannot provide either, the line highlights the incompatible
setting and prevents source review until you select a compatible value.
Review applies the speaker, text and presentation together, preserving IDs,
unchanged timing, events and other attached metadata.

Open **Recorded voice** to choose or type a logical voice cue, source
recording locale, fallback policy, and whether recorded speech mixes with
chatter. Empty the cue field to remove the voice directive. The initial
suggestions come from authored project dialogues. **Find cues** also searches
checked audio-system cue declarations for the current prefix. Dynamic audio
sources remain unknown.

For a selected cue, **Recordings** lists matching locale associations from
Localization Explorer and unambiguous local audio-system asset mappings.
Choose a recording and **Load audio preview**, then play, pause, seek or
adjust the audition volume using the compact transport. **Find cues** displays
matching project entries that can be selected directly. Auditions read only supported project-local files of at most 8 MiB.
For a saved line with a matching cue, **Reuse on this line** copies an existing
recording association for its configured locale into
`dialogue-localization.json`. Save that metadata buffer to persist the change.
**Localization…** opens the explorer to manage other recordings.

### Schedule line notifications

Open an existing utterance's **Notifications** disclosure or choose a
notification from **+ Step**. The menu attaches it to the line being edited,
or to the section's final line when no line editor is open.

| Control | Purpose |
| --- | --- |
| Notification type | Choose a typed registry event or a legacy named event. |
| Event definition | Select a checked event name and its typed payload fields, or type the legacy event name. |
| Anchor | Start the delay when the line is shown or its full text is revealed. |
| Delay | Finite, nonnegative seconds. |
| Stable event ID | Generated automatically for a new typed event. Optional for legacy events in a document with an identity. |
| Payload | Edit a legacy string or the typed JSON record. |

**Review notification** proposes the line-attached directive. Each saved row
shows the name, anchor, delay and identity. Its action menu reorders the
notifications on the same utterance, duplicates one with a fresh identity when
needed, reviews removal, or opens the authored directive. An identity change
is explicit. Existing line and section duplication continues to regenerate
copied event identities.

Typed action and event forms use checked payload field types, including nested
records. Switch between **Fields** and **JSON** to edit the same payload.
Required fields are identified before review, and complex values remain visible
in the field list. Use JSON for arrays and other shapes that need direct JSON
editing. Syntax errors and duplicate JSON keys are surfaced before review.
The compiler validates the proposed payload against
the actual imported registry. **Open event definition…** or **Open action
definition…** opens its checked declaration when available. Playtest continues
to simulate the host outcome through its existing controls.

### Format text and insert bindings

Focus a line, choice, disabled reason or opening-line draft. Choose a declared
binding from **Insert text binding** to insert its placeholder at the cursor or
replace the selection. This works in plain and rich scripts.

For a script with `@text rich`, focus any line, choice, disabled reason or
opening-line draft. The formatting toolbar appears beside that field and a
live preview displays the formatted draft before any source edit.

| Control | Effect |
| --- | --- |
| **B**, **I**, **U**, **S** | Emphasis, thought, underline, strikethrough |
| **Effects** | Highlight, whisper, wave, shake, warning, success, radio |
| **More effects** | Custom named style, pronunciation, reveal speed, pause |
| **Replay motion** | Replay a short illustrative wave or shake in the draft preview |

Select prose before applying a mark. Select the complete marked fragment and
apply the same mark again to remove it. Pause inserts an annotation at the
cursor. Speed and pause are available only for utterances. The timing and motion
preview illustrates authored effects; the game renderer determines their
actual appearance. The editor respects reduced-motion preferences.

The compiler validates the draft's syntax and preserves placeholders such as
`%{name}`, escapes and balanced marks. The editable field retains the authored
markup. Review and apply the draft when ready. For a plain script,
**More → Enable rich text…** proposes the opt-in directive after validating
existing text.

Use **Duplicate** in a line’s action menu to insert a copy immediately before it, including
its authored speaker, voice, expression, timing and events. The original line
keeps its ending or choices. To copy the entire section including conditional
choices and routes, use **More → Duplicate section…** and choose a
new label. Routes back to the original section itself become routes back to
the copy. Other destinations are retained. To finish a conversation at its
last utterance, choose **End here…** and review the removal of its choices
and fallback.

New lines receive project-unique text IDs. Existing lines retain their IDs
and moving a line keeps its attached metadata. Copies receive fresh text and
event/action IDs. The section editor preserves
line drafts while changing selection or refreshing the preview. Review any
source conflicts before applying the draft. Section creation opens an inline
composer. Renaming and removal use the existing source proposals. All applied edits support normal
editor undo and redo.

### Edit document settings

Open **Document** in the panel header to manage the current script.
Changes use the same source review and Apply workflow as dialogue lines.
The document inspector groups the settings into collapsible sections while
keeping document identity and the selected section's entry visible.

| Setting | Authoring action |
| --- | --- |
| Document ID and section entry | Assign or rename the document ID and expose the selected section to other scripts. |
| Text mode | Enable rich text or return to plain text once existing prose is compatible. |
| Typed modules | Change or remove context, actions and events imports using extensionless project module names. |
| Shared casts | Review the module behind an existing alias or browse compatible casts. |
| Local speakers | Edit display names and remove unused speakers. |
| Text bindings | Select a checked scalar field and, when needed, a string, number or boolean default. |

The inspector displays the project starter defaults alongside the document's
authored declarations. **Use project value** fills a module field for review.
Existing scripts have their own explicit declarations. **Project setup…** opens
the project-wide settings for future scripts. Document and character font
inheritance is configured separately through **Fonts…**.

To add a placeholder, expand **Add binding**, enter its name, select a typed
field, and review the proposal. Select the binding in the writing toolbar to
insert `%{name}` in your dialogue text. A binding
can be edited or removed from its own disclosure. Default values use text,
number or boolean controls depending on the selected type. **Reset draft**
restores the currently authored value. The compiler checks imports,
dependent speakers, placeholders, field types and defaults before applying
changes. Repair dependent references before removing declarations they use.

### Arrange connections

Drag a connection line or its numbered badge to adjust its routing. Click
the connection to select it and reveal two bend handles. Drag the handles
horizontally to move the outgoing and incoming segments independently.
Dragging the number vertically moves the crossing segment when the bends
occupy separate lanes. The connection stays attached to its original sections.

With the number focused, use the arrow keys to adjust the route. Focus a
bend handle and use the left/right arrow keys to adjust that bend. Hold
Shift for larger steps. **Reset connector** (or Delete with a handle focused)
restores the selected connection's automatic route. **Automatic layout**
in the Layout tab restores card and connector positions together.

Manual connector positions are saved per dialogue in workspace storage.
They are layout changes and leave dialogue source, choice identities and
playback unchanged. Fit includes manually routed connections.

### Change a connection's destination

Drag the small numbered badge at a connector's destination arrow onto
another section card. The destination card receives an outline while dragging.
Drop it to review a source edit, then choose **Apply source edit** to redirect
the connection. The choice text, text ID and attached metadata are retained.
The new connection uses automatic routing. Dropping on empty space or the
existing destination leaves the script alone.

Click the destination badge to open the connection editor. You can also
focus the badge and press Enter, then choose another destination or change
the choice text. A destination is an authored section label or a compatible
external entry. Local section cards support dragging, and the destination
picker includes compatible cross-file entries.

### Reuse characters from the project

Choose **Characters…** in Write to see the dialogue's available speakers and
imported cast aliases. **Browse project casts** checks the owning project's
indexed modules for compatible character exports. The library includes
re-exported characters and unsaved module edits. Search discovered casts by
module, export or display name. For larger projects, choose **Scan more
modules** until the library reports that all modules have been checked.

Select a cast to review its import. Enter a script-local alias, such as
`Cast`, then choose **Review import** and apply the source change. The entire
cast becomes available in the Write speaker pickers. An already imported cast
shows its existing alias and can be used immediately.

Use **+ Local speaker** to declare a speaker ID and display name for this
dialogue. Use **New shared cast…** to create an ordinary typed character module
from the project's character template, edit its records in source, and import
it through the library. See [shared characters](characters-and-audio.md#share-characters-between-scripts)
for the supported metadata. The library checks source types and never loads
or executes a game module.

### Connect conversations across files

Open the destination dialogue in Flow, select the desired section and open
**Document** in the panel header.

1. Give the dialogue a unique **Document ID** if it has none, then review and
   apply the header edit.
2. For any section other than the first, choose **Make public** to declare an
   `@entry`. The first section is always public.
3. Open the source dialogue, assign its document ID if needed, and choose the
   destination from a choice, wait, branch, action or fallback picker.

The picker includes the public entries of dialogues with matching context,
bindings, event and action contracts. A qualified destination uses
`document#entry`, such as `story.tower#arrival`. Cross-file routes appear as
rows on their source cards with an arrow to open the destination entry in Flow.
The Cross-file connections list also opens the destination source.

Flow marks sections that are unreachable under the declared entry roots.
The **Flow issues** list identifies unresolved project routes and links their
source. Choose **Repair route** to select a valid destination. When local syntax
or a missing local target prevents a preview, select the compiler's diagnostic
to repair the source. Unreachable warnings use the same [conservative flow analysis](#diagnose-unreachable-sections)
as the checker.

To rename a linked section or document ID, use **Rename** or **Rename ID…** in
Write. The shared Rename Symbol operation updates qualified references across
the project. Redirect incoming routes before making an entry private.

### Control when choices appear or are enabled

Expand a choice in **Write**, then open **Conditions and fallback**. These
controls are available when the dialogue imports a typed context.

| Field | Behavior |
| --- | --- |
| **Visible when** | Hide the choice when the expression is false. |
| **Enabled when** | Keep the choice visible but unavailable when the expression is false. |
| **Disabled explanation** | Optional localized message shown for a disabled choice. |
| **Fallback destination** | Shared destination for the choice group when no visible, enabled choice remains. |

Leave a condition empty to make it always true. Use **Build condition** to
select a typed context or local field, compare it with a compatible value,
and combine the comparison with the existing expression using AND or OR.
You can also enter the [condition syntax](conditions.md#conditions-branches-and-available-choices)
directly. The builder offers numeric comparisons for numbers and missing-value
checks for optional fields.

Every conditional choice group needs a fallback. Set it while editing the
first condition, or change the shared destination later. To remove it, first
clear the group's remaining conditions. Adding a disabled explanation generates
a stable text ID for localization. Editing an existing explanation retains its
ID, and rich-text documents support formatting the explanation with the writing
toolbar. Review the proposed source edit before applying the rules.

### Create and edit flow steps

In **Write**, choose **+ Step** and search for a section type. The menu explains
where each step can be inserted and its routing behavior. **Dialogue section**
creates a new terminal utterance with a selected speaker or narration and a
fresh text ID. For control
sections, select one of the following types and fill its fields.

| Type | Fields |
| --- | --- |
| Wait | Duration in seconds and destination |
| Conditional branch | Condition, true destination and false destination |
| Host action | Registered action, typed payload fields, stable action ID, success and failure destinations |

Branch conditions require an imported typed context. Build comparisons and
logical expressions using checked context or local-variable fields, or enter
the expression directly. The field picker inserts resolved paths, and the condition field accepts the
[authored condition syntax](conditions.md). Host actions require
an action registry and document ID. The action selector lists registered names
and their payload fields. **Review section** checks the proposed source and its
types before applying it. The new section opens in Write.

Select an existing control section to edit its fields and destinations. Action
IDs remain stable when editing an action unless the ID field is explicitly changed.
Connector destination badges also
support retargeting individual routes. A branch or action always retains two
outcomes, and these controls can connect to local labels or compatible external
entries. Review and apply the source change with normal editor undo/redo.

### Edit and organize the flow map

Drag a section card to arrange the conversation. Open the dialogue panel and use
**Layout** to assign the selected card to a named group or choose a custom card
color. Cards with the same group name share an outline. The editor remembers
positions, groups and colors for each dialogue file in workspace storage.
**Automatic layout** restores the computed columns while retaining groups and
colors. Stable text and action identities keep layouts associated with
sections when their labels change.

Hold Shift, Ctrl or Command while clicking cards to add or remove them from
the selection. Open the **Selection** menu or right-click a card to copy,
paste, fit the selection or select all visible cards. With several cards
selected, drag any selected card to move the group together. **Layout** applies
only the group or color you change, preserving other card decorations. **Copy**
and **Paste** are also available directly on the map toolbar, with clipboard
feedback beneath them. **Project…**
opens project-wide search and navigation.

| Shortcut (when graph or line row has focus) | Action |
| --- | --- |
| Ctrl/Command + A | Select all visible sections or all lines in the section |
| Ctrl/Command + C | Copy selected sections or lines |
| Ctrl/Command + V | Review paste of sections or paste before the focused line |
| Escape | Clear selection |
| Shift + F10 | Open the graph selection menu |

The dialogue clipboard retains a captured source snapshot while the preview
is in use. Paste in the same Tua project, including another compatible
dialogue. Copied sections receive unique labels and fresh text, action and
event IDs. Connections within the copied group follow the copied sections.
In another file, an outgoing local destination outside the group must be a
public entry in the original document. Otherwise, include that destination
in the copy. The destination must have compatible text mode, speakers,
bindings and contracts. Existing group names and colors follow section copies.

For utterances, use **Copy line / selection** and **Paste before…** in the
line action menu. Select several lines to reveal the selection controls in
Write. The clipboard status shows whether sections or lines are available to
paste. Lines retain their authored delivery, voice and notifications
with fresh IDs. The receiving section retains its existing ending and choices.
Copied identities start their own translation and recording workflow.

In the **Flow edits** tab, choose an action and **Preview source edit** to review
the exact proposed changes before using **Apply source edit**. For a section
with incoming cross-file references, use **Rename Symbol** to update all files.
The graph editor offers compatible project entries as choice destinations.

| Action | Effect |
| --- | --- |
| New section | Appends a labeled narration with a fresh project-wide text ID |
| Rename section | Updates the label and its authored flow references |
| Edit line | Replaces the selected line's text and retains its ID |
| Remove section | Removes its authored content after incoming routes and external entries are redirected |
| Add choice connection | Adds a choice to the last utterance and generates its text ID |
| Edit connection | Changes a route's destination and, for a choice, its text |
| Remove connection | Removes a choice or an optional fallback if the resulting source is valid |

You can also drag from a card's output handle to a destination input handle
to prepare a new choice. Required branch, action and wait routes can be
redirected. Their section must retain valid control-flow destinations.
Removing the last choice adds an ending marker to its utterance. The last
section cannot be removed.

The compiler checks the current source and reserves text identities against
captured project files, catalogs and production metadata. Removing text with
localization or recording records requires resolving those records first.
Invalid or stale proposals are rejected. Applied edits
enter the source editor's normal undo/redo history. Ordinary comments and
unrelated source are retained, and the map refreshes from the edited buffer.

Select a locale in the preview to see translated card excerpts and the Reader.
Write continues to edit the authored text. The Problems disclosure links up to
100 current compiler diagnostics to their source, including when the map is
collapsed. Use the editor's Problems view for all diagnostics.
Use **Localization…** in a line or choice action menu to open the corresponding
text identity in Localization Explorer. Text changes retain the translations,
the prior review baseline and recording associations. Use **Recording export…**
under **More** to export a recording sheet for the current dialogue. Drafts
remain associated with their document while switching between files.

Use **Character** in the graph tools to select a source-owned shared character
and apply an editor accent to its module. The accent appears under the speaker
token in source, on the card's speaker name, and in the dialogue reader. See
[shared character colors](characters-and-audio.md#choose-editor-character-colors).

This is an authoring walkthrough, not runtime simulation. Following a branch never
updates variables, executes actions, waits in real time, or plays audio. All authored
routes remain inspectable regardless of mock results. Rich text uses a small editor presentation: emphasis, highlight, underline, strike,
thought, whisper, warning, success and radio styles. Other named styles and
speed/pronunciation marks retain hover annotations; pauses show timing labels.
Read uses static rich-text presentation and literal catalog translations. Game shaders,
animation, reveal timing and dynamic localization require the runtime.
Plain scripts remain plain, and substituted argument values are never reparsed as
rich markup. Older compilers or exhausted rich-preview limits fall back to plain text.
Rich payloads are bounded to 64 KiB of text/mark data per field and 1 MiB in each
of the authored and mock presentations.

### Portraits in the reader

Shared characters supply their authored literal name and portrait. An `@expression`
override selects the corresponding literal expression portrait. Table declarations
and local table initializers are inspected through the compiler's export index;
computed fields and game code are never executed. Later runtime mutations are not
simulated. Unsaved character edits refresh the reader.

Portrait strings that are local image paths resolve relative to the owning Tua
project's source directory, including when a parent examples folder is open.
For game-defined IDs, add an explicit editor mapping in workspace settings:

```json
{
  "tua.dialogue.preview.portraits": {
    "mara": "assets/portraits/mara.png",
    "mara.happy": "assets/portraits/mara.happy.png"
  }
}
```

This mapping affects only the editor. It supports PNG, JPEG and WebP, up to 2 MiB
per image, 8 MiB per preview and 32 distinct portrait IDs. Remote URLs, absolute
paths and symlinks outside the source directory are rejected. Unknown IDs, missing
files and decoding failures show a fallback instead of a broken image. Characters
without portraits have a badge with their initials. Use **Reload** after changing an image
if the editor has not yet received its filesystem event.

Expand **Test conditions** to see structured JSON prefilled with known context,
local and unbound text argument fields. Fields start at `null` (nil). Edit
the values, then choose **Apply mock context**. The editor highlights JSON keys, strings, numbers and keywords, and formats valid JSON
when you leave the field or choose **Format JSON**. **Reset template** restores
the latest source-derived structure. The panel distinguishes applied data from unapplied drafts:

```json
{
  "context": { "coins": 20, "unlocked": true },
  "locals": { "visits": 1 },
  "args": { "name": "Ada" }
}
```

Lines, choices and disabled-choice reasons show substituted plain text. When the
result differs, expand **Authored text** to inspect the original template. Arguments
come from optional scalar `args` and typed `@bind` declarations; bindings override
explicit args, defaults apply only to nil, and false is preserved. Replacement values
stay literal, even if they contain placeholders or rich-text marks. Missing arguments
keep the authored field visible with a source-linked error. A binding-resolution
error keeps all text authored while independent condition probes remain available.

Each branch, visibility and availability condition is tested independently. The
preview shows `true`, `false`, or a source-linked error. All routes remain visible:
this does not simulate traversal, action results, waits, or mutations between
sections. For example, an availability condition is tested even when its choice's
visibility condition is false. Missing fields and JSON `null` behave as nil.

Editing the JSON changes only the draft; press **Apply mock context** to apply it.
Source refreshes reuse the last applied JSON. Workspace file changes also refresh
the preview; deletion clears a clean buffer's preview until the file is recreated.
Unsaved text stays authoritative. Closing a buffer refreshes from the reopened
source, while hidden previews defer work until revealed. **Use authored view** stops evaluation
and keeps the draft available. Closing the preview or switching to another dialogue
clears both draft and applied input; they are not saved to project files or settings.

Input accepts `context` and `locals` record roots and optional scalar or null
`args`, with
no arrays. Limits are
64 KiB of JSON, 4,096 values, 32 nesting levels and finite numbers within ±2⁵³.
At most 4,096 conditions are tested per request, with a notice if truncated.
Text output is capped at 4,096 fields and 1 MiB combined, with 64 KiB per field
and 64 KiB of retained argument text. Remaining fields stay authored with a notice.
Numbers use deterministic decimal formatting; Lua's `tostring` may spell them
differently. Supply a preformatted string when exact display spelling matters.
Imported context schemas are not validated against this input. Audio and game
rendering effects are excluded. Literal localized templates use the same static
argument formatter and shared rich-text parser. Game handlers never run. See the
[editor reference](../../tooling/lsp/index.md) for refresh behavior and display limits.

## Playtest the conversation

Open a `.tdialogue` script and choose **Tua: Playtest Dialogue** from its toolbar
or the Command Palette. **Playtest** in the dialogue preview starts at the
selected section using the preview locale and applied mock context, or the
playtest defaults. In **Setup**, choose a different starting section and locale,
review the prefilled mock JSON, then select **Start session**. Required
primitive fields have neutral typed values; optional fields can remain null.
**Format JSON** tidies the input and **Reset defaults** restores the template. The Conversation tab opens with the active line and
transcript. Use **Live state** to edit context and locals, and **Effects** to
inspect simulated host events and actions. Restart is always available in the
header.
The editor uses the bundled dialogue player with compiler-emitted script data,
including compatible linked documents.

![VSCodium dialogue playtest showing a translated line, voice cue and transcript](../../assets/editor/dialogue-playtest.png)

Try the [runnable harbor playtest](https://github.com/Kyonru/tua-lang/tree/main/examples/dialogue/playtest)
with the following mock input and the French locale.

```json
{
  "context": { "name": "Ada", "open": true },
  "locals": { "visits": 0 },
  "args": {}
}
```

Advance the greeting to see the disabled choice. Apply `{"visits":1}` to the
live locals, select the enabled choice, complete the wait, and simulate failure
on the action. Review the translated farewell and the transcript.

| Control | What it exercises |
| --- | --- |
| Advance, choice buttons | Authored branches, visibility, enabled conditions and fallback routes |
| Reveal, simulated time, finish wait | Player updates, timed events and wait transitions |
| Live context and locals | Update copied mock facts and local state during the conversation |
| Success, failure, pending | Mock action outcomes, including asynchronous settlement and cancellation |
| Locale | Static catalog translations, plural forms and runtime fallback |
| Voice cue | Authored cue and locale metadata |
| Transcript and effects | Visited dialogue and choices, delivered events and simulated action requests |

Each panel holds an independent session. Restart resets the conversation and
its accumulated effects. Changes to the conversation, linked scripts,
contracts or catalogs invalidate the session. Opening an unchanged source
location keeps the session active. For projects with localization disabled,
the playtest uses the authored text and the player's normal binding behavior.
The source links beside the active line
and transcript open the corresponding authored locations.

Mock JSON accepts record-shaped context and locals and scalar or null arguments, up to
64 KiB. Starting field values are neutral placeholders inferred from supported
types. Supply meaningful game-specific values yourself. The session uses the
actual player with isolated mock contracts, with a maximum of 256 steps.
Game code, actual host actions and audio playback are excluded from the simulation.
Static catalog values and literal character metadata are available. Computed
catalog or character values and character-supplied speech profiles may be
unavailable; the playtest reports these limitations in setup.

## Inspect a running dialogue

Enable the [Runtime Inspector](../../tooling/debugging/inspector.md#live-runtime-inspector) and restart the
game. The **Dialogue players and actions** group shows sampled state, node/action
IDs, waits and issue codes for `Dialogue.new` and typed context/action/event constructors.
It omits dialogue text, context values, payloads and error messages. Inspection
never runs handlers or advances the conversation. Sampling can miss brief states;
this is not event tracing or a translation coverage audit. Optional **Dialogue
sampled history** retains the latest 20 observed changes per player, with generation
and visit IDs; enable it in **Configure Runtime Inspection** and restart the game.
Public action handles also show ignored completion counters, including attempts
after cancellation. Handle IDs link attached handles to player samples without
recording result values or rejection messages.

**Translation provenance** shows current rich-text resolver metadata for lines,
choices and disabled reasons, capped at 64 fields. It distinguishes requested-locale
matches, locale fallback and authored-source fallback with the direct
`I18n.dialogueTemplate` resolver. Plain resolvers and custom resolvers without
provenance remain unknown. Text and arguments are omitted; inspection never calls
the resolver again. See [sampling limits](../../tooling/debugging/inspector.md#live-runtime-inspector).
