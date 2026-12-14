//! Adopted-project API/MCP inputs and facts. The transport captures disk
//! sources/configuration only on explicit refresh; the same Core VFS,
//! resolver, generated definitions and retained upstream Frontend serve
//! diagnostics and position queries. No legacy semantic snapshot is used.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use tua_core::analysis::luau_definitions::{generate_project_definitions, project_luau_settings};
use tua_core::analysis::luau_project::LuauProjectAnalysis;
use tua_core::analysis::luau_project_config::{effective_luau_config, EffectiveLuauConfig};
use tua_core::analysis::luau_spike::{
    LuauBytePosition, LuauCompletionEntryKind, LuauEditorOperation, LuauQuery, LuauQueryDetails,
    LuauSettings, LuauStatus,
};
use tua_core::{
    path_security::reject_symlink_path, AnalysisHost, AnalysisSourceKind, Diagnostic,
    DiagnosticCode, ParsedLanguage, ProjectSourceKind, ProjectWorkspace, SourcePosition,
};

use crate::error::CliError;
use crate::source::{discover_lua_files, discover_project_files, read_source_file};

use super::{diagnostic_json, display_path, format_preview_json, span_json, ApiError};

#[path = "dialogue_adopted.rs"]
mod dialogue;
#[path = "adopted_editor.rs"]
mod editor;

const MAX_NATIVE_SOURCE_BYTES: usize = 1024 * 1024;
const MAX_NATIVE_PROJECT_BYTES: usize = 32 * 1024 * 1024;
const MAX_NATIVE_SOURCE_COUNT: usize = 4096;

pub(super) const METHODS: &[&str] = &[
    "projectSummary",
    "refresh",
    "setOverlay",
    "clearOverlay",
    "diagnostics",
    "hover",
    "completion",
    "formatPreview",
    "assetMetadata",
    "codeActions",
    "semanticFacts",
    "moduleGraph",
    "references",
    "languageContract",
    "completionContext",
    "validateCompletion",
];

#[derive(Debug)]
pub(super) struct AdoptedInputs {
    definitions: Result<String, String>,
    base: LuauSettings,
    disk_configs: BTreeMap<PathBuf, String>,
    capture_diagnostics: Vec<Diagnostic>,
    effective: Option<EffectiveLuauConfig>,
    diagnostics: Vec<Diagnostic>,
}

impl AdoptedInputs {
    pub(super) fn capture(
        workspace: &ProjectWorkspace,
        host: &AnalysisHost,
        overlays: &BTreeMap<PathBuf, String>,
    ) -> Self {
        let definitions = generate_project_definitions(workspace.config());
        let mut capture_diagnostics = Vec::new();
        if let Err(message) = &definitions {
            capture_diagnostics.push(config_diagnostic(workspace.config_path(), message));
        }
        // Keep a disk-only baseline so clearOverlay restores captured state
        // without an implicit filesystem scan. Configs for newly introduced
        // source directories are captured on explicit refresh.
        let mut paths = host.file_paths();
        paths.extend(overlays.keys().filter(|path| is_luaurc(path)).cloned());
        let disk_configs = match workspace.luau_config_sources(&paths, &BTreeMap::new()) {
            Ok(sources) => sources,
            Err(diagnostic) => {
                capture_diagnostics.push(diagnostic);
                BTreeMap::new()
            }
        };
        let mut inputs = Self {
            definitions,
            base: project_luau_settings(workspace.config()),
            disk_configs,
            capture_diagnostics,
            effective: None,
            diagnostics: Vec::new(),
        };
        inputs.recompute(workspace, host, overlays);
        inputs
    }

    /// Overlay edits only consult the captured config bytes and effective
    /// VFS sources. Configuration overlays are not Luau source modules.
    pub(super) fn recompute(
        &mut self,
        workspace: &ProjectWorkspace,
        host: &AnalysisHost,
        overlays: &BTreeMap<PathBuf, String>,
    ) {
        let mut config_sources = self.disk_configs.clone();
        config_sources.extend(
            overlays
                .iter()
                .filter(|(path, _)| is_luaurc(path))
                .map(|(path, source)| (path.clone(), source.clone())),
        );
        self.diagnostics = self.capture_diagnostics.clone();
        self.effective = None;
        if !self.diagnostics.is_empty() {
            return;
        }
        match effective_luau_config(workspace, &config_sources, &host.file_paths(), &self.base) {
            Ok(effective) => {
                for issue in &effective.diagnostics {
                    let mut diagnostic = config_diagnostic(&issue.path, &issue.message);
                    if let Some(span) = issue.span.and_then(|span| {
                        config_sources
                            .get(&issue.path)
                            .and_then(|source| span.to_source_span(source))
                    }) {
                        diagnostic = diagnostic.with_range(
                            span.start.line,
                            span.start.column,
                            span.end.line,
                            span.end.column,
                        );
                    }
                    self.diagnostics.push(diagnostic);
                }
                self.effective = Some(effective);
            }
            Err(error) => self.diagnostics.push(config_diagnostic(
                workspace.config_path(),
                error.to_string(),
            )),
        }
    }

