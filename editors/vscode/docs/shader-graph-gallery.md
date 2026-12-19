# Shader Graph documentation gallery

The editor screenshots show the actual VS Code Shader Graph custom editor
on the feature tour's wave, controls and stage-link shaders. Full graph views
include the canvas and scene preview. Close-ups show the node palette,
individual node cards and examples, an unconnected draft, graph search, the
typed connection picker, shader presets, Controls and cross-stage edit review. The linked stage screenshot shows the
applied vertex-to-pixel wire. Close-ups are cropped directly from the rendered
editor at its native resolution.

The seven effect PNGs are
384 × 384 captures of the feature tour's existing GLSL with its player
texture, drawn by stock LÖVE at 1.5 seconds. The wave, billboard and
color-layer effects preserve their shader alpha in the PNG. The renderer
writes the shader's RGBA directly, so the transparent outputs can be shown
over either docs theme.

## Regenerate

Install the extension dependencies and stage the current compiler first.

```bash
make extension-deps extension-server
make shader-docs-capture
make shader-docs-capture-check
make docs-build
```

The capture needs a graphical VS Code and LÖVE installation. Set
`VSCODE_EXECUTABLE_PATH` for a custom VS Code executable,
`TUA_LOVE_BIN` for the LÖVE executable, or `TUA_REAL_SERVER_PATH`
for an already built compiler. Set `TUA_SHADER_DOCS_OUTPUT` to capture
into a separate output directory for review.

The command creates a temporary project and VS Code profile, renders the
shader effects, and captures the actual graph. It checks that the preview
uses the project sprite, verifies the stage edit review and new varying
connection, and checks that transparent effects retain both visible and
transparent pixels. Only a completed capture replaces the gallery.

The headless check runs in `make ci-check`. It validates PNG dimensions and matches the image hashes
against `capture.json`, which also records the compiler, extension, LÖVE
version and bundle hash. Review the resulting images for readable controls,
populated graph nodes, and complete previews before committing them.
