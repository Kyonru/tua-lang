use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tua_core::ProjectConfig;
use tua_core::{
    AnalysisCacheStats, AnalysisHost as CoreAnalysisHost, AnalysisSourceKind, AssetInventory,
    AssetLoaderKind, Completion, CompletionAdaptiveStats, Diagnostic, DocumentSymbol, FoldingRange,
    FormatOptions, ModelCompletionContext, ModelCompletionValidation,
    ModelCompletionValidationRequest, ModuleLink, PatternCorpusBatchEntry, PatternCorpusBuildInput,
    PatternCorpusStats, PreparedInlineCompletion, ProjectModel, ProjectModelOptions,
    ProjectWorkspace, RetrievalLimits, SelectionRange, SemanticToken, SourcePosition, SourceSpan,
    TextEdit, VfsSourceKind, WorkspaceSymbol,
};

use tua_core::project_model::output_ownership::{
    ProjectOutputOwnership, MANIFEST as BUILD_MANIFEST,
};

use super::completion_stats::{
    completion_stats_enabled, current_epoch, file_scope_hash, load_completion_stats,
    remove_completion_stats, retain_observed_file_scopes, save_completion_stats,
};
use super::configuration::{SourceKind, WorkspaceSettings};
use super::uri::{is_untitled_uri, path_from_uri};

use tua_core::analysis::{
    luau_spike::LuauError,
    luau_standalone::{StandaloneLuauDocument, UNTITLED_SOURCE_ROOT},
};

#[path = "analysis_file_rename.rs"]
mod file_rename;

#[derive(Clone, Default)]
pub(super) struct AnalysisHost {
    core: CoreAnalysisHost,
    documents: HashMap<String, OpenDocument>,
    project_model: Option<ProjectModel>,
    project_model_error: Option<Diagnostic>,
    output_ownership: BTreeMap<PathBuf, Arc<Result<ProjectOutputOwnership, Diagnostic>>>,
    luau_inputs: BTreeMap<PathBuf, Arc<LuauEditorInputs>>,
    standalone_luau: BTreeMap<PathBuf, Result<StandaloneLuauDocument, LuauError>>,
    luau_shader_snapshots: Arc<std::sync::Mutex<BTreeMap<PathBuf, LuauShaderSnapshot>>>,
}

struct LuauEditorInputs {
    workspace: ProjectWorkspace,
    paths: Vec<PathBuf>,
    config_sources: BTreeMap<PathBuf, String>,
    definitions: Result<String, String>,
    effective: Result<tua_core::analysis::luau_project_config::EffectiveLuauConfig, String>,
    diagnostics: Vec<Diagnostic>,
    output_diagnostics: Vec<Diagnostic>,
}

impl LuauEditorInputs {
    fn has_typed_sources(&self) -> bool {
        self.workspace.config().language == tua_core::ProjectLanguage::Luau
            && self.paths.iter().any(|path| {
                path.starts_with(self.workspace.root())
                    && !self.workspace.is_ignored(path)
                    && !self.workspace.is_type_library_path(path)
                    && self.workspace.source_classification(path).is_typed()
            })
    }
}

struct LuauShaderSnapshot {
    revision: u64,
    complete: bool,
    catalog: Arc<tua_core::analysis::luau_shader::LuauShaderCatalog>,
    loaders: BTreeMap<PathBuf, Vec<tua_core::analysis::luau_shader::LuauShaderLoaderFact>>,
}

/// Immutable current-revision GLSL work from already checked native modules.
/// It owns no general-purpose type graph and never reads a shader from disk.
pub(super) struct ShaderBatch {
    pub(super) requests: Vec<tua_core::shader_validation::ShaderValidationRequest>,
    catalogs: Vec<Arc<tua_core::analysis::luau_shader::LuauShaderCatalog>>,
    sources: BTreeMap<PathBuf, Arc<str>>,
    configs: Vec<(PathBuf, tua_core::ProjectConfig)>,
    settings: WorkspaceSettings,
}

impl ShaderBatch {
    fn add_request(
        &mut self,
        request: tua_core::shader_validation::ShaderValidationRequest,
    ) -> Result<(), String> {
        if let Some(existing) = self.requests.iter_mut().find(|existing| {
            existing.asset.path == request.asset.path
                && existing.target == request.target
                && existing.mode == request.mode
                && existing.source == request.source
                && existing.source_origin == request.source_origin
                && existing.source_map == request.source_map
        }) {
            for reference in request.asset.references {
                if !existing.asset.references.contains(&reference) {
                    existing.asset.references.push(reference);
                }
            }
        } else {
            self.requests.push(request);
            tua_core::shader_validation::check_request_limits(&self.requests)?;
        }
        Ok(())
    }

    pub(super) fn owns(&self, path: &Path) -> bool {
        self.configs.iter().any(|(root, _)| path.starts_with(root))
    }

    pub(super) fn diagnostic(&self, diagnostic: Diagnostic) -> Option<(String, serde_json::Value)> {
        let (_, config) = self
            .configs
            .iter()
            .filter(|(root, _)| diagnostic.file.starts_with(root))
            .max_by_key(|(root, _)| root.components().count())?;
        let mut diagnostics = self
            .settings
            .apply_project_config(config.clone())
            .diagnostics
            .apply_severity_policy(vec![diagnostic]);
        let diagnostic = diagnostics.pop()?;
        let uri = super::uri::uri_from_path(&diagnostic.file);
        let source = self.sources.get(&diagnostic.file).map(AsRef::as_ref);
        let mut value =
            super::protocol::lsp_diagnostic_from_core(diagnostic.clone(), source.unwrap_or(""));
        if source.is_none() {
            let position = |line: usize, column: usize| {
                let character = self
                    .catalogs
                    .iter()
                    .find_map(|catalog| catalog.definition_source_line(&diagnostic.file, line))
                    .map(|text| {
                        text.chars()
                            .take(column.saturating_sub(1))
                            .map(char::len_utf16)
                            .sum::<usize>()
                    })
                    .unwrap_or_else(|| column.saturating_sub(1));
                serde_json::json!({"line": line.saturating_sub(1), "character": character})
            };
            value["range"] = serde_json::json!({
                "start": position(diagnostic.line, diagnostic.column),
                "end": position(diagnostic.end_line, diagnostic.end_column),
            });
        }
        Some((uri, value))
    }
}

#[derive(Clone, Debug)]
struct OpenDocument {
    path: PathBuf,
    source: String,
    config_root: Option<PathBuf>,
}

