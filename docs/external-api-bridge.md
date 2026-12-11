---
icon: lucide/unplug
---

# External API And MCP

Tua exposes its compiler analysis to trusted local tools without giving those
tools write access to the workspace. Both servers are explicitly started,
stdio-only processes and reuse one `AnalysisHost` for the session.

## JSON-RPC API

Start the newline-delimited JSON-RPC API in a Tua project:

```bash
tua api --stdio
tua api --stdio --workspace /path/to/project
```

Each request and response occupies one UTF-8 JSON line. Stdout is reserved for
protocol messages; diagnostics about loading the process are written to stderr.
The first request must negotiate protocol version `1`:

```json
{"jsonrpc":"2.0","id":1,"method":"tua.api/initialize","params":{"capabilities":{"sourceContext":true}}}
```

`capabilities.sourceContext` must be `true` before Tua returns model-ready
prefix or suffix excerpts. It also gates formatting and code-action previews
that may contain source text.

The session supports:

| Method | Result |
| --- | --- |
| `tua.api/projectSummary` | Roots, config summary, files, overlays, revision, and the running CLI path |
| `tua.api/languageContract` | The same compact contract embedded in model prompts |
| `tua.api/refresh` | Explicit disk rescan; semantic requests never rescan implicitly |
| `tua.api/setOverlay`, `clearOverlay` | In-memory document content for unsaved files |
| `tua.api/diagnostics` | Compiler diagnostics |
| `tua.api/semanticFacts` | Symbols and typed bindings |
| `tua.api/moduleGraph` | Static require edges and exports |
| `tua.api/references` | Project references at a zero-based position |
| `tua.api/assetMetadata` | LOVE asset inventory and reference metadata |
| `tua.api/completionContext` | Bounded FIM prompt, suffix, revision, fingerprint, local/function scope, and candidate limits |
| `tua.api/validateCompletion` | Normalized candidate or stable rejection reason |
| `tua.api/formatPreview` | Formatted text preview; never applied |
| `tua.api/codeActions` | Compiler-proven edit previews; never applied |

Send `tua.api/shutdown` to end the session. Paths may be workspace-relative or
absolute but cannot escape the selected workspace.

### Opt-in standard Luau projects during migration

For a project explicitly selecting `language = "luau"`, a native-enabled
migration build uses the retained upstream Luau analysis session, not the
legacy Tua semantic snapshot. The initialize response adds
`capabilities.language = "luau"` and `capabilities.supportedMethods`.
The current adopted slice supports project summary, explicit refresh, overlays,
strict upstream typed-source diagnostics, format preview and these position
queries:

| Method | Result |
| --- | --- |
| `tua.api/hover` | Actual upstream type at `path` and `position`; binding range only when backed by a resolved authored identity |
| `tua.api/completion` | Actual upstream completion labels and available types at `path` and `position`, including recovery of incomplete expressions |

API positions use zero-based lines and Unicode-scalar columns (not LSP UTF-16
columns). These semantic queries do not return source excerpts. Format preview
still requires `sourceContext`, and uses the same adopted formatter as the CLI
and editor.

During the staged migration, `diagnostics` declares
`coverage: "upstream-typed"`: the upstream checker and resolved project
inputs are authoritative, while the final emission-only target and remaining
game-domain diagnostics are still qualified through the build/check and domain
migration gates. Unmigrated methods, including legacy language-contract and
model-completion context, symbols, module graph, references and domain queries,
return an explicit `-32011` error rather than a legacy or fabricated result.
Source-bearing unavailable methods still enforce their capability first.
This temporary availability list is not the final cutover contract.

Adopted source and `.luaurc` overlays stay in memory. A clear restores
the last captured disk version, not an implicit new disk read. Explicit
`refresh` captures new disk sources/configuration and reapplies the overlays;
restart the session after changing the project's language marker.

## MCP

Start the MCP adapter over the same internal session:

```bash
tua mcp --stdio
tua mcp --stdio --workspace /path/to/project
```

The adapter pins stable MCP protocol `2025-11-25` and implements
`initialize`, `tools/list`, and `tools/call`. Its tools are:

```text
tua_project_summary       tua_language_contract
tua_refresh               tua_diagnostics
tua_semantic_facts        tua_module_graph
tua_references            tua_asset_metadata
tua_completion_context    tua_validate_completion
tua_format_preview        tua_code_actions
```

Tool results contain compact text plus `structuredContent`. The MCP process
does not call a model, execute project Lua, open a socket, authenticate remote
clients, or apply edits.

In the opt-in Luau migration slice, `tools/list` reports only the migrated
tools: project summary, refresh, diagnostics, format preview, `tua_hover`
and `tua_completion`. A direct call to an unmigrated tool returns an error;
it does not expose legacy analysis for adopted source. Source-bearing
MCP tools remain explicit tool calls.

### Agents using the VS Code extension

The extension advertises its bundled MCP server to supported VS Code agents
when a trusted local project is open. Each workspace folder gets its own
read-only analysis session. This registration does not connect external
terminal agents.

VS Code agents also get editor tools to build the active Tua project, run a
LÖVE game, start LÖVE debugging, and inspect recent Tua run output. At a
breakpoint, the debug-context tool can return a bounded stack and local
variables from the active Tua debug session.

Build, run, and debug use the
same editor actions as the Command Palette; their tool calls report when a
task starts, and the context tool reports its later status.

Debugging needs
LÖVE and the optional Lua debugger extension. These editor tools require a
trusted local workspace and are available only while the VS Code extension
is running. They are separate from the read-only MCP server.

For terminal agents, run **Tua: Set Up Agent Tools** from the Command Palette. It
lets you select a client, copies the bundled CLI to a stable path in extension
storage, and verifies an MCP project-summary call. It registers Tua through
the selected agent's CLI when available and verifies the saved command and
workspace arguments. Existing entries with the same name are preserved.

If automatic registration is unavailable, the command copies a client-specific
snippet to the clipboard for you to merge into existing settings.
Supported VS Code agents discover Tua through the extension's MCP provider.

The action shows the stable CLI path for terminal `check`, `build`, `test`, and
`dev` use; it does not change the shell's `PATH`. Start a new agent session
after setup, and run the command again after an extension update to
refresh the copied CLI. The agent must launch the CLI on the same host where
the extension installed it.

Agents can also configure Tua's MCP server manually using the
`tua mcp --stdio --workspace /path/to/project` command shown above. The project
summary returns `cliPath`, so a connected agent can discover the executable
for build, test, and launch commands. Live VS Code debug sessions are available
through the editor agent's debug-context tool.

## Privacy And Trust

- The API and MCP servers read only configured source roots and type libraries,
  honor ignored paths, and never start from `tua lsp`.
- Adopted API loading rejects source/output roots escaping the selected
  workspace and symlinks below admitted roots. Explicitly configured external
  type libraries can contribute semantic inputs, but direct document queries
  and source excerpts remain confined to the selected workspace.
- There is no HTTP, TCP, pipe, cloud, telemetry, or workspace-writing mode.
- Source excerpts require an explicit API capability. MCP source-returning
  tools are explicit tool calls by the parent client.
- Overlays exist only in memory. `refresh` reloads disk and reapplies them.
- Dynamic Lua behavior is never executed or guessed; unresolved facts remain
  dynamic or `any`.
- Protocol request and response lines are bounded to 8 MiB; a response that
  exceeds the bound returns an explicit error, not a truncated success.

The machine-readable language contract is also available as
[`llms.txt`](llms.txt).
