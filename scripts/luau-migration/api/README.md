# M4 adopted-project stdio API/MCP slice

This qualification uses the actual feature-enabled release CLI, with the same
Core retained upstream Luau session, project classifier/resolver and generated
definitions as CLI/LSP. It does not run a legacy AnalysisSnapshot, execute
project source, call a model, open a socket or write project files from API
requests. The harness itself writes only its own inert test fixtures.

## Reproduce

```sh
python3 scripts/luau-migration/api/verify_adopted.py \
  --tua /absolute/path/to/feature/tua \
  --out internal/luau-migration-evidence/m4/api-new
```

The script runs real persistent newline-delimited stdio API and MCP
processes, separately, against an explicit adopted project containing both
typed suffixes, a host Lua file, a nonexecuting control and an unsaved
dependency. It saves request/response logs, artifact hash and report in
the ignored evidence directory. POSIX pipe readiness provides a bounded
per-request timeout in this local harness; Windows process/transport
qualification remains at the release gate.

## Observed local result

Native-enabled release CLI
`internal/luau-migration-evidence/m3/project-build-final/tua-luau-build`,
SHA-256 `625a19a2cf99079a2d6da6c895d1677e39042cb79a287409c5e387143aab2dc5`,
passed 68 API and 9 MCP requests. Evidence at
`internal/luau-migration-evidence/m4/api-01`:

- Report SHA-256:
  `d0f078c52bc30ab6f267548c24960e95a31a88feb9991ebcff0435f797ae71ff`.
- API log SHA-256:
  `f86c4e4fcffd3206092f45debf1efd30c5b44b19aa36a631e02320d51683692e`.
- MCP log SHA-256:
  `e9ef2a7b2a64197afaa3ba662a96c8c0ac0a439d703ed36669b51ce6fc624dbe`.

The actual hover type followed disk number -> unsaved string -> string after
disk edit and explicit refresh (overlay still wins) -> captured disk boolean
when cleared -> boolean through another disk mutation/absent-overlay clear
-> number after explicit refresh. Revisions advanced only with the retained
session's captured inputs; queries did not silently rescan disk. Real
upstream recovery completion returned the edited dependency's typed fields
for an incomplete `dep.` expression. An unsaved new .luau document's
diagnostic appeared, and vanished when its overlay was removed. A
`.luaurc` nocheck overlay affected diagnostics; invalid config reported
a config error and refused semantic queries; clear restored the captured
config.

The source-context capability denied preview and model-context before
negotiation; after opt-in, the actual shared typed and separate host Lua
formatter returned in-memory previews without touching saved files.
Unsupported legacy/model/domain methods returned explicit errors, not
legacy facts or empty approximate results. Invalid paths, non-string
optional path, over-limit/invalid positions and overlays, a symlink overlay,
and a language marker switch during refresh were rejected. An authored
runtime error was never invoked and a user-defined type function was
rejected before semantic evaluation. MCP advertised six actually supported
tools, returned upstream typed hover/completion/diagnostics, honored explicit
source-preview invocation and rejected an unsupported tool and an escaping
path.

## Remaining qualification

This is the first adopted M4 route, not full API parity. The existing
legacy tool set remains distinct. The adopted advertised availability and
`coverage: "upstream-typed"` diagnostic indicator deliberately do not claim
migration of file-level symbols/bindings, project reference/export graph,
asset/game queries, language-contract/FIM context/validation, or code
actions; those use no legacy fallback. Shared incremental emission-only
target diagnostics (including project runtime-helper/global-write proof)
must be connected to API/LSP from Core before full diagnostic parity is
claimed. Native position results expose only actual types; any binding
location must be backed by an authored local/import occurrence, not a
synthetic/global definition position.

The remaining M4/M5/M6 gates include broader legacy transport regression
coverage, all domain APIs and the adopted model contract, source identity/
overlay parity, actual editor-host behavior, and trusted release/package
checks. See [external API bridge](../../../docs/tooling/external-api-bridge.md).