impl AnalysisHost {
    fn read_source_input(&mut self, path: &Path) -> std::io::Result<String> {
        if let Some(workspace) = self.luau_workspace_for_path(path) {
            let root = if path.starts_with(workspace.root()) {
                Some(workspace.root())
            } else {
                workspace
                    .require_roots()
                    .iter()
                    .map(PathBuf::as_path)
                    .chain(
                        workspace
                            .type_libraries()
                            .iter()
                            .map(|library| library.root()),
                    )
                    .filter(|root| path.starts_with(root))
                    .max_by_key(|root| root.components().count())
            };
            if let Some(root) = root {
                if let Err(error) = tua_core::path_security::reject_symlink_path(root, path) {
                    self.core.set_input_error(path, error.clone());
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::PermissionDenied,
                        error,
                    ));
                }
            }
        }
        tua_core::input_limits::read_source(path).inspect_err(|error| {
            self.core.set_input_error(path, error.to_string());
        })
    }
    pub(super) fn prepare_local_inline_completion(
        &self,
        path: &Path,
        include_project: bool,
        include_statistical: bool,
    ) -> Option<PreparedInlineCompletion> {
        if let Some(document) = self.standalone_luau.get(path) {
            return document.as_ref().ok()?.prepare_local_inline_completion();
        }
        self.core.prepare_local_inline_completion_with_sources(
            path,
            include_project,
            include_statistical,
        )
    }

    pub(super) fn adopted_model_context(
        &self,
        path: &Path,
        position: SourcePosition,
        budget: usize,
        cancellation: Option<&tua_core::analysis::luau_spike::LuauCancellation>,
    ) -> Result<Option<ModelCompletionContext>, tua_core::analysis::luau_spike::LuauError> {
        use tua_core::analysis::luau_spike::LuauError;
        if let Some(document) = self.standalone_luau.get(path) {
            return document
                .as_ref()
                .map_err(Clone::clone)?
                .model_completion_context(position, budget, self.core.revision(), cancellation);
        }
        let workspace = self
            .luau_workspace_for_path(path)
            .ok_or_else(|| LuauError::InvalidInput("no adopted workspace".into()))?;
        let inputs = self
            .luau_inputs
            .get(workspace.root())
            .ok_or_else(|| LuauError::InvalidInput("no captured workspace inputs".into()))?;
        if let Some(error) = inputs.diagnostics.first() {
            return Err(LuauError::InvalidInput(error.message.clone()));
        }
        self.core.luau_model_completion_context(
            workspace,
            path,
            position,
            budget,
            inputs
                .definitions
                .as_ref()
                .map_err(|error| LuauError::InvalidInput(error.clone()))?,
            inputs
                .effective
                .as_ref()
                .map_err(|error| LuauError::InvalidInput(error.clone()))?,
            cancellation,
        )
    }

    pub(super) fn adopted_validate_model(
        &self,
        path: &Path,
        request: ModelCompletionValidationRequest<'_>,
        cancellation: Option<&tua_core::analysis::luau_spike::LuauCancellation>,
    ) -> Result<ModelCompletionValidation, tua_core::analysis::luau_spike::LuauError> {
        use tua_core::analysis::luau_spike::LuauError;
        if let Some(document) = self.standalone_luau.get(path) {
            return document
                .as_ref()
                .map_err(Clone::clone)?
                .validate_model_completion(request, self.core.revision(), cancellation);
        }
        let workspace = self
            .luau_workspace_for_path(path)
            .ok_or_else(|| LuauError::InvalidInput("no adopted workspace".into()))?;
        let inputs = self
            .luau_inputs
            .get(workspace.root())
            .ok_or_else(|| LuauError::InvalidInput("no captured workspace inputs".into()))?;
        if let Some(error) = inputs.diagnostics.first() {
            return Err(LuauError::InvalidInput(error.message.clone()));
        }
        self.core.validate_luau_model_completion(
            workspace,
            path,
            request,
            inputs
                .definitions
                .as_ref()
                .map_err(|error| LuauError::InvalidInput(error.clone()))?,
            inputs
                .effective
                .as_ref()
                .map_err(|error| LuauError::InvalidInput(error.clone()))?,
            cancellation,
        )
    }

    pub(super) fn cache_stats(&self) -> AnalysisCacheStats {
        self.core.cache_stats()
    }

    /// Latest completed native session fact, not synthetic legacy warm counts.
    pub(super) fn luau_session_health(&self) -> serde_json::Value {
        {
            match self.core.luau_session_health() {
                Ok(Some(sessions)) => serde_json::json!({
                    "revision": self.core.revision(),
                    "sessions": sessions,
                }),
                Ok(None) => serde_json::json!({
                    "revision": self.core.revision(),
                    "busy": true,
                }),
                Err(error) => serde_json::json!({
                    "revision": self.core.revision(),
                    "error": error.to_string(),
                }),
            }
        }
    }

    pub(super) fn file_paths(&self) -> Vec<PathBuf> {
        self.core.file_paths()
    }

    pub(super) fn project_model_error(&self) -> Option<&Diagnostic> {
        self.project_model_error.as_ref()
    }

    pub(super) fn project_model(&self) -> Option<ProjectModel> {
        self.project_model.clone()
    }

    pub(super) fn has_luau_projects(&self) -> bool {
        self.project_model.as_ref().is_some_and(|model| {
            model
                .workspaces()
                .iter()
                .any(|workspace| workspace.config().language == tua_core::ProjectLanguage::Luau)
        })
    }

    pub(super) fn has_typed_asset_workspaces(&self) -> bool {
        self.luau_inputs
            .values()
            .any(|input| input.has_typed_sources())
    }

    pub(super) fn luau_workspace_for_path(&self, path: &Path) -> Option<&ProjectWorkspace> {
        let workspace = self.owning_workspace(path)?;
        (workspace.config().language == tua_core::ProjectLanguage::Luau
            || admitted_workspace_source_kind(workspace, path) == Some(SourceKind::Dialogue)
            || workspace.source_classification(path) == tua_core::ProjectSourceKind::Lua)
            .then_some(workspace)
    }

    pub(super) fn owning_workspace(&self, path: &Path) -> Option<&ProjectWorkspace> {
        workspace_owner_for_path(self.project_model.as_ref()?, path)
    }

    pub(super) fn is_luau_path(&self, path: &Path) -> bool {
        self.is_standalone_luau(path)
            || self.luau_workspace_for_path(path).is_some_and(|workspace| {
                workspace.source_classification(path) != tua_core::ProjectSourceKind::Other
                    || self.is_output_manifest_path(path)
            })
    }

    pub(super) fn luau_adoption_diagnostic(&self, path: &Path) -> Option<Diagnostic> {
        if self.is_standalone_luau(path) || self.project_model_error.is_some() {
            return None;
        }
        if let Some(workspace) = self
            .project_model
            .as_ref()
            .and_then(|model| workspace_owner_for_path(model, path))
        {
            return if workspace.is_ignored(path) {
                None
            } else {
                workspace.luau_adoption_diagnostic(path)
            };
        }
        (path.extension().is_some_and(|extension| extension == "tua"))
            .then(|| tua_core::project_model::luau_adoption_required(path))
    }

    pub(super) fn is_standalone_luau(&self, path: &Path) -> bool {
        self.standalone_luau.contains_key(path)
    }

    fn set_standalone_luau(&mut self, _uri: &str, _settings: &WorkspaceSettings) -> bool {
        {
            let Some(document) = self.documents.get(_uri) else {
                return false;
            };
            let path = &document.path;
            if !self.selects_standalone_luau(document)
                && !self.selects_standalone_stock_source(document, _settings)
            {
                if self.standalone_luau.remove(path).is_some() {
                    self.core.invalidate_luau_project_inputs();
                }
                return false;
            }
            if let Some(Ok(active)) = self.standalone_luau.get_mut(path) {
                if active.source() == Some(document.source.as_str()) {
                    return true;
                }
                active.set_source(document.source.clone());
            } else {
                let config = path.with_file_name(".luaurc");
                let overlay = self
                    .documents
                    .values()
                    .find(|document| document.path == config)
                    .map(|document| document.source.as_str());
                self.standalone_luau.insert(
                    path.clone(),
                    StandaloneLuauDocument::with_config(
                        path,
                        document.source.clone(),
                        overlay,
                        _settings.apply_project_config(ProjectConfig::default()),
                    ),
                );
                if self.core.source_text(path).is_some() {
                    self.core.remove_file(path);
                }
            }
            // Keep native completion, code lens and call hierarchy values
            // tied to the same document version as adopted project values.
            self.core.invalidate_luau_project_inputs();
            true
        }
    }

    pub(super) fn is_standalone_luau_config(&self, path: &Path) -> bool {
        is_luaurc_path(path)
            && self
                .standalone_luau
                .keys()
                .any(|entry| entry.parent() == path.parent())
    }

    pub(super) fn invalidate_standalone_luau_settings(&mut self) {
        if !self.standalone_luau.is_empty() {
            self.standalone_luau.clear();
            self.core.invalidate_luau_project_inputs();
        }
    }

    pub(super) fn refresh_standalone_luau_configuration(
        &mut self,
        _path: &Path,
        _settings: &WorkspaceSettings,
    ) -> bool {
        if self.is_standalone_luau_config(_path) {
            let affected = self
                .documents
                .iter()
                .filter(|(_, document)| {
                    document.path.parent() == _path.parent()
                        && self.is_standalone_luau(&document.path)
                })
                .map(|(uri, document)| (uri.clone(), document.path.clone()))
                .collect::<Vec<_>>();
            for (uri, path) in affected {
                self.standalone_luau.remove(&path);
                self.set_standalone_luau(&uri, _settings);
            }
            return true;
        }
        false
    }

    fn is_workspace_luaurc(&self, path: &Path) -> bool {
        is_luaurc_path(path) && self.owning_workspace(path).is_some()
    }

    pub(super) fn is_luau_typed_path(&self, path: &Path) -> bool {
        self.luau_workspace_for_path(path).is_some_and(|workspace| {
            matches!(
                workspace.source_classification(path),
                tua_core::ProjectSourceKind::Typed | tua_core::ProjectSourceKind::Declaration
            )
        })
    }

    pub(super) fn has_unmarked_workspaces(&self) -> bool {
        self.project_model.as_ref().is_none_or(|model| {
            model.workspaces().is_empty()
                || model.workspaces().iter().any(|workspace| {
                    workspace.config().language == tua_core::ProjectLanguage::Unmarked
                })
        })
    }

    fn refresh_output_ownership(&mut self) {
        let mut authored = BTreeSet::new();
        self.output_ownership = self
            .project_model
            .as_ref()
            .into_iter()
            .flat_map(|model| model.workspaces())
            .map(|workspace| {
                let capture = (|| {
                    let ownership = ProjectOutputOwnership::load(workspace)?;
                    authored.extend(ownership.authored_lua_paths(workspace)?);
                    Ok::<_, std::io::Error>(ownership)
                })();
                (
                    workspace.root().to_path_buf(),
                    Arc::new(capture.map_err(|error| {
                        Diagnostic::error(
                            workspace.primary_output_root().join(BUILD_MANIFEST),
                            1,
                            1,
                            error.to_string(),
                        )
                        .with_code(tua_core::DiagnosticCode::CONFIG_IO)
                    })),
                )
            })
            .collect();
        self.core.set_authored_output_paths(authored);
    }

    fn refresh_authored_output_path(&mut self, path: &Path, source: Option<&str>) {
        let admitted = self.luau_workspace_for_path(path).is_some_and(|workspace| {
            workspace
                .analysis_output_roots()
                .iter()
                .any(|root| path.starts_with(root))
                && workspace.source_classification(path) == tua_core::ProjectSourceKind::Lua
                && !workspace.is_ignored(path)
                && source.is_some_and(|source| !self.is_owned_output_text(path, source))
                && tua_core::path_security::reject_symlink_path(workspace.root(), path).is_ok()
                && path.is_file()
        });
        self.core.set_authored_output_path(path, admitted);
    }

    fn is_owned_output_text(&self, path: &Path, source: &str) -> bool {
        self.luau_workspace_for_path(path)
            .and_then(|workspace| self.output_ownership.get(workspace.root()))
            .and_then(|ownership| ownership.as_ref().as_ref().ok())
            .is_some_and(|ownership| ownership.matches_captured_bytes(path, source.as_bytes()))
    }

    pub(super) fn is_output_manifest_path(&self, path: &Path) -> bool {
        self.owning_workspace(path).is_some_and(|workspace| {
            self.output_ownership.contains_key(workspace.root())
                && path == workspace.primary_output_root().join(BUILD_MANIFEST)
        })
    }

    /// Capture configuration at input boundaries, not from a semantic worker.
    /// Source text edits leave this immutable workspace input set unchanged.
    fn refresh_luau_inputs(&mut self, force: bool) {
        use tua_core::analysis::luau_definitions::{
            generate_project_definitions, project_luau_settings,
        };
        use tua_core::analysis::luau_project_config::effective_luau_config;
        if self.project_model_error.is_some() {
            self.luau_inputs.clear();
            return;
        }
        let Some(model) = self.project_model.as_ref() else {
            self.luau_inputs.clear();
            return;
        };
        let paths = self.core.file_paths();
        let overlays = self
            .documents
            .values()
            .filter(|document| is_luaurc_path(&document.path))
            .map(|document| (document.path.clone(), document.source.clone()))
            .collect::<BTreeMap<_, _>>();
        let mut next = BTreeMap::new();
        let mut changed = false;
        for workspace in model.workspaces() {
            let root = workspace.root().to_path_buf();
            let mut paths = paths
                .iter()
                .filter(|path| {
                    workspace_owner_for_path(model, path).is_some_and(|owner| owner.root() == root)
                })
                .cloned()
                .collect::<Vec<_>>();
            let adopted = workspace.config().language == tua_core::ProjectLanguage::Luau;
            if !adopted && paths.is_empty() {
                continue;
            }
            paths.sort();
            paths.dedup();
            let previous = self.luau_inputs.get(&root);
            if !force
                && previous
                    .is_some_and(|input| input.workspace == *workspace && input.paths == paths)
            {
                next.insert(root, Arc::clone(previous.unwrap()));
                continue;
            }
            let definitions = generate_project_definitions(workspace.config());
            let mut diagnostics = Vec::new();
            if let Some(Err(error)) = self.output_ownership.get(&root).map(Arc::as_ref) {
                diagnostics.push(error.clone());
            }
            let output_diagnostics = if adopted {
                match workspace.plan_luau_outputs(paths.iter().cloned(), []) {
                    Ok(plan) => plan
                        .conflicts
                        .into_iter()
                        .filter_map(|conflict| {
                            let file = conflict.sources.first()?;
                            Some(
                                Diagnostic::error(
                                    file,
                                    1,
                                    1,
                                    format!(
                                        "Conflicting Luau output paths: {}; sources: {}",
                                        conflict
                                            .outputs
                                            .iter()
                                            .map(|path| path.display().to_string())
                                            .collect::<Vec<_>>()
                                            .join(", "),
                                        conflict
                                            .sources
                                            .iter()
                                            .map(|path| path.display().to_string())
                                            .collect::<Vec<_>>()
                                            .join(", ")
                                    ),
                                )
                                .with_code(tua_core::DiagnosticCode::EMIT_OUTPUT_COLLISION),
                            )
                        })
                        .collect(),
                    Err(error) => {
                        vec![
                            Diagnostic::error(workspace.config_path(), 1, 1, error.to_string())
                                .with_code(tua_core::DiagnosticCode::CONFIG_PARSE),
                        ]
                    }
                }
            } else {
                Vec::new()
            };
            let config_sources = workspace.luau_config_sources(&paths, &overlays);
            let (config_sources, effective) = match config_sources {
                Ok(config_sources) => {
                    let effective = effective_luau_config(
                        workspace,
                        &config_sources,
                        &paths,
                        &project_luau_settings(workspace.config()),
                    )
                    .map_err(|error| error.to_string());
                    if let Ok(effective) = &effective {
                        for diagnostic in &effective.diagnostics {
                            let mut error =
                                Diagnostic::error(&diagnostic.path, 1, 1, &diagnostic.message)
                                    .with_code(tua_core::DiagnosticCode::CONFIG_PARSE);
                            if let Some(span) = diagnostic.span.and_then(|span| {
                                config_sources
                                    .get(&diagnostic.path)
                                    .and_then(|source| span.to_source_span(source))
                            }) {
                                error = error.with_range(
                                    span.start.line,
                                    span.start.column,
                                    span.end.line,
                                    span.end.column,
                                );
                            }
                            diagnostics.push(error);
                        }
                    }
                    (config_sources, effective)
                }
                Err(diagnostic) => {
                    let message = diagnostic.message.clone();
                    diagnostics.push(diagnostic);
                    (BTreeMap::new(), Err(message))
                }
            };
            changed |= previous.is_none_or(|input| {
                input.workspace != *workspace
                    || input.paths != paths
                    || input.config_sources != config_sources
                    || input.diagnostics != diagnostics
                    || input.output_diagnostics != output_diagnostics
                    || input.definitions != definitions
            });
            next.insert(
                root,
                Arc::new(LuauEditorInputs {
                    workspace: workspace.clone(),
                    paths,
                    config_sources,
                    definitions,
                    effective,
                    diagnostics,
                    output_diagnostics,
                }),
            );
        }
        changed |= next.len() != self.luau_inputs.len();
        self.luau_inputs = next;
        if changed {
            self.core.invalidate_luau_project_inputs();
        }
    }

    pub(super) fn adopted_i18n_catalog(
        &self,
        workspace: &tua_core::ProjectWorkspace,
    ) -> Result<
        Option<std::sync::Arc<tua_core::analysis::luau_i18n::LuauI18nCatalog>>,
        tua_core::analysis::luau_spike::LuauError,
    > {
        self.core.luau_localization_catalog(workspace)
    }

    pub(super) fn localization_proposals(
        &self,
        workspace: &tua_core::ProjectWorkspace,
        changes: &[tua_core::TranslationChange],
    ) -> Result<Vec<tua_core::TranslationProposal>, tua_core::analysis::luau_spike::LuauError> {
        self.core.luau_translation_proposals(workspace, changes)
    }

    pub(super) fn dialogue_production(
        &self,
        workspace: &tua_core::ProjectWorkspace,
        selected: Option<&Path>,
        locale: Option<&str>,
    ) -> Result<
        tua_core::dialogue_asset::production::DialogueProduction,
        tua_core::analysis::luau_spike::LuauError,
    > {
        let project = self.core.luau_dialogue_project(workspace)?;
        let catalog = self.core.luau_localization_catalog(workspace)?;
        project
            .production(
                workspace.primary_source_root(),
                selected,
                locale,
                catalog.as_deref(),
            )
            .map_err(tua_core::analysis::luau_spike::LuauError::InvalidInput)
    }

    pub(super) fn adopted_i18n_references(
        &self,
        analysis: &tua_core::analysis::luau_project::LuauProjectAnalysis,
        key: &str,
        declarations: bool,
    ) -> Option<Vec<tua_core::Reference>> {
        self.core.luau_i18n_references(
            analysis,
            self.luau_workspace_for_path(&analysis.analysis.entry)?,
            key,
            declarations,
        )
    }

    pub(super) fn adopted_i18n_rename(
        &self,
        analysis: &tua_core::analysis::luau_project::LuauProjectAnalysis,
        key: &str,
        replacement: &str,
    ) -> Option<tua_core::RenameEdit> {
        self.core.luau_i18n_rename(
            analysis,
            self.luau_workspace_for_path(&analysis.analysis.entry)?,
            key,
            replacement,
        )
    }

    pub(super) fn adopted_i18n_quick_fixes(
        &self,
        analysis: &tua_core::analysis::luau_project::LuauProjectAnalysis,
        selection: SourceSpan,
    ) -> Vec<tua_core::CodeAction> {
        self.luau_workspace_for_path(&analysis.analysis.entry)
            .map_or_else(Vec::new, |workspace| {
                self.core
                    .luau_i18n_quick_fixes(analysis, workspace, selection)
            })
    }

    pub(super) fn adopted_diagnostics_for_analysis(
        &self,
        analysis: &tua_core::analysis::luau_project::LuauProjectAnalysis,
    ) -> Vec<Diagnostic> {
        if let Some(Ok(document)) = self.standalone_luau.get(&analysis.analysis.entry) {
            return document.diagnostics_for(analysis);
        }
        self.luau_workspace_for_path(&analysis.analysis.entry)
            .map(|workspace| self.core.luau_project_diagnostics(analysis, workspace))
            .unwrap_or_default()
    }

    pub(super) fn adopted_missing_require_actions(
        &self,
        analysis: &tua_core::analysis::luau_project::LuauProjectAnalysis,
        selection: SourceSpan,
        diagnostics: &[Diagnostic],
    ) -> Result<Vec<tua_core::CodeAction>, tua_core::analysis::luau_spike::LuauError> {
        let Some(workspace) = self.luau_workspace_for_path(&analysis.analysis.entry) else {
            return Ok(Vec::new());
        };
        self.core
            .luau_missing_require_actions(workspace, analysis, selection, diagnostics)
    }

    pub(super) fn adopted_type_import_actions(
        &self,
        analysis: &tua_core::analysis::luau_project::LuauProjectAnalysis,
        selection: SourceSpan,
        diagnostics: &[Diagnostic],
        cancellation: &tua_core::analysis::luau_spike::LuauCancellation,
    ) -> Result<Vec<tua_core::CodeAction>, tua_core::analysis::luau_spike::LuauError> {
        use tua_core::analysis::luau_spike::LuauError;
        if self.is_standalone_luau(&analysis.analysis.entry) {
            return Ok(Vec::new());
        }
        let workspace = self
            .luau_workspace_for_path(&analysis.analysis.entry)
            .ok_or_else(|| LuauError::InvalidInput("Missing type import workspace".into()))?;
        let inputs = self.luau_inputs.get(workspace.root()).ok_or_else(|| {
            LuauError::InvalidInput("Missing type import workspace inputs".into())
        })?;
        let definitions = inputs
            .definitions
            .as_ref()
            .map_err(|error| LuauError::InvalidInput(error.clone()))?;
        let effective = inputs
            .effective
            .as_ref()
            .map_err(|error| LuauError::InvalidInput(error.clone()))?;
        self.core.luau_type_import_actions(
            workspace,
            analysis,
            selection,
            diagnostics,
            definitions,
            effective,
            Some(cancellation),
        )
    }

    pub(super) fn adopted_type_import_completions(
        &self,
        analysis: &tua_core::analysis::luau_project::LuauProjectAnalysis,
        context: &tua_core::analysis::luau_spike::LuauTypeImportCompletionContext,
        cancellation: &tua_core::analysis::luau_spike::LuauCancellation,
    ) -> Result<(Vec<Completion>, bool), LuauError> {
        let Some(workspace) = self.luau_workspace_for_path(&analysis.analysis.entry) else {
            return Ok((Vec::new(), false));
        };
        let inputs = self.luau_inputs.get(workspace.root()).ok_or_else(|| {
            LuauError::InvalidInput("Missing type import completion workspace".into())
        })?;
        let definitions = inputs
            .definitions
            .as_ref()
            .map_err(|error| LuauError::InvalidInput(error.clone()))?;
        let effective = inputs
            .effective
            .as_ref()
            .map_err(|error| LuauError::InvalidInput(error.clone()))?;
        self.core.luau_type_import_completions(
            workspace,
            analysis,
            context,
            definitions,
            effective,
            Some(cancellation),
        )
    }

    pub(super) fn adopted_value_import_completions(
        &self,
        analysis: &tua_core::analysis::luau_project::LuauProjectAnalysis,
        context: &tua_core::analysis::luau_spike::LuauValueImportCompletionContext,
        cancellation: &tua_core::analysis::luau_spike::LuauCancellation,
    ) -> Result<(Vec<Completion>, bool), LuauError> {
        let Some(workspace) = self.luau_workspace_for_path(&analysis.analysis.entry) else {
            return Ok((context.completions().collect(), context.existing_incomplete));
        };
        let inputs = self.luau_inputs.get(workspace.root()).ok_or_else(|| {
            LuauError::InvalidInput("Missing value import completion workspace inputs".into())
        })?;
        let definitions = inputs
            .definitions
            .as_ref()
            .map_err(|error| LuauError::InvalidInput(error.clone()))?;
        let effective = inputs
            .effective
            .as_ref()
            .map_err(|error| LuauError::InvalidInput(error.clone()))?;
        self.core.luau_value_import_completions(
            workspace,
            analysis,
            context,
            definitions,
            effective,
            Some(cancellation),
        )
    }

    pub(super) fn adopted_inspections(
        &self,
        analysis: &tua_core::analysis::luau_project::LuauProjectAnalysis,
        position: Option<SourcePosition>,
    ) -> Vec<tua_core::InspectorItem> {
        self.luau_workspace_for_path(&analysis.analysis.entry)
            .map(|workspace| self.core.adopted_inspections(analysis, workspace, position))
            .unwrap_or_default()
    }

    pub(super) fn adopted_asset_hover(
        &self,
        analysis: &tua_core::analysis::luau_project::LuauProjectAnalysis,
        position: SourcePosition,
    ) -> Option<tua_core::Hover> {
        self.core.adopted_asset_hover(
            analysis,
            self.luau_workspace_for_path(&analysis.analysis.entry)?,
            position,
        )
    }

    pub(super) fn adopted_asset_completions(
        &self,
        analysis: &tua_core::analysis::luau_project::LuauProjectAnalysis,
        position: SourcePosition,
    ) -> Option<Vec<Completion>> {
        self.core.adopted_asset_completions(
            analysis,
            self.luau_workspace_for_path(&analysis.analysis.entry)?,
            position,
        )
    }

    pub(super) fn adopted_asset_definition(
        &self,
        analysis: &tua_core::analysis::luau_project::LuauProjectAnalysis,
        position: SourcePosition,
    ) -> Option<tua_core::Definition> {
        self.core.adopted_asset_definition(
            analysis,
            self.luau_workspace_for_path(&analysis.analysis.entry)?,
            position,
        )
    }

    pub(super) fn adopted_asset_references(
        &self,
        analysis: &tua_core::analysis::luau_project::LuauProjectAnalysis,
        position: SourcePosition,
        cancellation: &tua_core::analysis::luau_spike::LuauCancellation,
    ) -> Result<Option<Vec<tua_core::Reference>>, LuauError> {
        let Some(workspace) = self.luau_workspace_for_path(&analysis.analysis.entry) else {
            return Ok(None);
        };
        let Some(mut references) =
            self.core
                .adopted_asset_references(analysis, workspace, position, || {
                    let inputs = self.luau_inputs.get(workspace.root()).ok_or_else(|| {
                        LuauError::Transport("Missing adopted asset workspace inputs".into())
                    })?;
                    self.qualify_asset_workspace(inputs, cancellation)
                })?
        else {
            return Ok(None);
        };
        references.retain(|reference| {
            self.owning_workspace(&reference.path)
                .is_some_and(|owner| owner.root() == workspace.root())
        });
        if cancellation.is_cancelled() {
            return Err(LuauError::Cancelled);
        }
        Ok(Some(references))
    }

    pub(super) fn stock_luajit_asset_metadata(
        &self,
        path: &Path,
        position: SourcePosition,
        cancellation: &tua_core::analysis::luau_spike::LuauCancellation,
    ) -> Result<Option<tua_core::AssetMetadata>, LuauError> {
        let Some(workspace) = self.stock_lua_workspace(path) else {
            return Ok(None);
        };
        self.core
            .stock_luajit_asset_metadata(workspace, path, position, Some(cancellation))
    }

    pub(super) fn indexed_asset_definition(
        &self,
        metadata: &tua_core::AssetMetadata,
    ) -> Option<tua_core::Definition> {
        self.core.indexed_asset_definition(metadata)
    }

    pub(super) fn stock_lua_asset_references(
        &self,
        path: &Path,
        metadata: &tua_core::AssetMetadata,
        cancellation: &tua_core::analysis::luau_spike::LuauCancellation,
    ) -> Result<Vec<tua_core::Reference>, LuauError> {
        let workspace = self
            .stock_lua_workspace(path)
            .ok_or_else(|| LuauError::InvalidInput("Missing stock asset workspace".into()))?;
        let owns = |candidate: &Path| {
            self.owning_workspace(candidate)
                .is_some_and(|owner| owner.root() == workspace.root())
        };
        let mut references = if workspace.config().language == tua_core::ProjectLanguage::Luau {
            self.core
                .adopted_asset_references_for_metadata(workspace, metadata, || {
                    let inputs = self.luau_inputs.get(workspace.root()).ok_or_else(|| {
                        LuauError::Transport("Missing adopted asset workspace inputs".into())
                    })?;
                    self.qualify_asset_workspace(inputs, cancellation)
                })?
        } else {
            self.core
                .stock_lua_asset_references(workspace, metadata, owns)?
        };
        references.retain(|reference| owns(&reference.path));
        if cancellation.is_cancelled() {
            return Err(LuauError::Cancelled);
        }
        Ok(references)
    }

    pub(super) fn luau_module_graphs(
        &self,
        cancellation: &tua_core::analysis::luau_spike::LuauCancellation,
    ) -> Result<
        Vec<tua_core::analysis::luau_module_graph::LuauModuleGraph>,
        tua_core::analysis::luau_spike::LuauError,
    > {
        use tua_core::analysis::luau_spike::LuauError;
        let mut graphs = Vec::new();
        if let Some(error) = &self.project_model_error {
            return Err(LuauError::InvalidInput(error.message.clone()));
        }
        for inputs in self.luau_inputs.values() {
            if let Some(error) = inputs.diagnostics.first() {
                return Err(LuauError::InvalidInput(error.message.clone()));
            }
            graphs.push(
                self.core.luau_module_graph(
                    &inputs.workspace,
                    inputs.paths.iter().cloned(),
                    inputs
                        .definitions
                        .as_ref()
                        .map_err(|error| LuauError::InvalidInput(error.clone()))?,
                    inputs
                        .effective
                        .as_ref()
                        .map_err(|error| LuauError::InvalidInput(error.clone()))?,
                    Some(cancellation),
                )?,
            );
        }
        Ok(graphs)
    }

    pub(super) fn luau_workspace_symbols(
        &self,
        query: &str,
        cancellation: &tua_core::analysis::luau_spike::LuauCancellation,
    ) -> Result<Vec<WorkspaceSymbol>, tua_core::analysis::luau_spike::LuauError> {
        use tua_core::analysis::luau_spike::LuauError;
        if let Some(error) = self.project_model_error.as_ref() {
            return Err(LuauError::InvalidInput(error.message.clone()));
        }
        let mut result = Vec::new();
        if let Some(model) = self.project_model.as_ref() {
            for workspace in model.workspaces() {
                let symbols =
                    self.core
                        .luau_workspace_symbols(workspace, query, Some(cancellation))?;
                result.extend(symbols.into_iter().filter(|symbol| {
                    workspace_owner_for_path(model, &symbol.path)
                        .is_some_and(|owner| owner.root() == workspace.root())
                }));
                if result.len() > 8192 {
                    return Err(LuauError::InvalidInput(
                        "Workspace symbol query exceeds 8192 matches; use a narrower query".into(),
                    ));
                }
            }
        }
        Ok(result)
    }

    pub(super) fn dialogue_quick_fixes(
        &self,
        path: &Path,
        source: &str,
        selection: tua_core::AssistRange,
    ) -> Vec<tua_core::Assist> {
        tua_core::dialogue_asset::assists::quick_fixes(path, source, selection, || {
            self.dialogue_text_ids(path, source)
        })
    }

    pub(super) fn dialogue_text_ids(&self, path: &Path, source: &str) -> Option<BTreeSet<String>> {
        use tua_core::dialogue_asset::assists::text_ids;
        let mut reserved = text_ids(source).map(str::to_owned).collect::<BTreeSet<_>>();
        let Some(workspace) = self.luau_workspace_for_path(path) else {
            return Some(reserved);
        };
        let inputs = self.luau_inputs.get(workspace.root())?;
        let paths = inputs
            .paths
            .iter()
            .cloned()
            .chain(self.core.file_paths())
            .collect::<BTreeSet<_>>();
        for other in paths {
            if other == path
                || other
                    .extension()
                    .is_none_or(|extension| extension != "tdialogue")
                || self.owning_workspace(&other).map(ProjectWorkspace::root)
                    != Some(workspace.root())
                || workspace.is_ignored(&other)
                || !workspace
                    .source_roots()
                    .iter()
                    .any(|root| other.starts_with(root))
            {
                continue;
            }
            // A missing capture cannot establish project-unique text IDs.
            let text = self.luau_source_text(&other)?;
            reserved.extend(text_ids(text).map(str::to_owned));
        }
        Some(reserved)
    }

    pub(super) fn dialogue_project(
        &self,
        path: &Path,
    ) -> Result<
        std::sync::Arc<tua_core::dialogue_asset::project::DialogueProject>,
        tua_core::analysis::luau_spike::LuauError,
    > {
        let workspace = self.luau_workspace_for_path(path).ok_or_else(|| {
            tua_core::analysis::luau_spike::LuauError::InvalidInput(
                "Dialogue project is outside the captured workspace".into(),
            )
        })?;
        self.core.luau_dialogue_project(workspace)
    }

    pub(super) fn dialogue_playtest_plan(
        &self,
        path: &Path,
        cancellation: &tua_core::analysis::luau_spike::LuauCancellation,
    ) -> Result<
        tua_core::dialogue_asset::playtest::PlaytestPlan,
        tua_core::analysis::luau_spike::LuauError,
    > {
        use tua_core::analysis::luau_spike::LuauError;
        let workspace = self.luau_workspace_for_path(path).ok_or_else(|| {
            LuauError::InvalidInput("Open a dialogue inside its Tua project".into())
        })?;
        let inputs = self.luau_inputs.get(workspace.root()).ok_or_else(|| {
            LuauError::InvalidInput("Missing captured Luau workspace inputs".into())
        })?;
        if let Some(error) = inputs.diagnostics.first() {
            return Err(LuauError::InvalidInput(error.message.clone()));
        }
        self.core.luau_dialogue_playtest_plan(
            workspace,
            path,
            inputs
                .definitions
                .as_ref()
                .map_err(|error| LuauError::InvalidInput(error.clone()))?,
            inputs
                .effective
                .as_ref()
                .map_err(|error| LuauError::InvalidInput(error.clone()))?,
            cancellation,
        )
    }

    pub(super) fn luau_dialogue_facts(
        &self,
        path: &Path,
        position: Option<SourcePosition>,
        cancellation: &tua_core::analysis::luau_spike::LuauCancellation,
    ) -> Result<
        tua_core::analysis::luau_dialogue_contracts::LuauDialogueEditorFacts,
        tua_core::analysis::luau_spike::LuauError,
    > {
        use tua_core::analysis::luau_spike::LuauError;
        if let Some(document) = self.standalone_luau.get(path) {
            return document
                .as_ref()
                .map_err(Clone::clone)?
                .dialogue_editor_facts(position, cancellation);
        }
        let workspace = self.luau_workspace_for_path(path).ok_or_else(|| {
            LuauError::InvalidInput("Dialogue document is outside the captured workspace".into())
        })?;
        let inputs = self.luau_inputs.get(workspace.root()).ok_or_else(|| {
            LuauError::InvalidInput("missing captured Luau workspace inputs".into())
        })?;
        if let Some(error) = inputs.diagnostics.first() {
            return Err(LuauError::InvalidInput(error.message.clone()));
        }
        let definitions = inputs
            .definitions
            .as_ref()
            .map_err(|error| LuauError::InvalidInput(error.clone()))?;
        let effective = inputs
            .effective
            .as_ref()
            .map_err(|error| LuauError::InvalidInput(error.clone()))?;
        self.core.luau_dialogue_editor_facts(
            workspace,
            path,
            position,
            definitions,
            effective,
            Some(cancellation),
        )
    }

    pub(super) fn dialogue_character_casts(
        &self,
        path: &Path,
        query: tua_core::analysis::luau_dialogue_contracts::LuauDialogueCastQuery<'_>,
        cancellation: &tua_core::analysis::luau_spike::LuauCancellation,
    ) -> Result<
        tua_core::analysis::luau_dialogue_contracts::LuauDialogueCastPage,
        tua_core::analysis::luau_spike::LuauError,
    > {
        use tua_core::analysis::luau_spike::LuauError;
        let workspace = self
            .luau_workspace_for_path(path)
            .ok_or_else(|| LuauError::InvalidInput("Open a dialogue inside its project".into()))?;
        let inputs = self.luau_inputs.get(workspace.root()).ok_or_else(|| {
            LuauError::InvalidInput("Missing captured Luau workspace inputs".into())
        })?;
        if let Some(error) = inputs.diagnostics.first() {
            return Err(LuauError::InvalidInput(error.message.clone()));
        }
        self.core.luau_dialogue_casts(
            workspace,
            path,
            query,
            inputs
                .definitions
                .as_ref()
                .map_err(|error| LuauError::InvalidInput(error.clone()))?,
            inputs
                .effective
                .as_ref()
                .map_err(|error| LuauError::InvalidInput(error.clone()))?,
            Some(cancellation),
        )
    }

    pub(super) fn dialogue_proposal_diagnostics(
        &self,
        path: &Path,
        source: &str,
        cancellation: &tua_core::analysis::luau_spike::LuauCancellation,
    ) -> Result<Vec<Diagnostic>, tua_core::analysis::luau_spike::LuauError> {
        use tua_core::analysis::luau_spike::LuauError;
        let workspace = self
            .luau_workspace_for_path(path)
            .ok_or_else(|| LuauError::InvalidInput("Open an adopted dialogue project".into()))?;
        let inputs = self
            .luau_inputs
            .get(workspace.root())
            .ok_or_else(|| LuauError::InvalidInput("Missing captured project inputs".into()))?;
        if let Some(error) = inputs.diagnostics.first() {
            return Err(LuauError::InvalidInput(error.message.clone()));
        }
        let definitions = inputs
            .definitions
            .as_ref()
            .map_err(|error| LuauError::InvalidInput(error.clone()))?;
        let effective = inputs
            .effective
            .as_ref()
            .map_err(|error| LuauError::InvalidInput(error.clone()))?;
        self.core.luau_dialogue_proposal_diagnostics(
            workspace,
            path,
            source,
            definitions,
            effective,
            cancellation,
        )
    }

    pub(super) fn luau_analysis(
        &self,
        path: &Path,
        queries: &[tua_core::analysis::luau_spike::LuauQuery],
        cancellation: &tua_core::analysis::luau_spike::LuauCancellation,
    ) -> Result<
        tua_core::analysis::luau_project::LuauProjectAnalysis,
        tua_core::analysis::luau_spike::LuauError,
    > {
        use tua_core::analysis::luau_spike::LuauError;
        if let Some(document) = self.standalone_luau.get(path) {
            return document.as_ref().map_err(Clone::clone)?.analyze(
                queries,
                Some(cancellation),
                true,
            );
        }
        if let Some(error) = self.project_model_error.as_ref() {
            return Err(LuauError::InvalidInput(error.message.clone()));
        }
        let workspace = self.luau_workspace_for_path(path).ok_or_else(|| {
            LuauError::InvalidInput("document is not in an adopted workspace".into())
        })?;
        let inputs = self.luau_inputs.get(workspace.root()).ok_or_else(|| {
            LuauError::InvalidInput("missing captured Luau workspace inputs".into())
        })?;
        if !inputs.diagnostics.is_empty() {
            return Err(LuauError::InvalidInput(
                inputs.diagnostics[0].message.clone(),
            ));
        }
        let definitions = inputs
            .definitions
            .as_ref()
            .map_err(|error| LuauError::InvalidInput(error.clone()))?;
        let effective = inputs
            .effective
            .as_ref()
            .map_err(|error| LuauError::InvalidInput(error.clone()))?;
        let minimal = !queries.is_empty()
            && queries
                .iter()
                .all(tua_core::analysis::luau_spike::LuauQuery::supports_minimal_response);
        let result = if minimal {
            self.core.luau_editor_cursor_analysis(
                workspace,
                path,
                queries,
                definitions,
                effective,
                Some(cancellation),
            )?
        } else {
            self.core.luau_editor_analysis(
                workspace,
                path,
                queries,
                definitions,
                effective,
                Some(cancellation),
            )?
        };
        // A diagnostic/query already ran the one retained Frontend. The
        // native boundary supplies all clean actually checked loader facts;
        // idle asset qualification visits only dirty disconnected candidates
        // in this same retained session when current coverage is incomplete.
        let revision = result.analysis.revision();
        let checked = result.analysis.status == tua_core::analysis::luau_spike::LuauStatus::Checked;
        let mut snapshots = self
            .luau_shader_snapshots
            .lock()
            .map_err(|_| LuauError::Transport("shader validation snapshot lock poisoned".into()))?;
        let root = workspace.root().to_path_buf();
        if snapshots
            .get(&root)
            .is_none_or(|previous| previous.revision <= revision)
        {
            if queries.is_empty()
                || queries.iter().any(|query| {
                    query.operation
                        == Some(tua_core::analysis::luau_spike::LuauEditorOperation::AssetProject)
                })
            {
                let mut loaders = if checked {
                    result.analysis.shader_project_loaders.clone()
                } else {
                    BTreeMap::new()
                };
                if checked {
                    loaders.insert(path.to_path_buf(), result.analysis.shader_loaders.clone());
                }
                snapshots.insert(
                    root,
                    LuauShaderSnapshot {
                        revision,
                        complete: checked && result.analysis.asset_project_complete,
                        catalog: Arc::clone(&result.shader_catalog),
                        loaders,
                    },
                );
            } else if checked {
                if let Some(previous) = snapshots
                    .get_mut(&root)
                    .filter(|previous| previous.revision == revision)
                {
                    previous
                        .loaders
                        .insert(path.to_path_buf(), result.analysis.shader_loaders.clone());
                } else {
                    snapshots.insert(
                        root,
                        LuauShaderSnapshot {
                            revision,
                            complete: false,
                            catalog: Arc::clone(&result.shader_catalog),
                            loaders: BTreeMap::from([(
                                path.to_path_buf(),
                                result.analysis.shader_loaders.clone(),
                            )]),
                        },
                    );
                }
            }
        }
        Ok(result)
    }

    pub(super) fn collect_luau_game_graphs(
        &self,
        operation: tua_core::analysis::luau_spike::LuauEditorOperation,
        cancellation: &tua_core::analysis::luau_spike::LuauCancellation,
        workspace_root: Option<&Path>,
        mut collect: impl FnMut(tua_core::analysis::luau_spike::LuauAnalysis),
    ) -> Result<(), LuauError> {
        use tua_core::analysis::luau_spike::{LuauQuery, LuauStatus};
        use tua_core::ProjectSourceKind;

        if let Some(error) = &self.project_model_error {
            return Err(LuauError::InvalidInput(error.message.clone()));
        }
        let query = LuauQuery {
            id: "game-graph".into(),
            position: SourcePosition { line: 1, column: 1 },
            complete: false,
            operation: Some(operation),
            options: None,
        };
        for inputs in self.luau_inputs.values() {
            let workspace = &inputs.workspace;
            if workspace_root.is_some_and(|root| root != workspace.root()) {
                continue;
            }
            let output_roots = workspace.analysis_output_roots();
            let admitted = |path: &&PathBuf| {
                !workspace.is_ignored(path)
                    && !workspace.is_type_library_path(path)
                    && !output_roots.iter().any(|root| path.starts_with(root))
            };
            let typed =
                inputs.paths.iter().filter(admitted).filter(|path| {
                    workspace.source_classification(path) == ProjectSourceKind::Typed
                });
            let stock = inputs
                .paths
                .iter()
                .filter(admitted)
                .filter(|path| workspace.source_classification(path) == ProjectSourceKind::Lua);
            let mut opaque_entry = None;
            for entry in typed.chain(stock) {
                if cancellation.is_cancelled() {
                    return Err(LuauError::Cancelled);
                }
                let analysis =
                    match self.luau_analysis(entry, std::slice::from_ref(&query), cancellation) {
                        Ok(analysis) => analysis.analysis,
                        Err(error @ LuauError::LuaRuntime { .. }) => {
                            opaque_entry.get_or_insert(error);
                            continue;
                        }
                        Err(error) => return Err(error),
                    };
                if analysis.status != LuauStatus::Checked {
                    return Err(LuauError::Transport(format!(
                        "Upstream game graph did not return checked facts: {:?}",
                        analysis.status
                    )));
                }
                collect(analysis);
                opaque_entry = None;
                break;
            }
            if let Some(error) = opaque_entry {
                return Err(error);
            }
        }
        Ok(())
    }

    fn qualify_asset_workspace(
        &self,
        inputs: &LuauEditorInputs,
        cancellation: &tua_core::analysis::luau_spike::LuauCancellation,
    ) -> Result<
        Option<tua_core::analysis::luau_project::LuauProjectAnalysis>,
        tua_core::analysis::luau_spike::LuauError,
    > {
        use tua_core::analysis::luau_spike::LuauError;
        if let Some(error) = inputs.diagnostics.first() {
            return Err(LuauError::InvalidInput(error.message.clone()));
        }
        let definitions = inputs
            .definitions
            .as_ref()
            .map_err(|error| LuauError::InvalidInput(error.clone()))?;
        let effective = inputs
            .effective
            .as_ref()
            .map_err(|error| LuauError::InvalidInput(error.clone()))?;
        let result = self.core.luau_asset_project_analysis(
            &inputs.workspace,
            definitions,
            effective,
            Some(cancellation),
        )?;
        if let Some(analysis) = &result {
            let revision = analysis.analysis.revision();
            let mut snapshots = self.luau_shader_snapshots.lock().map_err(|_| {
                LuauError::Transport("shader validation snapshot lock poisoned".into())
            })?;
            let root = inputs.workspace.root().to_path_buf();
            if snapshots
                .get(&root)
                .is_none_or(|previous| previous.revision <= revision)
            {
                snapshots.insert(
                    root,
                    LuauShaderSnapshot {
                        revision,
                        complete: analysis.analysis.asset_project_complete,
                        catalog: Arc::clone(&analysis.shader_catalog),
                        loaders: analysis.analysis.shader_project_loaders.clone(),
                    },
                );
            }
        }
        Ok(result)
    }

    pub(super) fn qualify_idle_shader_assets(
        &self,
        cancellation: &tua_core::analysis::luau_spike::LuauCancellation,
    ) -> Result<(), String> {
        for inputs in self.luau_inputs.values() {
            if inputs.workspace.config().language != tua_core::ProjectLanguage::Luau
                || inputs.workspace.config().shaders.validate
                    == tua_core::config::ShaderValidationMode::Off
                || !inputs.diagnostics.is_empty()
                || inputs.definitions.is_err()
                || inputs.effective.is_err()
            {
                continue;
            }
            let current = self
                .luau_shader_snapshots
                .lock()
                .map_err(|_| "shader validation snapshot lock poisoned")?
                .get(inputs.workspace.root())
                .is_some_and(|snapshot| snapshot.revision == self.revision() && snapshot.complete);
            if !current {
                self.qualify_asset_workspace(inputs, cancellation)
                    .map_err(|error| error.to_string())?;
            }
        }
        Ok(())
    }

    pub(super) fn retained_asset_inventory(
        &self,
        cancellation: Option<&tua_core::analysis::luau_spike::LuauCancellation>,
    ) -> Result<(AssetInventory, bool), tua_core::analysis::luau_spike::LuauError> {
        use tua_core::analysis::luau_spike::LuauError;

        let mut result = AssetInventory::default();
        let mut complete = true;
        let Some(model) = &self.project_model else {
            return Ok((result, complete));
        };
        for workspace in model.workspaces() {
            if cancellation.is_some_and(|token| token.is_cancelled()) {
                return Err(LuauError::Cancelled);
            }
            let owns = |path: &Path| {
                workspace_owner_for_path(model, path)
                    .is_some_and(|owner| owner.root() == workspace.root())
            };
            let (mut inventory, covered) = if let Some(inputs) = self
                .luau_inputs
                .get(workspace.root())
                .filter(|inputs| inputs.has_typed_sources())
            {
                let cancellation = cancellation.ok_or_else(|| {
                    LuauError::Transport("Missing native asset query cancellation".into())
                })?;
                let analysis = self.qualify_asset_workspace(inputs, cancellation)?;
                let covered = analysis.as_ref().map_or_else(
                    || self.core.adopted_empty_asset_coverage(workspace),
                    |analysis| analysis.analysis.asset_project_coverage_complete,
                );
                let mut inventory =
                    self.core
                        .adopted_asset_inventory(analysis.as_ref(), workspace, covered);
                inventory.assets.retain(|asset| owns(&asset.path));
                inventory
                    .diagnostics
                    .retain(|diagnostic| owns(&diagnostic.file));
                (inventory, covered)
            } else {
                self.core
                    .stock_lua_asset_inventory(workspace, owns)
                    .map_err(LuauError::Transport)?
            };
            complete &= covered;
            result.assets.append(&mut inventory.assets);
            result.diagnostics.append(&mut inventory.diagnostics);
        }
        result.assets.sort_by(|a, b| {
            a.category
                .cmp(&b.category)
                .then_with(|| a.relative_path.cmp(&b.relative_path))
                .then_with(|| a.path.cmp(&b.path))
        });
        result.assets.dedup_by(|a, b| a.path == b.path);
        Ok((result, complete))
    }

    fn checked_shader_batch(
        &self,
        settings: &WorkspaceSettings,
    ) -> Result<Option<ShaderBatch>, String> {
        let snapshots = self
            .luau_shader_snapshots
            .lock()
            .map_err(|_| "shader validation snapshot lock poisoned")?;
        let mut batch = ShaderBatch {
            requests: Vec::new(),
            catalogs: Vec::new(),
            sources: BTreeMap::new(),
            configs: self
                .project_model
                .as_ref()
                .into_iter()
                .flat_map(ProjectModel::workspaces)
                .map(|workspace| (workspace.root().to_path_buf(), workspace.config().clone()))
                .collect(),
            settings: settings.clone(),
        };
        for inputs in self.luau_inputs.values() {
            let workspace = &inputs.workspace;
            let config = workspace.config();
            if config.language != tua_core::ProjectLanguage::Luau
                || config.shaders.validate == tua_core::config::ShaderValidationMode::Off
                || !inputs.diagnostics.is_empty()
                || inputs.definitions.is_err()
                || inputs.effective.is_err()
            {
                continue;
            }
            let Some(snapshot) = snapshots
                .get(workspace.root())
                .filter(|snapshot| snapshot.revision == self.revision() && snapshot.complete)
            else {
                // A queued adopted diagnostic will establish the same current
                // solver state. Never publish an older or guessed model.
                if self.documents.values().any(|document| {
                    self.is_luau_typed_path(&document.path)
                        && document.path.starts_with(workspace.root())
                }) {
                    return Ok(None);
                }
                continue;
            };
            batch.catalogs.push(Arc::clone(&snapshot.catalog));
            for (module, loaders) in &snapshot.loaders {
                let Some(source) = self.core.source_text(module) else {
                    continue;
                };
                if loaders.is_empty() {
                    continue;
                }
                batch.sources.insert(module.clone(), Arc::from(source));
                for request in snapshot.catalog.validation_requests_for_module(
                    module,
                    source,
                    loaders,
                    &config.shaders,
                )? {
                    batch.add_request(request)?;
                }
            }
        }
        Ok(Some(batch))
    }

    pub(super) fn complete_shader_batch(
        &self,
        settings: &WorkspaceSettings,
        cancellation: &tua_core::analysis::luau_spike::LuauCancellation,
    ) -> Result<ShaderBatch, String> {
        let mut batch = match self.checked_shader_batch(settings)? {
            Some(batch) => batch,
            None => {
                self.qualify_idle_shader_assets(cancellation)?;
                self.checked_shader_batch(settings)?.ok_or_else(|| {
                    "Current shader loader facts are unavailable after qualification".to_owned()
                })?
            }
        };
        let Some(model) = self.project_model.as_ref() else {
            return Ok(batch);
        };
        for workspace in model.workspaces() {
            if cancellation.is_cancelled() {
                return Err("shader asset qualification cancelled".to_owned());
            }
            let owns = |path: &Path| {
                workspace_owner_for_path(model, path)
                    .is_some_and(|owner| owner.root() == workspace.root())
            };
            for request in self
                .core
                .stock_lua_shader_validation_requests(workspace, owns)?
            {
                let paths = std::iter::once(&request.asset.path).chain(
                    request
                        .source_map
                        .iter()
                        .flatten()
                        .map(|location| &location.path),
                );
                for path in paths {
                    if !batch.sources.contains_key(path) {
                        if let Some(source) = self
                            .core
                            .source_text(path)
                            .or_else(|| self.core.shader_validation_source(path))
                        {
                            batch.sources.insert(path.clone(), Arc::from(source));
                        }
                    }
                }
                for reference in &request.asset.references {
                    if !batch.sources.contains_key(&reference.path) {
                        if let Some(source) = self.core.source_text(&reference.path) {
                            batch
                                .sources
                                .insert(reference.path.clone(), Arc::from(source));
                        }
                    }
                }
                batch.add_request(request)?;
            }
        }
        Ok(batch)
    }

    pub(super) fn luau_diagnostics(
        &self,
        path: &Path,
        cancellation: &tua_core::analysis::luau_spike::LuauCancellation,
    ) -> Result<Vec<Diagnostic>, tua_core::analysis::luau_spike::LuauError> {
        use tua_core::analysis::luau_spike::LuauError;
        if self.is_standalone_luau(path) {
            return match self.luau_analysis(path, &[], cancellation) {
                Ok(analysis) => Ok(self.adopted_diagnostics_for_analysis(&analysis)),
                Err(
                    LuauError::DomainRejected(diagnostics)
                    | LuauError::LuaRuntime { diagnostics, .. },
                ) => Ok(diagnostics),
                Err(error) => Err(error),
            };
        }
        if let Some(error) = self.project_model_error.as_ref() {
            return Ok(vec![error.clone()]);
        }
        let workspace = self.luau_workspace_for_path(path).ok_or_else(|| {
            LuauError::InvalidInput("document is not in an adopted workspace".into())
        })?;
        if workspace.is_ignored(path) {
            return Ok(Vec::new());
        }
        let inputs = self.luau_inputs.get(workspace.root()).ok_or_else(|| {
            LuauError::InvalidInput("missing captured Luau workspace inputs".into())
        })?;
        let mut diagnostics = inputs.diagnostics.clone();
        diagnostics.extend(inputs.output_diagnostics.clone());
        // A collision invalidates the admitted source identity, so the
        // native session cannot safely analyze the project. Report the
        // shared output-plan diagnostic rather than converting a known
        // project failure into a transport/request error.
        if !diagnostics.is_empty()
            || is_luaurc_path(path)
            || self.is_output_manifest_path(path)
            || self
                .luau_source_text(path)
                .is_some_and(|source| self.is_owned_output_text(path, source))
        {
            return Ok(diagnostics);
        }
        match self.luau_analysis(path, &[], cancellation) {
            Ok(analysis) => {
                diagnostics.extend(self.core.luau_project_diagnostics(&analysis, workspace))
            }
            Err(
                LuauError::DomainRejected(errors)
                | LuauError::LuaRuntime {
                    diagnostics: errors,
                    ..
                },
            ) => {
                diagnostics.extend(errors);
            }
            Err(error) => return Err(error),
        }
        Ok(diagnostics)
    }

    pub(super) fn luau_source_text(&self, path: &Path) -> Option<&str> {
        if let Some(source) = self
            .documents
            .values()
            .find(|document| document.path == path)
            .map(|document| document.source.as_str())
        {
            return Some(source);
        }
        if is_luaurc_path(path) {
            if let Some(source) = self
                .standalone_luau
                .values()
                .find_map(|document| document.as_ref().ok()?.config_source(path))
            {
                return Some(source);
            }
            return self
                .luau_inputs
                .get(self.luau_workspace_for_path(path)?.root())?
                .config_sources
                .get(path)
                .map(String::as_str);
        }
        self.core.source_text(path)
    }

    pub(super) fn prepare_project_pattern_file(
        &self,
        path: &Path,
    ) -> Option<PatternCorpusBuildInput> {
        self.core.prepare_project_pattern_file(path)
    }

    pub(super) fn project_pattern_source_bytes(&self, path: &Path) -> Option<usize> {
        self.core.project_pattern_source_bytes(path)
    }

    pub(super) fn set_project_pattern_eligibility_generation(&mut self, generation: u64) {
        self.core
            .set_project_pattern_eligibility_generation(generation);
    }

    pub(super) fn adopt_project_pattern_batch(
        &mut self,
        generation: u64,
        entries: impl IntoIterator<Item = PatternCorpusBatchEntry>,
    ) -> tua_core::CorpusAdoptionResult {
        self.core.adopt_project_pattern_batch(generation, entries)
    }

    pub(super) fn tombstone_project_pattern_file(
        &mut self,
        generation: u64,
        path: &Path,
    ) -> tua_core::CorpusAdoptionResult {
        let tombstone = self.core.prepare_project_pattern_tombstone(path);
        self.core.adopt_project_pattern_batch(
            generation,
            [PatternCorpusBatchEntry::Tombstone(tombstone)],
        )
    }

    pub(super) fn prepare_project_pattern_remerge(
        &self,
    ) -> Option<tua_core::PreparedPatternCorpusRemerge> {
        self.core.prepare_project_pattern_remerge()
    }

    pub(super) fn try_adopt_project_pattern_remerge(
        &mut self,
        outcome: tua_core::PatternCorpusRemergeOutcome,
    ) -> Result<tua_core::RetiredProjectPatternCorpus, tua_core::PatternCorpusRemergeOutcome> {
        self.core.try_adopt_project_pattern_remerge(outcome)
    }

    pub(super) fn clear_project_pattern_corpus(
        &mut self,
    ) -> Option<tua_core::RetiredProjectPatternCorpus> {
        self.core.clear_project_pattern_corpus()
    }

    pub(super) fn project_pattern_corpus_stats(&self) -> PatternCorpusStats {
        self.core.project_pattern_corpus_stats()
    }

    pub(super) fn project_pattern_retrieval_limits(&self) -> RetrievalLimits {
        RetrievalLimits::default()
    }

    pub(super) fn project_pattern_path_is_eligible(
        &self,
        path: &Path,
        roots: &[PathBuf],
        settings: &WorkspaceSettings,
    ) -> bool {
        if self.is_standalone_luau(path) {
            return false;
        }
        let Some(model) = self.project_model.as_ref() else {
            return false;
        };
        let Some(workspace) = model.workspace_for_path(path) else {
            return false;
        };

        workspace
            .source_roots()
            .iter()
            .any(|root| path.starts_with(root))
            && !workspace
                .output_roots()
                .iter()
                .any(|root| path.starts_with(root))
            && !workspace.is_type_library_path(path)
            && !workspace.is_ignored(path)
            && !settings.is_ignored(path, roots)
            && !path_is_vendored(path)
            && workspace.source_kind_for_path(path).is_some()
    }

    pub(super) fn reset_completion_adaptive_stats(
        &mut self,
        roots: &[PathBuf],
        settings: &WorkspaceSettings,
    ) -> usize {
        self.sync_core_project_inputs(roots, settings);
        self.core.reset_completion_adaptive_stats();

        let Some(model) = self.project_model.as_ref() else {
            return 0;
        };

        model
            .workspaces()
            .iter()
            .filter_map(|workspace| remove_completion_stats(workspace.root()).ok())
            .filter(|removed| *removed)
            .count()
    }

    pub(super) fn stock_lua_workspace(&self, path: &Path) -> Option<&ProjectWorkspace> {
        if source_kind_for_path(path, self.project_model.as_ref()) != Some(SourceKind::Lua) {
            return None;
        }
        self.owning_workspace(path)
    }

    fn standalone_stock_lua(&self, path: &Path) -> Option<&StandaloneLuauDocument> {
        self.standalone_luau
            .get(path)?
            .as_ref()
            .ok()
            .filter(|document| document.is_stock_lua())
    }

    pub(super) fn is_stock_lua_document(&self, path: &Path) -> bool {
        self.standalone_stock_lua(path).is_some() || self.stock_lua_workspace(path).is_some()
    }

    pub(super) fn stock_lua_semantic_tokens(&self, path: &Path) -> Option<Vec<SemanticToken>> {
        if let Some(document) = self.standalone_stock_lua(path) {
            return document.stock_lua_semantic_tokens();
        }
        self.core.stock_lua_semantic_tokens(path)
    }

    pub(super) fn stock_lua_literal_inlay_hints(
        &self,
        path: &Path,
        range: SourceSpan,
    ) -> Option<Vec<tua_core::analysis::luau_spike::LuauInlayHint>> {
        if let Some(document) = self.standalone_stock_lua(path) {
            return document.stock_lua_literal_inlay_hints(range);
        }
        self.core.stock_lua_literal_inlay_hints(path, range)
    }

    pub(super) fn stock_document_links(
        &self,
        path: &Path,
        cancellation: &tua_core::analysis::luau_spike::LuauCancellation,
    ) -> Option<Result<Vec<ModuleLink>, tua_core::analysis::luau_spike::LuauError>> {
        use tua_core::analysis::luau_spike::LuauError;
        if let Some(document) = self.standalone_stock_lua(path) {
            return Some(document.stock_lua_document_links(cancellation));
        }
        let workspace = self.stock_lua_workspace(path)?;
        let Some(inputs) = self.luau_inputs.get(workspace.root()) else {
            return Some(Err(LuauError::InvalidInput(
                "Missing captured stock Lua workspace inputs".into(),
            )));
        };
        if let Some(error) = inputs.diagnostics.first() {
            return Some(Err(LuauError::InvalidInput(error.message.clone())));
        }
        Some(
            inputs
                .effective
                .as_ref()
                .map_err(|error| LuauError::InvalidInput(error.clone()))
                .and_then(|effective| {
                    self.core
                        .stock_lua_document_links(workspace, path, effective, cancellation)
                }),
        )
    }

    pub(super) fn documentation_annotation_hover(
        &self,
        path: &Path,
        position: SourcePosition,
    ) -> Option<tua_core::Hover> {
        if let Some(Ok(document)) = self.standalone_luau.get(path) {
            return document.documentation_annotation_hover(position);
        }
        self.core.documentation_annotation_hover(path, position)
    }

    pub(super) fn documentation_annotation_completions(
        &self,
        path: &Path,
        position: SourcePosition,
    ) -> Option<Vec<Completion>> {
        if let Some(Ok(document)) = self.standalone_luau.get(path) {
            return document.documentation_annotation_completions(position);
        }
        self.core
            .documentation_annotation_completions(path, position, self.is_luau_path(path))
    }

    pub(super) fn stock_lua_annotation_query(
        &self,
        path: &Path,
        position: SourcePosition,
        operation: tua_core::analysis::luau_spike::LuauEditorOperation,
        options: Option<&tua_core::analysis::luau_spike::LuauEditorOptions>,
    ) -> Option<tua_core::analysis::luau_spike::LuauQueryDetails> {
        if let Some(Ok(document)) = self.standalone_luau.get(path) {
            return document.stock_lua_annotation_query(position, operation, options);
        }
        self.core
            .stock_lua_annotation_query(path, position, operation, options)
    }

    pub(super) fn stock_luajit_lexical_query(
        &self,
        path: &Path,
        position: SourcePosition,
        operation: tua_core::analysis::luau_spike::LuauEditorOperation,
        options: Option<&tua_core::analysis::luau_spike::LuauEditorOptions>,
        cancellation: &tua_core::analysis::luau_spike::LuauCancellation,
    ) -> Option<
        Result<
            Option<tua_core::analysis::luau_spike::LuauQueryDetails>,
            tua_core::analysis::luau_spike::LuauError,
        >,
    > {
        if let Some(Ok(document)) = self.standalone_luau.get(path) {
            return Some(document.stock_luajit_lexical_query(
                position,
                operation,
                options,
                cancellation,
            ));
        }
        let workspace = self.stock_lua_workspace(path)?;
        Some(self.core.stock_luajit_lexical_query(
            workspace,
            path,
            position,
            operation,
            options,
            Some(cancellation),
        ))
    }

    pub(super) fn stock_luajit_literal_binding(
        &self,
        path: &Path,
        position: SourcePosition,
        cancellation: &tua_core::analysis::luau_spike::LuauCancellation,
    ) -> Result<
        Option<tua_core::analysis::StockLuaLiteralBinding>,
        tua_core::analysis::luau_spike::LuauError,
    > {
        if let Some(Ok(document)) = self.standalone_luau.get(path) {
            return document.stock_luajit_literal_binding(position, cancellation);
        }
        let Some(workspace) = self.stock_lua_workspace(path) else {
            return Ok(None);
        };
        self.core
            .stock_luajit_literal_binding(workspace, path, position, Some(cancellation))
    }

    pub(super) fn document_symbols(&self, path: &Path) -> Vec<DocumentSymbol> {
        if let Some(document) = self.standalone_stock_lua(path) {
            return document.stock_lua_document_symbols();
        }
        if self.is_stock_lua_document(path) {
            return self.core.document_symbols(path);
        }
        Vec::new()
    }

    pub(super) fn selection_ranges(
        &self,
        path: &Path,
        positions: &[SourcePosition],
    ) -> Vec<Option<SelectionRange>> {
        if let Some(document) = self.standalone_stock_lua(path) {
            return document.stock_lua_selection_ranges(positions);
        }
        if self.is_stock_lua_document(path) {
            return self.core.selection_ranges(path, positions);
        }
        vec![None; positions.len()]
    }

    pub(super) fn folding_ranges(&self, path: &Path) -> Vec<FoldingRange> {
        if let Some(document) = self.standalone_stock_lua(path) {
            return document.stock_lua_folding_ranges();
        }
        if self.is_stock_lua_document(path) {
            return self.core.folding_ranges(path);
        }
        Vec::new()
    }

    pub(super) fn open_document(
        &mut self,
        uri: impl Into<String>,
        source: impl Into<String>,
        roots: &[PathBuf],
        settings: &WorkspaceSettings,
    ) -> bool {
        let uri = uri.into();
        let path = path_from_uri(&uri);
        let source = source.into();
        let previous_roots = self.effective_workspace_folders(roots);
        let config_root = if is_untitled_uri(&uri) {
            None
        } else {
            self.documents
                .get(&uri)
                .and_then(|document| document.config_root.clone())
                .or_else(|| tua_core::config::nearest_config_root(&path).map(Path::to_path_buf))
        };

        {
            let _trace = tua_core::profile::diagnostics_span(
                tua_core::profile::DiagnosticsTraceCategory::ReadVfsUpdate,
            );

            self.sync_core_project_inputs(roots, settings);
            self.documents.insert(
                uri.clone(),
                OpenDocument {
                    path: path.clone(),
                    source: source.clone(),
                    config_root,
                },
            );
        }
        let current_roots = self.effective_workspace_folders(roots);
        let project_inputs_changed = path_sets_differ(&previous_roots, &current_roots);
        if project_inputs_changed {
            self.reindex_workspace(roots, settings);
        }
        if self.set_standalone_luau(&uri, settings)
            || self.refresh_standalone_luau_configuration(&path, settings)
        {
            return project_inputs_changed;
        }
        if self.is_workspace_luaurc(&path) {
            self.refresh_luau_inputs(true);
            return project_inputs_changed;
        }
        if self.is_luau_path(&path) {
            // Overlay text is not a disk write. Preserve the backing file
            // previously captured during workspace discovery; didClose
            // must restore it, not the first unsaved editor buffer.
            if let Some(kind) = source_kind_for_path(&path, self.project_model.as_ref()) {
                if !settings.is_ignored(&path, &current_roots) {
                    if self.is_owned_output_text(&path, &source) {
                        self.core.remove_file(&path);
                        self.refresh_luau_inputs(false);
                        return project_inputs_changed;
                    }
                    if self.core.source_text(&path).is_none() && path.is_file() {
                        if let Ok(disk_source) = self.read_source_input(&path) {
                            if !self.is_owned_output_text(&path, &disk_source) {
                                self.core.set_file_with_kind(
                                    &path,
                                    disk_source,
                                    core_source_kind(kind),
                                );
                            }
                        }
                    }
                    self.capture_configless_native_siblings(&path, settings);
                    self.core.add_indexed_module_path(path.clone());
                    self.core
                        .open_document_with_kind(&path, source, core_source_kind(kind));
                    self.refresh_luau_inputs(false);
                    return project_inputs_changed;
                }
            }
        }
        let kind = {
            let _trace = tua_core::profile::diagnostics_span(
                tua_core::profile::DiagnosticsTraceCategory::ReadVfsUpdate,
            );

            self.cache_source_after_sync(path.clone(), source.clone(), &current_roots, settings)
        };
        if let Some(kind) = kind {
            self.core
                .open_document_with_kind(path.clone(), source.clone(), core_source_kind(kind));
        } else {
            self.remove_completion_adaptive_source(&path);
            self.core.remove_file(&path);
            if is_shader_document(&path)
                && !settings.is_ignored(&path, &self.effective_workspace_folders(roots))
            {
                self.core
                    .set_shader_source_overlay(&path, Some(source.clone()));
            }
        }
        self.refresh_luau_inputs(false);
        project_inputs_changed
    }

    pub(super) fn update_document(
        &mut self,
        uri: impl Into<String>,
        source: impl Into<String>,
        roots: &[PathBuf],
        settings: &WorkspaceSettings,
    ) {
        let uri = uri.into();
        let source = source.into();

        let Some(document) = self.documents.get_mut(&uri) else {
            self.open_document(uri, source, roots, settings);
            return;
        };

        document.source = source.clone();
        let path = document.path.clone();
        if self.set_standalone_luau(&uri, settings)
            || self.refresh_standalone_luau_configuration(&path, settings)
        {
            return;
        }
        if self.is_workspace_luaurc(&path) {
            self.refresh_luau_inputs(true);
            return;
        }
        let effective_roots = self.effective_workspace_folders(roots);

        if settings.is_ignored(&path, &effective_roots) {
            self.remove_completion_adaptive_source(&path);
            self.core.remove_file(&path);
            if is_shader_document(&path) {
                self.core.set_shader_source_overlay(&path, None);
            }
            return;
        }

        let Some(kind) = source_kind_for_path(&path, self.project_model.as_ref()) else {
            self.remove_completion_adaptive_source(&path);
            self.core.remove_file(&path);
            if is_shader_document(&path)
                && !settings.is_ignored(&path, &self.effective_workspace_folders(roots))
            {
                self.core
                    .set_shader_source_overlay(&path, Some(source.clone()));
            }
            return;
        };

        if self.is_luau_path(&path) {
            let had_source = self.core.source_text(&path).is_some();
            if self.is_owned_output_text(&path, &source) {
                if had_source {
                    self.core.remove_file(&path);
                    self.refresh_luau_inputs(false);
                }
                return;
            }
            self.core.add_indexed_module_path(path.clone());
            self.core
                .open_document_with_kind(&path, source, core_source_kind(kind));
            if !had_source {
                self.refresh_luau_inputs(false);
            }
            return;
        }
        self.core
            .open_document_with_kind(path, source, core_source_kind(kind));
    }

    pub(super) fn save_document(
        &mut self,
        uri: impl Into<String>,
        source: impl Into<String>,
        roots: &[PathBuf],
        settings: &WorkspaceSettings,
    ) {
        let uri = uri.into();
        let source = source.into();

        let Some(document) = self.documents.get_mut(&uri) else {
            self.open_document(uri, source, roots, settings);
            return;
        };

        document.source = source.clone();
        let path = document.path.clone();
        if self.set_standalone_luau(&uri, settings)
            || self.refresh_standalone_luau_configuration(&path, settings)
        {
            return;
        }
        if self.is_workspace_luaurc(&path) {
            self.refresh_luau_inputs(true);
            return;
        }
        if self.is_owned_output_text(&path, &source) {
            self.core.remove_file(&path);
            self.refresh_luau_inputs(false);
            return;
        }
        let effective_roots = self.effective_workspace_folders(roots);
        let kind = {
            let _trace = tua_core::profile::diagnostics_span(
                tua_core::profile::DiagnosticsTraceCategory::ReadVfsUpdate,
            );

            self.cache_source_after_sync(path.clone(), source.clone(), &effective_roots, settings)
        };

        if let Some(kind) = kind {
            self.core
                .open_document_with_kind(path.clone(), source.clone(), core_source_kind(kind));
            self.persist_completion_adaptive_source(&path, &source);
        } else {
            self.remove_completion_adaptive_source(&path);
            self.core.remove_file(&path);
            if is_shader_document(&path)
                && !settings.is_ignored(&path, &self.effective_workspace_folders(roots))
            {
                self.core
                    .set_shader_source_overlay(&path, Some(source.clone()));
            }
        }
        self.refresh_luau_inputs(false);
    }

    pub(super) fn close_document(&mut self, uri: &str, settings: &WorkspaceSettings) {
        if let Some(document) = self.documents.remove(uri) {
            if self.standalone_luau.remove(&document.path).is_some() {
                self.core.invalidate_luau_project_inputs();
                return;
            }
            if self.refresh_standalone_luau_configuration(&document.path, settings) {
                return;
            }
            if self.is_workspace_luaurc(&document.path) {
                self.refresh_luau_inputs(true);
                return;
            }
            if is_shader_document(&document.path) {
                self.core.set_shader_source_overlay(&document.path, None);
            }
            if document.path.is_file() {
                if self.is_luau_path(&document.path) {
                    let Some(kind) =
                        source_kind_for_path(&document.path, self.project_model.as_ref())
                    else {
                        self.core.remove_file(&document.path);
                        self.refresh_luau_inputs(false);
                        return;
                    };
                    match self.read_source_input(&document.path) {
                        Ok(source) if self.is_owned_output_text(&document.path, &source) => {
                            self.core.remove_file(&document.path);
                            self.refresh_luau_inputs(false);
                            return;
                        }
                        Ok(source) => self.core.set_file_with_kind(
                            &document.path,
                            source,
                            core_source_kind(kind),
                        ),
                        Err(_) => {
                            self.core.remove_file(&document.path);
                            self.refresh_luau_inputs(false);
                            return;
                        }
                    }
                }
                self.core.close_document(&document.path);
            } else {
                self.core.remove_file(&document.path);
            }
            self.refresh_luau_inputs(false);
        }
    }

    pub(super) fn remove_file(&mut self, uri: &str) {
        let path = path_from_uri(uri);

        self.documents.remove(uri);
        self.core.set_authored_output_path(&path, false);
        self.remove_completion_adaptive_source(&path);
        self.core.remove_file(&path);
        self.refresh_luau_inputs(false);
    }

    pub(super) fn cache_disk_file(
        &mut self,
        uri: &str,
        roots: &[PathBuf],
        settings: &WorkspaceSettings,
    ) {
        let _trace = tua_core::profile::diagnostics_span(
            tua_core::profile::DiagnosticsTraceCategory::ReadVfsUpdate,
        );
        let path = path_from_uri(uri);

        if self.is_standalone_luau(&path) {
            return;
        }
        self.sync_core_project_inputs(roots, settings);
        if self.is_workspace_luaurc(&path) {
            self.refresh_luau_inputs(true);
            return;
        }
        if !self.is_luau_path(&path)
            && self
                .documents
                .values()
                .any(|document| document.path == path)
        {
            return;
        }

        if settings.is_ignored(&path, roots) {
            self.remove_completion_adaptive_source(&path);
            self.core.remove_file(&path);
            return;
        }

        if self.is_luau_path(&path) {
            let open_text = self
                .documents
                .values()
                .find(|document| document.path == path)
                .map(|document| document.source.clone());
            let overlay_owned = open_text
                .as_ref()
                .is_some_and(|source| self.is_owned_output_text(&path, source));
            if overlay_owned {
                // Open generated text is not an authored module, even when
                // a simultaneous disk mutation changes its fingerprint.
                self.core.remove_file(&path);
                self.refresh_luau_inputs(false);
                return;
            }
            if let Ok(source) = self.read_source_input(&path) {
                self.refresh_authored_output_path(&path, Some(&source));
                if self.is_owned_output_text(&path, &source) {
                    if open_text.is_none() {
                        self.core.remove_file(&path);
                    }
                    self.refresh_luau_inputs(false);
                    return;
                }
                let effective_roots = self.effective_workspace_folders(roots);
                if open_text.is_none() {
                    self.persist_completion_adaptive_source(&path, &source);
                }
                self.cache_source_after_sync(path, source, &effective_roots, settings);
            }
            self.refresh_luau_inputs(false);
            return;
        }
        if let Ok(source) = self.read_source_input(&path) {
            let effective_roots = self.effective_workspace_folders(roots);

            if self
                .cache_source_after_sync(path.clone(), source.clone(), &effective_roots, settings)
                .is_some()
            {
                self.persist_completion_adaptive_source(&path, &source);
            }
        }
        self.refresh_luau_inputs(false);
    }

    pub(super) fn shader_graph_include_source(&self, path: &Path) -> Option<String> {
        let source = self.core.shader_validation_source(path)?;
        (source.len() <= 128 * 1024).then(|| source.to_owned())
    }

    pub(super) fn document_text(&self, uri: &str) -> Option<&str> {
        self.documents
            .get(uri)
            .map(|document| document.source.as_str())
    }

    pub(super) fn contains_document(&self, uri: &str) -> bool {
        self.documents.contains_key(uri)
    }

    pub(super) fn open_uris(&self) -> Vec<String> {
        self.documents.keys().cloned().collect()
    }

    pub(super) fn refresh_open_documents(
        &mut self,
        roots: &[PathBuf],
        settings: &WorkspaceSettings,
    ) {
        let _trace = tua_core::profile::diagnostics_span(
            tua_core::profile::DiagnosticsTraceCategory::ReadVfsUpdate,
        );

        self.sync_core_project_inputs(roots, settings);
        let effective_roots = self.effective_workspace_folders(roots);
        for uri in self.open_uris() {
            if self.set_standalone_luau(&uri, settings) {
                continue;
            }
            let document = &self.documents[&uri];
            let path = document.path.clone();
            let source = document.source.clone();
            if self.is_luau_path(&path) {
                if let Some(kind) = source_kind_for_path(&path, self.project_model.as_ref()) {
                    if !settings.is_ignored(&path, &effective_roots)
                        && !self.is_owned_output_text(&path, &source)
                    {
                        self.core.add_indexed_module_path(path.clone());
                        self.core
                            .open_document_with_kind(&path, source, core_source_kind(kind));
                    } else {
                        self.core.remove_file(&path);
                    }
                }
            } else {
                self.core.invalidate_file_analysis(&path);
                self.cache_source_after_sync(path, source, &effective_roots, settings);
            }
        }
        self.refresh_luau_inputs(false);
    }

    pub(super) fn reindex_workspace(&mut self, roots: &[PathBuf], settings: &WorkspaceSettings) {
        let (effective_roots, open_paths, open_documents, model) = {
            let _trace = tua_core::profile::diagnostics_span(
                tua_core::profile::DiagnosticsTraceCategory::ReadVfsUpdate,
            );

            self.sync_core_project_inputs(roots, settings);
            let effective_roots = self.effective_workspace_folders(roots);
            let open_documents = self
                .documents
                .values()
                .map(|document| (document.path.clone(), document.source.clone()))
                .collect::<Vec<_>>();
            let open_paths = open_documents
                .iter()
                .map(|(path, _)| path.clone())
                .collect::<BTreeSet<_>>();
            let model = self.project_model.clone();

            (effective_roots, open_paths, open_documents, model)
        };

        if self.project_model_error.is_some() {
            return;
        }
        let Some(model) = model else {
            self.core.reset_completion_adaptive_stats();
            return;
        };

        self.refresh_output_ownership();
        let now = current_epoch();
        let mut combined_adaptive_stats = CompletionAdaptiveStats::default();
        let mut indexed_module_paths = BTreeSet::new();

        for workspace in model.workspaces() {
            let adopted = workspace.config().language == tua_core::ProjectLanguage::Luau;
            let mut workspace_stats = load_completion_stats(workspace.root());
            let mut observed_file_scopes = BTreeSet::new();

            for source_dir in workspace.source_roots() {
                let sources = {
                    let _trace = tua_core::profile::diagnostics_span(
                        tua_core::profile::DiagnosticsTraceCategory::DiscoverFiles,
                    );

                    discover_project_sources(source_dir, workspace, settings)
                };

                for (path, kind) in sources {
                    let native = match self.luau_workspace_for_path(&path) {
                        Some(owner) if owner.root() == workspace.root() => true,
                        None if !adopted => false,
                        _ => continue,
                    };
                    if native
                        && workspace
                            .analysis_output_roots()
                            .iter()
                            .any(|root| path.starts_with(root))
                        && !self.core.is_authored_output_path(&path)
                    {
                        continue;
                    }
                    indexed_module_paths.insert(path.clone());
                    if open_paths.contains(&path) {
                        if native
                            && open_documents
                                .iter()
                                .find(|(open, _)| *open == path)
                                .is_some_and(|(_, source)| self.is_owned_output_text(&path, source))
                        {
                            indexed_module_paths.remove(&path);
                        }
                        continue;
                    }

                    if let Ok(source) = self.read_source_input(&path) {
                        if native && self.is_owned_output_text(&path, &source) {
                            indexed_module_paths.remove(&path);
                            continue;
                        }
                        let file_scope = file_scope_hash(workspace.root(), &path);

                        observed_file_scopes.insert(file_scope);

                        let _trace = tua_core::profile::diagnostics_span(
                            tua_core::profile::DiagnosticsTraceCategory::ReadVfsUpdate,
                        );

                        self.cache_source_with_kind_after_sync(
                            path,
                            source,
                            &effective_roots,
                            settings,
                            kind,
                        );
                    }
                }
            }

            for require_root in workspace.require_roots() {
                if workspace.source_roots().contains(require_root) {
                    continue;
                }

                let modules = {
                    let _trace = tua_core::profile::diagnostics_span(
                        tua_core::profile::DiagnosticsTraceCategory::DiscoverFiles,
                    );

                    if !workspace.config_found() && require_root == workspace.root() {
                        discover_project_sources_shallow(require_root, workspace, settings)
                    } else {
                        discover_project_sources(require_root, workspace, settings)
                    }
                };

                for (path, kind) in modules {
                    let native = match self.luau_workspace_for_path(&path) {
                        Some(owner) if owner.root() == workspace.root() => true,
                        None if !adopted => false,
                        _ => continue,
                    };
                    if !native {
                        indexed_module_paths.insert(path);
                        continue;
                    }
                    if workspace
                        .analysis_output_roots()
                        .iter()
                        .any(|root| path.starts_with(root))
                        && !self.core.is_authored_output_path(&path)
                        || !indexed_module_paths.insert(path.clone())
                    {
                        continue;
                    }
                    if open_paths.contains(&path) {
                        if open_documents
                            .iter()
                            .find(|(open, _)| *open == path)
                            .is_some_and(|(_, source)| self.is_owned_output_text(&path, source))
                        {
                            indexed_module_paths.remove(&path);
                        }
                    } else if let Ok(source) = self.read_source_input(&path) {
                        if self.is_owned_output_text(&path, &source) {
                            indexed_module_paths.remove(&path);
                            continue;
                        }
                        observed_file_scopes.insert(file_scope_hash(workspace.root(), &path));
                        self.cache_source_with_kind_after_sync(
                            path,
                            source,
                            &effective_roots,
                            settings,
                            kind,
                        );
                    }
                }
            }

            for library in workspace.type_libraries() {
                let sources = {
                    let _trace = tua_core::profile::diagnostics_span(
                        tua_core::profile::DiagnosticsTraceCategory::DiscoverFiles,
                    );

                    discover_type_library_sources(library.root(), workspace, settings)
                };

                for path in sources {
                    if self
                        .luau_workspace_for_path(&path)
                        .is_some_and(|owner| owner.root() != workspace.root())
                    {
                        continue;
                    }
                    if adopted {
                        if self
                            .luau_workspace_for_path(&path)
                            .is_none_or(|owner| owner.root() != workspace.root())
                        {
                            continue;
                        }
                        indexed_module_paths.insert(path.clone());
                    }
                    if open_paths.contains(&path) {
                        continue;
                    }

                    if let Ok(source) = self.read_source_input(&path) {
                        if self.is_owned_output_text(&path, &source) {
                            indexed_module_paths.remove(&path);
                            continue;
                        }
                        let _trace = tua_core::profile::diagnostics_span(
                            tua_core::profile::DiagnosticsTraceCategory::ReadVfsUpdate,
                        );
                        let Some(kind) = admitted_workspace_source_kind(workspace, &path) else {
                            indexed_module_paths.remove(&path);
                            continue;
                        };
                        self.core
                            .set_file_with_kind(path, source, core_source_kind(kind));
                    }
                }
            }

            for (path, source) in &open_documents {
                if self
                    .luau_workspace_for_path(path)
                    .is_some_and(|owner| owner.root() != workspace.root())
                {
                    continue;
                }
                if self.is_owned_output_text(path, source) {
                    indexed_module_paths.remove(path);
                    self.core.remove_file(path);
                    continue;
                }
                if admitted_workspace_source_kind(workspace, path).is_none()
                    || workspace.is_ignored(path)
                    || settings.is_ignored(path, &effective_roots)
                {
                    continue;
                }

                indexed_module_paths
                    .extend(configless_sibling_module_paths(path, workspace, settings));
                indexed_module_paths.insert(path.clone());
                let file_scope = file_scope_hash(workspace.root(), path);

                observed_file_scopes.insert(file_scope);
            }

            if !workspace_stats.is_empty() {
                retain_observed_file_scopes(&mut workspace_stats, &observed_file_scopes);
                workspace_stats.evict(now);
                let _ = save_completion_stats(workspace.root(), &workspace_stats);
                combined_adaptive_stats.merge(workspace_stats);
            }
        }

        // Remove disappeared or now-output-only native disk inputs. Overlays
        // remain authoritative until didClose.
        for path in self.core.file_paths() {
            if self.luau_adoption_diagnostic(&path).is_some() {
                self.core.remove_file(&path);
                continue;
            }
            if self.is_luau_path(&path)
                && !indexed_module_paths.contains(&path)
                && !open_paths.contains(&path)
            {
                self.core.remove_file(&path);
            }
        }
        self.core
            .set_completion_adaptive_stats(combined_adaptive_stats);
        self.core.set_indexed_module_paths(indexed_module_paths);
        self.refresh_luau_inputs(true);
    }

    fn persist_completion_adaptive_source(&mut self, path: &Path, source: &str) {
        if !completion_stats_enabled() {
            return;
        }
        let Some(root) = self.completion_stats_workspace_root(path) else {
            return;
        };
        let file_scope = file_scope_hash(&root, path);
        let now = current_epoch();

        if self.is_luau_path(path) {
            if let Some(observations) = self
                .core
                .record_luau_completion_observations(&root, path, source, now)
            {
                let mut stats = load_completion_stats(&root);
                stats.replace_file_statistics(file_scope, observations, now);
                let _ = save_completion_stats(&root, &stats);
            }
            return;
        }

        self.core
            .replace_completion_adaptive_file_observations(file_scope, source, now);

        let mut stats = load_completion_stats(&root);

        stats.replace_file_observations(file_scope, source, now);
        let _ = save_completion_stats(&root, &stats);
    }

    fn remove_completion_adaptive_source(&mut self, path: &Path) {
        let Some(root) = self.completion_stats_workspace_root(path) else {
            return;
        };
        let file_scope = file_scope_hash(&root, path);

        self.core
            .remove_completion_adaptive_file_observations(file_scope);

        let mut stats = load_completion_stats(&root);

        stats.remove_file_observations(file_scope);
        let _ = save_completion_stats(&root, &stats);
    }

    fn completion_stats_workspace_root(&self, path: &Path) -> Option<PathBuf> {
        if self.is_luau_path(path) {
            let workspace = self.luau_workspace_for_path(path)?;
            return matches!(
                admitted_workspace_source_kind(workspace, path),
                Some(SourceKind::Tua | SourceKind::Lua)
            )
            .then(|| workspace.root().to_path_buf());
        }
        self.project_model
            .as_ref()?
            .workspace_for_path(path)
            .map(|workspace| workspace.root().to_path_buf())
    }

    fn cache_source_after_sync(
        &mut self,
        path: PathBuf,
        source: String,
        roots: &[PathBuf],
        settings: &WorkspaceSettings,
    ) -> Option<SourceKind> {
        if settings.is_ignored(&path, roots) {
            self.core.remove_file(&path);
            return None;
        }

        let Some(kind) = source_kind_for_path(&path, self.project_model.as_ref()) else {
            self.core.remove_file(&path);
            return None;
        };

        self.cache_source_with_kind_after_sync(path, source, roots, settings, kind)
    }

    fn cache_source_with_kind_after_sync(
        &mut self,
        path: PathBuf,
        source: String,
        roots: &[PathBuf],
        settings: &WorkspaceSettings,
        kind: SourceKind,
    ) -> Option<SourceKind> {
        if settings.is_ignored(&path, roots) {
            self.core.remove_file(&path);
            return None;
        }

        self.index_configless_sibling_module_paths(&path, settings);
        self.core.add_indexed_module_path(path.clone());
        self.core
            .set_file_with_kind(path, source, core_source_kind(kind));

        Some(kind)
    }

    fn index_configless_sibling_module_paths(&mut self, path: &Path, settings: &WorkspaceSettings) {
        let sibling_paths = {
            let Some(workspace) = self
                .project_model
                .as_ref()
                .and_then(|model| model.workspace_for_path(path))
                .filter(|workspace| {
                    !workspace.config_found() && path.starts_with(workspace.root())
                })
            else {
                return;
            };

            configless_sibling_module_paths(path, workspace, settings)
        };

        for sibling_path in sibling_paths {
            self.core.add_indexed_module_path(sibling_path);
        }
    }

    fn capture_configless_native_siblings(&mut self, path: &Path, settings: &WorkspaceSettings) {
        let Some(workspace) = self.luau_workspace_for_path(path) else {
            return;
        };
        let siblings = configless_sibling_module_paths(path, workspace, settings);
        let root = workspace.root().to_path_buf();
        for sibling in siblings {
            if sibling == path || self.core.source_text(&sibling).is_some() {
                continue;
            }
            let Some(kind) = self
                .luau_workspace_for_path(&sibling)
                .filter(|owner| owner.root() == root)
                .and_then(|owner| admitted_workspace_source_kind(owner, &sibling))
            else {
                continue;
            };
            let Ok(source) = self.read_source_input(&sibling) else {
                continue;
            };
            if !self.is_owned_output_text(&sibling, &source) {
                self.core.add_indexed_module_path(sibling.clone());
                self.core
                    .set_file_with_kind(sibling, source, core_source_kind(kind));
            }
        }
    }

    fn sync_core_project_inputs(&mut self, roots: &[PathBuf], settings: &WorkspaceSettings) {
        let effective_roots = self.effective_workspace_folders(roots);
        let model = match project_model_for_roots(&effective_roots, settings) {
            Ok(model) => {
                self.project_model_error = None;
                model
            }
            Err(error) => {
                self.project_model_error = Some(error.to_diagnostic());
                {
                    self.luau_inputs.clear();
                    self.core.invalidate_luau_project_inputs();
                }
                return;
            }
        };
        let source_roots = model
            .workspaces()
            .iter()
            .flat_map(|workspace| workspace.source_roots().iter().cloned())
            .collect::<Vec<_>>();
        let output_roots = model
            .workspaces()
            .iter()
            .flat_map(|workspace| workspace.analysis_output_roots())
            .collect::<Vec<_>>();
        let ignored_paths = model
            .workspaces()
            .iter()
            .flat_map(|workspace| workspace.ignored_paths().iter().cloned())
            .collect::<Vec<_>>();
        let asset_roots = model
            .workspaces()
            .iter()
            .flat_map(|workspace| workspace.asset_roots())
            .collect::<Vec<_>>();

        self.core.set_source_roots(source_roots);
        self.core.set_output_roots(output_roots);
        self.core.set_module_path_workspaces(
            model
                .workspaces()
                .iter()
                .map(ProjectWorkspace::module_path_workspace),
        );
        self.core
            .set_require_path_separator(settings.module_path_separator());
        self.core
            .set_completion_sequence_ranking(settings.completion_sequence_ranking_config());
        self.core
            .set_inline_statistical_enabled(settings.inline_statistical_enabled());
        self.core
            .set_inline_project_enabled(settings.inline_project_enabled());
        self.core.set_ignored_paths(ignored_paths);
        self.core.set_asset_roots(asset_roots);

        if let Some(workspace) = model.primary_workspace() {
            self.core
                .set_config(settings.apply_project_config(workspace.config().clone()));
        }
        // Explicitly admitted external roots inherit their unique owning
        // workspace's settings. Never apply one adopted marker to another
        // project via the primary-workspace fallback.
        let mut workspace_configs = model
            .workspaces()
            .iter()
            .map(|workspace| {
                (
                    workspace.root().to_path_buf(),
                    settings.apply_project_config(workspace.config().clone()),
                )
            })
            .collect::<Vec<_>>();
        let mut external = BTreeMap::new();
        for workspace in model.workspaces() {
            for root in workspace
                .require_roots()
                .iter()
                .map(PathBuf::as_path)
                .chain(
                    workspace
                        .type_libraries()
                        .iter()
                        .map(|library| library.root()),
                )
            {
                if model.workspaces().iter().any(|candidate| {
                    root.starts_with(candidate.root()) || candidate.root().starts_with(root)
                }) {
                    continue;
                }
                if workspace_owner_for_path(&model, root)
                    .is_some_and(|owner| owner.root() == workspace.root())
                {
                    external.insert(
                        root.to_path_buf(),
                        settings.apply_project_config(workspace.config().clone()),
                    );
                }
            }
        }
        workspace_configs.extend(external);
        self.core.set_workspace_configs(workspace_configs);
        self.core.refresh_asset_index_from_disk();

        self.project_model = Some(model);
    }

    pub(super) fn format_language_for_path(&self, path: &Path) -> tua_core::ParsedLanguage {
        match source_kind_for_path(path, self.project_model.as_ref()) {
            Some(SourceKind::Lua) => tua_core::ParsedLanguage::Lua,
            _ => tua_core::ParsedLanguage::Tua,
        }
    }

    pub(super) fn uses_luau_formatter(&self, uri: &str) -> bool {
        if self.project_model_error.is_some() {
            return false;
        }
        let Some(document) = self.documents.get(uri) else {
            return false;
        };
        self.is_luau_typed_path(&document.path) || self.selects_standalone_luau(document)
    }

    fn selects_standalone_luau(&self, document: &OpenDocument) -> bool {
        let path = &document.path;
        if path.starts_with(UNTITLED_SOURCE_ROOT) {
            return true;
        }
        self.project_model_error.is_none()
            && path.is_absolute()
            && tua_core::config::is_loose_luau(path)
            && document.config_root.is_none()
            && self
                .project_model
                .as_ref()
                .and_then(|model| workspace_owner_for_path(model, path))
                .is_none_or(|workspace| !workspace.config_found())
    }

    fn selects_standalone_stock_source(
        &self,
        document: &OpenDocument,
        settings: &WorkspaceSettings,
    ) -> bool {
        let path = &document.path;
        let kind = source_kind_from_extension(path);
        self.project_model_error.is_none()
            && path.is_absolute()
            && matches!(kind, Some(SourceKind::Lua | SourceKind::Dialogue))
            && document.config_root.is_none()
            && self.owning_workspace(path).is_none()
            && source_kind_for_path(path, self.project_model.as_ref()) == kind
            && !settings.is_ignored(path, &[])
    }

    pub(super) fn refresh_document_config_roots(&mut self, config_path: &Path) {
        let Some(root) = config_path.parent() else {
            return;
        };
        for document in self
            .documents
            .values_mut()
            .filter(|document| document.path.starts_with(root))
        {
            document.config_root =
                tua_core::config::nearest_config_root(&document.path).map(Path::to_path_buf);
        }
    }

    pub(super) fn format_options_for_path(
        &self,
        path: &Path,
        settings: &WorkspaceSettings,
    ) -> FormatOptions {
        let format_config = self
            .project_model
            .as_ref()
            .and_then(|model| {
                if path
                    .extension()
                    .is_some_and(|extension| extension == "luau")
                {
                    workspace_owner_for_path(model, path)
                } else {
                    model.workspace_for_path(path)
                }
            })
            .map(|workspace| workspace.config().format.clone())
            .unwrap_or_default();

        settings.format_options(format_config)
    }

    pub(super) fn is_source_uri(
        &self,
        uri: &str,
        roots: &[PathBuf],
        settings: &WorkspaceSettings,
    ) -> bool {
        let path = path_from_uri(uri);

        if settings.is_ignored(&path, roots) {
            return false;
        }

        source_kind_for_path(&path, self.project_model.as_ref()).is_some()
    }

    pub(super) fn is_asset_uri(
        &self,
        uri: &str,
        roots: &[PathBuf],
        settings: &WorkspaceSettings,
    ) -> bool {
        let path = path_from_uri(uri);

        if settings.is_ignored(&path, roots) || !is_love_asset_path(&path) {
            return false;
        }

        self.project_model
            .as_ref()
            .map(|model| {
                model.workspaces().iter().any(|workspace| {
                    workspace
                        .asset_roots()
                        .into_iter()
                        .any(|root| path.starts_with(root))
                })
            })
            .unwrap_or_else(|| roots.iter().any(|root| path.starts_with(root)))
    }

    fn effective_workspace_folders(&self, roots: &[PathBuf]) -> Vec<PathBuf> {
        let mut effective = roots.to_vec();

        for document in self.documents.values() {
            if let Some(root) = document.config_root.clone() {
                push_unique_path(&mut effective, root);
            }
        }

        effective
    }

    pub(super) fn revision(&self) -> u64 {
        self.core.revision()
    }
}