    fn analyze(
        &self,
        host: &AnalysisHost,
        workspace: &ProjectWorkspace,
        path: &Path,
        queries: &[LuauQuery],
        recovery: bool,
    ) -> Result<LuauProjectAnalysis, ApiError> {
        if let Some(diagnostic) = self.diagnostics.first() {
            return Err(ApiError::invalid_params(format!(
                "Luau workspace configuration is invalid: {}",
                diagnostic.message
            )));
        }
        let definitions = self
            .definitions
            .as_ref()
            .map_err(|message| ApiError::internal(message.clone()))?;
        let config = self
            .effective
            .as_ref()
            .ok_or_else(|| ApiError::internal("missing captured Luau configuration"))?;
        // API hover returns source-owned binding origins, which require
        // complete entry usage/import facts. Completion does not consume
        // them and shares the explicit minimum-response native path.
        let minimal = recovery
            && !queries.is_empty()
            && queries
                .iter()
                .all(|query| query.complete && query.supports_minimal_response());
        let result = if minimal {
            host.luau_editor_cursor_analysis(workspace, path, queries, definitions, config, None)
        } else if recovery {
            host.luau_editor_analysis(workspace, path, queries, definitions, config, None)
        } else {
            host.luau_project_analysis(workspace, path, queries, definitions, config, None)
        };
        result.map_err(|error| ApiError::internal(error.to_string()))
    }

    pub(super) fn model_context(
        &self,
        workspace: &ProjectWorkspace,
        host: &AnalysisHost,
        path: &Path,
        position: SourcePosition,
    ) -> Result<tua_core::ModelCompletionContext, ApiError> {
        if !self.diagnostics.is_empty() {
            return Err(ApiError::invalid_params(
                "invalid Luau workspace configuration",
            ));
        }
        host.luau_model_completion_context(
            workspace,
            path,
            position,
            tua_core::DEFAULT_MODEL_CONTEXT_BYTES,
            self.definitions
                .as_ref()
                .map_err(|error| ApiError::internal(error.clone()))?,
            self.effective
                .as_ref()
                .ok_or_else(|| ApiError::internal("missing native configuration"))?,
            None,
        )
        .map_err(|error| ApiError::internal(error.to_string()))?
        .ok_or_else(|| ApiError::invalid_params("no completion context at this position"))
    }

    pub(super) fn validate_model(
        &self,
        workspace: &ProjectWorkspace,
        host: &AnalysisHost,
        path: &Path,
        request: tua_core::ModelCompletionValidationRequest<'_>,
    ) -> Result<tua_core::ModelCompletionValidation, ApiError> {
        if !self.diagnostics.is_empty() {
            return Err(ApiError::invalid_params(
                "invalid Luau workspace configuration",
            ));
        }
        host.validate_luau_model_completion(
            workspace,
            path,
            request,
            self.definitions
                .as_ref()
                .map_err(|error| ApiError::internal(error.clone()))?,
            self.effective
                .as_ref()
                .ok_or_else(|| ApiError::internal("missing native configuration"))?,
            None,
        )
        .map_err(|error| ApiError::internal(error.to_string()))
    }

