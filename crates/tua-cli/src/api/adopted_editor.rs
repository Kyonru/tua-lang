//! Read-only editor operations over the same owned upstream facts as LSP.
use std::path::Path;

use serde_json::{json, Value};
use tua_core::analysis::luau_spike::{
    adopted_editor_code_actions, LuauEditorOperation, LuauQuery, LuauQueryDetails, LuauStatus,
};
use tua_core::{AnalysisHost, AssistKind, ProjectWorkspace, SourcePosition, SourceSpan};

use super::super::{assist_json, ApiError};
use super::AdoptedInputs;

impl AdoptedInputs {
    pub(in crate::api) fn code_actions(
        &self,
        workspace: &ProjectWorkspace,
        host: &AnalysisHost,
        path: &Path,
        selection: SourceSpan,
    ) -> Result<Value, ApiError> {
        if workspace.source_classification(path) == tua_core::ProjectSourceKind::Dialogue {
            let source = host
                .source_text(path)
                .ok_or_else(|| ApiError::invalid_params("path is not indexed"))?;
            let actions = tua_core::dialogue_asset::editor::selection_actions(
                path,
                source,
                tua_core::AssistRange {
                    start: selection.start,
                    end: selection.end,
                },
            )
            .unwrap_or_default();
            return Ok(
                json!({"analysisRevision":host.revision(),"actions":actions.into_iter().map(assist_json).collect::<Vec<_>>(),"applied":false}),
            );
        }
        if !workspace.source_classification(path).is_typed() {
            return Err(ApiError::not_migrated("code actions for this source kind"));
        }
        let source = host
            .source_text(path)
            .ok_or_else(|| ApiError::invalid_params("path is not indexed"))?;
        let analysis = self.analyze(
            host,
            workspace,
            path,
            &[LuauQuery {
                id: "actions".into(),
                position: SourcePosition { line: 1, column: 1 },
                complete: false,
                operation: Some(LuauEditorOperation::CodeActions),
                options: None,
            }],
            true,
        )?;
        if analysis.analysis.status != LuauStatus::Checked {
            return Err(ApiError::internal(format!(
                "Native code actions are unqualified: {:?}",
                analysis.analysis.status
            )));
        }
        let Some(LuauQueryDetails::CodeActions {
            actions, omission, ..
        }) = analysis
            .analysis
            .queries
            .first()
            .and_then(|query| query.details.as_ref())
        else {
            return Err(ApiError::internal("missing native code action result"));
        };
        if let Some(reason) = omission {
            return Err(ApiError::internal(reason.clone()));
        }
        let diagnostics = host.luau_project_diagnostics(&analysis, workspace);
        let mut actions = adopted_editor_code_actions(
            actions,
            path,
            source,
            selection,
            &[
                AssistKind::QuickFix,
                AssistKind::SourceOrganizeImports,
                AssistKind::SourceRemoveUnusedImports,
                AssistKind::SourceFixAll,
            ],
            &diagnostics,
        );
        actions.extend(host.luau_i18n_quick_fixes(&analysis, workspace, selection));
        let definitions = self
            .definitions
            .as_ref()
            .map_err(|error| ApiError::internal(error.clone()))?;
        let config = self
            .effective
            .as_ref()
            .ok_or_else(|| ApiError::internal("Missing effective type import config"))?;
        actions.extend(
            host.luau_type_import_actions(
                workspace,
                &analysis,
                selection,
                &diagnostics,
                definitions,
                config,
                None,
            )
            .map_err(|error| ApiError::internal(error.to_string()))?,
        );
        Ok(json!({
            "analysisRevision": analysis.analysis.revision(),
            "actions": actions.into_iter().map(assist_json).collect::<Vec<_>>(),
            "applied": false
        }))
    }
}

impl AdoptedInputs {
    fn model_facts(
        &self,
        workspace: &ProjectWorkspace,
        host: &AnalysisHost,
        path: &Path,
    ) -> Result<tua_core::analysis::luau_project::LuauProjectAnalysis, ApiError> {
        self.analyze(
            host,
            workspace,
            path,
            &[LuauQuery {
                id: "model-facts".into(),
                position: SourcePosition { line: 1, column: 1 },
                complete: false,
                operation: Some(LuauEditorOperation::ModelFacts),
                options: None,
            }],
            true,
        )
    }

