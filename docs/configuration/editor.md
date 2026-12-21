---
icon: lucide/settings
---

# Workspace and editor settings

Understand root resolution and VS Code settings that inherit or override your project configuration.

[← Configuration overview](../configuration.md)

## Workspace Resolution {#workspace-resolution}

The LSP chooses the nearest workspace folder or ancestor containing `tua.toml`
when resolving diagnostic settings. If no config is found, defaults are used.

## Editor Settings {#editor-settings}

The LSP also accepts editor-provided settings through
`workspace/didChangeConfiguration`.

Configuration precedence is:

1. Built-in defaults.
2. The nearest applicable `tua.toml`.
3. Editor settings sent by the LSP client.

!!! info "Editor settings are temporary overlays"
    Editor settings apply in memory to the running language server and do not
    rewrite `tua.toml`. For diagnostic toggles, use `true` or `false` to
    override project configuration; leave a value unset or `null` to inherit
    from `tua.toml`.

Supported editor settings:

- `tua.diagnostics.*`: overrides matching `[diagnostics]` keys.
- `tua.diagnostics.globals`: replaces the configured global allow-list.
- Set `tua.fileAssociations` to map additional editor glob patterns to `lua`
  or `tua`. The Luau frontend checks associated Lua files against the
  configured runtime and accepts associated typed files in adopted
  projects. To configure a typed suffix for CLI builds, set `extension`
  in `tua.toml`.
- `tua.jit.enabled`: overrides `[jit].enabled` for opt-in LuaJIT guidance.
- `tua.ecs.enabled`: overrides `[ecs].enabled` for built-in ECS support.
- `tua.completion.sequenceRanking.enabled`: enables the experimental local
  contextual sequence ranker for completion ordering. It defaults to `false`
  and never adds non-compiler candidates.
- `tua.completion.sequenceRanking.timeoutMs`: maximum sequence-ranking budget
  in milliseconds. A timeout keeps the pre-sequence completion order.
- `tua.completion.sequenceRanking.maxCandidates`: maximum compiler candidates
  sent to the sequence ranker.
- `tua.completion.multiToken.enabled`: enables the experimental multi-token
  completion lane. It defaults to `false`.
- `tua.completion.multiToken.advanced`: allows multi-token suggestions even when
  normal compiler completion has ordinary confidence.
- `tua.completion.multiToken.allowModelIntegration`: explicit opt-in policy
  gate for local Ollama inline completions. It defaults to `false`.
- `tua.completion.multiToken.maxSuggestions`: maximum validated multi-token
  suggestions appended to completion results.
- `tua.completion.inline.enabled`: enables experimental deterministic inline
  ghost text. It defaults to `false`. Independently of this setting, the
  extension sets `editor.suggest.preview` to `true` for Tua files, so a
  selected menu item is previewed and can be extended; override it in a
  `"[tua]"` settings block. Files larger than about 6.8 KB of Tua or
  31 KB of Lua receive no suggestions, because validation could not fit the
  request budget.
- `tua.completion.inline.sources.semantic`: enables unique source-only
  statement snippets for deterministic inline completion. It defaults to
  `true`, but has no effect while the parent feature is disabled.
- `tua.completion.inline.sources.currentFile`: enables conservative
  single-line recall from repeated lines in the active document. It defaults
  to `true`, but has no effect while the parent feature is disabled.
- `tua.completion.inline.sources.statistical`: enables the experimental,
  Tua-only project statistical fallback after semantic and current-file
  sources abstain. It defaults to `false`. The predictor uses matching cached
  scope facts when available and otherwise treats bare identifiers as bound
  slots; it requires support from at least two distinct project files at the
  deciding context order, stays within the immutable in-memory corpus and
  request budget, and is not quality-approved or enabled by default.
- `tua.completion.ollama.endpoint`: machine-scoped loopback endpoint; defaults
  to `http://127.0.0.1:11434`.
- `tua.completion.ollama.model`: machine-scoped model name; defaults to
  `qwen2.5-coder:1.5b-base`.
- `tua.completion.ollama.timeoutMs`: generation timeout; defaults to `5000`.
- `tua.completion.ollama.keepAlive`: Ollama residency hint; defaults to `10m`.
- `tua.completion.ollama.contextTokens`: requested Ollama context window;
  defaults to `4096`.
- `tua.completion.ollama.maxTokens`: user generation ceiling; defaults to
  `256`. Tua uses at most 64 tokens for local expressions and 512 for function
  bodies.
- `tua.ignoredPaths`: excludes matching paths from indexing and diagnostics.
- `tua.requirePathSeparator`: controls suggested require paths, either `.` or
  `/`. Resolved static Luau requirements use the same separator in their
  canonical emitted Lua module names.
- `tua.preview.enabled`: enables explicit experimental editor previews such as
  `Tua: Preview Sprite Animations` and `Tua: Preview State Machine`. Preview
  metadata comes from the local Tua language server through `tua/inspect`; no
  project source or asset metadata is sent off-device. It does not execute
  state-machine code or enable proposed VS Code APIs,
  source-definition/multi-document-highlight/auto-insert behavior, or the
  external API or MCP processes.

Run **Tua: Toggle Experimental Completions** to switch both
`tua.completion.sequenceRanking.enabled` and
`tua.completion.multiToken.enabled` for the current workspace. If either
feature is off, the command enables both; if both are on, it disables both.
Advanced multi-token and model-integration policy settings are not changed.
Use **Tua: Toggle Deterministic Inline Completions** to switch only
`tua.completion.inline.enabled` for the current workspace. The command leaves
the semantic, current-file, and statistical source choices and Ollama policy
unchanged.
Use **Tua: Toggle Local Ollama Completions** for the separate model-integration
gate and consent flow.