    pub(super) fn diagnostics(
        &self,
        workspace: &ProjectWorkspace,
        host: &AnalysisHost,
        paths: &[PathBuf],
        requested: Option<&Path>,
    ) -> Result<Value, ApiError> {
        if !self.diagnostics.is_empty() {
            return Ok(json!({
                "analysisRevision": host.revision(),
                "coverage": "upstream-typed",
                "diagnostics": self.diagnostics.iter().cloned().map(diagnostic_json).collect::<Vec<_>>()
            }));
        }
        if requested.is_some_and(is_luaurc) {
            return Ok(
                json!({"analysisRevision":host.revision(),"coverage":"upstream-typed","diagnostics":[]}),
            );
        }
        let mut diagnostics = Vec::new();
        let mut seen = BTreeSet::new();
        let mut diagnostic_bytes = 0usize;
        for path in paths {
            let role = workspace.source_classification(path);
            if !role.is_typed()
                && !matches!(role, ProjectSourceKind::Dialogue | ProjectSourceKind::Lua)
            {
                if requested.is_some() {
                    return Err(ApiError::unsupported_source("Diagnostics"));
                }
                continue;
            }
            if host.source_text(path).is_none() {
                if requested.is_some() {
                    return Err(ApiError::invalid_params("path is not indexed"));
                }
                continue;
            }
            let definitions = self
                .definitions
                .as_ref()
                .map_err(|message| ApiError::internal(message.clone()))?;
            let config = self
                .effective
                .as_ref()
                .ok_or_else(|| ApiError::internal("missing captured Luau configuration"))?;
            let result = if role == ProjectSourceKind::Lua {
                host.luau_editor_analysis(workspace, path, &[], definitions, config, None)
            } else {
                host.luau_project_analysis(workspace, path, &[], definitions, config, None)
            };
            let current = match result {
                Ok(analysis) => host.luau_project_diagnostics(&analysis, workspace),
                Err(
                    tua_core::analysis::luau_spike::LuauError::DomainRejected(errors)
                    | tua_core::analysis::luau_spike::LuauError::LuaRuntime {
                        diagnostics: errors,
                        ..
                    },
                ) => errors,
                Err(error) => return Err(ApiError::internal(error.to_string())),
            };
            for diagnostic in current {
                // The dependency closure may report the same issue from
                // multiple entries. Deduplicate before accumulating a
                // project-wide response, not after allocating every copy.
                let key = serde_json::to_vec(&diagnostic_json(diagnostic.clone()))
                    .map_err(|error| ApiError::internal(error.to_string()))?;
                let key_bytes = key.len();
                if seen.insert(key) {
                    diagnostic_bytes = diagnostic_bytes.saturating_add(key_bytes);
                    if diagnostic_bytes > super::MAX_PROTOCOL_LINE_BYTES {
                        return Err(ApiError::internal(
                            "diagnostic response exceeds protocol bound",
                        ));
                    }
                    diagnostics.push(diagnostic);
                }
            }
        }
        let mut diagnostics = crate::diagnostics::sorted_diagnostics(diagnostics);
        diagnostics.dedup();
        if let Some(path) = requested {
            diagnostics.retain(|diagnostic| {
                diagnostic.file == path || diagnostic.file == workspace.config_path()
            });
        }
        Ok(json!({
            "analysisRevision": host.revision(),
            "coverage": "upstream-typed",
            "diagnostics": diagnostics.into_iter().map(diagnostic_json).collect::<Vec<_>>()
        }))
    }

    pub(super) fn asset_inventory(
        &self,
        workspace: &ProjectWorkspace,
        host: &AnalysisHost,
    ) -> Result<Value, ApiError> {
        if let Some(diagnostic) = self.diagnostics.first() {
            return Err(ApiError::invalid_params(format!(
                "Luau workspace configuration is invalid: {}",
                diagnostic.message
            )));
        }
        let (definitions, config) = self.luau_asset_inputs()?;
        let latest = host
            .luau_asset_project_analysis(workspace, definitions, config, None)
            .map_err(|error| ApiError::internal(error.to_string()))?;
        let complete = latest.as_ref().map_or_else(
            || host.adopted_empty_asset_coverage(workspace),
            |analysis| analysis.analysis.asset_project_coverage_complete,
        );
        let inventory = host.adopted_asset_inventory(latest.as_ref(), workspace, complete);
        let assets = inventory.assets.into_iter().map(|asset| json!({
            "path": display_path(&asset.path), "relativePath": asset.relative_path,
            "category": asset.category.name(), "extension": asset.extension,
            "dimensions": asset.dimensions.map(|(width,height)| json!({"width":width,"height":height})),
            "references": asset.references.into_iter().map(|reference| json!({
                "path": display_path(&reference.path), "range": span_json(reference.span)
            })).collect::<Vec<_>>()
        })).collect::<Vec<_>>();
        Ok(
            json!({"analysisRevision": host.revision(), "coverage": if complete {"static-typed"} else {"checked-typed-partial"},
            "assets": assets, "diagnostics": inventory.diagnostics.into_iter().map(diagnostic_json).collect::<Vec<_>>() }),
        )
    }

    fn luau_asset_inputs(&self) -> Result<(&str, &EffectiveLuauConfig), ApiError> {
        let definitions = self
            .definitions
            .as_ref()
            .map_err(|message| ApiError::internal(message.clone()))?;
        let config = self
            .effective
            .as_ref()
            .ok_or_else(|| ApiError::internal("missing captured Luau configuration"))?;
        Ok((definitions, config))
    }