fn core_source_kind(kind: SourceKind) -> AnalysisSourceKind {
    match kind {
        SourceKind::Lua => AnalysisSourceKind::Lua,
        SourceKind::Dialogue => AnalysisSourceKind::Dialogue,
        SourceKind::Tua => AnalysisSourceKind::Tua,
    }
}

fn source_kind_from_vfs(kind: VfsSourceKind) -> SourceKind {
    match kind {
        VfsSourceKind::Lua => SourceKind::Lua,
        VfsSourceKind::Dialogue => SourceKind::Dialogue,
        VfsSourceKind::Tua => SourceKind::Tua,
    }
}

fn project_model_for_roots(
    roots: &[PathBuf],
    settings: &WorkspaceSettings,
) -> Result<ProjectModel, tua_core::ConfigError> {
    ProjectModel::load_with_options(ProjectModelOptions {
        workspace_folders: roots.to_vec(),
        ignored_paths: settings.ignored_paths.clone(),
        file_associations: settings.project_file_associations(),
        require_path_separator: settings.module_path_separator(),
        ..ProjectModelOptions::default()
    })
    .map(|model| {
        model.with_analysis_preferences(|diagnostics, ecs| {
            settings.apply_analysis_preferences(diagnostics, ecs);
        })
    })
}

fn path_is_vendored(path: &Path) -> bool {
    path.components().any(|component| {
        matches!(
            component.as_os_str().to_str(),
            Some("vendor" | "node_modules" | ".git")
        )
    })
}