    pub(in crate::api) fn semantic_facts(
        &self,
        workspace: &ProjectWorkspace,
        host: &AnalysisHost,
        path: &Path,
    ) -> Result<Value, ApiError> {
        let source = host
            .source_text(path)
            .ok_or_else(|| ApiError::invalid_params("path is not indexed"))?;
        let analysis = self.model_facts(workspace, host, path)?;
        if analysis.analysis.status != LuauStatus::Checked {
            return Err(ApiError::internal("Native model facts are unqualified"));
        }
        let Some(LuauQueryDetails::ModelFacts {
            bindings,
            symbols,
            authored_bindings,
            ..
        }) = analysis
            .analysis
            .queries
            .first()
            .and_then(|query| query.details.as_ref())
        else {
            return Err(ApiError::internal("missing native model fact result"));
        };
        let bindings = bindings.iter().map(|binding| {
            binding.span.to_source_span(source).map(|span| json!({
                "name": binding.name, "type": binding.ty, "range": super::super::span_json(span),
                "truncated": binding.truncated, "invalid": binding.invalid, "recursive": binding.recursive
            })).ok_or_else(|| ApiError::internal("model binding lacks an authored range"))
        }).collect::<Result<Vec<_>, _>>()?;
        let symbols = symbols
            .iter()
            .map(|symbol| symbol_json(symbol, source))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(json!({
            "analysisRevision": analysis.analysis.revision(),
            "path": super::super::display_path(path),
            "coverage": if *authored_bindings {"upstream-authored"} else {"upstream-interface"},
            "symbols": symbols, "bindings": bindings
        }))
    }

    pub(in crate::api) fn module_graph(
        &self,
        workspace: &ProjectWorkspace,
        host: &AnalysisHost,
    ) -> Result<Value, ApiError> {
        use tua_core::analysis::luau_project::LuauRequireOrigin;
        use tua_core::analysis::luau_spike::LuauRequireIssueKind;
        use tua_core::ProjectSourceKind;
        let mut modules = Vec::new();
        // Explicit graph requests may populate unseen modules in the same
        // retained Frontend. Cursor/edit requests never perform this walk.
        for path in host.file_paths() {
            if !path.starts_with(workspace.root())
                || !matches!(
                    workspace.source_classification(&path),
                    ProjectSourceKind::Typed
                        | ProjectSourceKind::Declaration
                        | ProjectSourceKind::Lua
                )
            {
                continue;
            }
            let Some(source) = host.source_text(&path) else {
                continue;
            };
            let analysis = self.model_facts(workspace, host, &path)?;
            let mut requires = Vec::new();
            for edge in analysis
                .requires
                .iter()
                .filter(|edge| edge.importer == path)
            {
                let Some(span) = edge.span.to_source_span(source) else {
                    continue;
                };
                let target = (edge.origin == LuauRequireOrigin::Authored
                    && edge.module.analysis_path.starts_with(workspace.root()))
                .then(|| super::super::display_path(&edge.module.analysis_path));
                requires.push(json!({
                    "module": edge.literal, "status": "resolved", "path": target,
                    "range": super::super::span_json(span), "typeOnly": edge.type_only,
                    "canonicalRuntimeKey": edge.module.canonical_runtime_key,
                    "origin": format!("{:?}", edge.origin)
                }));
            }
            for issue in analysis
                .analysis
                .unresolved_requires
                .iter()
                .filter(|issue| issue.importer == path)
            {
                let Some(span) = issue.span.to_source_span(source) else {
                    continue;
                };
                let status = match issue.kind {
                    LuauRequireIssueKind::Missing | LuauRequireIssueKind::UnavailableHostModule => {
                        "missing"
                    }
                    LuauRequireIssueKind::Ambiguous { .. }
                    | LuauRequireIssueKind::HostRuntimeKeyConflict { .. } => "duplicate",
                    LuauRequireIssueKind::InvalidSpecifier
                    | LuauRequireIssueKind::OutsideWorkspace => "invalid",
                };
                requires.push(
                    json!({"module": issue.literal, "status": status, "path": Value::Null,
                    "range": super::super::span_json(span)}),
                );
            }
            let (exports, type_exports, coverage) = match analysis
                .analysis
                .queries
                .first()
                .and_then(|query| query.details.as_ref())
            {
                Some(LuauQueryDetails::ModelFacts {
                    exports,
                    type_exports,
                    coverage,
                    ..
                }) => (json!(exports), json!(type_exports), json!(coverage)),
                _ => (json!([]), json!([]), json!("unqualified")),
            };
            modules.push(json!({
                "path": super::super::display_path(&path),
                "requires": requires, "exports": exports, "typeExports": type_exports, "coverage": coverage
            }));
        }
        Ok(json!({"analysisRevision": host.revision(), "modules": modules}))
    }

