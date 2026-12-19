---
icon: lucide/route
---

# Sections, choices and flow

Write utterances and choices, request host actions, and connect branches with explicit targets and conditions.

[← Dialect And Semantics overview](../dialect.md)

## Sections, lines and choices {#sections-lines-and-choices}

### `[label]` — Section {#label-section}

**Definition:** Declares a unique section label within the current file. The
first label is the default entry.

**Example:**

```text
[start]
```

### `//` — Comment {#comment}

**Definition:** A whole-line comment ignored by playback. Inside an utterance,
`//` is ordinary prose rather than a comment.

**Example:**

```text
// The guide introduces the harbor here.
```

### `// @id` — Text identity {#id-text-identity}

**Definition:** Assigns a stable, project-unique ID to the following utterance,
choice, or disabled reason. Keep IDs stable when editing the wording.

**Example:**

```text
// @id harbor.hello
Guide: Hello!
```

### `Speaker:` — Utterance {#speaker-utterance}

**Definition:** Spoken text associated with a declared local speaker or a shared
character export. The player resolves the speaker name and metadata.

**Example:**

```text
// @id harbor.guide
Guide: Hello!
// @id harbor.captain
Cast.Captain: Welcome aboard!
```

### `:` — Narration {#narration}

**Definition:** An utterance without a speaker, useful for narration or scene text.

**Example:**

```text
// @id harbor.weather
: It is raining.
```

### `->` — Choice {#-choice}

**Definition:** A reply attached to the preceding utterance. Its
`[target:label]` identifies the next section, and its stable text ID is passed to
`player:choose(id)`.

**Example:**

```text
// @id harbor.question
: Are you ready?
// @id harbor.ready
-> Continue [target:next]
```

### `(end)` — Terminal utterance {#end-terminal-utterance}

**Definition:** Ends this path when the host acknowledges the line. It does not
complete the conversation automatically while the final text is visible.

**Example:**

```text
// @id harbor.goodbye
: Goodbye. (end)
```

### `@wait` — Timed wait {#wait-timed-wait}

**Definition:** A wait-only section. The duration is finite and between 0 and
86,400 seconds. `player:update` advances the clock and follows the target;
ordinary advancement or choice input does not skip it.

**Example:**

```text
[delay]
@wait 0.5 [target:next]
```

### `@branch` — Conditional route {#branch-conditional-route}

**Definition:** A branch-only section that automatically selects a destination
using a typed condition. Requires `@context` and both true and false targets.

**Example:**

```text
[gate]
@branch context.ready [target:yes] [else:no]
```

### `@action` — Host action {#action-host-action}

**Definition:** An action-only section that awaits an explicit call to
`player:runAction()` and a host outcome. Requires `@actions`, `@document`,
a stable action ID, two destination tags, and a matching JSON payload record.

**Example:**

```text
[buy]
@action purchase [id:shop.purchase] [success:done] [failure:declined] {"item":"shell"}
```

