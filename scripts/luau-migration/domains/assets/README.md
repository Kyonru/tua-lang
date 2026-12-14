# Retained asset project qualification

Actual asset and GLSL loaders are recognized by checked upstream function
identity. The source preflight only proposes lexical root candidates; their
reverse import closure supplies disconnected candidates and imported loader
aliases. A single retained Frontend checks at most 64 dirty candidate modules
per explicit asset inventory/idle shader request (plus ordinary dependencies),
releasing the host project lock between chunks. Warm queries check no clean
modules. Native source facts—not field spellings or guessed raw strings—join
the captured asset index. Grouped/cast literal paths and Sprite image ownership
retain original spans; erased typeof calls and shadow functions do not emit
runtime references. No user code is executed.

Coverage is truthful: independently projected LuaCATS and Dialogue bodies,
syntax-incomplete sources and dynamic paths cannot establish a complete unused
assertion. Raw compatible Lua is checked by the same pinned parser and upstream
Frontend. Actual checked references remain available with partial coverage;
no whole-project second language analyzer is used. The project-wide file rename
adapter returns only confined, actual source edits; it never applies them.
Literal encoding preserves the existing quote/long-bracket style when safe.
Idle shader validation visits only dirty disconnected candidates and submits
actual file/inline loader references to the existing stock LÖVE worker, with
revision/generation cancellation and stale-result discard.

## Reproduction

```sh
python3 scripts/luau-migration/domains/assets/verify_project_native.py --help
python3 scripts/luau-migration/domains/assets/verify_project_cli.py \
  --tua target/release/tua \
  --out internal/luau-migration-evidence/m5/asset-project-transport
python3 scripts/luau-migration/domains/assets/verify_idle_shader_cli.py \
  --tua target/release/tua --love /Applications/love.app/Contents/MacOS/love \
  --out internal/luau-migration-evidence/m5/asset-idle-stock
```

Actual integrated native adapter report SHA-256
`39f769c9a66fd20bb1765d443011b5d0b2c023bd611663f0f89d1b7d537a8b82`
(including 80 disconnected candidate modules in bounded 64+16 chunks and
warm zero checked modules). Actual integrated release CLI/LSP/API/MCP
inventory/asset rename/overlay report
`e11ac5a2e1980216fa092bf425b21df413be3bf8352fe5d1ebe6cd4c159326db`.
Actual local stock LÖVE idle disconnected shader diagnostic/overlay recovery
report
`12d04629936156c092b61cf5fe8e4136173eb0d71499384da68ae1f2864727ea`.
The host test compiles a generated inert shader validator, never the project.
Installed editor rendering and visible responsiveness remain separate gates.
