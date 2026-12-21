---
icon: lucide/list
---

# Complete configuration schema

Look up each configuration path, value type, default and corresponding VS Code override.

[← Configuration overview](../configuration.md)

## Schema Reference {#schema-reference}

This compact reference is generated from the same metadata used for config-key
validation and editor-setting drift checks. The detailed sections below explain
the behavior and tradeoffs of each option.

<!-- tua-config-schema:start -->
| TOML path | Type | Default | VS Code override |
| --- | --- | --- | --- |
| `language` | string | `"luau"` | - |
| `source` | string | `"src"` | - |
| `out` | string | `"build"` | - |
| `main` | string | `"main.tua"` | - |
| `target` | string | `"love11-luajit"` | - |
| `extension` | string | `"tua"` | - |
| `emit_maps` | boolean | `true` | - |
| `test.source` | string | `""` | - |
| `test.exclude_specs` | boolean | `true` | - |
| `type_libraries` | array | `[]` | - |
| `asset_pipelines` | array | `[]` | - |
| `package_pipelines` | array | `[]` | - |
| `emit.annotation_mode` | string | `"off"` | - |
| `dialogue.directory` | string | `"dialogue"` | - |
| `dialogue.characters` | string | `""` | - |
| `dialogue.character_alias` | string | `"Cast"` | - |
| `dialogue.context` | string | `""` | - |
| `dialogue.actions` | string | `""` | - |
| `dialogue.events` | string | `""` | - |
| `dialogue.rich_text` | boolean | `true` | - |
| `dialogue.font` | string | `""` | - |
| `dialogue.document_fonts` | string-map | `{}` | - |
| `dialogue.character_fonts` | string-map | `{}` | - |
| `dialogue.style_fonts` | string-map | `{}` | - |
| `dialogue.preview_view` | string | `"flow"` | - |
| `dialogue.export_directory` | string | `"dialogue-exports"` | - |
| `i18n.enabled` | boolean | `false` | - |
| `i18n.default_locale` | string | `"en"` | - |
| `i18n.fallback_locale` | string | `"en"` | - |
| `i18n.catalogs` | array | `[]` | - |
| `i18n.catalogs.locale` | string | `"en"` | - |
| `i18n.catalogs.path` | string | `"locales/en.lua"` | - |
| `format.indent_style` | string | `"spaces"` | `tua.format.indentStyle` |
| `format.indent_width` | integer | `2` | `tua.format.indentWidth` |
| `format.line_width` | integer | `100` | `tua.format.lineWidth` |
| `format.quote_style` | string | `"auto-double"` | `tua.format.quoteStyle` |
| `format.line_ending` | string | `"lf"` | `tua.format.lineEnding` |
| `format.final_newline` | boolean | `true` | `tua.format.finalNewline` |
| `jit.enabled` | boolean | `false` | `tua.jit.enabled` |
| `jit.variable_type_drift` | boolean | `true` | - |
| `jit.table_shape_drift` | boolean | `true` | - |
| `jit.hot_loop_hints` | boolean | `true` | - |
| `scene3d.enabled` | boolean | `false` | - |
| `ecs.enabled` | boolean | `true` | `tua.ecs.enabled` |
| `ecs.backend` | string | `"tua"` | - |
| `shaders.validate` | string | `"auto"` | - |
| `shaders.targets` | string-array | `["desktop"]` | - |
| `shaders.warn_unsent` | boolean | `false` | - |
| `diagnostics.rules` | boolean | `true` | `tua.diagnostics.rules` |
| `diagnostics.duplicate_keys` | boolean | `false` | `tua.diagnostics.duplicateKeys` |
| `diagnostics.missing_requires` | boolean | `true` | `tua.diagnostics.missingRequires` |
| `diagnostics.self_assignments` | boolean | `false` | `tua.diagnostics.selfAssignments` |
| `diagnostics.doc_annotations` | boolean | `false` | `tua.diagnostics.docAnnotations` |
| `diagnostics.undefined_variables` | boolean | `false` | `tua.diagnostics.undefinedVariables` |
| `diagnostics.unused_locals` | boolean | `false` | `tua.diagnostics.unusedLocals` |
| `diagnostics.unused_parameters` | boolean | `false` | `tua.diagnostics.unusedParameters` |
| `diagnostics.use_before_definition` | boolean | `false` | `tua.diagnostics.useBeforeDefinition` |
| `diagnostics.duplicate_parameters` | boolean | `false` | `tua.diagnostics.duplicateParameters` |
| `diagnostics.bad_requires` | boolean | `false` | `tua.diagnostics.badRequires` |
| `diagnostics.impossible_boolean_expressions` | boolean | `false` | `tua.diagnostics.impossibleBooleanExpressions` |
| `diagnostics.duplicate_if_conditions` | boolean | `false` | `tua.diagnostics.duplicateIfConditions` |
| `diagnostics.duplicate_binary_operands` | boolean | `false` | `tua.diagnostics.duplicateBinaryOperands` |
| `diagnostics.float_equality` | boolean | `false` | `tua.diagnostics.floatEquality` |
| `diagnostics.const_assignments` | boolean | `false` | `tua.diagnostics.constAssignments` |
| `diagnostics.assignment_arity` | boolean | `false` | `tua.diagnostics.assignmentArity` |
| `diagnostics.local_declaration_arity` | boolean | `false` | `tua.diagnostics.localDeclarationArity` |
| `diagnostics.unused_assignments` | boolean | `false` | `tua.diagnostics.unusedAssignments` |
| `diagnostics.binary_operator_type_mismatches` | boolean | `false` | `tua.diagnostics.binaryOperatorTypeMismatches` |
| `diagnostics.uncalled_local_functions` | boolean | `false` | `tua.diagnostics.uncalledLocalFunctions` |
| `diagnostics.max_cyclomatic_complexity` | integer | `0` | `tua.diagnostics.maxCyclomaticComplexity` |
| `diagnostics.divide_by_zero` | boolean | `false` | `tua.diagnostics.divideByZero` |
| `diagnostics.almost_swapped` | boolean | `false` | `tua.diagnostics.almostSwapped` |
| `diagnostics.mixed_tables` | boolean | `false` | `tua.diagnostics.mixedTables` |
| `diagnostics.unknown_record_fields` | boolean | `false` | `tua.diagnostics.unknownRecordFields` |
| `diagnostics.love_callback_order` | boolean | `true` | `tua.diagnostics.loveCallbackOrder` |
| `diagnostics.inline_ignores` | boolean | `true` | `tua.diagnostics.inlineIgnores` |
| `diagnostics.inline_ignore_scopes` | string-array | `["tua-ignore-line","tua-ignore-next-line","tua-ignore-file"]` | `tua.diagnostics.inlineIgnoreScopes` |
| `diagnostics.inline_ignore_max_per_file` | integer | `0` | `tua.diagnostics.inlineIgnoreMaxPerFile` |
| `diagnostics.globals` | string-array | `[]` | `tua.diagnostics.globals` |
| `diagnostics.severity` | severity-map | `{}` | - |
<!-- tua-config-schema:end -->
