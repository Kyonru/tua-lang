---
icon: lucide/tags
---

# Dialogue dialect and semantics

The `.tdialogue` format is a declarative, line-oriented dialect for conversation
data. Use directives to declare facts and metadata, labels to organize flow,
and inline marks to describe text presentation. Dialogue text never executes Lua.

Start with the [first conversation](../index.md#your-first-conversation) if you
have not written a script before. The syntax chapters cover the complete
version-one authoring format, including optional features. Each entry gives a
definition and an example. Short code blocks are script fragments: add the required
header, imports, text IDs and destination labels as appropriate. The script below
is a complete example.

## Script anatomy

```text
@dialogue 1
@text rich
@character Guide "Harbor guide"

[start]
// @id harbor.welcome
Guide: Welcome to the [em]harbor[/em].
// @id harbor.proceed
-> [style=highlight]Continue[/style] [target:done]

[done]
// @id harbor.farewell
: [pause=0.25]Safe travels. (end)
```

The header declares the format and opts into rich text. The first label, `start`,
is the default entry. After the host acknowledges the line, the player presents
one choice, whose stable ID is `harbor.proceed`. Selecting it visits `done`.
Acknowledging the final line completes the conversation. The player does not
fall through to the next label by source order.

## Choose a guide

| Task | Read next |
| --- | --- |
| Declare the cast, context and event/action registries | [Headers and declarations](headers.md) |
| Write lines, choices and conditional routes | [Sections, choices and flow](flow.md) |
| Attach timing, voice or notifications | [Utterance metadata](metadata.md) |
| Write placeholders, escapes and text styles | [Rich text and escaping](rich-text.md) |

## Authoring rules and common mistakes

- Labels, text IDs and event names begin with an ASCII letter or underscore, then
  use letters, digits, underscores, dots or hyphens. Import aliases are simple
  identifiers. `else` and `endif` are reserved labels. Display text accepts Unicode.
- Give every utterance, choice and reason a project-unique text ID. Blank lines
  and ordinary comments may separate an ID from its text; another ID, label or
  unrelated directive may not. Event/action IDs are unique within the document
  and use a separate namespace from text IDs.
- Declare characters and imports before labels. Inline characters and shared
  imports can coexist, but their aliases must not collide.
- The host may start at a named label. Use `@entry` to describe external entries
  to the checker. Public entries can also be targeted with
  `document#entry` from another script.

| Symptom | Check |
| --- | --- |
| Formatting buttons are disabled even with selected text | Put `@text rich` immediately after `@dialogue 1`. Select text inside one line, choice or reason; exclude speaker/target/end syntax. |
| A style does not appear in game | The renderer must consume the semantic runs and map the style; `node.text` is deliberately plain. |
| An event never fires | The host must call `update`; check the reveal flag, handler name and whether the line ended early. |
| `advance()` does nothing | You may be at a choice; use `choose()` with a stable option ID. |
| The final line stays visible | `(end)` still waits for acknowledgement. |
| A portrait does not appear | The host must load and render the snapshot's portrait identifier. |
| A character reference reports `TL5012` | Check the imported module, exported member, required string name and optional string portrait. |
| Edited text still appears unchanged | Rebuild and refresh the running document/player and Lua module cache. |

## Section links

Find a specific section or follow an older bookmark.

??? info "Headers and declarations"

    - <span id="header-directives"></span>[Header directives](headers.md#header-directives)
    - <span id="dialogue-script-version"></span>[`@dialogue` — Script version](headers.md#dialogue-script-version)
    - <span id="text-rich-rich-text-mode"></span>[`@text rich` — Rich-text mode](headers.md#text-rich-rich-text-mode)
    - <span id="document-document-identity"></span>[`@document` — Document identity](headers.md#document-document-identity)
    - <span id="entry-external-entry-point"></span>[`@entry` — External entry point](headers.md#entry-external-entry-point)
    - <span id="character-local-speaker"></span>[`@character` — Local speaker](headers.md#character-local-speaker)
    - <span id="characters-shared-cast"></span>[`@characters` — Shared cast](headers.md#characters-shared-cast)
    - <span id="context-typed-conversation-data"></span>[`@context` — Typed conversation data](headers.md#context-typed-conversation-data)
    - <span id="bind-named-placeholder-binding"></span>[`@bind` — Named placeholder binding](headers.md#bind-named-placeholder-binding)
    - <span id="events-typed-event-registry"></span>[`@events` — Typed event registry](headers.md#events-typed-event-registry)
    - <span id="actions-typed-action-registry"></span>[`@actions` — Typed action registry](headers.md#actions-typed-action-registry)

??? info "Sections, choices and flow"

    - <span id="sections-lines-and-choices"></span>[Sections, lines and choices](flow.md#sections-lines-and-choices)
    - <span id="label-section"></span>[`\[label\]` — Section](flow.md#label-section)
    - <span id="comment"></span>[`//` — Comment](flow.md#comment)
    - <span id="id-text-identity"></span>[`// @id` — Text identity](flow.md#id-text-identity)
    - <span id="speaker-utterance"></span>[`Speaker:` — Utterance](flow.md#speaker-utterance)
    - <span id="narration"></span>[`:` — Narration](flow.md#narration)
    - <span id="-choice"></span>[`->` — Choice](flow.md#-choice)
    - <span id="end-terminal-utterance"></span>[`(end)` — Terminal utterance](flow.md#end-terminal-utterance)
    - <span id="wait-timed-wait"></span>[`@wait` — Timed wait](flow.md#wait-timed-wait)
    - <span id="branch-conditional-route"></span>[`@branch` — Conditional route](flow.md#branch-conditional-route)
    - <span id="action-host-action"></span>[`@action` — Host action](flow.md#action-host-action)
    - <span id="choice-conditions-and-reasons"></span>[Choice conditions and reasons](flow.md#choice-conditions-and-reasons)
    - <span id="visible-choice-visibility"></span>[`@visible` — Choice visibility](flow.md#visible-choice-visibility)
    - <span id="enabled-choice-availability"></span>[`@enabled` — Choice availability](flow.md#enabled-choice-availability)
    - <span id="reason-disabled-choice-explanation"></span>[`@reason` — Disabled-choice explanation](flow.md#reason-disabled-choice-explanation)
    - <span id="fallback-no-available-choices"></span>[`@fallback` — No available choices](flow.md#fallback-no-available-choices)
    - <span id="structural-tags"></span>[Structural tags](flow.md#structural-tags)
    - <span id="label-section-declaration"></span>[`\[label\]` — Section declaration](flow.md#label-section-declaration)
    - <span id="targetlabel-destination"></span>[`\[target:label\]` — Destination](flow.md#targetlabel-destination)
    - <span id="elselabel-false-branch-destination"></span>[`\[else:label\]` — False branch destination](flow.md#elselabel-false-branch-destination)
    - <span id="successlabel-and-failurelabel-action-outcomes"></span>[`\[success:label\]` and `\[failure:label\]` — Action outcomes](flow.md#successlabel-and-failurelabel-action-outcomes)
    - <span id="idstableid-event-or-action-identity"></span>[`\[id:stable.id\]` — Event or action identity](flow.md#idstableid-event-or-action-identity)

??? info "Utterance metadata"

    - <span id="utterance-metadata"></span>[Utterance metadata](metadata.md#utterance-metadata)
    - <span id="expression-character-expression"></span>[`@expression` — Character expression](metadata.md#expression-character-expression)
    - <span id="timing-hold-and-fade-hints"></span>[`@timing` — Hold and fade hints](metadata.md#timing-hold-and-fade-hints)
    - <span id="event-named-notification"></span>[`@event` — Named notification](metadata.md#event-named-notification)
    - <span id="emit-typed-notification"></span>[`@emit` — Typed notification](metadata.md#emit-typed-notification)
    - <span id="speech-character-chatter"></span>[`@speech` — Character chatter](metadata.md#speech-character-chatter)
    - <span id="voice-recorded-voice-cue"></span>[`@voice` — Recorded voice cue](metadata.md#voice-recorded-voice-cue)

??? info "Rich text and escaping"

    - <span id="whitespace-and-escaping"></span>[Whitespace and escaping](rich-text.md#whitespace-and-escaping)
    - <span id="n-t-r-text-spacing"></span>[`\n`, `\t`, `\r` — Text spacing](rich-text.md#n-t-r-text-spacing)
    - <span id="escaped-literal-characters"></span>[Escaped literal characters](rich-text.md#escaped-literal-characters)
    - <span id="end-literal-terminal-marker"></span>[`\(end)` — Literal terminal marker](rich-text.md#end-literal-terminal-marker)
    - <span id="name-named-placeholder"></span>[`%{name}` — Named placeholder](rich-text.md#name-named-placeholder)
    - <span id="literal-percent"></span>[`%%` — Literal percent](rich-text.md#literal-percent)
    - <span id="rich-text-tags"></span>[Rich-text tags](rich-text.md#rich-text-tags)
    - <span id="emem-emphasis"></span>[`\[em\]…\[/em\]` — Emphasis](rich-text.md#emem-emphasis)
    - <span id="stylekeystyle-named-style"></span>[`\[style=key\]…\[/style\]` — Named style](rich-text.md#stylekeystyle-named-style)
    - <span id="speedratespeed-scoped-reveal-speed"></span>[`\[speed=rate\]…\[/speed\]` — Scoped reveal speed](rich-text.md#speedratespeed-scoped-reveal-speed)
    - <span id="pauseseconds-reveal-pause"></span>[`\[pause=seconds\]` — Reveal pause](rich-text.md#pauseseconds-reveal-pause)
    - <span id="pronouncehintpronounce-pronunciation-hint"></span>[`\[pronounce="hint"\]…\[/pronounce\]` — Pronunciation hint](rich-text.md#pronouncehintpronounce-pronunciation-hint)
    - <span id="combining-and-nesting-tags"></span>[Combining and nesting tags](rich-text.md#combining-and-nesting-tags)
    - <span id="named-style-vocabulary"></span>[Named style vocabulary](rich-text.md#named-style-vocabulary)
    - <span id="stylethought-thought-italic"></span>[`style=thought` — Thought / italic](rich-text.md#stylethought-thought-italic)
    - <span id="styleunderline-underline"></span>[`style=underline` — Underline](rich-text.md#styleunderline-underline)
    - <span id="stylestrike-strikethrough"></span>[`style=strike` — Strikethrough](rich-text.md#stylestrike-strikethrough)
    - <span id="stylehighlight-highlight"></span>[`style=highlight` — Highlight](rich-text.md#stylehighlight-highlight)
    - <span id="stylewhisper-whisper"></span>[`style=whisper` — Whisper](rich-text.md#stylewhisper-whisper)
    - <span id="stylewarning-warning"></span>[`style=warning` — Warning](rich-text.md#stylewarning-warning)
    - <span id="stylesuccess-success"></span>[`style=success` — Success](rich-text.md#stylesuccess-success)
    - <span id="styleradio-radio"></span>[`style=radio` — Radio](rich-text.md#styleradio-radio)
    - <span id="stylewave-wave"></span>[`style=wave` — Wave](rich-text.md#stylewave-wave)
    - <span id="styleshake-shake"></span>[`style=shake` — Shake](rich-text.md#styleshake-shake)
    - <span id="styleclue-custom-style"></span>[`style=clue` — Custom style](rich-text.md#styleclue-custom-style)
