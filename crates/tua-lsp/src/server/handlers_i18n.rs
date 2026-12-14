//! Thin transport for source-owned localization identities.
use super::*;
use tua_core::analysis::{
    luau_project::LuauProjectAnalysis,
    luau_spike::{LuauCancellation, LuauEditorOperation, LuauQuery, LuauStatus},
};

impl LspServer {
    pub(super) fn adopted_i18n_response(
        &self,
        id: &Value,
        document: &DocumentRequest,
        request: RequestKind,
        position: SourcePosition,
        analysis: &LuauProjectAnalysis,
        cancellation: &LuauCancellation,
    ) -> Option<Value> {
        let catalog = analysis.i18n_catalog.as_ref()?;
        let empty = Vec::new();
        let uses = analysis
            .analysis
            .i18n_uses
            .get(&document.path)
            .unwrap_or(&empty);
        let location = |path: &Path, span: SourceSpan| {
            let source = self.analysis.luau_source_text(path)?;
            Some(json!({"uri": uri_from_path(path), "range": lsp_range_for_source(source, span)}))
        };
        match request {
            RequestKind::Hover => catalog
                .hover(&document.path, document.source, position, uses)
                .map(|hover| response(id.clone(), lsp_hover_from_core(hover, document.source))),
            RequestKind::Completion => {
                catalog
                    .completions(document.source, position, uses)
                    .map(|items| {
                        self.adopted_resolved_completions(id.clone(), document, position, items)
                    })
            }
            RequestKind::Definition => catalog
                .definition(&document.path, document.source, position, uses)
                .and_then(|target| location(&target.path, target.span))
                .map(|target| response(id.clone(), target)),
            RequestKind::PrepareRename => {
                let (key, _) = catalog.key_site(&document.path, document.source, position, uses)?;
                Some(response(
                    id.clone(),
                    catalog
                        .prepare_rename(&document.path, document.source, position, uses)
                        .map(|target| {
                            json!({"range": lsp_range_for_source(document.source, target),
                            "placeholder": key.rsplit('.').next().unwrap_or(&key)})
                        })
                        .unwrap_or(Value::Null),
                ))
            }
            RequestKind::References | RequestKind::DocumentHighlight | RequestKind::Rename => {
                let (key, _) = catalog.key_site(&document.path, document.source, position, uses)?;
                let all = match self.analysis.luau_analysis(
                    &analysis.analysis.entry,
                    &[LuauQuery {
                        id: "i18n-uses".into(),
                        position: SourcePosition { line: 1, column: 1 },
                        complete: false,
                        operation: Some(LuauEditorOperation::I18nUses),
                        options: None,
                    }],
                    cancellation,
                ) {
                    Ok(all) if all.analysis.status == LuauStatus::Checked => all,
                    Ok(_) => {
                        return Some(error_response(
                            id.clone(),
                            -32603,
                            "Localization uses are unqualified".into(),
                        ))
                    }
                    Err(error) => return Some(adopted_error(id.clone(), error)),
                };
                if request == RequestKind::Rename {
                    let replacement = document.params.get("newName").and_then(Value::as_str)?;
                    let edit = self.analysis.adopted_i18n_rename(&all, &key, replacement);
                    let mut changes: BTreeMap<String, Vec<Value>> = BTreeMap::new();
                    if let Some(edit) = edit {
                        for edit in edit.edits {
                            let Some(source) = self.analysis.luau_source_text(&edit.path) else {
                                return Some(error_response(
                                    id.clone(),
                                    -32603,
                                    "Missing current localization source".into(),
                                ));
                            };
                            changes.entry(uri_from_path(&edit.path)).or_default().push(json!({
                                "range": lsp_range_for_source(source, edit.span), "newText": edit.new_text
                            }));
                        }
                        return Some(response(id.clone(), json!({"changes": changes})));
                    }
                    return Some(response(id.clone(), Value::Null));
                }
                let declaration = request == RequestKind::DocumentHighlight
                    || document
                        .params
                        .pointer("/context/includeDeclaration")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                let references = self
                    .analysis
                    .adopted_i18n_references(&all, &key, declaration)?;
                let items = if request == RequestKind::DocumentHighlight {
                    references.into_iter().filter(|reference| reference.path == document.path)
                        .map(|reference| json!({"range": lsp_range_for_source(document.source, reference.span), "kind": 1})).collect()
                } else {
                    references
                        .into_iter()
                        .map(|reference| location(&reference.path, reference.span))
                        .collect::<Option<Vec<_>>>()?
                };
                Some(response(id.clone(), json!(items)))
            }
            _ => None,
        }
    }

    pub(super) fn localization_catalog_response(&self, id: Value, message: &Value) -> Value {
        let search = message
            .pointer("/params/search")
            .and_then(Value::as_str)
            .unwrap_or("");
        let offset = message
            .pointer("/params/offset")
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize;
        let model = self.analysis.project_model();
        let workspace = if let Some(uri) = message.pointer("/params/uri").and_then(Value::as_str) {
            self.analysis.owning_workspace(&path_from_uri(uri))
        } else {
            if self.analysis.has_luau_projects() && self.analysis.has_unmarked_workspaces() {
                return error_response(
                    id,
                    -32602,
                    "Select a project for the Localization Explorer".into(),
                );
            }
            model
                .as_ref()
                .and_then(tua_core::ProjectModel::primary_workspace)
        };
        let Some(workspace) = workspace else {
            return error_response(
                id,
                -32602,
                "Localization Explorer source is outside the workspace".into(),
            );
        };
        let page = match self.analysis.adopted_i18n_catalog(workspace) {
            Ok(Some(catalog)) => catalog.page(search, offset, 100),
            Ok(None) => tua_core::LocalizationPage {
                enabled: false,
                locales: Vec::new(),
                total: 0,
                rows: Vec::new(),
            },
            Err(error) => {
                return response(
                    id,
                    json!({"analysisRevision": self.analysis.revision(), "enabled": false,
                "locales": [], "total":0, "offset":offset, "rows":[], "error":error.to_string()}),
                )
            }
        };
        let rows = page.rows.into_iter().map(|row| json!({
            "key": row.key,
            "source": row.source.map(|cell| {
                let range = cell.path.as_ref().zip(cell.span).and_then(|(path, span)| self.analysis.luau_source_text(path).map(|source| lsp_range_for_source(source, span)));
                json!({ "preview": cell.preview, "placeholders": cell.placeholders, "uri": cell.path.as_deref().map(uri_from_path), "range": range })
            }),
            "cells": row.cells.into_iter().map(|cell| {
                let range = cell.path.as_ref().zip(cell.span).and_then(|(path, span)| self.analysis.luau_source_text(path).map(|source| lsp_range_for_source(source, span)));
                json!({ "locale": cell.locale, "status": cell.status, "preview": cell.preview,
                    "forms": cell.forms, "placeholders": cell.placeholders,
                    "uri": cell.path.as_deref().map(uri_from_path), "range": range })
            }).collect::<Vec<_>>()
        })).collect::<Vec<_>>();
        response(
            id,
            json!({ "analysisRevision": self.analysis.revision(), "enabled": page.enabled,
            "locales": page.locales, "total": page.total, "offset": offset, "rows": rows }),
        )
    }
}