fn discover_project_sources(
    source_dir: &Path,
    workspace: &ProjectWorkspace,
    settings: &WorkspaceSettings,
) -> Vec<(PathBuf, SourceKind)> {
    let mut files = Vec::new();

    discover_project_sources_into(source_dir, workspace, settings, &mut files);
    files.sort_by(|left, right| left.0.cmp(&right.0));
    files
}

fn discover_project_sources_shallow(
    source_dir: &Path,
    workspace: &ProjectWorkspace,
    settings: &WorkspaceSettings,
) -> Vec<(PathBuf, SourceKind)> {
    let Ok(entries) = fs::read_dir(source_dir) else {
        return Vec::new();
    };
    let mut files = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let file_type = entry.file_type().ok()?;

            if !file_type.is_file()
                || workspace.is_type_library_path(&path)
                || workspace.is_ignored(&path)
                || settings.is_ignored(&path, &[workspace.root().to_path_buf()])
            {
                return None;
            }

            admitted_workspace_source_kind(workspace, &path).map(|kind| (path, kind))
        })
        .collect::<Vec<_>>();

    files.sort_by(|left, right| left.0.cmp(&right.0));
    files
}

fn configless_sibling_module_paths(
    path: &Path,
    workspace: &ProjectWorkspace,
    settings: &WorkspaceSettings,
) -> Vec<PathBuf> {
    if workspace.config_found() || !path.starts_with(workspace.root()) {
        return Vec::new();
    }
    let Some(parent) = path.parent() else {
        return Vec::new();
    };

    discover_project_sources_shallow(parent, workspace, settings)
        .into_iter()
        .map(|(path, _)| path)
        .collect()
}

