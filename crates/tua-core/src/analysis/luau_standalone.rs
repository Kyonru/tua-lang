//! Explicit single-file analysis. Nearby source files do not enter the VFS.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::luau_definitions::{generate_project_definitions, project_luau_settings};
use super::luau_dialogue_contracts::LuauDialogueEditorFacts;
use super::luau_project::LuauProjectAnalysis;
use super::luau_project_config::{effective_luau_config, EffectiveLuauConfig};
use super::luau_spike::{
    LuauCancellation, LuauEditorOperation, LuauEditorOptions, LuauError, LuauQuery,
    LuauQueryDetails,
};
use super::StockLuaLiteralBinding;
use crate::{
    AnalysisHost, AnalysisSourceKind, Completion, Diagnostic, DiagnosticCode, DocumentSymbol,
    FoldingRange, Hover, LoadedConfig, ModelCompletionContext, ModelCompletionRejectionReason,
    ModelCompletionValidation, ModelCompletionValidationRequest, ModuleLink,
    PreparedInlineCompletion, ProjectConfig, ProjectLanguage, ProjectWorkspace, SelectionRange,
    SourcePosition, SourceSpan,
};

/// In-memory source identities for unsaved editor buffers.
pub const UNTITLED_SOURCE_ROOT: &str = "tua:/untitled";

/// The usual project query path with an immutable scope containing one
/// explicitly selected file. An editor can keep it for that buffer's lifetime.
#[derive(Clone)]
pub struct StandaloneLuauDocument {
    path: PathBuf,
    kind: AnalysisSourceKind,
    host: AnalysisHost,
    workspace: ProjectWorkspace,
    definitions: String,
    config_sources: BTreeMap<PathBuf, String>,
    effective: EffectiveLuauConfig,
}

impl StandaloneLuauDocument {
    pub fn new(
        path: &Path,
        source: String,
        config_overlay: Option<&str>,
    ) -> Result<Self, LuauError> {
        Self::with_config(path, source, config_overlay, ProjectConfig::default())
    }

    pub fn with_config(
        path: &Path,
        source: String,
        config_overlay: Option<&str>,
        mut config: ProjectConfig,
    ) -> Result<Self, LuauError> {
        let (Some(root), Some(name)) = (path.parent(), path.file_name()) else {
            return Err(LuauError::InvalidInput(
                "standalone source needs a directory and a file name".into(),
            ));
        };
        let untitled = path.starts_with(UNTITLED_SOURCE_ROOT);
        if !untitled {
            crate::path_security::reject_symlink_path(root, path)
                .map_err(LuauError::InvalidInput)?;
        }
        config.language = ProjectLanguage::Luau;
        config.source = ".".into();
        config.main = name.into();
        let workspace = ProjectWorkspace::from_loaded(
            root,
            LoadedConfig {
                path: root.join(crate::CONFIG_FILE),
                config: config.clone(),
                found: false,
            },
        );
        let definitions = generate_project_definitions(&config).map_err(LuauError::InvalidInput)?;
        let paths = [path.to_path_buf()];
        let config_sources = if untitled {
            BTreeMap::new()
        } else {
            let overlays = config_overlay
                .map(|text| (root.join(".luaurc"), text.to_owned()))
                .into_iter()
                .collect();
            workspace
                .luau_config_sources(&paths, &overlays)
                .map_err(|error| LuauError::DomainRejected(vec![error]))?
        };
        let effective = effective_luau_config(
            &workspace,
            &config_sources,
            &paths,
            &project_luau_settings(&config),
        )?;
        let kind = match path.extension().and_then(|extension| extension.to_str()) {
            Some("lua") => AnalysisSourceKind::Lua,
            Some("tdialogue") => AnalysisSourceKind::Dialogue,
            _ => AnalysisSourceKind::Tua,
        };
        let mut host = AnalysisHost::with_config(config);
        host.set_source_roots(workspace.source_roots().iter().cloned());
        host.set_module_path_workspaces([workspace.module_path_workspace()]);
        host.set_file_with_kind(path, source, kind);
        Ok(Self {
            path: path.to_path_buf(),
            kind,
            host,
            workspace,
            definitions,
            config_sources,
            effective,
        })
    }

    pub fn set_source(&mut self, source: String) {
        self.host.set_file_with_kind(&self.path, source, self.kind);
    }

    pub fn source(&self) -> Option<&str> {
        self.host.source_text(&self.path)
    }

    pub fn prepare_local_inline_completion(&self) -> Option<PreparedInlineCompletion> {
        self.host
            .prepare_local_inline_completion_with_sources(&self.path, false, false)
    }

    pub fn config_source(&self, path: &Path) -> Option<&str> {
        self.config_sources.get(path).map(String::as_str)
    }

    pub fn is_stock_lua(&self) -> bool {
        self.kind == AnalysisSourceKind::Lua
    }

    pub fn stock_lua_document_links(
        &self,
        cancellation: &LuauCancellation,
    ) -> Result<Vec<ModuleLink>, LuauError> {
        self.validate_config()?;
        self.host.stock_lua_document_links(
            &self.workspace,
            &self.path,
            &self.effective,
            cancellation,
        )
    }

    pub fn stock_lua_document_symbols(&self) -> Vec<DocumentSymbol> {
        self.host.document_symbols(&self.path)
    }

    pub fn stock_lua_folding_ranges(&self) -> Vec<FoldingRange> {
        self.host.folding_ranges(&self.path)
    }

    pub fn stock_lua_semantic_tokens(&self) -> Option<Vec<crate::SemanticToken>> {
        self.host.stock_lua_semantic_tokens(&self.path)
    }