Local targets are labels in the same script. Forward references are allowed.
Use `document#entry` for a target in another dialogue asset.
Consecutive utterances advance in order. A prose section must end with a
choice group or terminal utterance; a wait, branch or action occupies its own
section and cannot contain utterances. See [player timing](../player.md) and
[registered host actions](../events-and-actions.md#run-a-registered-host-action).

## Connect dialogue files {#connect-dialogue-files}

Give each participating script a project-unique `@document` ID. The first
section and explicit `@entry` sections are public destinations.

`harbor.tdialogue`:

```text
@dialogue 1
@document story.harbor
[start]
// @id harbor.question
: Shall we visit the lighthouse?
// @id harbor.go
-> Continue [target:story.lighthouse#arrival]
```

`lighthouse.tdialogue`:

```text
@dialogue 1
@document story.lighthouse
@entry arrival
[start]
// @id lighthouse.start
: The lighthouse is closed. (end)
[arrival]
// @id lighthouse.welcome
: The lantern is lit.
// @id lighthouse.return
-> Return [target:story.harbor#start]
```

The portion before `#` is the authored document identity. The portion after
it is a public section label. Labels can repeat in different files. Any choice,
wait, branch, action outcome or fallback accepts this syntax. Missing and
ambiguous documents, private destinations and incompatible contracts are
compiler errors.

!!! note "Shared typed contracts"
    Connected files must declare the same context, action and event module
    names and equivalent placeholder bindings. Casts may differ. This keeps
    the player's facts, locals, host handlers and event types consistent across
    transitions. The compiler checks each asset against its actual imported types.

A file with outgoing links emits schema 11 using canonical runtime module keys.
The player loads and validates linked modules when created, including cycles,
and keeps one conversation state as it follows targets. No scripts or handlers
execute during compiler or editor analysis. See the [linked dialogue example](https://github.com/Kyonru/tua-lang/tree/main/examples/dialogue/project)
and [player behavior](../player.md#linked-dialogue-documents).

## Choice conditions and reasons {#choice-conditions-and-reasons}

A choice may have the following metadata when `@context` is declared. Conditions
read accepted facts/locals; they do not mutate data or call host functions.

### `@visible` — Choice visibility {#visible-choice-visibility}

**Definition:** A condition attached to a choice. When false, that choice is
omitted from the snapshot.

**Example:**

```text
// @id shop.secret
-> Secret offer [target:bought]
@visible context.unlocked
```

### `@enabled` — Choice availability {#enabled-choice-availability}

**Definition:** A condition attached to a choice. When false, the choice remains
visible but cannot be selected.

**Example:**

```text
// @id shop.buy
-> Buy [target:bought]
@enabled context.coins >= 20
```

### `@reason` — Disabled-choice explanation {#reason-disabled-choice-explanation}

**Definition:** Localizable text explaining why a choice is unavailable. Follows
the choice and has its own unique `// @id`. Shown only when the choice is disabled.

**Example:**

```text
// @id shop.buy
-> Buy [target:bought]
@enabled context.coins >= 20
// @id shop.buy.reason
@reason Requires 20 coins.
```

### `@fallback` — No available choices {#fallback-no-available-choices}

**Definition:** Routes a conditional choice group to a label when no visible
and enabled reply remains. Required after a conditional group.

**Example:**

```text
// @id shop.buy
-> Buy [target:bought]
@enabled context.coins >= 20
@fallback closed
```

Conditions support field paths, scalar literals (`true`, `false`, `nil`, finite
numbers and double-quoted JSON strings), parentheses, `not`, `and`, `or`, and
comparisons (`==`, `~=`, `!=`, `<`, `<=`, `>`, `>=`). Arithmetic, indexing, calls
and assignment are not supported. See [conditional flow](../conditions.md#conditions-branches-and-available-choices)
for precedence, optional values, type rules and a complete shop example.

## Structural tags {#structural-tags}

Bracketed flow tags are not rich-text marks and do not appear in the displayed
text. They belong in the position shown above, even in a rich script.

### `[label]` — Section declaration {#label-section-declaration}

**Definition:** A section name on its own line. See [section syntax](#label-section)
for how it participates in flow.

**Example:**

```text
[shop.done]
```

### `[target:label]` — Destination {#targetlabel-destination}

**Definition:** Names the destination of a choice, wait, or true branch.

**Example:**

```text
-> Continue [target:next]
```

### `[else:label]` — False branch destination {#elselabel-false-branch-destination}

**Definition:** Names the destination when a branch condition is false.

**Example:**

```text
@branch context.ready [target:yes] [else:no]
```

### `[success:label]` and `[failure:label]` — Action outcomes {#successlabel-and-failurelabel-action-outcomes}

**Definition:** Name the two destinations of a registered host action, chosen by
its explicit result (`true` or `false`).

**Example:**

```text
@action purchase [id:shop.purchase] [success:done] [failure:declined] {"item":"shell"}
```

### `[id:stable.id]` — Event or action identity {#idstableid-event-or-action-identity}

**Definition:** An optional ID on legacy `@event`, required on typed `@emit`
and `@action`. IDs are unique within the document and distinct from text
identities (`// @id`).

**Example:**

```text
@event shown 0 pulse [id:harbor.pulse] "soft"
```
