---
icon: lucide/workflow
---

# Tua Shader Graph with two-way GLSL editing

**Status — Proposed.**

## Summary

Ship **Shader Graph** in the existing Tua VS Code extension. The graph and
text editor share one editable `.glsl` file. Editing `sin(phase) * 0.01` to
`sin(phase) * 0.02` updates the multiplier in the graph. Reconnecting that
multiplier updates the corresponding GLSL expression. Both directions work
before saving and share VS Code’s undo history.

The first release covers full LÖVE shader bodies, including helper functions,
vertex and pixel stages, control flow, and macros. Users can edit macro
definitions and explicitly inline a single invocation. Feather Studio is the
interaction reference. Tua adds the reverse path from edited GLSL back to the
graph. The reference files in Feather are
`apps/studio/e2e/shader-export.spec.ts` and
`apps/studio/src/tools/shader-graph/codegen.ts`.

## Editor and project integration

- Register **Shader Graph** as an optional `CustomTextEditorProvider` for
  `.glsl`. Keep normal text editing as the default. Users can reopen a shader
  as a graph or open both views side by side. Each graph action submits one
  `WorkspaceEdit` to the shared document. Document-change events drive the
  refresh in every open view.
  [VS Code Custom Editor API](https://code.visualstudio.com/api/extension-guides/custom-editors)
- Add **Open Shader Graph** to statically resolved shader references in `.tua`
  and `.luau`. Reuse Tua’s existing shader asset resolution so the command
  opens the same file that supplies uniform completion and diagnostics. A
  shader that Tua cannot resolve still opens directly from the editor when the
  user selects the file. [Tua shader uniform editing](../../tooling/lsp/shaders.md#shader-uniform-editing)
- Use `.tuashader` only for optional shared layout metadata, stored at
  `shader-graphs/<source-relative-path>.tuashader`. Store the schema version,
  positions, and collapsed groups. Keep personal zoom and pan in VS Code
  workspace state. Missing or invalid metadata falls back to automatic
  layout. Exclude the metadata from game output, including when
  `source = "."`. A layout-only edit leaves the GLSL bytes untouched.
- Make the saved `.glsl` the runtime artifact. `tua build`, watch, package, and
  `ShaderScan` continue consuming it through their existing paths. A project
  cloned without layout files can build and open shaders in the graph
  immediately. [Tua shader assets and hot reload](../../tooling/shaders.md)

## Source model and editing rules

- Build a concrete syntax tree (CST) backed shader model in `tua-core` using
  `tree-sitter-glsl-spec`. Keep original source bytes authoritative and
  retain source ranges for nodes, connections, and directives. Cover
  declarations, calls, assignments, expressions, branches, loops, `switch`,
  and early exits. Show expression dependencies as wires and statement
  execution as ordered blocks. Use LÖVE validation as the authority for
  compilation and types.
  [GLSL grammar](https://docs.rs/crate/tree-sitter-glsl-spec/1.0.0) ·
  [Tree-sitter incremental parsing](https://tree-sitter.github.io/tree-sitter/using-parsers/3-advanced-parsing.html) ·
  [Tua architecture](../../project/architecture.md)
- Project complete shader bodies into the graph. Preserve constructs without
  a safe structured edit as source-backed code blocks that can be opened and
  edited in place. A graph action patches the smallest verified span. It
  preserves surrounding bytes, including comments and inactive preprocessor
  branches. Reconnecting a wire must preserve scope and execution order.
  When Tua cannot establish that, show the relevant source range for a text
  edit.
- Add `tua/shaderGraph` for versioned graph snapshots and `tua/shaderGraphEdit`
  for proposed text edits. Return node IDs, source ranges, available actions,
  and diagnostics. Require the current document version on each action, and
  check it again before applying the edit. During incomplete typing, display
  recoverable regions and disable structural edits in uncertain regions.
  Discard late results. Reconcile layout through scoped declaration identity
  and syntax matching, and auto-layout nodes when matches are ambiguous.
  [Existing shader buffer synchronization](https://github.com/Kyonru/tua-lang/blob/main/editors/vscode/src/shader-documents.js) ·
  [Existing stale shader result handling](https://github.com/Kyonru/tua-lang/blob/main/crates/tua-lsp/src/server/shaders.rs)

## Macro editing and specialization

- Show macro definitions, invocation arguments, includes, and conditional
  branches as authored. Keep inactive branches visible and editable.
  Expanded code can link to its definition and call site, with cross-file
  changes opened in the owning source document.
  [Khronos GLSL specifications](https://registry.khronos.org/OpenGL/index_gl.php)
- **Inline Macro Here** previews a patch replacing one invocation. Use a
  GLSL preprocessor with Tua’s existing LÖVE stage headers, configured targets,
  and resolved includes. Offer the action only when Tua can establish the
  expansion for every reachable configuration and verify that the proposed
  replacement produces equivalent preprocessed tokens. An unresolved
  definition, target-dependent expansion, or context-sensitive built-in that
  changes the result disables the action and shows the reason. Apply the
  replacement as one undoable edit. The newly inlined code can then be
  specialized in text or graph.
  [GLSL preprocessor library](https://docs.rs/glsl-lang-pp/latest/glsl_lang_pp/) ·
  [Tua shader compilation diagnostics](../../tooling/lsp/shaders.md#shader-compilation-diagnostics)

## Implementation sequence and release checks

1. **Prove the round trip on the existing wave shader.** Test unchanged bytes
   on open, graph-to-text and text-to-graph edits, comments, multiple editor
   splits, unsaved edits, and undo and redo. Verify that stale requests and
   malformed text leave user edits intact.
   [Wave shader fixture](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/assets/wave.glsl)
2. **Add full-body and macro fixtures.** Cover vertex and pixel code, scoped
   variables, loops, early exits, helper functions, nested directives,
   inactive branches, and includes. Test both successful macro inlining and
   refusal when expansions differ across configured profiles. Compile the
   edited shaders through Tua’s existing validators.
3. **Verify the project workflow in a real VS Code host.** Open a graph from
   a Luau shader reference, navigate between a node and its source, edit in
   both directions, see validator errors at the corresponding node, and run
   the result in stock LÖVE. Verify that layout-only changes leave the GLSL
   and package contents identical. Test keyboard graph navigation and
   confirmation before applying a macro expansion.

All three milestones are part of the first release. Feather import, live
material preview, and live game controls are follow-ups.

The [authoring plan](authoring.md) builds on these checks and
tracks the Feather Studio inventory, starting with palette-to-canvas placement.
