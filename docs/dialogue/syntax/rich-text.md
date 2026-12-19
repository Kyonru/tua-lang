---
icon: lucide/type
---

# Rich text and escaping

Write literal characters, placeholders and rich text that the host can reveal and style.

[← Dialect And Semantics overview](../dialect.md)

## Whitespace and escaping {#whitespace-and-escaping}

Indentation before a statement is ignored. One optional ASCII space following
`:` is syntax; additional leading and trailing utterance whitespace is preserved.
The choice prefix is `-> ` and its target suffix is ` [target:label]`. One space
before a terminal `(end)` is syntax; whitespace after that marker is ignored.
There are no inline comments: `//` inside utterance text is literal text.

### `\n`, `\t`, `\r` — Text spacing {#n-t-r-text-spacing}

**Definition:** Represent a newline, tab, or carriage return inside one prose
field, without starting a new script statement.

**Example:**

```text
: Welcome.\nYour room is ready.
```

### Escaped literal characters {#escaped-literal-characters}

**Definition:** Use a backslash to preserve a reserved character as text:
`\\`, `\"`, `\{`, `\}`, `\[`, `\]`, `\$`, `\(` and `\)`. Escaped quotes are
especially useful inside quoted speaker names.

**Example:**

```text
: Read the \[notice\] on the wall. The sign says \"Welcome\".
```

### `\(end)` — Literal terminal marker {#end-literal-terminal-marker}

**Definition:** Displays `(end)` literally, instead of terminating the utterance.

**Example:**

```text
: The card reads \(end)
```

### `%{name}` — Named placeholder {#name-named-placeholder}

**Definition:** Receives a scalar argument or typed binding. The substituted
value remains literal prose, even if it contains markup characters.

**Example:**

```text
: Welcome, %{name}!
```

### `%%` — Literal percent {#literal-percent}

**Definition:** Represents a literal percent during template formatting. In a
rich-text template, `%%{name}` displays `%{name}` without substituting it.

**Example:**

```text
: Progress: 100%%. Literal token: %%{name}.
```