    pub fn stock_lua_literal_inlay_hints(
        &self,
        range: crate::SourceSpan,
    ) -> Option<Vec<super::luau_spike::LuauInlayHint>> {
        self.host.stock_lua_literal_inlay_hints(&self.path, range)
    }

    pub fn stock_lua_selection_ranges(
        &self,
        positions: &[SourcePosition],
    ) -> Vec<Option<SelectionRange>> {
        self.host.selection_ranges(&self.path, positions)
    }

    pub fn documentation_annotation_hover(&self, position: SourcePosition) -> Option<Hover> {
        self.host
            .documentation_annotation_hover(&self.path, position)
    }

    pub fn documentation_annotation_completions(
        &self,
        position: SourcePosition,
    ) -> Option<Vec<Completion>> {
        self.host
            .documentation_annotation_completions(&self.path, position, true)
    }

    pub fn stock_lua_annotation_query(
        &self,
        position: SourcePosition,
        operation: LuauEditorOperation,
        options: Option<&LuauEditorOptions>,
    ) -> Option<LuauQueryDetails> {
        self.host
            .stock_lua_annotation_query(&self.path, position, operation, options)
    }

    pub fn stock_luajit_lexical_query(
        &self,
        position: SourcePosition,
        operation: LuauEditorOperation,
        options: Option<&LuauEditorOptions>,
        cancellation: &LuauCancellation,
    ) -> Result<Option<LuauQueryDetails>, LuauError> {
        self.host.stock_luajit_lexical_query(
            &self.workspace,
            &self.path,
            position,
            operation,
            options,
            Some(cancellation),
        )
    }

    pub fn stock_luajit_literal_binding(
        &self,
        position: SourcePosition,
        cancellation: &LuauCancellation,
    ) -> Result<Option<StockLuaLiteralBinding>, LuauError> {
        self.host.stock_luajit_literal_binding(
            &self.workspace,
            &self.path,
            position,
            Some(cancellation),
        )
    }

    pub fn dialogue_editor_facts(
        &self,
        position: Option<SourcePosition>,
        cancellation: &LuauCancellation,
    ) -> Result<LuauDialogueEditorFacts, LuauError> {
        self.validate_config()?;
        self.host.luau_dialogue_editor_facts(
            &self.workspace,
            &self.path,
            position,
            &self.definitions,
            &self.effective,
            Some(cancellation),
        )
    }

    pub fn analyze(
        &self,
        queries: &[LuauQuery],
        cancellation: Option<&LuauCancellation>,
        editor: bool,
    ) -> Result<LuauProjectAnalysis, LuauError> {
        self.validate_config()?;
        let query = if !editor {
            AnalysisHost::luau_project_analysis
        } else if !queries.is_empty() && queries.iter().all(LuauQuery::supports_minimal_response) {
            AnalysisHost::luau_editor_cursor_analysis
        } else {
            AnalysisHost::luau_editor_analysis
        };
        query(
            &self.host,
            &self.workspace,
            &self.path,
            queries,
            &self.definitions,
            &self.effective,
            cancellation,
        )
    }

    pub fn model_completion_context(
        &self,
        position: SourcePosition,
        budget: usize,
        editor_revision: u64,
        cancellation: Option<&LuauCancellation>,
    ) -> Result<Option<ModelCompletionContext>, LuauError> {
        self.validate_config()?;
        let mut context = self.host.luau_model_completion_context(
            &self.workspace,
            &self.path,
            position,
            budget,
            &self.definitions,
            &self.effective,
            cancellation,
        )?;
        // A sibling .luaurc edit can rebuild this document's analysis host.
        // The editor revision also invalidates completions from that old host.
        if let Some(context) = &mut context {
            context.analysis_revision = editor_revision;
        }
        Ok(context)
    }

    pub fn validate_model_completion(
        &self,
        request: ModelCompletionValidationRequest<'_>,
        editor_revision: u64,
        cancellation: Option<&LuauCancellation>,
    ) -> Result<ModelCompletionValidation, LuauError> {
        if request.analysis_revision != editor_revision {
            return Ok(ModelCompletionValidation::rejected(
                ModelCompletionRejectionReason::Stale,
                SourceSpan {
                    start: request.position,
                    end: request.position,
                },
            ));
        }
        self.validate_config()?;
        self.host.validate_luau_model_completion(
            &self.workspace,
            &self.path,
            ModelCompletionValidationRequest {
                analysis_revision: self.host.revision(),
                ..request
            },
            &self.definitions,
            &self.effective,
            cancellation,
        )
    }

    fn validate_config(&self) -> Result<(), LuauError> {
        if !self.effective.diagnostics.is_empty() {
            let diagnostics = self
                .effective
                .diagnostics
                .iter()
                .map(|diagnostic| {
                    let error = Diagnostic::error(&diagnostic.path, 1, 1, &diagnostic.message)
                        .with_code(DiagnosticCode::CONFIG_PARSE);
                    let span = diagnostic.span.and_then(|span| {
                        span.to_source_span(self.config_source(&diagnostic.path)?)
                    });
                    if let Some(span) = span {
                        error.with_range(
                            span.start.line,
                            span.start.column,
                            span.end.line,
                            span.end.column,
                        )
                    } else {
                        error
                    }
                })
                .collect();
            return Err(LuauError::DomainRejected(diagnostics));
        }
        Ok(())
    }

    pub fn diagnostics_for(&self, analysis: &LuauProjectAnalysis) -> Vec<Diagnostic> {
        self.host
            .luau_project_diagnostics(analysis, &self.workspace)
    }
}
