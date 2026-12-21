---
icon: lucide/file-code
---

# Headers and declarations

Declare the script version, document identity, cast, context, bindings and registries before its first section.

[← Dialect And Semantics overview](../dialect.md)

## Header directives {#header-directives}

Place declarations before the first label. Module names in quotes refer to Tua
or Lua modules in the configured source directory, not arbitrary executable text.

### `@dialogue` — Script version {#dialogue-script-version}

**Definition:** Required first directive of every script. The authoring version
is `1`, independently of the emitted document schema version.

**Example:**

```text
@dialogue 1
```

### `@text rich` — Rich-text mode {#text-rich-rich-text-mode}

**Definition:** Enables semantic marks and the formatting toolbar for the entire
script. Optional, but must follow `@dialogue 1` before imports or text IDs.

**Example:**

```text
@dialogue 1
@text rich
```

### `@document` — Document identity {#document-document-identity}

**Definition:** A stable logical ID, independent of the source filename. Required
for explicit event and action IDs; also useful for checkpoints. At most one.

**Example:**

```text
@document harbor
```

### `@entry` — External entry point {#entry-external-entry-point}

**Definition:** Declares an additional public entry for host code or a qualified cross-file
route. Repeatable; it does not change the default entry or restrict
`player:start(label)`.

**Example:**

```text
@entry victory
@entry defeat
```

### `@character` — Local speaker {#character-local-speaker}

**Definition:** Declares a speaker ID with a plain display name. Repeat for
several local speakers.

**Example:**

```text
@character Guide "Harbor guide"
```

Use `Guide:` before a spoken line. The displayed name is “Harbor guide.”

### `@characters` — Shared cast {#characters-shared-cast}

**Definition:** Imports a shared character module under a script-local alias.
Repeat with distinct aliases to use several casts.

**Example:**

```text
@characters Cast "characters"
```

If that module exports `Guide`, use `Cast.Guide:` before a spoken line.

### `@context` — Typed conversation data {#context-typed-conversation-data}

**Definition:** Imports a typed context definition. Required for field bindings
and conditional flow. At most one per script.

**Example:**

```text
@context "story.context"
```

### `@bind` — Named placeholder binding {#bind-named-placeholder-binding}

**Definition:** Binds a simple placeholder name to a scalar field path rooted at
`context` or `locals`. An optional field path requires a compatible string,
finite number, or boolean `default`. Repeat with distinct binding names.

**Example:**

```text
@bind name context.player.name
@bind nickname context.nickname default "traveler"
@bind visits locals.visits
```

The prose `Welcome, %{nickname}.` uses the bound nickname or “traveler” when the
field is missing.

### `@events` — Typed event registry {#events-typed-event-registry}

**Definition:** Imports a registry of typed notification names and their payloads.
Required for `@emit`. At most one per script.

**Example:**

```text
@events "story.events"
```

### `@actions` — Typed action registry {#actions-typed-action-registry}

**Definition:** Imports a registry of typed host actions and their payloads.
Required for `@action`. At most one per script.

**Example:**

```text
@actions "story.actions"
```

See [shared characters](../characters-and-audio.md#share-characters-between-scripts),
[typed context](../conditions.md#typed-context-and-conversation-locals), and
[events and actions](../events-and-actions.md) for the matching Tua definitions.