Unknown or unfinished escapes are errors. Use simple placeholder names (ASCII
letters, digits and underscores, not starting with a digit). See
[localization](../localization.md) and [typed bindings](../conditions.md#typed-context-and-conversation-locals).
Plain text is decoded without rich markup; placeholders are substituted by the
configured resolver or typed bindings. Rich text resolves its template even
without a catalog. Substituted values are literal text, never new markup or code.

## Rich-text tags {#rich-text-tags}

Enable rich text explicitly, immediately after the version header:

```text
@dialogue 1
@text rich
```

Blank lines and ordinary comments may separate these directives. Plain scripts
must opt in before using tags or the editor's formatting toolbar. In a rich
script, lines, choices and disabled reasons support semantic marks; character
display names stay plain. Timing marks are supported only in utterances.

### `[em]…[/em]` — Emphasis {#emem-emphasis}

**Definition:** Semantic emphasis on a line, choice, or reason. The editor
preview draws it in bold; the game's renderer decides how to present it. Beacon
Harbor uses heavier lettering and an accent color.

**Example:**

```text
: Please read the [em]important notice[/em].
```

### `[style=key]…[/style]` — Named style {#stylekeystyle-named-style}

**Definition:** A host-defined presentation key on a line, choice, or reason.
The key is a simple ASCII identifier of 1–64 bytes (letters, underscores, digits
after the first character). The same syntax supports all [named styles](#named-style-vocabulary).

**Example:**

```text
: [style=warning]The tide is rising.[/style]
```

### `[speed=rate]…[/speed]` — Scoped reveal speed {#speedratespeed-scoped-reveal-speed}

**Definition:** Sets reveal speed for the marked utterance text in grapheme
clusters per second, greater than 0 and at most 1,000. Closing the mark restores
the enclosing/default rate. Lines only.

**Example:**

```text
: Listen. [speed=8]Very carefully.[/speed] Are you ready?
```

The marked words reveal at eight clusters per second; the remaining text uses
the ordinary rate.

### `[pause=seconds]` — Reveal pause {#pauseseconds-reveal-pause}

**Definition:** Pauses reveal at the current boundary for 0–60 seconds. Lines
only; this is a standalone tag with no closing mark.

**Example:**

```text
: Wait… [pause=0.5]There it is.
```

### `[pronounce="hint"]…[/pronounce]` — Pronunciation hint {#pronouncehintpronounce-pronunciation-hint}

**Definition:** Attaches an opaque speech hint of 1–256 UTF-8 bytes to text in a
line, choice, or reason. Does not synthesize speech or play audio. Pronunciation
marks cannot nest within one another.

**Example:**

```text
: [pronounce="ahoy"]Ahoy[/pronounce], traveler!
```

### Combining and nesting tags {#combining-and-nesting-tags}

Marks nest strictly; close them in reverse order of opening. Unknown tags,
mismatched closing tags and empty paired regions fail. Use ordinary unsigned
decimals (`15` or `0.25`) for speed and pause values; exponents and signs are
not accepted. Marks must not split a final grapheme cluster, including across
placeholder substitutions.

```text
@dialogue 1
@text rich
[start]
// @id harbor.demo
: [pause=0.25][em][style=highlight]Look here[/style][/em]. [speed=8]Read slowly[/speed]. [pronounce="ahoy"]Ahoy[/pronounce]! (end)
```

This displays “Look here. Read slowly. Ahoy!” without brackets or parameters.
The reveal controller waits a quarter second, uses the host's default rate for
“Look here.”, reveals “Read slowly” at eight clusters per second, then returns to
the default rate. A plain renderer may draw `node.text` and ignore all visual
styles. See [text presentation and reveal](../presentation.md#rich-presentations-and-timing)
for accessing runs, pauses and origin ranges, and for manual finish behavior.

Per-field limits: 65,536 UTF-8 bytes for templates and resolved text, 4,096 tokens,
16 nested marks, 256 pauses and 120 seconds of total pauses.

## Named style vocabulary {#named-style-vocabulary}

`[style=key]…[/style]` is a single built-in mark with a host-defined name. There
are no separate `[b]`, `[i]`, color, font, image or animation tags. Arbitrary valid
style keys can be authored, nested and combined with emphasis. The preview and
runnable showcase agree on common names, but these are **not guaranteed game
rendering effects**: your game decides how each name maps to fonts, colors,
geometry, motion or audio.

### `style=thought` — Thought / italic {#stylethought-thought-italic}

**Definition:** An inner thought or reflection. The editor preview uses italic text and Beacon Harbor uses slanted lettering.

**Example:**

```text
: [style=thought]I wonder…[/style]
```

### `style=underline` — Underline {#styleunderline-underline}

**Definition:** Identifies words that should be underlined. Both the editor preview and Beacon Harbor draw an underline.

**Example:**

```text
: Remember [style=underline]this part[/style].
```

### `style=strike` — Strikethrough {#stylestrike-strikethrough}

**Definition:** Marks crossed-out, corrected or obsolete prose. Both the editor preview and Beacon Harbor draw strikethrough.

**Example:**

```text
: [style=strike]Old route[/style] Take the new path.
```

### `style=highlight` — Highlight {#stylehighlight-highlight}

**Definition:** Draws attention to a phrase. Both the editor preview and Beacon Harbor display a highlighted background.

**Example:**

```text
: The [style=highlight]key clue[/style] is here.
```

### `style=whisper` — Whisper {#stylewhisper-whisper}

**Definition:** Signals a quiet aside. The editor preview and Beacon Harbor use muted text color; it does not automatically change audio volume.

**Example:**

```text
: [style=whisper]Be quiet.[/style]
```

### `style=warning` — Warning {#stylewarning-warning}

**Definition:** Signals caution. The editor preview uses a wavy underline; Beacon Harbor uses a warning color and shake.

**Example:**

```text
: [style=warning]Danger ahead![/style]
```

### `style=success` — Success {#stylesuccess-success}

**Definition:** Signals a successful outcome. The editor preview uses a green underline; Beacon Harbor uses a success color.

**Example:**

```text
: [style=success]The gate is unlocked.[/style]
```

### `style=radio` — Radio {#styleradio-radio}

**Definition:** Suggests a transmitted message. The editor preview uses a monospace font; Beacon Harbor uses its radio accent color.

**Example:**

```text
: [style=radio]Harbor radio, calling in.[/style]
```

### `style=wave` — Wave {#stylewave-wave}

**Definition:** Suggests moving text. The editor preview annotates the custom style without motion; Beacon Harbor draws a vertical wave.

**Example:**

```text
: [style=wave]The water is moving.[/style]
```

### `style=shake` — Shake {#styleshake-shake}

**Definition:** Suggests trembling text. The editor preview annotates the custom style without motion; Beacon Harbor draws a shake.

**Example:**

```text
: [style=shake]Oh no![/style]
```

### `style=clue` — Custom style {#styleclue-custom-style}

**Definition:** Any valid key can describe a game-specific treatment. The editor preview annotates the custom key; a renderer without a mapping should fall back to readable plain text.

**Example:**

```text
: [style=clue]An important clue.[/style]
```

!!! tip "Use the formatting toolbar"
    The six editor buttons insert or remove emphasis (`[em]`) and the named
    styles `thought`, `underline`, `strike`, `highlight` and `whisper`.
    Select **only the dialogue prose** in a rich script to enable them. See
    [formatting toolbar](../editor.md#format-rich-text-with-the-toolbar).

Unknown named styles remain valid metadata and should fall back to readable
text. The showcase disables motion effects in reduced motion mode; the core
runtime does not load fonts, shaders, images or sounds or automatically animate
text.

Try the [LÖVE showcase](../showcase.md) and press **F3** for the rich-text tour.
Its [`rich_styles.tua`](https://github.com/kyonru/tua-lang/blob/main/examples/dialogue/showcase/src/rich_styles.tua)
illustrates how rendering can consume these semantic keys.