    pub(super) fn query(
        &self,
        workspace: &ProjectWorkspace,
        host: &AnalysisHost,
        path: &Path,
        position: SourcePosition,
        complete: bool,
    ) -> Result<Value, ApiError> {
        let role = workspace.source_classification(path);
        if !role.is_typed() && !matches!(role, ProjectSourceKind::Dialogue | ProjectSourceKind::Lua)
        {
            return Err(ApiError::unsupported_source("Position queries"));
        }
        let source = host
            .source_text(path)
            .ok_or_else(|| ApiError::invalid_params("path is not indexed"))?;
        if LuauBytePosition::from_source_position(source, position).is_none() {
            return Err(ApiError::invalid_params(
                "query position outside authored source",
            ));
        }
        if role == ProjectSourceKind::Dialogue {
            return self.dialogue_query(workspace, host, path, source, position, complete);
        }
        if !complete && role == ProjectSourceKind::Lua && self.diagnostics.is_empty() {
            if let Some(metadata) = host
                .stock_luajit_asset_metadata(workspace, path, position, None)
                .map_err(|error| ApiError::internal(error.to_string()))?
            {
                let definitions = host.indexed_asset_definition(&metadata)
                    .filter(|definition| definition.path.starts_with(workspace.root()))
                    .into_iter()
                    .map(|definition| json!({"path": display_path(&definition.path), "range": span_json(definition.span)}))
                    .collect::<Vec<_>>();
                return Ok(json!({
                    "analysisRevision": host.revision(),
                    "path": display_path(path),
                    "type": metadata.inferred_love_type,
                    "binding": Value::Null,
                    "documentation": metadata.hover_markdown(),
                    "range": span_json(metadata.span),
                    "definitions": definitions,
                }));
            }
            if let Some(binding) = host
                .stock_luajit_literal_binding(workspace, path, position, None)
                .map_err(|error| ApiError::internal(error.to_string()))?
            {
                let declaration = span_json(binding.declaration);
                return Ok(json!({
                    "analysisRevision": host.revision(),
                    "path": display_path(path),
                    "type": binding.ty,
                    "binding": {"type": binding.ty, "range": declaration},
                    "range": span_json(binding.selection),
                    "definitions": [{"path": display_path(path), "range": declaration}],
                }));
            }
        }
        // The public API uses zero-based Unicode-scalar coordinates, which
        // required_position translates to Core's one-based source position.
        let analysis = self.analyze(
            host,
            workspace,
            path,
            &[LuauQuery {
                id: "api".into(),
                position,
                // A hover already owns the actual retained checker query.
                // Request its exact navigation facts in the same batch,
                // including trusted domain literal identities.
                operation: (!complete).then_some(LuauEditorOperation::Definition),
                options: None,
                complete,
            }],
            true,
        )?;
        if analysis.analysis.status != LuauStatus::Checked {
            return Err(ApiError::internal(format!(
                "Upstream Luau did not return a checked query result: {:?}",
                analysis.analysis.status
            )));
        }
        let query = analysis
            .analysis
            .queries
            .iter()
            .find(|query| query.id == "api")
            .ok_or_else(|| ApiError::internal("missing upstream query result"))?;
        let signals = analysis.analysis.signal_catalog.within(workspace.root());
        if let Some(catalog) = analysis.i18n_catalog.as_ref() {
            let empty = Vec::new();
            let uses = analysis.analysis.i18n_uses.get(path).unwrap_or(&empty);
            if complete {
                if let Some(completions) = catalog.completions(source, position, uses) {
                    let items = completions
                        .into_iter()
                        .map(|item| {
                            json!({
                                "label": item.label, "type": Value::Null, "detail": item.detail,
                                "documentation": item.documentation, "insertText": item.insert_text,
                            })
                        })
                        .collect::<Vec<_>>();
                    return Ok(
                        json!({"analysisRevision":analysis.analysis.revision(),"path":display_path(path),
                        "items":items,"isIncomplete":false}),
                    );
                }
            } else if let Some(hover) = catalog.hover(path, source, position, uses) {
                let definitions = catalog.definition(path, source, position, uses).into_iter()
                    .filter(|definition| definition.path.starts_with(workspace.root()))
                    .map(|definition| json!({"path":display_path(&definition.path), "range":span_json(definition.span)}))
                    .collect::<Vec<_>>();
                return Ok(
                    json!({"analysisRevision":analysis.analysis.revision(),"path":display_path(path),
                    "type":query.ty,"binding":Value::Null,"documentation":format!("{}\n{}",hover.contents,hover.documentation.unwrap_or_default()),
                    "range":hover.span.map(span_json),"definitions":definitions}),
                );
            }
        }
        if complete {
            if let Some(completions) = signals.completions(path, source, position) {
                let items = completions
                    .into_iter()
                    .map(|item| {
                        json!({
                            "label": item.label, "type": Value::Null, "detail": item.detail,
                            "documentation": item.documentation, "insertText": item.insert_text,
                        })
                    })
                    .collect::<Vec<_>>();
                return Ok(
                    json!({"analysisRevision": analysis.analysis.revision(), "path": display_path(path),
                    "items": items, "isIncomplete": false}),
                );
            }
            if let Some(completions) = analysis.shader_catalog.completions(
                source,
                position,
                &analysis.analysis.shader_sends,
            ) {
                let visible = analysis.shader_catalog.source_models_within(
                    source,
                    position,
                    &analysis.analysis.shader_sends,
                    workspace.root(),
                );
                let items = completions
                    .into_iter()
                    .map(|item| {
                        json!({
                            "label": item.label, "type": Value::Null, "detail": item.detail,
                            "documentation": if visible { item.documentation } else { None }, "insertText": item.insert_text
                        })
                    })
                    .collect::<Vec<_>>();
                return Ok(json!({
                    "analysisRevision": analysis.analysis.revision(),
                    "path": display_path(path), "items": items, "isIncomplete": false
                }));
            }
            if let Some(completions) =
                host.adopted_asset_completions(&analysis, workspace, position)
            {
                let items = completions
                    .into_iter()
                    .map(|item| {
                        json!({
                            "label": item.label, "type": Value::Null, "detail": item.detail,
                            "documentation": item.documentation, "insertText": item.insert_text
                        })
                    })
                    .collect::<Vec<_>>();
                return Ok(
                    json!({"analysisRevision": analysis.analysis.revision(), "path": display_path(path),
                    "items": items, "isIncomplete": false}),
                );
            }
            // Actual upstream candidate identity, type preference and source
            // edit. Source documentation has its own privacy boundary;
            // stock catalog docs can be selected by a real native symbol.
            let items = query
                .ordered_completions()
                .into_iter()
                .map(|(label, ty)| {
                    let fact = query.completion_metadata.get(label)
                        .ok_or_else(|| ApiError::internal("missing upstream completion metadata"))?;
                    let documentation = fact.documentation_symbol.as_ref()
                        .filter(|_| fact.documentation.is_none())
                        .and_then(|_| fact.documentation());
                    let mut item = json!({"label":label,"type":ty,"kind":fact.kind,
                        "callable":fact.callable,"deprecated":fact.deprecated,
                        "wrongIndexType":fact.wrong_index_type,"typeCorrect":fact.type_correct,
                        "parentheses":fact.parentheses,"indexedWithSelf":fact.indexed_with_self,
                        "insertText":fact.insert_text,"range":fact.replacement.and_then(|span| span.to_source_span(source)).map(span_json),
                        "documentation":documentation});
                    if fact.kind == LuauCompletionEntryKind::DocumentationSnippet {
                        item["snippet"] = json!(fact.snippet);
                    }
                    Ok(item)
                })
                .collect::<Result<Vec<_>, ApiError>>()?;
            Ok(json!({
                "analysisRevision": analysis.analysis.revision(),
                "path": display_path(path),
                "items": items,
                "isIncomplete": query.completion_incomplete,
                "usageRankingLimited": query.usage_ranking_limited
            }))
        } else {
            if let Some(hover) = signals.hover(path, position) {
                let definitions = signals.definitions(path, position).unwrap_or_default().into_iter()
                    .map(|definition| json!({"path": display_path(&definition.path), "range": span_json(definition.span)}))
                    .collect::<Vec<_>>();
                return Ok(
                    json!({"analysisRevision": analysis.analysis.revision(), "path": display_path(path),
                    "type": query.ty, "binding": Value::Null, "documentation": format!("{}\n{}", hover.contents, hover.documentation.unwrap_or_default()),
                    "range": hover.span.map(span_json), "definitions": definitions}),
                );
            }
            if let Some(hover) =
                analysis
                    .shader_catalog
                    .hover(source, position, &analysis.analysis.shader_sends)
            {
                let definitions = analysis.shader_catalog.definitions(
                    source,
                    position,
                    &analysis.analysis.shader_sends,
                );
                // Configured external type libraries are not direct API
                // source-excerpt targets. A shader declaration outside
                // the selected workspace is not exposed as documentation.
                if definitions
                    .iter()
                    .all(|definition| definition.path.starts_with(workspace.root()))
                {
                    let definitions = definitions.into_iter().map(|definition| json!({
                        "path": display_path(&definition.path), "range": span_json(definition.span)
                    })).collect::<Vec<_>>();
                    return Ok(json!({
                        "analysisRevision": analysis.analysis.revision(), "path": display_path(path),
                        "type": query.ty, "binding": Value::Null, "documentation": hover.contents,
                        "range": hover.span.map(span_json), "definitions": definitions
                    }));
                }
            }
            if let Some(hover) = host.adopted_asset_hover(&analysis, workspace, position) {
                let definitions = host.adopted_asset_definition(&analysis, workspace, position)
                    .filter(|definition| definition.path.starts_with(workspace.root()))
                    .into_iter().map(|definition| json!({
                        "path": display_path(&definition.path), "range": span_json(definition.span)
                    })).collect::<Vec<_>>();
                return Ok(
                    json!({"analysisRevision": analysis.analysis.revision(), "path": display_path(path),
                    "type": query.ty, "binding": Value::Null, "documentation": hover.contents,
                    "range": hover.span.map(span_json), "definitions": definitions}),
                );
            }
            if let Some(field) = &query.schema_field {
                let definitions = field.document().map(|(uri, _, span)|
                    json!({"path":uri,"uri":uri,"range":span_json(span),"kind":"builtinSchema"}))
                    .into_iter().collect::<Vec<_>>();
                return Ok(json!({"analysisRevision":analysis.analysis.revision(),
                    "path":display_path(path), "type":field.ty,
                    "binding":Value::Null, "range":field.span.to_source_span(source).map(span_json),
                    "documentation":format!("(field) {}: {}", field.field, field.ty),
                    "definitions":definitions}));
            }
            let binding = query.binding.as_ref().and_then(|binding| {
                // The current wire binding contains a position but no
                // origin module ID. Only a resolved local use/import
                // proves this range belongs to the authored module.
                if !analysis
                    .analysis
                    .value_uses
                    .iter()
                    .any(|usage| usage.binding == binding.span)
                    && !analysis
                        .analysis
                        .import_bindings
                        .iter()
                        .any(|import| import.binding == binding.span)
                {
                    return None;
                }
                binding
                    .span
                    .to_source_span(source)
                    .map(|span| json!({"type":binding.ty,"range":span_json(span)}))
            });
            let definitions = match query.details.as_ref() {
                Some(LuauQueryDetails::Definition { locations, .. }) => locations
                    .iter()
                    // The local read-only API never exposes source targets
                    // outside its selected workspace, including configured
                    // external type-library files.
                    .filter(|location| location.module.starts_with(workspace.root()))
                    .filter_map(|location| {
                        let target = host.source_text(&location.module)?;
                        let span = location.span.to_source_span(target)?;
                        Some(json!({"path":display_path(&location.module),"range":span_json(span)}))
                    })
                    .collect::<Vec<_>>(),
                _ => Vec::new(),
            };
            let mut hover = json!({
                "analysisRevision": analysis.analysis.revision(),
                "path": display_path(path),
                "type": query.ty,
                "binding": binding,
                "definitions": definitions
            });
            let documentation = if definitions.is_empty() {
                query.catalog_documentation()
            } else {
                query.documentation()
            };
            if let Some(documentation) = documentation {
                hover["documentation"] = json!(documentation);
            }
            if let Some((literal, link)) = analysis.authored_module_link_at(path, source, position)
            {
                if let Ok(target) = link.target.strip_prefix(workspace.root()) {
                    let target = target
                        .to_string_lossy()
                        .replace(std::path::MAIN_SEPARATOR, "/");
                    hover["documentation"] = json!(format!("(module) {literal} -> {target}"));
                    hover["range"] = span_json(link.span);
                }
            }
            Ok(hover)
        }
    }
}

