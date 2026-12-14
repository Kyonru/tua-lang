//! Read-only editor operations over the same owned upstream facts as LSP.
use std::path::Path;

use serde_json::{json, Value};
use tua_core::analysis::luau_spike::{
    adopted_editor_code_actions, adopted_local_annotation_actions, adopted_love_callback_action,
    LuauBytePosition, LuauEditorOperation, LuauEditorOptions, LuauQuery, LuauQueryDetails,
    LuauStatus,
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
        let role = workspace.source_classification(path);
        if role == tua_core::ProjectSourceKind::Dialogue {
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
        if !role.is_typed() && role != tua_core::ProjectSourceKind::Lua {
            return Err(ApiError::unsupported_source("Code actions"));
        }
        let source = host
            .source_text(path)
            .ok_or_else(|| ApiError::invalid_params("path is not indexed"))?;
        let range = (LuauBytePosition::from_source_position(source, selection.start).is_some()
            && LuauBytePosition::from_source_position(source, selection.end).is_some())
        .then_some(selection);
        let analysis = self.analyze(
            host,
            workspace,
            path,
            &[LuauQuery {
                id: "actions".into(),
                position: range.map_or(SourcePosition { line: 1, column: 1 }, |range| range.start),
                complete: false,
                operation: Some(LuauEditorOperation::CodeActions),
                options: range.map(|range| LuauEditorOptions {
                    range: Some(range),
                    ..Default::default()
                }),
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
            omission,
            pool_wraps,
            missing_love_callbacks,
            local_annotations,
            ..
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
            &analysis.analysis,
            path,
            source,
            selection,
            &[
                AssistKind::QuickFix,
                AssistKind::SourceOrganizeImports,
                AssistKind::SourceSortImports,
                AssistKind::SourceRemoveUnusedImports,
                AssistKind::SourceFixAll,
            ],
            &diagnostics,
            &workspace.config().diagnostics,
        );
        actions.extend(tua_core::analysis::luau_spike::adopted_pool_wrap_actions(
            pool_wraps, path, source, selection,
        ));
        actions.extend(adopted_love_callback_action(
            missing_love_callbacks,
            path,
            source,
            &[],
        ));
        actions.extend(host.luau_i18n_quick_fixes(&analysis, workspace, selection));
        actions.extend(
            host.luau_missing_require_actions(workspace, &analysis, selection, &diagnostics)
                .map_err(|error| ApiError::internal(error.to_string()))?,
        );
        if role.is_typed() {
            actions.extend(adopted_local_annotation_actions(
                local_annotations,
                path,
                source,
                selection,
            ));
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
        }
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
        use tua_core::analysis::luau_module_graph::LuauGraphResolution;
        if let Some(error) = self.diagnostics.first() {
            return Err(ApiError::invalid_params(error.message.clone()));
        }
        let definitions = self
            .definitions
            .as_ref()
            .map_err(|error| ApiError::internal(error.clone()))?;
        let config = self
            .effective
            .as_ref()
            .ok_or_else(|| ApiError::internal("missing captured Luau config"))?;
        let graph = host
            .luau_module_graph(
                workspace,
                host.file_paths()
                    .into_iter()
                    .filter(|path| path.starts_with(workspace.root())),
                definitions,
                config,
                None,
            )
            .map_err(|error| ApiError::internal(error.to_string()))?;
        let mut modules = Vec::new();
        let mut by_source = std::collections::BTreeMap::<_, Vec<_>>::new();
        for edge in &graph.edges {
            by_source.entry(&edge.source).or_default().push(edge);
        }
        for node in graph.nodes.values() {
            let requires = by_source
                .get(&node.path)
                .into_iter()
                .flatten()
                .map(|edge| {
                    let (status, target) = match &edge.resolution {
                        LuauGraphResolution::Resolved(path) => {
                            ("resolved", Some(super::super::display_path(path)))
                        }
                        LuauGraphResolution::External(_) => ("resolved", None),
                        LuauGraphResolution::Missing => ("missing", None),
                        LuauGraphResolution::Ambiguous(_) => ("duplicate", None),
                        LuauGraphResolution::Invalid(_) => ("invalid", None),
                    };
                    json!({"module": edge.literal, "status": status, "path": target,
                    "range": super::super::span_json(edge.span), "typeOnly": edge.type_only,
                    "canonicalRuntimeKey": edge.canonical_runtime_key,
                    "origin": edge.origin.map(|origin| format!("{origin:?}"))})
                })
                .collect::<Vec<_>>();
            let exports = node
                .exports
                .iter()
                .filter(|item| !item.fact.type_only)
                .map(|item| &item.fact.name)
                .collect::<Vec<_>>();
            let type_exports = node
                .exports
                .iter()
                .filter(|item| item.fact.type_only)
                .map(|item| &item.fact.name)
                .collect::<Vec<_>>();
            let details = node.exports.iter().map(|item| json!({
                "name": item.fact.name, "type": item.fact.ty, "typeOnly": item.fact.type_only,
                "path": item.fact.location.as_ref().map(|location| super::super::display_path(&location.module)),
                "range": item.origin_span.map(super::super::span_json),
                "truncated": item.fact.truncated, "invalid": item.fact.invalid, "recursive": item.fact.recursive
            })).collect::<Vec<_>>();
            modules.push(json!({"path": super::super::display_path(&node.path),
                "requires": requires, "exports": exports, "typeExports": type_exports,
                "exportDetails": details, "coverage": node.coverage, "root": node.root, "inCycle": node.in_cycle}));
        }
        Ok(
            json!({"analysisRevision": host.revision(), "modules": modules,
            "cycles": graph.cycles, "inclusionLimited": graph.inclusion_limited}),
        )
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
        let options = LuauEditorOptions {
            include_declaration: Some(include_declaration),
            ..Default::default()
        };
        if let Some(metadata) = host
            .stock_luajit_asset_metadata(workspace, path, position, None)
            .map_err(|error| ApiError::internal(error.to_string()))?
        {
            let references = if workspace.config().language == tua_core::ProjectLanguage::Luau {
                let (definitions, config) = self.luau_asset_inputs()?;
                host.adopted_asset_references_for_metadata(workspace, &metadata, || {
                    host.luau_asset_project_analysis(workspace, definitions, config, None)
                })
            } else {
                host.stock_lua_asset_references(workspace, &metadata, |candidate| {
                    candidate.starts_with(workspace.root())
                })
            }
            .map_err(|error| ApiError::internal(error.to_string()))?;
            return Ok(asset_references_json(
                workspace,
                host.revision(),
                references,
            ));
        }
        if let Some(details) = host
            .stock_luajit_lexical_query(
                workspace,
                path,
                position,
                LuauEditorOperation::References,
                Some(&options),
                None,
            )
            .map_err(|error| ApiError::internal(error.to_string()))?
        {
            return reference_details(host, workspace, host.revision(), &details);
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
                options: Some(options),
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
        let (definitions, config) = self.luau_asset_inputs()?;
        if let Some(references) = host
            .adopted_asset_references(&analysis, workspace, position, || {
                host.luau_asset_project_analysis(workspace, definitions, config, None)
            })
            .map_err(|error| ApiError::internal(error.to_string()))?
        {
            return Ok(asset_references_json(
                workspace,
                analysis.analysis.revision(),
                references,
            ));
        }
        let details = analysis
            .analysis
            .queries
            .first()
            .and_then(|query| query.details.as_ref())
            .ok_or_else(|| ApiError::internal("missing native reference result"))?;
        reference_details(host, workspace, analysis.analysis.revision(), details)
    }
}

fn asset_references_json(
    workspace: &ProjectWorkspace,
    revision: u64,
    references: Vec<tua_core::Reference>,
) -> Value {
    let total = references.len();
    let references = references
        .into_iter()
        .filter(|reference| reference.path.starts_with(workspace.root()))
        .map(super::super::reference_json)
        .collect::<Vec<_>>();
    json!({
        "analysisRevision": revision,
        "omittedTargets": total - references.len(),
        "references": references
    })
}

fn reference_details(
    host: &AnalysisHost,
    workspace: &ProjectWorkspace,
    revision: u64,
    details: &LuauQueryDetails,
) -> Result<Value, ApiError> {
    let LuauQueryDetails::References {
        locations,
        omitted_targets,
        category,
    } = details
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
        json!({"analysisRevision": revision, "references": references,
        "omittedTargets": omissions}),
    )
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
