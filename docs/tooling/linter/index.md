---
icon: lucide/list-checks
---

# Linter

The linter owns code-quality guidance. Its role is comparable to ESLint: it
reports suspicious constructs without rewriting presentation. `tua lint`
enables Tua's standard rules automatically and reports syntax and lint
diagnostics; use `tua check` for type, project, and domain diagnostics.

```bash
tua lint
tua lint --strict
```

`tua lint` fails on warning and error diagnostics after applying the project's
exact-code severity policy. By contrast, `tua check` fails only on errors; use
`tua check --deny-warnings` for a warnings-as-errors CI gate.

`--strict` adds the broadly applicable Tua-specific optional lints to the
standard rules. It deliberately leaves project-policy rules such as
`uncalled_local_functions`, complexity, literal-zero division, failed swaps,
and mixed tables opt-in. The standard rules are also enabled by default in
`tua check` and the editor. A project can opt out of that default without
changing `tua lint`:

```toml title="tua.toml"
[diagnostics]
rules = false
```

Individual diagnostic codes can be hidden or assigned a different severity:

```toml title="tua.toml"
[diagnostics.severity]
TL4035 = "allow"
TL4045 = "error"
TL4056 = "info"
```

Accepted levels are `allow`, `hint`, `info`, `warning`, and `error`. Overrides
apply consistently to the CLI and editor after inline suppression. Unknown
codes and levels are configuration errors, preventing misspelled policy from
silently doing nothing.

## Formatter Boundary

`SameLineStatement` and `MultiLineStatement` remain lints because they identify
ambiguous statement structure. Whitespace, wrapping, quote style, indentation
width, and empty-line normalization belong only to the [Formatter](../formatter.md).

## Look up a diagnostic

Use the [lint rule reference](rules.md) to find each rule, its code
and its behavior. Set project-specific policy in [Diagnostics and severity](../../getting-started/configuration/diagnostics.md).

## Section links

Find a specific section or follow an older bookmark.

??? info "Lint rule reference"

    - <span id="rules"></span>[Rules](rules.md#rules)