fn config_diagnostic(path: &Path, message: impl Into<String>) -> Diagnostic {
    Diagnostic::error(path, 1, 1, message).with_code(DiagnosticCode::CONFIG_PARSE)
}

pub(super) fn is_luaurc(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == ".luaurc")
}

fn is_loose_format_overlay(workspace: &ProjectWorkspace, path: &Path) -> bool {
    !workspace.config_found()
        && !workspace.is_ignored(path)
        && !workspace
            .source_roots()
            .iter()
            .any(|root| path.starts_with(root))
        && tua_core::config::is_explicit_loose_luau(path, true)
}

/// Admission for the explicitly selected API workspace. Configured external
/// type libraries are trusted inputs but never direct source query targets.
fn validate_roots(workspace: &ProjectWorkspace) -> Result<(), CliError> {
    for root in workspace
        .source_roots()
        .iter()
        .chain(workspace.output_roots())
    {
        reject_symlink_path(workspace.root(), root).map_err(CliError::usage)?;
    }
    for library in workspace.type_libraries() {
        let root = library.root();
        if root.starts_with(workspace.root()) {
            reject_symlink_path(workspace.root(), root).map_err(CliError::usage)?;
        } else if let Some(parent) = root.parent() {
            // Reject an external configured library root that is itself a
            // symlink/reparse point; discovery never follows links below it.
            reject_symlink_path(parent, root).map_err(CliError::usage)?;
        }
    }
    Ok(())
}

