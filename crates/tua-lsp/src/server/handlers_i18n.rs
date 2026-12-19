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
                        if catalog.has_dialogue_source(&key) {
                            match self.dialogue_metadata_rename(
                                catalog,
                                &document.path,
                                &key,
                                replacement,
                                document.params,
                            ) {
                                Ok(Some((uri, metadata_edit, metadata_version))) => {
                                    changes.entry(uri.clone()).or_default().push(metadata_edit);
                                    if metadata_version.is_some() {
                                        let edits = changes.into_iter().map(|(path, edits)| {
                                            let version = if path == uri { metadata_version } else { self.document_versions.get(&path).copied() };
                                            json!({"textDocument":{"uri":path,"version":version},"edits":edits})
                                        }).collect::<Vec<_>>();
                                        return Some(response(
                                            id.clone(),
                                            json!({"documentChanges":edits}),
                                        ));
                                    }
                                }
                                Ok(None) => {}
                                Err(error) => {
                                    return Some(error_response(id.clone(), -32602, error))
                                }
                            }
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

    fn dialogue_metadata_rename(
        &self,
        catalog: &tua_core::analysis::luau_i18n::LuauI18nCatalog,
        anchor: &Path,
        key: &str,
        replacement: &str,
        params: &Value,
    ) -> Result<Option<(String, Value, Option<i64>)>, String> {
        let workspace = self
            .analysis
            .owning_workspace(anchor)
            .ok_or("Select a dialogue project")?;
        let path = workspace.root().join("dialogue-localization.json");
        tua_core::path_security::reject_symlink_path(workspace.root(), &path)?;
        let uri = uri_from_path(&path);
        let (source, version) = if let Some(snapshot) = params.get("dialogueMetadata") {
            if snapshot.get("uri").and_then(Value::as_str) != Some(uri.as_str()) {
                return Err("The dialogue localization metadata belongs to another project".into());
            }
            let source = snapshot
                .get("source")
                .and_then(Value::as_str)
                .ok_or("Invalid metadata snapshot")?;
            if source.len() > tua_core::input_limits::MAX_SOURCE_BYTES {
                return Err("Dialogue localization metadata exceeds its size limit".into());
            }
            (
                source.to_owned(),
                Some(
                    snapshot
                        .get("version")
                        .and_then(Value::as_i64)
                        .ok_or("Invalid metadata version")?,
                ),
            )
        } else if let Some(source) = self.analysis.luau_source_text(&path) {
            (source.to_owned(), self.document_versions.get(&uri).copied())
        } else {
            match tua_core::input_limits::read_source(&path) {
                Ok(source) => (source, None),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                Err(error) => return Err(error.to_string()),
            }
        };
        let proposed = catalog.rename_dialogue_metadata(key, replacement, &source)?;
        Ok(proposed.map(|text| {
            (
                uri,
                crate::server::protocol::lsp_full_document_text_edit(&source, text),
                version,
            )
        }))
    }

    fn localization_workspace(
        &self,
        message: &Value,
    ) -> Result<&tua_core::ProjectWorkspace, String> {
        if let Some(uri) = message.pointer("/params/uri").and_then(Value::as_str) {
            return self
                .analysis
                .owning_workspace(&path_from_uri(uri))
                .ok_or_else(|| "Localization source is outside the workspace".into());
        }
        if self.analysis.has_luau_projects() && self.analysis.has_unmarked_workspaces() {
            return Err("Select a project for the Localization Explorer".into());
        }
        self.analysis
            .project_model()
            .as_ref()
            .and_then(tua_core::ProjectModel::primary_workspace)
            .and_then(|workspace| self.analysis.owning_workspace(workspace.root()))
            .ok_or_else(|| "Select a Tua project".into())
    }

    pub(super) fn localization_edit_response(&self, id: Value, message: &Value) -> Value {
        let workspace = match self.localization_workspace(message) {
            Ok(workspace) => workspace,
            Err(error) => return error_response(id, -32602, error),
        };
        let input = message
            .pointer("/params/changes")
            .cloned()
            .unwrap_or(Value::Null);
        if input.to_string().len() > 2 * 1024 * 1024 {
            return error_response(id, -32602, "Translation input exceeds 2 MiB".into());
        }
        let changes = match serde_json::from_value::<Vec<tua_core::TranslationChange>>(input) {
            Ok(changes) => changes,
            Err(error) => return error_response(id, -32602, error.to_string()),
        };
        match self.analysis.localization_proposals(workspace, &changes) {
            Ok(proposals) => response(
                id,
                json!({"files":proposals.into_iter().map(|proposal| json!({"uri":uri_from_path(&proposal.path),"source":proposal.source,"proposedText":proposal.proposed})).collect::<Vec<_>>()}),
            ),
            Err(error) => adopted_error(id, error),
        }
    }

    pub(super) fn dialogue_production_response(&self, id: Value, message: &Value) -> Value {
        let workspace = match self.localization_workspace(message) {
            Ok(workspace) => workspace,
            Err(error) => return error_response(id, -32602, error),
        };
        let selected = message
            .pointer("/params/fileUri")
            .and_then(Value::as_str)
            .map(path_from_uri);
        let locale = message.pointer("/params/locale").and_then(Value::as_str);
        match self
            .analysis
            .dialogue_production(workspace, selected.as_deref(), locale)
        {
            Ok(production) => {
                let value = json!({"root":uri_from_path(workspace.root()),"production":production});
                if value.to_string().len() > 8 * 1024 * 1024 {
                    return error_response(
                        id,
                        -32602,
                        "Production data exceeds 8 MiB; select one dialogue file".into(),
                    );
                }
                response(id, value)
            }
            Err(error) => adopted_error(id, error),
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
        let workspace = match self.localization_workspace(message) {
            Ok(workspace) => workspace,
            Err(error) => return error_response(id, -32602, error),
        };
        let options_value = message.get("params").cloned().unwrap_or_else(|| json!({}));
        if options_value.to_string().len() > 2 * 1024 * 1024 {
            return error_response(id, -32602, "Localization filter exceeds 2 MiB".into());
        }
        let options = match serde_json::from_value::<tua_core::LocalizationOptions>(options_value) {
            Ok(options) => options,
            Err(error) => return error_response(id, -32602, error.to_string()),
        };
        let page = match self.analysis.adopted_i18n_catalog(workspace) {
            Ok(Some(catalog)) => catalog.workspace_page(search, offset, 100, &options),
            Ok(None) => tua_core::LocalizationPage {
                enabled: false,
                locales: Vec::new(),
                total: 0,
                rows: Vec::new(),
                progress: Vec::new(),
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
            "sourceChanged": row.source_changed,
            "dialogue": row.dialogue,
            "source": row.source.map(|cell| {
                let range = cell.path.as_ref().zip(cell.span).and_then(|(path, span)| self.analysis.luau_source_text(path).map(|source| lsp_range_for_source(source, span)));
                json!({ "preview": cell.preview, "placeholders": cell.placeholders, "uri": cell.path.as_deref().map(uri_from_path), "range": range })
            }),
            "cells": row.cells.into_iter().map(|cell| {
                let range = cell.path.as_ref().zip(cell.span).and_then(|(path, span)| self.analysis.luau_source_text(path).map(|source| lsp_range_for_source(source, span)));
                json!({ "locale": cell.locale, "status": cell.status, "preview": cell.preview,
                    "forms": cell.forms, "placeholders": cell.placeholders,
                    "exact":cell.exact,"editable":cell.editable,"resolvedLocale":cell.resolved_locale,
                    "uri": cell.path.as_deref().map(uri_from_path), "range": range })
            }).collect::<Vec<_>>()
        })).collect::<Vec<_>>();
        response(
            id,
            json!({ "analysisRevision": self.analysis.revision(), "enabled": page.enabled,
            "root":uri_from_path(workspace.root()),"locales": page.locales, "progress":page.progress,"total": page.total, "offset": offset, "rows": rows }),
        )
    }
}