fn discover_project_sources_into(
    dir: &Path,
    workspace: &ProjectWorkspace,
    settings: &WorkspaceSettings,
    files: &mut Vec<(PathBuf, SourceKind)>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };

        if file_type.is_dir() {
            if !workspace.is_type_library_path(&path)
                && !workspace.is_ignored(&path)
                && !settings.is_ignored(&path, &[workspace.root().to_path_buf()])
            {
                discover_project_sources_into(&path, workspace, settings, files);
            }
        } else if file_type.is_file()
            && !workspace.is_type_library_path(&path)
            && !workspace.is_ignored(&path)
            && !settings.is_ignored(&path, &[workspace.root().to_path_buf()])
        {
            if let Some(kind) = admitted_workspace_source_kind(workspace, &path) {
                files.push((path, kind));
            }
        }
    }
}

fn discover_type_library_sources(
    root: &Path,
    workspace: &ProjectWorkspace,
    settings: &WorkspaceSettings,
) -> Vec<PathBuf> {
    let mut files = Vec::new();

    discover_type_library_sources_into(root, workspace, settings, &mut files);
    files.sort();
    files
}

fn discover_type_library_sources_into(
    dir: &Path,
    workspace: &ProjectWorkspace,
    settings: &WorkspaceSettings,
    files: &mut Vec<PathBuf>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };

        if workspace.is_ignored(&path)
            || settings.is_ignored(&path, &[workspace.root().to_path_buf()])
        {
            continue;
        }

        if file_type.is_dir() {
            discover_type_library_sources_into(&path, workspace, settings, files);
        } else if file_type.is_file()
            && (path.extension().and_then(|extension| extension.to_str()) == Some("lua")
                || (workspace.config().language == tua_core::ProjectLanguage::Luau
                    && workspace.source_kind_for_path(&path).is_some()))
        {
            files.push(path);
        }
    }
}