pub(super) fn refresh_workspace(
    workspace: &ProjectWorkspace,
    host: &mut AnalysisHost,
) -> Result<Vec<PathBuf>, CliError> {
    validate_roots(workspace)?;
    // Core owns project classification, in-place generated-output filtering
    // and declaration/module resolution. API only admits its selected inputs.
    for path in host.file_paths() {
        host.remove_file(path);
    }
    host.set_config(workspace.config().clone());
    host.set_source_roots(workspace.source_roots().iter().cloned());
    host.set_output_roots(workspace.analysis_output_roots());
    host.set_asset_roots(workspace.asset_roots());
    host.set_module_path_workspaces([workspace.module_path_workspace()]);
    host.set_type_libraries(workspace.type_libraries().iter().cloned());
    let mut bytes = 0usize;
    let mut library_paths = BTreeSet::new();
    for library in workspace.type_libraries() {
        let paths = discover_lua_files(library.root()).map_err(|diagnostic| {
            CliError::from_diagnostics("failed to discover API type library", vec![diagnostic])
        })?;
        for path in paths {
            if !library_paths.insert(path.clone()) {
                continue;
            }
            reject_symlink_path(library.root(), &path).map_err(CliError::usage)?;
            let source = read_source_file(&path).map_err(|diagnostic| {
                CliError::from_diagnostics("failed to read API type library", vec![diagnostic])
            })?;
            bytes = bytes.saturating_add(source.len());
            if source.len() > MAX_NATIVE_SOURCE_BYTES
                || bytes > MAX_NATIVE_PROJECT_BYTES
                || library_paths.len() > MAX_NATIVE_SOURCE_COUNT
            {
                return Err(CliError::usage(
                    "API type libraries exceed native project limits",
                ));
            }
            host.set_file_with_kind(path, source, AnalysisSourceKind::Lua);
        }
    }
    let excluded = workspace
        .output_roots()
        .iter()
        .filter(|output| {
            workspace
                .source_roots()
                .iter()
                .any(|source| output.starts_with(source) && *output != source)
        })
        .map(PathBuf::as_path)
        .collect::<Vec<_>>();
    let files = if !workspace.config_found()
        && workspace
            .primary_source_root()
            .symlink_metadata()
            .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
    {
        Vec::new()
    } else {
        discover_project_files(workspace, true, &excluded).map_err(|diagnostic| {
            CliError::from_diagnostics("failed to discover API workspace", vec![diagnostic])
        })?
    };
    let output_modules =
        crate::source::authored_output_lua_paths(workspace).map_err(|diagnostic| {
            CliError::from_diagnostics("failed to discover authored output Lua", vec![diagnostic])
        })?;
    host.set_authored_output_paths(output_modules.iter().cloned());
    let mut indexed = BTreeSet::new();
    for file in files
        .into_iter()
        .map(|file| file.path)
        .chain(output_modules)
    {
        if workspace.is_ignored(&file) || workspace.is_type_library_path(&file) {
            continue;
        }
        if let Some(diagnostic) = workspace.luau_adoption_diagnostic(&file) {
            return Err(CliError::from_diagnostics(
                "API workspace requires Luau migration",
                vec![diagnostic],
            ));
        }
        let kind = match workspace.source_classification(&file) {
            ProjectSourceKind::Typed | ProjectSourceKind::Declaration => AnalysisSourceKind::Tua,
            ProjectSourceKind::Lua => AnalysisSourceKind::Lua,
            ProjectSourceKind::Dialogue => AnalysisSourceKind::Dialogue,
            _ => continue,
        };
        reject_symlink_path(workspace.root(), &file).map_err(CliError::usage)?;
        let source = read_source_file(&file).map_err(|diagnostic| {
            CliError::from_diagnostics("failed to read API workspace", vec![diagnostic])
        })?;
        bytes = bytes.saturating_add(source.len());
        if source.len() > MAX_NATIVE_SOURCE_BYTES
            || bytes > MAX_NATIVE_PROJECT_BYTES
            || indexed.len() + library_paths.len() >= MAX_NATIVE_SOURCE_COUNT
        {
            return Err(CliError::usage(
                "Luau API workspace exceeds native source resource limits",
            ));
        }
        host.set_file_with_kind(&file, source, kind);
        indexed.insert(file);
    }
    if workspace.target().love_version.is_some() {
        host.refresh_asset_index_from_disk();
    }
    Ok(indexed.into_iter().collect())
}

