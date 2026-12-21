---
icon: lucide/sparkles
---

# Inline completion

Configure local inline suggestions and choose the optional model integration when you want it.

[← Language Server overview](../lsp.md)

## Deterministic Local Inline Completion {#deterministic-local-inline-completion}

Run **Tua: Toggle Deterministic Inline Completions**, or set
`tua.completion.inline.enabled` to `true`, to try deterministic ghost text
without a model. The command changes only that workspace gate. The feature is
experimental and off by default. The public extension configuration has three
independently configurable sources:

- `tua.completion.inline.sources.semantic` reuses unique, source-only statement
  snippets after at least three prefix characters;
- `tua.completion.inline.sources.currentFile` recalls conservative
  continuations from other lines in the active file while preserving their
  original spelling and layout;
- `tua.completion.inline.sources.statistical` opts into the experimental,
  Tua-only project statistical fallback. It remains off by default and runs
  only after deterministic sources abstain.

Current-file recall excludes the line being edited, requires a meaningful
prefix, and stops at the end of the line. A continuation supported by only one
other line is shortened to its first token; longer common prefixes require at
least two supporting lines. Recall is currently suppressed in assignment and
member-access contexts, where the tuning data was substantially less precise.
Semantic statement snippets may contain their normal block body, but the
pattern-recall source is single-line.

The server returns at most one suggestion and abstains when the cursor, suffix,
document size, parse state, deadline, or cancellation state makes the result
unsafe. Suggestions are version-bound, so edits and newer requests discard
stale work. When the completion menu is open, ghost text appears only if it
extends the selected item.

Local sources run before Ollama and never send code over the network. A local
timeout or cancellation returns no suggestion instead of starting model work.
The language status reports `Local`, `Ollama`, `Local + Ollama`, or `off`.
Source-specific returned and accepted counters contain no completion text and
do not affect ranking.

Standalone clients can use the standard LSP 3.18
`textDocument/inlineCompletion` request. The VS Code extension combines local
and Ollama suggestions through one provider to avoid duplicate ghost text.

## Local Ollama Inline Completion {#local-ollama-inline-completion}

Install Ollama separately, then pull the default model:

```bash
ollama pull qwen2.5-coder:1.5b-base
```

Run **Tua: Test and Warm Ollama Model** to preload it. Enable the feature with
**Tua: Toggle Local Ollama Completions** after reviewing the source-sharing
consent message. Tua never installs or pulls a model.

The first release accepts unauthenticated `http://` endpoints only on
`localhost`, `127.0.0.0/8`, or IPv6 loopback. It keeps one Ollama request in
flight and cancels it on edits, cursor movement, configuration changes,
provider cancellation, or a newer request. Requests are skipped in comments,
strings, multi-cursor sessions, and while a normal completion item is selected;
the deterministic backend may still extend that selected item.

These expected
cancellations and document-version races are counted locally but do not produce
warnings. Completion status distinguishes Tua language-server availability
from Ollama transport, missing-model, and timeout failures.

Tua classifies each request as a local or function completion. Local expression
and statement candidates remain bounded to eight lines and 1 KiB. Inside an
unfinished function or method, Ollama may complete the remaining body and its
closing `end` with up to 64 lines and 8 KiB. The default generation
ceiling is 256 tokens, with a 5-second timeout; the function lane can use up to
512 configured tokens.

Tua removes FIM/end tokens and duplicated suffix text, then rejects Markdown,
empty output, stale fingerprints, obvious foreign-language constructs such as
TypeScript/JavaScript function syntax, and every newly introduced error.
Standalone `.luau` files use the same candidate validation against the current
buffer and its `.luaurc` settings. Editing either invalidates pending candidates.

The model prompt is itself valid commented Tua source. It teaches that ordinary
Lua/LuaJIT is the base, prefers inferred locals over redundant annotations,
includes native LOVE 11.x guidance, and carries a bounded inventory of the
standard Luau type, function, module, interop, and Tua game-helper features.
Cursor-specific expected types and visible bindings appear before that
inventory. Existing unrelated diagnostics and gradual `any` are preserved. The
live document and analysis host are never mutated.

The extension stores only source-free Ollama counters: request/cancellation/
timeout/empty/rejection counts, suggestions returned and accepted, and
accepted character totals. They appear alongside the deterministic counters in
copied debug information and are cleared by **Tua: Reset Completion Learning
Stats**.

The feature remains experimental and disabled by default.