pub(super) fn is_luaurc_path(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == ".luaurc")
}

fn workspace_owner_for_path<'a>(
    model: &'a ProjectModel,
    path: &Path,
) -> Option<&'a ProjectWorkspace> {
    if let Some(workspace) = model
        .workspaces()
        .iter()
        .filter(|workspace| path.starts_with(workspace.root()))
        .max_by_key(|workspace| workspace.root().components().count())
    {
        return Some(workspace);
    }
    let mut candidates = model
        .workspaces()
        .iter()
        .filter_map(|workspace| {
            let specificity = workspace
                .require_roots()
                .iter()
                .map(PathBuf::as_path)
                .chain(
                    workspace
                        .type_libraries()
                        .iter()
                        .map(|library| library.root()),
                )
                .filter(|root| path.starts_with(root))
                .map(|root| root.components().count())
                .max()?;
            Some((specificity, workspace))
        })
        .collect::<Vec<_>>();
    candidates.sort_by_key(|(specificity, _)| std::cmp::Reverse(*specificity));
    match candidates.as_slice() {
        [(best, workspace), (other, _), ..] if best != other => Some(*workspace),
        [(_, workspace)] => Some(*workspace),
        _ => None,
    }
}

fn source_kind_for_path(path: &Path, model: Option<&ProjectModel>) -> Option<SourceKind> {
    if let Some(model) = model {
        if let Some(workspace) = workspace_owner_for_path(model, path) {
            return admitted_workspace_source_kind(workspace, path)
                .or_else(|| {
                    source_kind_from_extension(path).filter(|kind| *kind != SourceKind::Tua)
                })
                .filter(|_| workspace.luau_adoption_diagnostic(path).is_none());
        }
        if model.workspaces().iter().any(|workspace| {
            workspace.config().language == tua_core::ProjectLanguage::Luau
                && (workspace
                    .require_roots()
                    .iter()
                    .any(|root| path.starts_with(root))
                    || workspace.is_type_library_path(path))
        }) {
            // An ambiguous shared external root has no authoritative adopted
            // workspace. Do not fall through to the legacy language.
            return None;
        }
    }
    model
        .and_then(|model| {
            model.primary_workspace().filter(|workspace| {
                workspace.config().language == tua_core::ProjectLanguage::Unmarked
            })
        })
        .and_then(|workspace| admitted_workspace_source_kind(workspace, path))
        .or_else(|| source_kind_from_extension(path).filter(|kind| *kind != SourceKind::Tua))
}