pub(super) fn is_shader_input(path: &Path) -> bool {
    path.extension()
        .and_then(|value| value.to_str())
        .is_some_and(|extension| {
            tua_core::AssetLoaderKind::Shader
                .supported_extensions()
                .contains(&extension.to_ascii_lowercase().as_str())
        })
}

fn overlay_kind(
    workspace: &ProjectWorkspace,
    path: &Path,
) -> Result<Option<AnalysisSourceKind>, ApiError> {
    if !path.starts_with(workspace.root()) || workspace.is_ignored(path) {
        return Err(ApiError::invalid_params(
            "overlay path is outside the admitted workspace",
        ));
    }
    reject_symlink_path(workspace.root(), path).map_err(ApiError::invalid_params)?;
    let admitted = workspace
        .source_roots()
        .iter()
        .any(|root| path.starts_with(root))
        || workspace.is_type_library_path(path);
    if is_luaurc(path) && (admitted || path == workspace.root().join(".luaurc")) {
        return Ok(None);
    }
    if workspace.target().love_version.is_some()
        && is_shader_input(path)
        && !path.starts_with(workspace.root().join(".tua"))
        && !workspace
            .analysis_output_roots()
            .iter()
            .any(|root| path.starts_with(root))
    {
        return Ok(None);
    }
    if !admitted
        || workspace
            .analysis_output_roots()
            .iter()
            .any(|root| path.starts_with(root))
    {
        return Err(ApiError::invalid_params(
            "overlay path is not an admitted source input",
        ));
    }
    if let Some(diagnostic) = workspace.luau_adoption_diagnostic(path) {
        return Err(ApiError::invalid_params(diagnostic.message));
    }
    match workspace.source_classification(path) {
        ProjectSourceKind::Typed | ProjectSourceKind::Declaration => {
            Ok(Some(AnalysisSourceKind::Tua))
        }
        ProjectSourceKind::Lua => Ok(Some(AnalysisSourceKind::Lua)),
        ProjectSourceKind::Dialogue => Ok(Some(AnalysisSourceKind::Dialogue)),
        _ => Err(ApiError::invalid_params(
            "overlay must name a source document or .luaurc",
        )),
    }
}