    pub(in crate::api) fn references(
        &self,
        workspace: &ProjectWorkspace,
        host: &AnalysisHost,
        path: &Path,
        position: SourcePosition,
        include_declaration: bool,
    ) -> Result<Value, ApiError> {
        use tua_core::analysis::luau_spike::{LuauBytePosition, LuauEditorOptions};
        let source = host
            .source_text(path)
            .ok_or_else(|| ApiError::invalid_params("path is not indexed"))?;
        if LuauBytePosition::from_source_position(source, position).is_none() {
            return Err(ApiError::invalid_params(
                "query position outside authored source",
            ));
        }
        if workspace.source_classification(path) == tua_core::ProjectSourceKind::Dialogue {
            return self.dialogue_references(
                workspace,
                host,
                path,
                source,
                position,
                include_declaration,
            );
        }
        let analysis = self.analyze(
            host,
            workspace,
            path,
            &[LuauQuery {
                id: "references".into(),
                position,
                complete: false,
                operation: Some(LuauEditorOperation::References),
                options: Some(LuauEditorOptions {
                    include_declaration: Some(include_declaration),
                    ..Default::default()
                }),
            }],
            true,
        )?;
        if analysis.analysis.status != LuauStatus::Checked {
            return Err(ApiError::internal("Native references are unqualified"));
        }
        if let Some(catalog) = analysis.i18n_catalog.as_ref() {
            let empty = Vec::new();
            let uses = analysis.analysis.i18n_uses.get(path).unwrap_or(&empty);
            if let Some((key, _)) = catalog.key_site(path, source, position, uses) {
                let all = self.analyze(
                    host,
                    workspace,
                    path,
                    &[LuauQuery {
                        id: "i18n-uses".into(),
                        position: SourcePosition { line: 1, column: 1 },
                        complete: false,
                        operation: Some(LuauEditorOperation::I18nUses),
                        options: None,
                    }],
                    true,
                )?;
                let references = host
                    .luau_i18n_references(&all, workspace, &key, include_declaration)
                    .ok_or_else(|| ApiError::internal("Localization references are unqualified"))?;
                return Ok(json!({"analysisRevision":all.analysis.revision(),
                    "references":references.into_iter().map(super::super::reference_json).collect::<Vec<_>>()}));
            }
        }
        if let Some(references) = analysis
            .analysis
            .signal_catalog
            .within(workspace.root())
            .references(path, position, include_declaration)
        {
            return Ok(json!({"analysisRevision": analysis.analysis.revision(),
                "references": references.into_iter().map(super::super::reference_json).collect::<Vec<_>>()}));
        }
        let Some(LuauQueryDetails::References {
            locations,
            omitted_targets,
            category,
        }) = analysis
            .analysis
            .queries
            .first()
            .and_then(|query| query.details.as_ref())
        else {
            return Err(ApiError::internal("missing native reference result"));
        };
        let mut references = Vec::new();
        let mut omissions = omitted_targets.len();
        for location in locations {
            if !location.module.starts_with(workspace.root()) {
                omissions += 1; // no source paths outside capability scope
                continue;
            }
            let Some(source) = host.source_text(&location.module) else {
                omissions += 1;
                continue;
            };
            let Some(span) = location.span.to_source_span(source) else {
                omissions += 1;
                continue;
            };
            let Some(category) = category else {
                omissions += 1;
                continue;
            };
            references.push(super::super::reference_json(tua_core::Reference {
                path: location.module.clone(),
                span,
                kind: category.to_core_kind(),
            }));
        }
        Ok(
            json!({"analysisRevision": analysis.analysis.revision(), "references": references,
            "omittedTargets": omissions}),
        )
    }
}

fn symbol_json(
    symbol: &tua_core::analysis::luau_spike::LuauDocumentSymbol,
    source: &str,
) -> Result<Value, ApiError> {
    let range = symbol
        .range
        .to_source_span(source)
        .ok_or_else(|| ApiError::internal("symbol lacks authored range"))?;
    let selection = symbol
        .selection_range
        .to_source_span(source)
        .ok_or_else(|| ApiError::internal("symbol lacks authored selection"))?;
    let children = symbol
        .children
        .iter()
        .map(|child| symbol_json(child, source))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(json!({
        "name": symbol.name, "kind": format!("{:?}", symbol.kind), "detail": Value::Null,
        "range": super::super::span_json(range), "selectionRange": super::super::span_json(selection),
        "children": children
    }))
}