fn admitted_workspace_source_kind(workspace: &ProjectWorkspace, path: &Path) -> Option<SourceKind> {
    let kind = workspace
        .source_kind_for_path(path)
        .map(source_kind_from_vfs)?;
    if workspace.luau_adoption_diagnostic(path).is_some()
        || (kind == SourceKind::Tua
            && workspace.config().language != tua_core::ProjectLanguage::Luau)
    {
        return None;
    }
    Some(kind)
}

fn source_kind_from_extension(path: &Path) -> Option<SourceKind> {
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("lua") => Some(SourceKind::Lua),
        Some("tua") => Some(SourceKind::Tua),
        Some("tdialogue") => Some(SourceKind::Dialogue),
        _ => None,
    }
}

fn is_love_asset_path(path: &Path) -> bool {
    let Some(extension) = path.extension().and_then(|extension| extension.to_str()) else {
        return false;
    };
    let extension = extension.to_ascii_lowercase();

    [
        AssetLoaderKind::Image,
        AssetLoaderKind::Sound,
        AssetLoaderKind::Music,
        AssetLoaderKind::Font,
        AssetLoaderKind::Shader,
        AssetLoaderKind::ImageData,
        AssetLoaderKind::ImageFont,
        AssetLoaderKind::SoundData,
        AssetLoaderKind::Video,
        AssetLoaderKind::VideoStream,
    ]
    .into_iter()
    .any(|kind| kind.supported_extensions().contains(&extension.as_str()))
}