pub(super) fn open_overlay(
    workspace: &ProjectWorkspace,
    host: &mut AnalysisHost,
    path: &Path,
    source: &str,
) -> Result<(), ApiError> {
    if is_loose_format_overlay(workspace, path) {
        // Store bytes for the explicit format request. A loose format
        // buffer does not become a module in the workspace frontend.
        return reject_symlink_path(workspace.root(), path).map_err(ApiError::invalid_params);
    }
    let kind = if workspace.source_classification(path) == ProjectSourceKind::Lua
        && workspace
            .analysis_output_roots()
            .iter()
            .any(|root| path.starts_with(root))
        && host.source_text(path).is_some()
    {
        reject_symlink_path(workspace.root(), path).map_err(ApiError::invalid_params)?;
        Some(AnalysisSourceKind::Lua)
    } else {
        overlay_kind(workspace, path)?
    };
    if source.len() > MAX_NATIVE_SOURCE_BYTES {
        return Err(ApiError::invalid_params("Luau overlay exceeds 1 MiB"));
    }
    if let Some(kind) = kind {
        let paths = host.file_paths();
        let bytes = paths
            .iter()
            .filter(|existing| existing.as_path() != path)
            .filter_map(|existing| host.source_text(existing))
            .map(str::len)
            .sum::<usize>()
            .saturating_add(source.len());
        if bytes > MAX_NATIVE_PROJECT_BYTES
            || paths.len() >= MAX_NATIVE_SOURCE_COUNT && !paths.iter().any(|item| item == path)
        {
            return Err(ApiError::invalid_params(
                "Luau overlay exceeds native project limits",
            ));
        }
        host.open_document_with_kind(path, source, kind);
    } else if is_shader_input(path) {
        host.set_shader_source_overlay(path, Some(source.to_owned()));
    } else {
        host.invalidate_luau_project_inputs();
    }
    Ok(())
}

pub(super) fn validate_overlay_collection(
    overlays: &BTreeMap<PathBuf, String>,
    path: &Path,
    source: &str,
) -> Result<(), ApiError> {
    let bytes = overlays
        .iter()
        .filter(|(existing, _)| existing.as_path() != path)
        .map(|(_, text)| text.len())
        .sum::<usize>()
        .saturating_add(source.len());
    if bytes > MAX_NATIVE_PROJECT_BYTES
        || overlays.len() >= MAX_NATIVE_SOURCE_COUNT && !overlays.contains_key(path)
    {
        return Err(ApiError::invalid_params(
            "Luau overlay collection exceeds resource limits",
        ));
    }
    Ok(())
}

pub(super) fn format_preview(
    workspace: &ProjectWorkspace,
    host: &AnalysisHost,
    path: &Path,
) -> Result<Value, ApiError> {
    let source = host
        .source_text(path)
        .ok_or_else(|| ApiError::invalid_params("path is not indexed"))?;
    let options = workspace.config().format.options();
    let result = match workspace.source_classification(path) {
        ProjectSourceKind::Typed | ProjectSourceKind::Declaration => {
            tua_core::formatter::format_luau_source(path, source, &options)
        }
        ProjectSourceKind::Lua => {
            tua_core::format_source(path, source, &options, ParsedLanguage::Lua)
        }
        ProjectSourceKind::Dialogue => {
            tua_core::format_source(path, source, &options, ParsedLanguage::Tua)
        }
        _ => {
            return Err(ApiError::invalid_params(
                "path is not a formattable source document",
            ))
        }
    };
    Ok(format_preview_json(path, source, result))
}