fn push_unique_path(paths: &mut Vec<PathBuf>, path: PathBuf) {
    if !paths.iter().any(|existing| existing == &path) {
        paths.push(path);
    }
}

fn path_sets_differ(left: &[PathBuf], right: &[PathBuf]) -> bool {
    left.len() != right.len()
        || left
            .iter()
            .any(|path| !right.iter().any(|other| other == path))
}

fn is_shader_document(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "glsl" | "vert" | "frag" | "vs" | "fs"
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changing_one_open_document_checks_only_its_native_module() {
        use tua_core::analysis::luau_spike::{LuauCancellation, LuauStatus};
        use tua_core::fixture::Fixture;

        let fixture = Fixture::parse(
            r#"-- file: tua.toml
language = 'luau'
source = 'src'
-- file: src/player.tua
local hp = 1
return hp
-- file: src/enemy.luau
local hp = 2
return hp
"#,
        );
        let project = fixture.write_to_temp("adopted-vfs-invalidation").unwrap();
        let roots = [project.path().to_path_buf()];
        let player = project.join("src/player.tua");
        let enemy = project.join("src/enemy.luau");
        let player_uri = super::super::uri::uri_from_path(&player);
        let enemy_uri = super::super::uri::uri_from_path(&enemy);
        let player_initial = fixture.source("src/player.tua");
        let enemy_initial = fixture.source("src/enemy.luau");
        let player_changed = "local hp = 3\nreturn hp\n";
        let mut host = AnalysisHost::default();
        let settings = WorkspaceSettings::default();
        let cancellation = LuauCancellation::new().unwrap();
        host.reindex_workspace(&roots, &settings);
        host.open_document(&player_uri, player_initial, &roots, &settings);
        host.open_document(&enemy_uri, enemy_initial, &roots, &settings);
        let before = host.revision();
        let analyze = |host: &AnalysisHost, path: &Path| {
            let analysis = host
                .luau_analysis(path, &[], &cancellation)
                .unwrap()
                .analysis;
            assert_eq!(analysis.status, LuauStatus::Checked);
            assert!(analysis.diagnostics.is_empty());
            analysis.metrics.expect("native check metrics")
        };
        for path in [&player, &enemy] {
            assert_eq!(
                analyze(&host, path).checked_modules,
                std::slice::from_ref(path)
            );
        }
        host.update_document(&player_uri, player_initial, &roots, &settings);
        assert_eq!(host.revision(), before);
        assert!(analyze(&host, &player).checked_modules.is_empty());

        host.update_document(&player_uri, player_changed, &roots, &settings);
        assert_eq!(host.revision(), before + 1);
        assert_eq!(host.luau_source_text(&player), Some(player_changed));
        assert_eq!(host.luau_source_text(&enemy), Some(enemy_initial));
        let changed = analyze(&host, &player);
        assert_eq!(changed.dirty_modules, std::slice::from_ref(&player));
        assert_eq!(changed.checked_modules, [player]);
        assert_eq!(changed.validated_modules, 1);
        let untouched = analyze(&host, &enemy);
        assert!(untouched.checked_modules.is_empty());
        assert_eq!(untouched.validated_modules, 0);
    }
}
