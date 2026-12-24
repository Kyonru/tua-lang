//! Project-wide Luau query routing. Adapters must not resolve module spellings
//! or select a language engine independently.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::module_path_index::ModulePathIndex;
use crate::{
    LuauModuleResolutionError, ProjectSourceKind, ProjectWorkspace, ResolvedLuauModule, VfsSnapshot,
};

mod document_links;
mod file_rename;
mod member_usage;
mod output_scope;
mod require_actions;
mod require_completion;
pub(super) mod resources;
pub(super) mod type_imports;
mod workspace_symbols;
use workspace_symbols::workspace_symbol_facts;

use super::luau_definitions::{qualified_game_runtime, qualified_game_runtime_modules};
use super::luau_host_modules::{generate_luau_host_modules, LuauHostModules, LuauHostNativeHook};
use super::luau_project_config::EffectiveLuauConfig;
use super::luau_shader::{
    LuauShaderAssets, LuauShaderCatalog, LuauShaderInlineInput, LuauShaderRawLiteral,
};
use super::luau_sources::SourceCatalog;
use super::luau_spike::{
    LuauAnalysis, LuauAnalysisSourceOverride, LuauAnalysisSourceRole, LuauBustedEnvironment,
    LuauCancellation, LuauDiagnostic, LuauDiagnosticOrigin, LuauDiagnosticSeverity,
    LuauEditorOperation, LuauError, LuauHostEnvironment, LuauHostModuleSource, LuauJitHints,
    LuauMetrics, LuauModuleEdge, LuauProjectInput, LuauProjectionDiagnostic, LuauQuery,
    LuauRequireIssue, LuauRequireIssueKind, LuauRequireScanStatus, LuauSession, LuauSettings,
    LuauSpan, LuauStatus,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LuauRequireOrigin {
    Authored,
    StockHost,
    BundledRuntime,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuauResolvedRequire {
    pub importer: PathBuf,
    pub literal: String,
    pub span: LuauSpan,
    pub type_only: bool,
    /// Distinguish real authored modules, native stock runtime keys, and
    /// bundled helper interfaces. None of the virtual IDs is emitted.
    pub origin: LuauRequireOrigin,
    pub module: ResolvedLuauModule,
}

/// Actual checker facts plus canonical runtime identities of the original
/// snapshot, so emission need not run a second name/type resolver.
#[derive(Clone, Debug)]
pub struct LuauProjectAnalysis {
    pub analysis: LuauAnalysis,
    pub requires: Arc<Vec<LuauResolvedRequire>>,
    // Keep all actual resolver facts for graph/navigation, but do not
    // publish diagnostics from unreferenced output-only authored Lua.
    disconnected_output_modules: Arc<BTreeSet<PathBuf>>,
    /// Number of source-local require facts resolved for this request.
    pub resolved_modules_recomputed: usize,
    /// Rich source-backed LuaCATS interface facts retained for every
    /// consumer, not just the native projected source and byte map.
    pub luacats_interfaces: Arc<BTreeMap<PathBuf, Arc<super::luau_luacats::LuaCatsProjection>>>,
    dialogue_projections:
        Arc<BTreeMap<PathBuf, Arc<super::luau_dialogue_source::DialogueProjection>>>,
    dialogue_diagnostics: Arc<Vec<crate::Diagnostic>>,
    dialogue_links: Arc<BTreeMap<PathBuf, BTreeMap<String, String>>>,
    dialogue_config: crate::config::DialogueAuthoringConfig,
    project_root: PathBuf,
    pub(super) stock_only_sources: Arc<BTreeSet<PathBuf>>,
    pub shader_catalog: Arc<LuauShaderCatalog>,
    pub i18n_catalog: Option<Arc<super::luau_i18n::LuauI18nCatalog>>,
}

impl LuauProjectAnalysis {
    /// Stock runtime data from the same source-owned projection and checked
    /// canonical require facts. No generated analysis text is emitted.
    pub fn emit_dialogue_module(
        &self,
        path: &Path,
    ) -> Result<crate::emit::LuaEmission, Vec<crate::Diagnostic>> {
        if self.analysis.entry != path
            || self.analysis.status != LuauStatus::Checked
            || self.analysis.entry_role
                != super::luau_spike::LuauAnalysisSourceRole::DialogueInterface
        {
            return Err(vec![crate::Diagnostic::error(
                path,
                1,
                1,
                "Dialogue module has no completed upstream analysis",
            )
            .with_code(crate::DiagnosticCode::DOMAIN_UPSTREAM_LUAU)]);
        }
        let projection = self.dialogue_projections.get(path).ok_or_else(|| {
            vec![
                crate::Diagnostic::error(path, 1, 1, "Missing checked dialogue projection")
                    .with_code(crate::DiagnosticCode::DOMAIN_UPSTREAM_LUAU),
            ]
        })?;
        let keys = self
            .requires
            .iter()
            .filter(|require| require.importer == path && !require.type_only)
            .map(|require| {
                (
                    require.literal.clone(),
                    require.module.canonical_runtime_key.clone(),
                )
            })
            .collect();
        let empty = BTreeMap::new();
        projection.runtime_emission(
            path,
            &keys,
            self.dialogue_links.get(path).unwrap_or(&empty),
            &self.dialogue_config,
            &self.project_root,
        )
    }

    /// Exact links from the already-resolved authored require facts.
    pub fn document_links(&self, path: &Path, source: &str) -> Vec<crate::ModuleLink> {
        document_links::links_for_module(self, path, source)
    }

    /// Authored require literal and exact resolved module at an editor cursor.
    pub fn authored_module_link_at(
        &self,
        path: &Path,
        source: &str,
        position: crate::SourcePosition,
    ) -> Option<(&str, crate::ModuleLink)> {
        document_links::link_at_position(self, path, source, position)
    }

    /// Convert upstream owned facts at the shared core boundary. Syntax,
    /// target and definition diagnostics remain hard failures independently
    /// of the ordinary source check mode.
    pub fn diagnostics(
        &self,
        snapshot: &VfsSnapshot,
        config_path: &Path,
    ) -> Vec<crate::Diagnostic> {
        use crate::{Diagnostic, DiagnosticCode, DiagnosticSeverity};
        let mut result = self.dialogue_diagnostics.as_ref().clone();
        let mut unresolved_literals = BTreeMap::<&Path, Vec<LuauSpan>>::new();
        for issue in &self.analysis.unresolved_requires {
            if snapshot
                .source(&issue.importer)
                .is_some_and(|source| issue.span.to_source_span(source).is_some())
            {
                unresolved_literals
                    .entry(&issue.importer)
                    .or_default()
                    .push(issue.span);
            }
        }
        for literals in unresolved_literals.values_mut() {
            literals.sort_unstable();
        }
        for diagnostic in &self.analysis.diagnostics {
            if self
                .disconnected_output_modules
                .contains(&diagnostic.module)
                && self.analysis.status == LuauStatus::Checked
            {
                continue;
            }
            // Plain Lua modules keep their checked exports without requiring
            // Luau annotations inside a stock Lua body.
            if diagnostic.origin == LuauDiagnosticOrigin::Type
                && diagnostic.code.as_deref() == Some("ExplicitFunctionAnnotationRecommended")
                && snapshot
                    .file(&diagnostic.module)
                    .is_some_and(|file| file.kind() == crate::VfsSourceKind::Lua)
            {
                continue;
            }
            // The project resolver owns authored literal failures. Luau
            // also reports a generic error at the enclosing call.
            if diagnostic.origin == LuauDiagnosticOrigin::Type
                && diagnostic.code.as_deref() == Some("UnknownRequire")
                && unresolved_literals
                    .get(diagnostic.module.as_path())
                    .is_some_and(|literals| {
                        let first =
                            literals.partition_point(|span| span.start < diagnostic.span.start);
                        literals
                            .get(first)
                            .is_some_and(|span| span.end <= diagnostic.span.end)
                    })
            {
                continue;
            }
            let mut message = std::borrow::Cow::Borrowed(diagnostic.message.as_str());
            let code = match diagnostic.origin {
                LuauDiagnosticOrigin::Syntax | LuauDiagnosticOrigin::Compiler => {
                    DiagnosticCode::SYNTAX_PARSE
                }
                LuauDiagnosticOrigin::Target => DiagnosticCode::EMIT_UNSUPPORTED_SYNTAX,
                LuauDiagnosticOrigin::Definition => DiagnosticCode::CONFIG_PARSE,
                LuauDiagnosticOrigin::Type => {
                    if let Some(hinted) = super::luau_type_hints::with_suggestion(&message) {
                        message = hinted.into();
                    }
                    DiagnosticCode::TYPE_UPSTREAM_LUAU
                }
                LuauDiagnosticOrigin::Lint => super::luau_diagnostic_policy::lint_code(
                    diagnostic.code.as_deref().unwrap_or("Unknown"),
                ),
                LuauDiagnosticOrigin::Asset => diagnostic
                    .code
                    .as_deref()
                    .and_then(|code| code.strip_prefix("TL"))
                    .and_then(|number| number.parse().ok())
                    .and_then(DiagnosticCode::new)
                    .filter(|code| {
                        code.is_known()
                            && code.category() == crate::DiagnosticCategory::LoweringEmission
                    })
                    .unwrap_or(DiagnosticCode::ASSET_SHADER_UNIFORM),
                LuauDiagnosticOrigin::Domain
                    if diagnostic.code.as_deref() == Some("TuaLoveUnknownCallback") =>
                {
                    let Some(replacement) = crate::love_callback::closest_name(&diagnostic.message)
                        .filter(|replacement| *replacement != diagnostic.message)
                    else {
                        continue;
                    };
                    message = format!(
                        "unknown LOVE callback `love.{}`; did you mean `love.{replacement}`?",
                        diagnostic.message
                    )
                    .into();
                    DiagnosticCode::DOMAIN_LOVE_CALLBACK
                }
                LuauDiagnosticOrigin::Domain
                    if diagnostic.code.as_deref() == Some("TuaLoveIncompatibleCallback") =>
                {
                    let Some(callback) = crate::love_callback::item(&diagnostic.message) else {
                        continue;
                    };
                    message = format!(
                        "LOVE callback `love.{}` has an incompatible parameter type; expected `{}`",
                        diagnostic.message, callback.detail
                    )
                    .into();
                    DiagnosticCode::DOMAIN_LOVE_CALLBACK
                }
                LuauDiagnosticOrigin::Domain => diagnostic
                    .code
                    .as_deref()
                    .and_then(|code| code.strip_prefix("TL"))
                    .and_then(|number| number.parse().ok())
                    .and_then(DiagnosticCode::new)
                    .filter(|code| code.category() == crate::DiagnosticCategory::Domain)
                    .unwrap_or(DiagnosticCode::DOMAIN_UPSTREAM_LUAU),
            };
            let severity = match diagnostic.severity {
                LuauDiagnosticSeverity::Error => DiagnosticSeverity::Error,
                LuauDiagnosticSeverity::Warning => DiagnosticSeverity::Warning,
                LuauDiagnosticSeverity::Info => DiagnosticSeverity::Info,
                LuauDiagnosticSeverity::Hint => DiagnosticSeverity::Hint,
            };
            if let Some(span) = snapshot
                .source(&diagnostic.module)
                .and_then(|source| diagnostic.span.to_source_span(source))
            {
                let mut finding = Diagnostic::new(
                    &diagnostic.module,
                    span.start.line,
                    span.start.column,
                    severity,
                    message.as_ref(),
                )
                .with_range(
                    span.start.line,
                    span.start.column,
                    span.end.line,
                    span.end.column,
                )
                .with_code(code);
                for related in &diagnostic.related {
                    if let Some(span) = snapshot
                        .source(&related.module)
                        .and_then(|source| related.span.to_source_span(source))
                    {
                        finding =
                            finding.with_related_information(crate::DiagnosticRelatedInformation {
                                file: related.module.clone(),
                                span,
                                message: related.message.clone(),
                            });
                    }
                }
                result.push(finding);
            } else {
                // Generated host definitions have no authored file range.
                // Report their failure on the project config, with the
                // original origin preserved in the owned upstream facts.
                result.push(
                    Diagnostic::error(
                        config_path,
                        1,
                        1,
                        format!("Luau {}: {}", diagnostic.module.display(), message),
                    )
                    .with_code(code),
                );
            }
        }
        for issue in &self.analysis.unresolved_requires {
            if self.disconnected_output_modules.contains(&issue.importer) {
                continue;
            }
            let message = match &issue.kind {
                LuauRequireIssueKind::Missing => {
                    format!("Cannot resolve module {:?}", issue.literal)
                }
                LuauRequireIssueKind::OutsideWorkspace => format!(
                    "Module {:?} escapes the configured require roots",
                    issue.literal
                ),
                LuauRequireIssueKind::InvalidSpecifier => {
                    format!("Invalid static module specifier {:?}", issue.literal)
                }
                LuauRequireIssueKind::UnavailableHostModule => format!(
                    "Stock module {:?} is unavailable on this target",
                    issue.literal
                ),
                LuauRequireIssueKind::HostRuntimeKeyConflict { candidate } => format!(
                    "Module {:?} conflicts with the stock runtime key at {}",
                    issue.literal,
                    candidate.display()
                ),
                LuauRequireIssueKind::Ambiguous { candidates } => format!(
                    "Ambiguous module {:?}: {}",
                    issue.literal,
                    candidates
                        .iter()
                        .map(|path| path.display().to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            };
            if let Some(span) = snapshot
                .source(&issue.importer)
                .and_then(|source| issue.span.to_source_span(source))
            {
                result.push(
                    Diagnostic::error(&issue.importer, span.start.line, span.start.column, message)
                        .with_range(
                            span.start.line,
                            span.start.column,
                            span.end.line,
                            span.end.column,
                        )
                        .with_code(match issue.kind {
                            LuauRequireIssueKind::UnavailableHostModule
                            | LuauRequireIssueKind::HostRuntimeKeyConflict { .. } => {
                                DiagnosticCode::EMIT_UNSUPPORTED_SYNTAX
                            }
                            _ => DiagnosticCode::LINT_MISSING_REQUIRE,
                        }),
                );
            }
        }
        let mut runtime_keys: BTreeMap<&Path, BTreeSet<&str>> = BTreeMap::new();
        for requirement in self.requires.iter().filter(|requirement| {
            !requirement.type_only
                && !self
                    .disconnected_output_modules
                    .contains(&requirement.importer)
        }) {
            if let Some(path) = &requirement.module.runtime_path {
                runtime_keys
                    .entry(path)
                    .or_default()
                    .insert(&requirement.module.authored_runtime_key);
            }
        }
        for requirement in self.requires.iter().filter(|requirement| {
            !requirement.type_only
                && !self
                    .disconnected_output_modules
                    .contains(&requirement.importer)
        }) {
            let message = match &requirement.module.runtime_path {
                None if requirement.origin != LuauRequireOrigin::Authored => None,
                None => Some(format!("Runtime require {:?} refers to an analysis-only module; use a real runtime module or an explicit shared type declaration", requirement.literal)),
                Some(path) if runtime_keys.get(path.as_path()).is_some_and(|keys| keys.len() > 1) => Some(format!(
                    "Module {:?} has conflicting Lua runtime require keys; use a consistent key {:?}",
                    requirement.literal, requirement.module.canonical_runtime_key
                )),
                _ => None,
            };
            if let Some(message) = message {
                if let Some(span) = snapshot
                    .source(&requirement.importer)
                    .and_then(|source| requirement.span.to_source_span(source))
                {
                    result.push(
                        Diagnostic::error(
                            &requirement.importer,
                            span.start.line,
                            span.start.column,
                            message,
                        )
                        .with_range(
                            span.start.line,
                            span.start.column,
                            span.end.line,
                            span.end.column,
                        )
                        .with_code(DiagnosticCode::EMIT_UNSUPPORTED_SYNTAX),
                    );
                }
            }
        }
        for unqualified in &self.analysis.unqualified_domains {
            if self
                .disconnected_output_modules
                .contains(&unqualified.module)
            {
                continue;
            }
            if let Some(span) = snapshot
                .source(&unqualified.module)
                .and_then(|source| unqualified.span.to_source_span(source))
            {
                result.push(
                    Diagnostic::error(
                        &unqualified.module,
                        span.start.line,
                        span.start.column,
                        format!(
                            "Signal event {:?} is not yet qualified by the Luau domain engine: {}",
                            unqualified.event, unqualified.reason
                        ),
                    )
                    .with_range(
                        span.start.line,
                        span.start.column,
                        span.end.line,
                        span.end.column,
                    )
                    .with_code(DiagnosticCode::DOMAIN_UPSTREAM_LUAU),
                );
            }
        }
        for diagnostic in &self.analysis.projection_diagnostics {
            if self
                .disconnected_output_modules
                .contains(&diagnostic.module)
            {
                continue;
            }
            result.push(
                Diagnostic::error(
                    config_path,
                    1,
                    1,
                    format!(
                        "Luau analysis interface {}: {} ({})",
                        diagnostic.authored_path.display(),
                        diagnostic.message,
                        diagnostic.reason
                    ),
                )
                .with_code(DiagnosticCode::CONFIG_PARSE),
            );
        }
        if let Some(catalog) = &self.i18n_catalog {
            result.extend(catalog.diagnostics());
        }
        if self.analysis.status != LuauStatus::Checked && result.is_empty() {
            result.push(
                Diagnostic::error(
                    config_path,
                    1,
                    1,
                    format!("Luau analysis did not complete: {:?}", self.analysis.status),
                )
                .with_code(DiagnosticCode::CONFIG_PARSE),
            );
        }
        result
    }
}

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauSessionHealth {
    pub revision: u64,
    pub entry: PathBuf,
    pub status: LuauStatus,
    pub resolved_modules_recomputed: usize,
    pub usage_facts_included: bool,
    pub metrics: Option<LuauMetrics>,
}

#[derive(Debug)]
struct PreparedHostInput {
    revision: u64,
    identity: Arc<()>,
    definitions: String,
    settings: LuauSettings,
}

#[derive(Debug)]
struct ResolvedRevision {
    revision: u64,
    source_identity: Arc<BTreeMap<PathBuf, crate::vfs::VfsSourceVersion>>,
    snapshot_options: crate::vfs::VfsOptions,
    definitions_input: Arc<str>,
    config: EffectiveLuauConfig,
    workspace_config: crate::ProjectConfig,
    module_path_revision: u64,
    sources: Vec<PathBuf>,
    declarations: BTreeMap<String, Vec<PathBuf>>,
    overrides: Vec<LuauAnalysisSourceOverride>,
    generated_data: Arc<super::luau_luacats::GeneratedDataAnnotations>,
    host_modules: Vec<LuauHostModuleSource>,
    luacats_interfaces: Arc<BTreeMap<PathBuf, Arc<super::luau_luacats::LuaCatsProjection>>>,
    dialogue_projections:
        Arc<BTreeMap<PathBuf, Arc<super::luau_dialogue_source::DialogueProjection>>>,
    dialogue_diagnostics: Arc<Vec<crate::Diagnostic>>,
    dialogue_links: Arc<BTreeMap<PathBuf, BTreeMap<String, String>>>,
    rejected_dialogues: BTreeMap<PathBuf, Vec<crate::Diagnostic>>,
    rejected_lua: BTreeMap<PathBuf, Vec<crate::Diagnostic>>,
    recoverable_lua_syntax: BTreeMap<PathBuf, Vec<crate::Diagnostic>>,
    paired_lua: BTreeSet<PathBuf>,
    stock_only_sources: Arc<BTreeSet<PathBuf>>,
    runtime_require_edges: Arc<BTreeSet<(PathBuf, String)>>,
    shader_catalog: Arc<LuauShaderCatalog>,
    shader_assets: Option<Arc<LuauShaderAssets>>,
    i18n_catalog: Option<Arc<super::luau_i18n::LuauI18nCatalog>>,
    shader_asset_generation: u64,
    resource_catalog: Arc<resources::ResourceCatalog>,
    shader_inline_keys: BTreeMap<PathBuf, Vec<LuauShaderRawLiteral>>,
    edges: Vec<LuauModuleEdge>,
    output_diagnostic_scope: output_scope::OutputDiagnosticScope,
    issues: Vec<LuauRequireIssue>,
    scan_diagnostics: Vec<LuauDiagnostic>,
    projection_diagnostics: Vec<LuauProjectionDiagnostic>,
    requires: Arc<Vec<LuauResolvedRequire>>,
    require_write: bool,
}

impl ResolvedRevision {
    fn authored_luacats_hover_documentation(
        &self,
        snapshot: &VfsSnapshot,
        location: &super::luau_spike::LuauEditorLocation,
    ) -> Option<&str> {
        if !self.generated_data.contains_key(&location.module) {
            return None;
        }
        let interface = self.luacats_interfaces.get(&location.module)?;
        let source = snapshot.source(&location.module)?;
        let span = location.span.to_source_span(source)?;
        let start = crate::source_text::byte_for_position(source, span.start)?;
        let end = crate::source_text::byte_for_position(source, span.end)?;
        let mut matching = interface.origins.iter().filter(|origin| {
            origin.kind == super::luau_luacats::LuaCatsOriginKind::Field
                && origin.source == (start..end)
        });
        let documentation = matching.next()?.documentation.as_deref()?;
        (matching.next().is_none()
            && !documentation.is_empty()
            && documentation.len() <= 4096
            && !documentation
                .bytes()
                .any(|byte| byte.is_ascii_control() && !matches!(byte, b'\t' | b'\n')))
        .then_some(documentation)
    }
}

#[derive(Debug)]
struct CachedRequires {
    version: crate::vfs::VfsSourceVersion,
    module_path_revision: u64,
    aliases: Option<BTreeMap<String, super::luau_project_config::LuauAliasTarget>>,
    extension: String,
    projection: Option<LuauAnalysisSourceOverride>,
    requires: Vec<LuauResolvedRequire>,
    external_runtime_requires: Vec<String>,
    issues: Vec<LuauRequireIssue>,
    diagnostics: Vec<LuauDiagnostic>,
    projection_diagnostics: Vec<LuauProjectionDiagnostic>,
    require_write: bool,
}

#[derive(Debug, Default)]
pub(super) struct ProjectSession {
    native: LuauSession,
    resolution: Option<ResolvedRevision>,
    source_requires: BTreeMap<PathBuf, CachedRequires>,
    output_diagnostics_cache: Option<(u64, PathBuf, Arc<BTreeSet<PathBuf>>)>,
    source_catalog: SourceCatalog,
    i18n_catalog: super::luau_i18n::LuauI18nCatalogCache,
    dialogue_voice: super::luau_dialogue_contracts::DialogueVoiceIndex,
    dialogue_project_cache: Option<(u64, Arc<crate::dialogue_asset::project::DialogueProject>)>,
    host_catalog: Option<(String, LuauHostModules)>,
    member_usage: member_usage::MemberUsageIndex,
    prepared_host: Option<PreparedHostInput>,
    health: Option<LuauSessionHealth>,
    scan_revision: Option<u64>,
}

pub(super) struct ProjectRequest<'a> {
    pub revision: u64,
    pub module_path_revision: u64,
    pub snapshot: &'a VfsSnapshot,
    pub modules: &'a ModulePathIndex,
    pub workspace: &'a ProjectWorkspace,
    pub asset_index: Option<&'a crate::asset::AssetIndex>,
    pub asset_index_generation: u64,
    pub entry: &'a Path,
    pub queries: &'a [LuauQuery],
    pub definitions: &'a str,
    pub config: &'a EffectiveLuauConfig,
    pub jit: &'a crate::JitConfig,
    pub completion_sequence_ranking: &'a crate::completion::CompletionSequenceRankingConfig,
    pub completion_adaptive_stats: &'a crate::CompletionAdaptiveStats,
    pub allow_incomplete: bool,
    pub include_usage_facts: bool,
}

impl ProjectSession {
    pub(super) fn cached_authored_member_uses(
        &self,
        path: &Path,
        version: crate::vfs::VfsSourceVersion,
    ) -> Option<super::luau_spike::LuauMemberUses> {
        self.native.cached_authored_member_uses(path, version)
    }

    fn sync_host_catalog(&mut self, target: &crate::ProjectTarget) -> Result<(), LuauError> {
        if self
            .host_catalog
            .as_ref()
            .is_none_or(|(raw, _)| raw != &target.raw)
        {
            let catalog = generate_luau_host_modules(target).map_err(LuauError::InvalidInput)?;
            self.host_catalog = Some((target.raw.clone(), catalog));
            self.source_requires.clear();
        }
        Ok(())
    }

    /// Speculative inline retrieval may use the current resolved dependency
    /// set without parsing or checking on the request path.
    pub(super) fn inline_pattern_targets(
        &self,
        revision: u64,
        path: &Path,
        version: crate::vfs::VfsSourceVersion,
        limit: usize,
    ) -> Option<BTreeSet<PathBuf>> {
        let resolved = self.resolution.as_ref()?;
        let cached = self.source_requires.get(path)?;
        if resolved.revision != revision || resolved.require_write || cached.version != version {
            return None;
        }
        let mut targets = BTreeSet::new();
        for requirement in &cached.requires {
            if requirement.origin == LuauRequireOrigin::Authored && !requirement.type_only {
                targets.insert(requirement.module.analysis_path.clone());
                if targets.len() > limit {
                    return None;
                }
            }
        }
        Some(targets)
    }

    pub(super) fn health(&self) -> Option<&LuauSessionHealth> {
        self.health.as_ref()
    }

    pub(super) fn dialogue_project(
        &mut self,
        revision: u64,
        snapshot: &VfsSnapshot,
        workspace: &ProjectWorkspace,
        modules: &ModulePathIndex,
    ) -> Result<Arc<crate::dialogue_asset::project::DialogueProject>, LuauError> {
        self.accept_scan_revision(revision)?;
        if let Some((cached_revision, project)) = &self.dialogue_project_cache {
            if *cached_revision == revision {
                return Ok(project.clone());
            }
        }
        let plan = self.source_catalog.prepare(snapshot, workspace, modules)?;
        let project = Arc::new(crate::dialogue_asset::project::DialogueProject::new(
            plan.dialogues
                .into_iter()
                .map(|(path, projection)| (path, projection.document.clone()))
                .collect(),
            plan.rejected_dialogues,
        ));
        self.dialogue_project_cache = Some((revision, project.clone()));
        Ok(project)
    }

    pub(super) fn dialogue_voice_facts(
        &mut self,
        revision: u64,
        snapshot: &VfsSnapshot,
        workspace: &ProjectWorkspace,
        modules: &ModulePathIndex,
    ) -> Result<Arc<Vec<(PathBuf, crate::dialogue_asset::DialogueName)>>, LuauError> {
        self.accept_scan_revision(revision)?;
        self.dialogue_voice
            .synchronize(revision, snapshot, workspace, modules)
            .map_err(LuauError::InvalidInput)
    }

    pub(super) fn localization_catalog(
        &mut self,
        revision: u64,
        snapshot: &VfsSnapshot,
        workspace: &ProjectWorkspace,
        modules: &ModulePathIndex,
    ) -> Result<Option<Arc<super::luau_i18n::LuauI18nCatalog>>, LuauError> {
        self.accept_scan_revision(revision)?;
        let dialogue_paths = if workspace.config().i18n.enabled {
            snapshot
                .files()
                .filter(|file| {
                    file.kind() == crate::VfsSourceKind::Dialogue
                        && file.path().starts_with(workspace.primary_source_root())
                        && modules.luau_workspace_root(file.path()) == Some(workspace.root())
                        && !workspace.is_ignored(file.path())
                })
                .map(|file| file.path().to_path_buf())
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        self.i18n_catalog
            .synchronize(
                snapshot,
                workspace.primary_source_root(),
                &workspace.config().i18n,
                &dialogue_paths,
            )
            .map_err(LuauError::InvalidInput)
    }

    fn accept_scan_revision(&mut self, revision: u64) -> Result<(), LuauError> {
        if let Some(accepted_revision) = self.scan_revision.filter(|accepted| *accepted > revision)
        {
            return Err(LuauError::Stale {
                revision,
                accepted_revision,
            });
        }
        self.scan_revision = Some(revision);
        Ok(())
    }

    pub(super) fn needs_stock_lua_lexical_facts(
        &mut self,
        revision: u64,
        snapshot: &VfsSnapshot,
        path: &Path,
        cancellation: Option<&LuauCancellation>,
    ) -> Result<bool, LuauError> {
        self.accept_scan_revision(revision)?;
        let status = self
            .native
            .authored_syntax_status(snapshot, path, cancellation)?;
        Ok(status == LuauRequireScanStatus::SyntaxRejected)
    }

    fn prepare_source_scans(
        &mut self,
        snapshot: &VfsSnapshot,
        workspace: &ProjectWorkspace,
        modules: &ModulePathIndex,
        cancellation: Option<&LuauCancellation>,
    ) -> Result<
        (
            super::luau_sources::SourcePlan,
            BTreeMap<PathBuf, super::luau_spike::LuauRequireScan>,
        ),
        LuauError,
    > {
        let mut plan = self.source_catalog.prepare(snapshot, workspace, modules)?;
        let mut scans = self.native.require_sites_with_overrides(
            snapshot,
            &plan.paths,
            &plan.overrides,
            cancellation,
        )?;
        let mut projected_static_lua = false;
        let mut unparsed_runtime_bodies = BTreeSet::new();
        let interface_only_runtimes = if plan.generated_data.is_empty() {
            BTreeSet::new()
        } else {
            let mut runtimes = qualified_game_runtime_modules(workspace.config())
                .into_iter()
                .filter(|module| !module.explicit_qualified)
                .map(|module| module.canonical_runtime_key)
                .collect::<BTreeSet<_>>();
            if qualified_game_runtime(workspace.config(), "Scene3D").is_some() {
                // The model importer emits checked LuaCATS load contracts.
                // These bundled loaders consume the generated mesh buffers
                // at runtime and have no explicit Luau module interface.
                runtimes.extend(["tuascene3d_model", "tuascene3d_animation"]);
            }
            runtimes
        };
        for (path, scan) in &scans {
            if plan.paired_lua.contains(path) {
                if scan.status == LuauRequireScanStatus::SyntaxRejected {
                    unparsed_runtime_bodies.insert(path.clone());
                }
                continue;
            }
            if workspace.source_classification(path) != ProjectSourceKind::Lua
                || plan.overrides.iter().any(|source| source.module == *path)
            {
                continue;
            }
            // Preserve the exact LuaCATS interface when the body imports
            // a bundled loader without a qualified require type, or when
            // the original LuaJIT body exceeds Luau's grammar.
            let runtime_interface_import = plan.generated_data.contains_key(path)
                && scan.requires.iter().any(|site| {
                    interface_only_runtimes.contains(site.literal.as_str())
                        && matches!(
                            modules.resolve_luau_requirement_with_declarations(
                                path,
                                &site.literal,
                                &workspace.config().extension,
                                workspace.require_path_separator(),
                                None,
                                &plan.declarations,
                            ),
                            Err(LuauModuleResolutionError::Missing)
                        )
                });
            if scan.status == LuauRequireScanStatus::SyntaxRejected || runtime_interface_import {
                plan.generated_data.remove(path);
                match self.source_catalog.project_static(
                    snapshot,
                    path,
                    workspace.target().lua_version,
                ) {
                    Ok(Some(source)) => {
                        plan.overrides.push(source);
                        if let Some(projection) = self.source_catalog.projection(path) {
                            plan.projections.insert(path.clone(), projection);
                        }
                        projected_static_lua = true;
                    }
                    Err(LuauError::DomainRejected(errors))
                        if scan.status == LuauRequireScanStatus::SyntaxRejected
                            && !snapshot.options().authored_output_paths.contains(path)
                            && !errors.is_empty()
                            && errors.iter().all(|error| {
                                error.code == Some(crate::DiagnosticCode::SYNTAX_PARSE)
                            }) =>
                    {
                        // The stock parser also rejected this source. Keep
                        // its authored text available for Luau's editor
                        // recovery while retaining the stock syntax errors
                        // for strict checks and emission.
                        plan.recoverable_lua_syntax.insert(path.clone(), errors);
                    }
                    Err(error) if snapshot.options().authored_output_paths.contains(path) => {
                        let text = snapshot
                            .source(path)
                            .expect("scanned authored output source");
                        let mut errors = scan
                            .diagnostics
                            .iter()
                            .filter_map(|diagnostic| {
                                let span = diagnostic.span.to_source_span(text)?;
                                Some(
                                    crate::Diagnostic::error(
                                        path,
                                        span.start.line,
                                        span.start.column,
                                        &diagnostic.message,
                                    )
                                    .with_range(
                                        span.start.line,
                                        span.start.column,
                                        span.end.line,
                                        span.end.column,
                                    )
                                    .with_code(crate::DiagnosticCode::SYNTAX_PARSE),
                                )
                            })
                            .collect::<Vec<_>>();
                        if errors.is_empty() {
                            errors.push(crate::Diagnostic::error(path, 1, 1, error.to_string()));
                        }
                        self.source_catalog.remember_rejected_lua(
                            path,
                            snapshot
                                .source_version(path)
                                .expect("scanned source version"),
                            errors.clone(),
                        );
                        plan.rejected_lua.insert(path.clone(), errors);
                    }
                    Err(LuauError::DomainRejected(errors)) => {
                        self.source_catalog.remember_rejected_lua(
                            path,
                            snapshot
                                .source_version(path)
                                .expect("scanned authored Lua source version"),
                            errors.clone(),
                        );
                        plan.rejected_lua.insert(path.clone(), errors);
                    }
                    Ok(None) => {}
                    Err(error) => return Err(error),
                }
            }
        }
        if !plan.rejected_lua.is_empty() || !unparsed_runtime_bodies.is_empty() {
            let admitted = |path: &Path| {
                !plan.rejected_lua.contains_key(path) && !unparsed_runtime_bodies.contains(path)
            };
            plan.paths.retain(|path| admitted(path));
            scans.retain(|path, _| admitted(path));
            plan.generated_data
                .retain(|path, _| !unparsed_runtime_bodies.contains(path));
        }
        if projected_static_lua {
            plan.overrides
                .sort_by(|left, right| left.module.cmp(&right.module));
            scans = self.native.require_sites_with_overrides(
                snapshot,
                &plan.paths,
                &plan.overrides,
                cancellation,
            )?;
        }
        Ok((plan, scans))
    }

    /// An explicit Module Explorer request uses the source catalog's
    /// actual admitted paths (not every file with a Lua extension).
    pub(super) fn module_graph_paths(
        &mut self,
        revision: u64,
        snapshot: &VfsSnapshot,
        workspace: &ProjectWorkspace,
        modules: &ModulePathIndex,
        cancellation: Option<&LuauCancellation>,
    ) -> Result<Vec<PathBuf>, LuauError> {
        if cancellation.is_some_and(LuauCancellation::is_cancelled) {
            return Err(LuauError::Cancelled);
        }
        self.accept_scan_revision(revision)?;
        if let Some(resolved) = self
            .resolution
            .as_ref()
            .filter(|resolved| resolved.revision == revision)
        {
            let mut paths = resolved.sources.clone();
            paths.retain(|path| !resolved.paired_lua.contains(path));
            paths.extend(resolved.rejected_dialogues.keys().cloned());
            paths.extend(resolved.rejected_lua.keys().cloned());
            return Ok(paths);
        }
        let (plan, _) = self.prepare_source_scans(snapshot, workspace, modules, cancellation)?;
        let mut paths = plan.paths;
        paths.retain(|path| !plan.paired_lua.contains(path));
        paths.extend(plan.rejected_dialogues.into_keys());
        paths.extend(plan.rejected_lua.into_keys());
        Ok(paths)
    }

    /// Source-only workspace navigation shares exactly the upstream parser
    /// records used by require discovery; it never invokes Frontend::check.
    pub fn workspace_symbols(
        &mut self,
        revision: u64,
        snapshot: &VfsSnapshot,
        workspace: &ProjectWorkspace,
        modules: &ModulePathIndex,
        query: &str,
        cancellation: Option<&LuauCancellation>,
    ) -> Result<Vec<crate::WorkspaceSymbol>, LuauError> {
        if cancellation.is_some_and(LuauCancellation::is_cancelled) {
            return Err(LuauError::Cancelled);
        }
        self.accept_scan_revision(revision)?;
        let (plan, scans) =
            self.prepare_source_scans(snapshot, workspace, modules, cancellation)?;
        workspace_symbol_facts(snapshot, workspace, &plan, &scans, query, cancellation)
    }

    /// Discover exact-name candidates from the same cached upstream AST
    /// scans already used for the current project resolution. This step
    /// does not type-check candidate modules; the explicit native operation
    /// will check only the bounded returned set in the retained Frontend.
    #[allow(clippy::too_many_arguments)] // Shared revision, snapshot, resolver, and bounded query.
    pub(super) fn import_targets(
        &mut self,
        revision: u64,
        snapshot: &VfsSnapshot,
        workspace: &ProjectWorkspace,
        modules: &ModulePathIndex,
        entry: &Path,
        selection: type_imports::ImportSelection<'_>,
        cancellation: Option<&LuauCancellation>,
    ) -> Result<type_imports::ImportTargets, LuauError> {
        let resolved = self
            .resolution
            .as_ref()
            .filter(|resolved| resolved.revision == revision)
            .ok_or_else(|| {
                LuauError::InvalidInput("Missing current import project resolution".into())
            })?;
        let host = &self
            .host_catalog
            .as_ref()
            .ok_or_else(|| LuauError::InvalidInput("Missing current import host catalog".into()))?
            .1;
        let scans = self.native.require_sites_with_overrides(
            snapshot,
            &resolved.sources,
            &resolved.overrides,
            cancellation,
        )?;
        type_imports::candidate_targets(
            entry,
            selection,
            &scans,
            resolved,
            workspace,
            modules,
            host,
            cancellation,
        )
    }

    pub fn analyze(
        &mut self,
        request: ProjectRequest<'_>,
        cancellation: Option<&LuauCancellation>,
    ) -> Result<LuauProjectAnalysis, LuauError> {
        if let Some(resolved) = self
            .resolution
            .as_ref()
            .filter(|resolved| resolved.revision > request.revision)
        {
            return Err(LuauError::Stale {
                revision: request.revision,
                accepted_revision: resolved.revision,
            });
        }
        if self.resolution.as_ref().is_some_and(|resolved| {
            resolved.revision == request.revision
                && (!Arc::ptr_eq(
                    &resolved.source_identity,
                    request.snapshot.source_identity(),
                ) || resolved.snapshot_options != *request.snapshot.options()
                    || resolved.definitions_input.as_ref() != request.definitions
                    || resolved.config != *request.config
                    || resolved.workspace_config != *request.workspace.config()
                    || resolved.module_path_revision != request.module_path_revision
                    || resolved.shader_asset_generation != request.asset_index_generation)
        }) {
            return Err(LuauError::Conflict {
                revision: request.revision,
            });
        }
        self.accept_scan_revision(request.revision)?;
        let target = crate::ProjectTarget::parse(&request.workspace.config().target);
        self.sync_host_catalog(&target)?;
        let capabilities = target
            .luau_runtime_capabilities()
            .ok_or_else(|| LuauError::InvalidInput("unqualified Luau target".into()))?;
        let mut resolved_modules_recomputed = 0;
        if self
            .resolution
            .as_ref()
            .is_none_or(|resolved| resolved.revision != request.revision)
        {
            let game_modules = qualified_game_runtime_modules(request.workspace.config())
                .into_iter()
                .filter(|module| module.explicit_qualified)
                .map(|module| (module.canonical_runtime_key, module))
                .collect::<BTreeMap<_, _>>();
            let external_runtime_interface =
                (!request.workspace.config().diagnostics.missing_requires).then(|| {
                    LuauHostModuleSource {
                        module: PathBuf::from("@tua-host-modules/optional-runtime-require.luau"),
                        analysis_source: Arc::from("local value: unknown = nil\nreturn value\n"),
                    }
                });
            if self
                .resolution
                .as_ref()
                .is_some_and(|resolved| resolved.workspace_config != *request.workspace.config())
            {
                self.source_requires.clear();
            }
            let (plan, scans) = self.prepare_source_scans(
                request.snapshot,
                request.workspace,
                request.modules,
                cancellation,
            )?;
            self.member_usage.synchronize(&scans);
            if self.resolution.as_ref().is_some_and(|resolved| {
                resolved.sources != plan.paths || resolved.declarations != plan.declarations
            }) {
                self.source_requires.clear();
            }
            let i18n_catalog = self.localization_catalog(
                request.revision,
                request.snapshot,
                request.workspace,
                request.modules,
            )?;
            let host_catalog = &self
                .host_catalog
                .as_ref()
                .expect("generated stock catalog")
                .1;
            let sources = plan.paths;
            let admitted = sources.iter().collect::<BTreeSet<_>>();
            let mut edges = BTreeSet::new();
            let mut runtime_require_edges = BTreeSet::new();
            let mut issues = Vec::new();
            let mut requires = Vec::new();
            let mut scan_diagnostics = Vec::new();
            let mut projection_diagnostics = Vec::new();
            let mut require_write = false;
            self.source_requires
                .retain(|path, _| admitted.contains(path));
            let has_love = target.love_version.is_some();
            let resource_catalog = if let Some(prior) = self.resolution.as_ref().filter(|prior| {
                prior.workspace_config == *request.workspace.config()
                    && prior.shader_asset_generation == request.asset_index_generation
            }) {
                Arc::clone(&prior.resource_catalog)
            } else if has_love {
                Arc::new(resources::catalog(request.asset_index, request.workspace))
            } else {
                Arc::new(resources::ResourceCatalog::default())
            };
            let shader_inline_keys = if has_love {
                scans
                    .iter()
                    .filter(|(module, scan)| {
                        !scan.raw_string_literals.is_empty()
                            && !plan
                                .overrides
                                .iter()
                                .any(|source| source.module == **module)
                    })
                    .map(|(module, scan)| (module.clone(), scan.raw_string_literals.clone()))
                    .collect::<BTreeMap<_, _>>()
            } else {
                BTreeMap::new()
            };
            // Ordinary edits with unchanged raw GLSL sites and the same
            // captured asset generation do not parse/project shader models.
            let (shader_catalog, shader_assets) = if let Some(prior) =
                self.resolution.as_ref().filter(|prior| {
                    prior.workspace_config == *request.workspace.config()
                        && prior.shader_asset_generation == request.asset_index_generation
                        && prior.shader_inline_keys == shader_inline_keys
                }) {
                (
                    Arc::clone(&prior.shader_catalog),
                    prior.shader_assets.clone(),
                )
            } else if has_love {
                let mut excluded = request.workspace.analysis_output_roots();
                excluded.push(request.workspace.root().join(".tua"));
                let dist = request.workspace.root().join("dist");
                if !request.workspace.primary_source_root().starts_with(&dist) {
                    excluded.push(dist);
                }
                let catalog = LuauShaderCatalog::build(
                    request.asset_index,
                    &excluded,
                    shader_inline_keys.iter().filter_map(|(module, literals)| {
                        Some(LuauShaderInlineInput {
                            module,
                            source: request.snapshot.source(module)?,
                            literals,
                        })
                    }),
                )
                .map_err(LuauError::InvalidInput)?;
                let wire = Some(Arc::new(catalog.wire.clone()));
                (Arc::new(catalog), wire)
            } else {
                (Arc::new(LuauShaderCatalog::default()), None)
            };
            for (importer, mut scan) in scans {
                let version = request.snapshot.source_version(&importer).ok_or_else(|| {
                    LuauError::InvalidInput("Require source is not in snapshot".into())
                })?;
                let aliases = request.config.aliases_for_source(&importer);
                let extension = &request.workspace.config().extension;
                let projection = plan
                    .overrides
                    .iter()
                    .find(|source| source.module == importer);
                let luacats_interface = projection
                    .is_some_and(|source| source.role == LuauAnalysisSourceRole::LuaCatsInterface);
                let reused = self.source_requires.get(&importer).is_some_and(|cached| {
                    cached.version == version
                        && cached.module_path_revision == request.module_path_revision
                        && cached.aliases.as_ref() == aliases
                        && cached.extension == *extension
                        && cached.projection.as_ref() == projection
                });
                if !reused {
                    resolved_modules_recomputed += 1;
                    let mut cached = CachedRequires {
                        version,
                        module_path_revision: request.module_path_revision,
                        aliases: aliases.cloned(),
                        extension: extension.clone(),
                        projection: projection.cloned(),
                        requires: Vec::new(),
                        external_runtime_requires: Vec::new(),
                        issues: Vec::new(),
                        diagnostics: scan.diagnostics,
                        projection_diagnostics: scan.projection_diagnostics,
                        require_write: scan.require_write,
                    };
                    // The pinned recovery parser may still identify complete
                    // literal require nodes in a partially typed source. Use
                    // only those exact nodes, not guessed dependency strings.
                    // Strict requests will reject syntax before analysis.
                    if scan.status == LuauRequireScanStatus::SyntaxRejected
                        && (request
                            .workspace
                            .source_classification(&importer)
                            .is_typed()
                            || plan.recoverable_lua_syntax.contains_key(&importer))
                    {
                        scan.requires = scan.recovered_requires;
                    }
                    for site in scan.requires {
                        let alias_base = site
                            .literal
                            .strip_prefix('@')
                            .map(|alias| alias.split('/').next().unwrap_or(""))
                            .and_then(|alias| request.config.alias_target(&importer, alias))
                            .map(|target| target.path.as_path());
                        let authored = request.modules.resolve_luau_requirement_with_declarations(
                            &importer,
                            &site.literal,
                            &request.workspace.config().extension,
                            request.workspace.require_path_separator(),
                            alias_base,
                            &plan.declarations,
                        );
                        let stock = host_catalog.modules.get(&site.literal);
                        let bundled = game_modules.get(site.literal.as_str());
                        let resolved = match authored {
                            Ok(module)
                                if stock.is_some()
                                    || host_catalog
                                        .modules
                                        .contains_key(&module.canonical_runtime_key) =>
                            {
                                Err(LuauRequireIssueKind::HostRuntimeKeyConflict {
                                    candidate: module.analysis_path,
                                })
                            }
                            Ok(module)
                                if admitted.contains(&module.analysis_path)
                                    || plan.rejected_lua.contains_key(&module.analysis_path) =>
                            {
                                Ok((module, LuauRequireOrigin::Authored))
                            }
                            Err(LuauModuleResolutionError::Missing) if stock.is_some() => {
                                let host = stock.expect("known stock module");
                                Ok((
                                    ResolvedLuauModule {
                                        analysis_path: host.analysis_path.clone(),
                                        runtime_path: None,
                                        canonical_runtime_key: host.canonical_runtime_key.clone(),
                                        authored_runtime_key: host.canonical_runtime_key.clone(),
                                    },
                                    LuauRequireOrigin::StockHost,
                                ))
                            }
                            Err(LuauModuleResolutionError::Missing) if bundled.is_some() => {
                                let runtime = bundled.expect("qualified bundled module");
                                Ok((
                                    ResolvedLuauModule {
                                        analysis_path: runtime.analysis_path.clone(),
                                        runtime_path: None,
                                        canonical_runtime_key: runtime.canonical_runtime_key.into(),
                                        authored_runtime_key: runtime.canonical_runtime_key.into(),
                                    },
                                    LuauRequireOrigin::BundledRuntime,
                                ))
                            }
                            Err(LuauModuleResolutionError::Missing)
                                if host_catalog.unavailable_modules.contains(&site.literal) =>
                            {
                                Err(LuauRequireIssueKind::UnavailableHostModule)
                            }
                            Err(LuauModuleResolutionError::Missing)
                                if external_runtime_interface.is_some()
                                    && !luacats_interface
                                    && !site.type_only
                                    && !site.literal.starts_with(['.', '@']) =>
                            {
                                // A stock runtime loader may supply this name.
                                // Only the checker sees the unknown contract.
                                cached.external_runtime_requires.push(site.literal);
                                continue;
                            }
                            Ok(_) | Err(LuauModuleResolutionError::Missing) => {
                                Err(LuauRequireIssueKind::Missing)
                            }
                            Err(LuauModuleResolutionError::OutsideWorkspace) => {
                                Err(LuauRequireIssueKind::OutsideWorkspace)
                            }
                            Err(LuauModuleResolutionError::InvalidSpecifier) => {
                                Err(LuauRequireIssueKind::InvalidSpecifier)
                            }
                            Err(LuauModuleResolutionError::Ambiguous { candidates }) => {
                                Err(LuauRequireIssueKind::Ambiguous { candidates })
                            }
                        };
                        match resolved {
                            Ok((module, origin)) => cached.requires.push(LuauResolvedRequire {
                                importer: importer.clone(),
                                literal: site.literal,
                                span: site.span,
                                type_only: site.type_only,
                                origin,
                                module,
                            }),
                            Err(kind) => {
                                let creation_target = (kind == LuauRequireIssueKind::Missing
                                    && !site.type_only)
                                    .then(|| {
                                        require_actions::creation_path(
                                            request.workspace,
                                            &importer,
                                            &site.literal,
                                        )
                                    })
                                    .flatten()
                                    .filter(|(target, key)| {
                                        request.modules.luau_workspace_root(target)
                                            == Some(request.workspace.root())
                                            && !host_catalog.modules.contains_key(key)
                                            && !request.modules.occupies_luau_module_key(
                                                &importer,
                                                key,
                                                extension,
                                                &plan.declarations,
                                            )
                                    })
                                    .map(|(target, _)| target);
                                cached.issues.push(LuauRequireIssue {
                                    importer: importer.clone(),
                                    literal: site.literal,
                                    span: site.span,
                                    creation_target,
                                    kind,
                                });
                            }
                        }
                    }

                    self.source_requires.insert(importer.clone(), cached);
                }
                let cached = self
                    .source_requires
                    .get(&importer)
                    .expect("cached require scan");
                for require in &cached.requires {
                    // LuaCATS imports link the generated interface in the
                    // checker. Authored runtime requirements stay in the
                    // shared project facts and the unchanged stock Lua.
                    // Native runtime facts require an admitted target.
                    if !luacats_interface
                        && !plan
                            .rejected_lua
                            .contains_key(&require.module.analysis_path)
                        && !require.type_only
                        && require.origin == LuauRequireOrigin::Authored
                        && require.module.runtime_path.is_some()
                    {
                        runtime_require_edges
                            .insert((require.importer.clone(), require.literal.clone()));
                    }
                    edges.insert(LuauModuleEdge {
                        importer: require.importer.clone(),
                        literal: require.literal.clone(),
                        target: require.module.analysis_path.clone(),
                    });
                }
                if let Some(interface) = &external_runtime_interface {
                    edges.extend(cached.external_runtime_requires.iter().map(|literal| {
                        LuauModuleEdge {
                            importer: importer.clone(),
                            literal: literal.clone(),
                            target: interface.module.clone(),
                        }
                    }));
                }
                issues.extend(cached.issues.iter().cloned());
                if !plan.paired_lua.contains(&importer) {
                    requires.extend(cached.requires.iter().cloned());
                    scan_diagnostics.extend(cached.diagnostics.iter().cloned());
                    projection_diagnostics.extend(cached.projection_diagnostics.iter().cloned());
                    require_write |= cached.require_write;
                }
            }
            self.resolution = Some(ResolvedRevision {
                revision: request.revision,
                source_identity: Arc::clone(request.snapshot.source_identity()),
                snapshot_options: request.snapshot.options().clone(),
                definitions_input: Arc::from(request.definitions),
                config: request.config.clone(),
                workspace_config: request.workspace.config().clone(),
                module_path_revision: request.module_path_revision,
                runtime_require_edges: Arc::new(runtime_require_edges),
                sources,
                declarations: plan.declarations,
                overrides: plan.overrides,
                host_modules: host_catalog
                    .modules
                    .values()
                    .map(|module| LuauHostModuleSource {
                        module: module.analysis_path.clone(),
                        analysis_source: Arc::from(module.analysis_source.as_str()),
                    })
                    .chain(game_modules.values().map(|module| LuauHostModuleSource {
                        module: module.analysis_path.clone(),
                        analysis_source: Arc::from(module.analysis_source.as_str()),
                    }))
                    .chain(external_runtime_interface)
                    .collect(),
                luacats_interfaces: Arc::new(plan.projections),
                generated_data: Arc::new(plan.generated_data),
                dialogue_projections: Arc::new(plan.dialogues),
                dialogue_diagnostics: Arc::new(plan.dialogue_diagnostics),
                dialogue_links: Arc::new(plan.dialogue_links),
                stock_only_sources: Arc::new(
                    plan.rejected_lua
                        .keys()
                        .chain(plan.paired_lua.iter())
                        .cloned()
                        .collect(),
                ),
                rejected_dialogues: plan.rejected_dialogues,
                rejected_lua: plan.rejected_lua.clone(),
                recoverable_lua_syntax: plan.recoverable_lua_syntax.clone(),
                paired_lua: plan.paired_lua,
                shader_catalog,
                shader_assets,
                i18n_catalog,
                shader_asset_generation: request.asset_index_generation,
                resource_catalog,
                shader_inline_keys,
                output_diagnostic_scope: output_scope::OutputDiagnosticScope::new(
                    request
                        .snapshot
                        .options()
                        .authored_output_paths
                        .iter()
                        .chain(plan.rejected_lua.keys())
                        .chain(plan.recoverable_lua_syntax.keys()),
                    &edges,
                ),
                // Rejected Lua paths keep real canonical resolver edges
                // but must never enter native analysis as invented interfaces.
                edges: edges
                    .into_iter()
                    .filter(|edge| !plan.rejected_lua.contains_key(&edge.target))
                    .collect(),
                issues,
                scan_diagnostics,
                projection_diagnostics,
                requires: Arc::new(requires),
                require_write,
            });
        }
        let host_catalog = &self
            .host_catalog
            .as_ref()
            .expect("generated stock catalog")
            .1;
        let resolved = self.resolution.as_ref().expect("resolved project revision");
        if let Some(errors) = resolved.rejected_dialogues.get(request.entry) {
            return Err(LuauError::DomainRejected(errors.clone()));
        }
        if resolved.paired_lua.contains(request.entry) {
            let runtime_body_hints = !request.queries.is_empty()
                && request.queries.iter().all(|query| {
                    !query.complete && query.operation == Some(LuauEditorOperation::InlayHints)
                })
                && resolved
                    .sources
                    .binary_search_by(|path| path.as_path().cmp(request.entry))
                    .is_ok();
            if !runtime_body_hints {
                let diagnostics = if request.queries.is_empty() {
                    self.source_catalog
                        .paired_runtime_diagnostics(request.snapshot, request.entry)
                } else {
                    Vec::new()
                };
                return Err(LuauError::LuaRuntime {
                    diagnostics,
                    paired_declaration: true,
                });
            }
        }
        if request.allow_incomplete
            && request.queries.is_empty()
            && resolved
                .rejected_lua
                .get(request.entry)
                .is_some_and(|errors| {
                    !errors.is_empty()
                        && errors.iter().all(|error| {
                            error.code == Some(crate::DiagnosticCode::TYPE_UNPARSED_MODULE)
                        })
                })
        {
            // A static module interface is required at a checked import.
            // The stock parser already accepted this runtime source, and
            // its own document diagnostics do not require an export contract.
            return Err(LuauError::LuaRuntime {
                diagnostics: Vec::new(),
                paired_declaration: false,
            });
        }
        let recover_stock_lua = request.allow_incomplete && !request.queries.is_empty();
        let strict_lua_syntax = (!recover_stock_lua).then_some(&resolved.recoverable_lua_syntax);
        if !resolved.rejected_lua.is_empty()
            || strict_lua_syntax.is_some_and(|errors| !errors.is_empty())
        {
            let disconnected = resolved.output_diagnostic_scope.disconnected(request.entry);
            let mut errors = resolved
                .rejected_lua
                .iter()
                .chain(strict_lua_syntax.into_iter().flatten())
                .filter(|(path, _)| !disconnected.contains(*path))
                .flat_map(|(_, errors)| errors.iter().cloned())
                .collect::<Vec<_>>();
            if !errors.is_empty() {
                for require in resolved
                    .requires
                    .iter()
                    .filter(|require| require.importer == request.entry)
                {
                    let target = &require.module.analysis_path;
                    let cause = resolved
                        .rejected_lua
                        .get(target)
                        .or_else(|| strict_lua_syntax.and_then(|errors| errors.get(target)))
                        .and_then(|errors| {
                            errors.iter().find(|cause| {
                                matches!(
                                    cause.code,
                                    Some(
                                        crate::DiagnosticCode::SYNTAX_PARSE
                                            | crate::DiagnosticCode::TYPE_UNPARSED_MODULE
                                    )
                                )
                            })
                        });
                    let Some((source, cause)) = request.snapshot.source(request.entry).zip(cause)
                    else {
                        continue;
                    };
                    let Some(span) = require.span.to_source_span(source) else {
                        continue;
                    };
                    let (severity, problem) =
                        if cause.code == Some(crate::DiagnosticCode::SYNTAX_PARSE) {
                            (crate::DiagnosticSeverity::Warning, "does not parse")
                        } else {
                            (
                                crate::DiagnosticSeverity::Error,
                                "has no qualified Lua interface",
                            )
                        };
                    errors.push(
                        crate::Diagnostic::new(
                            request.entry,
                            span.start.line,
                            span.start.column,
                            severity,
                            format!(
                                "cannot check module `{}` because {}:{}:{} {problem}: {}",
                                require.literal,
                                target.to_string_lossy().replace('\\', "/"),
                                cause.line,
                                cause.column,
                                cause.message
                            ),
                        )
                        .with_range(
                            span.start.line,
                            span.start.column,
                            span.end.line,
                            span.end.column,
                        )
                        .with_code(crate::DiagnosticCode::TYPE_UNPARSED_MODULE),
                    );
                }
                return Err(LuauError::DomainRejected(errors));
            }
        }
        if request.workspace.source_classification(request.entry) == ProjectSourceKind::Dialogue
            && request.queries.iter().any(|query| {
                query.complete
                    || !matches!(
                        query.operation,
                        Some(
                            super::luau_spike::LuauEditorOperation::I18nUses
                                | super::luau_spike::LuauEditorOperation::ModelFacts
                                | super::luau_spike::LuauEditorOperation::ModuleExports
                        )
                    )
            })
        {
            return Err(LuauError::InvalidInput(
                "Dialogue editor queries require authored domain cursor facts".into(),
            ));
        }
        if self
            .prepared_host
            .as_ref()
            .is_none_or(|prepared| prepared.revision != request.revision)
        {
            let admitted = resolved.sources.iter().collect::<BTreeSet<_>>();
            let mut settings = request.config.settings.clone();
            settings.generated_data = Arc::clone(&resolved.generated_data);
            let jit = request.jit;
            settings.diagnostic_policy.jit_hints = (jit.enabled
                && (jit.table_shape_drift || jit.hot_loop_hints))
                .then_some(LuauJitHints {
                    table_shape_drift: jit.table_shape_drift,
                    hot_loop_hints: jit.hot_loop_hints,
                });
            settings.shader_assets = resolved.shader_assets.clone();
            // Bundled-runtime replacements can be selected implicitly by
            // checked helper usage, without an authored literal require.
            // Such occupied paths must never be classified as utilities.
            let authored_outputs = &request.snapshot.options().authored_output_paths;
            let runtime_outputs = if authored_outputs.is_empty() {
                BTreeSet::new()
            } else {
                request
                    .workspace
                    .output_roots()
                    .iter()
                    .flat_map(|root| {
                        crate::bundled_runtime::RUNTIMES.iter().map(|runtime| {
                            root.join(runtime.file_name)
                                .to_string_lossy()
                                .to_ascii_lowercase()
                        })
                    })
                    .collect::<BTreeSet<_>>()
            };
            settings.runtime_output_modules = authored_outputs
                .iter()
                .filter(|path| {
                    admitted.contains(path)
                        && !runtime_outputs.contains(&path.to_string_lossy().to_ascii_lowercase())
                        && request.snapshot.file(path).map(|file| file.kind())
                            == Some(crate::VfsSourceKind::Lua)
                        && !resolved
                            .overrides
                            .iter()
                            .any(|source| source.module == **path)
                })
                .cloned()
                .collect();
            settings.runtime_require_edges = Arc::clone(&resolved.runtime_require_edges);
            settings.i18n_catalog = resolved
                .i18n_catalog
                .as_ref()
                .map(|catalog| Arc::clone(&catalog.wire));
            let test_root = request.workspace.test_source_root();
            let test_modules = resolved
                .sources
                .iter()
                .filter(|path| {
                    !request.workspace.is_type_library_path(path)
                        && !resolved
                            .overrides
                            .iter()
                            .any(|source| source.module == **path)
                        && (request.workspace.is_spec_path(path)
                            || test_root
                                .as_ref()
                                .is_some_and(|root| path.starts_with(root)))
                        && matches!(
                            request.workspace.source_classification(path),
                            ProjectSourceKind::Typed | ProjectSourceKind::Lua
                        )
                })
                .cloned()
                .collect::<BTreeSet<_>>();
            let test_environment = if test_modules.is_empty() {
                None
            } else {
                Some(LuauBustedEnvironment {
                    modules: test_modules,
                    definitions: super::luau_definitions::generate_busted_definitions()
                        .map_err(LuauError::InvalidInput)?,
                })
            };
            let mut members: BTreeMap<String, BTreeSet<String>> = capabilities
                .members
                .iter()
                .map(|(name, members)| (name.clone(), members.keys().cloned().collect()))
                .collect();
            // These exact Tua helpers are separately qualified and lowered;
            // the measured stock Lua capability manifest stays unchanged.
            members
                .entry("math".into())
                .or_default()
                .extend(crate::game_math::qualified_helper_names().map(str::to_owned));
            // Use the same admitted interface as an explicit require. This is
            // resolved once per revision, including unsaved editor overlays.
            let layout = &crate::builtin_module::LAYOUT;
            let mut runtime_replacements = BTreeMap::new();
            if let Some(module) = request
                .modules
                .resolve_luau_requirement_with_declarations(
                    request.entry,
                    layout.runtime,
                    &request.workspace.config().extension,
                    request.workspace.require_path_separator(),
                    None,
                    &resolved.declarations,
                )
                .ok()
                .filter(|module| {
                    module.runtime_path.is_some() && admitted.contains(&module.analysis_path)
                })
            {
                runtime_replacements.insert(layout.name.to_owned(), module.analysis_path);
            }
            settings.host_environment = Some(LuauHostEnvironment {
                runtime_replacements,
                globals: capabilities.globals.keys().cloned().collect(),
                members,
                preferred_game_modules: crate::builtin_module::preferred_names(
                    request.workspace.config().ecs.enabled,
                    request.workspace.config().i18n.enabled,
                    true,
                )
                .map(str::to_owned)
                .collect(),
                builtin_helpers: crate::builtin_module::helper_names()
                    .map(str::to_owned)
                    .collect(),
                unavailable_globals: [
                    "buffer",
                    "vector",
                    "bit32",
                    "typeof",
                    "utf8",
                    "bit",
                    "jit",
                    "love",
                    "game",
                    "workspace",
                    "Instance",
                    "Enum",
                    "Vector3",
                    "CFrame",
                    "task",
                    "shared",
                    "script",
                    "warn",
                ]
                .into_iter()
                .filter(|name| !capabilities.has_global(name))
                .map(str::to_owned)
                .collect(),
                augmentations: host_catalog
                    .augmentations
                    .iter()
                    .map(|entry| (entry.global.clone(), entry.alias.clone()))
                    .collect(),
                fresh_table_alias: host_catalog
                    .modules
                    .values()
                    .find(|module| {
                        module.required_native_hook == Some(LuauHostNativeHook::FreshTable)
                    })
                    .map(|module| module.type_alias.clone()),
                test_environment,
            });
            // Actual catalog definitions remain trusted, not VFS files.
            let definitions = format!(
                "{}\n{}",
                request.definitions.replace(
                    resources::DEFAULT_DECLARATION,
                    &resolved.resource_catalog.definitions
                ),
                host_catalog.definitions
            );
            settings
                .module_strictness
                .retain(|path, _| admitted.contains(path));
            settings
                .module_diagnostic_policies
                .retain(|path, _| admitted.contains(path));
            self.prepared_host = Some(PreparedHostInput {
                revision: request.revision,
                identity: Arc::new(()),
                definitions,
                settings,
            });
        }
        let prepared = self.prepared_host.as_ref().expect("qualified host inputs");
        // If the native request fails/cancels after changing its frontend,
        // health must not advertise the prior state as current.
        self.health = None;
        let mut analysis = self.native.analyze_resolved(
            LuauProjectInput {
                revision: request.revision,
                snapshot: request.snapshot,
                source_paths: &resolved.sources,
                source_overrides: &resolved.overrides,
                host_modules: &resolved.host_modules,
                allow_incomplete: request.allow_incomplete,
                edges: &resolved.edges,
                unresolved_requires: &resolved.issues,
                definitions: &prepared.definitions,
                settings: &prepared.settings,
                entry: request.entry,
                queries: request.queries,
            },
            &prepared.identity,
            request.include_usage_facts,
            cancellation,
        )?;
        let resolve_members = |facts: &mut Vec<super::luau_assets::LuauAssetLoaderFact>| {
            facts.retain_mut(|fact| {
                let Some(member) = &fact.resource_member else {
                    return true;
                };
                let Some((path, kind)) = resolved
                    .resource_catalog
                    .members
                    .get(&(member.directory.clone(), member.key.clone()))
                else {
                    return false;
                };
                fact.kind = *kind;
                fact.literal = Some(
                    request
                        .workspace
                        .primary_source_root()
                        .join(path)
                        .to_string_lossy()
                        .into_owned(),
                );
                true
            });
        };
        resolve_members(&mut analysis.asset_loaders);
        for facts in analysis.asset_project_loaders.values_mut() {
            resolve_members(facts);
        }
        // Preserve the existing replaceable BrineVector runtime contract.
        // An actual authored module may implement different metamethods;
        // only the bundled runtime (or its byte-identical authored copy)
        // qualifies allocation-eliding recipes. No disk lookup here.
        if !analysis.vector_fusions.operations.is_empty() {
            let runtime = request.modules.resolve_luau_requirement_with_declarations(
                request.entry,
                crate::vector::RUNTIME_MODULE,
                &request.workspace.config().extension,
                request.workspace.require_path_separator(),
                None,
                &resolved.declarations,
            );
            let stock = match runtime {
                Err(LuauModuleResolutionError::Missing) => true,
                Ok(module) => {
                    module
                        .runtime_path
                        .as_ref()
                        .and_then(|path| request.snapshot.source(path))
                        == Some(crate::vector::runtime_source())
                }
                _ => false,
            };
            if !stock {
                analysis.vector_fusions = Default::default();
            }
        }
        if analysis.status == LuauStatus::Checked {
            for query in &mut analysis.queries {
                if let Some(documentation) =
                    query.authored_member_hover.as_ref().and_then(|location| {
                        resolved.authored_luacats_hover_documentation(request.snapshot, location)
                    })
                {
                    query.authored_hover_documentation = Some(documentation.to_owned());
                }
                require_completion::augment_require_completions(
                    query,
                    request.entry,
                    request.workspace,
                    resolved,
                    request.modules,
                    host_catalog,
                    cancellation,
                )?;
                if let Some(expected) = request
                    .queries
                    .iter()
                    .find(|expected| expected.id == query.id)
                {
                    self.member_usage.rank(
                        query,
                        request.entry,
                        expected.position,
                        request.completion_adaptive_stats,
                    );
                    if request.completion_sequence_ranking.enabled && !query.completions.is_empty()
                    {
                        if let Some(source) = request.snapshot.source(request.entry) {
                            crate::completion::sequence::rank_checked_completion_sequence(
                                query,
                                source,
                                expected.position,
                                request.completion_sequence_ranking,
                            );
                        }
                    }
                }
            }
        }
        for diagnostic in &resolved.scan_diagnostics {
            if !analysis.diagnostics.contains(diagnostic) {
                analysis.diagnostics.push(diagnostic.clone());
            }
        }
        for diagnostic in &resolved.projection_diagnostics {
            if !analysis.projection_diagnostics.contains(diagnostic) {
                analysis.projection_diagnostics.push(diagnostic.clone());
            }
        }
        self.health = Some(LuauSessionHealth {
            revision: request.revision,
            entry: request.entry.to_path_buf(),
            status: analysis.status,
            resolved_modules_recomputed,
            usage_facts_included: analysis.usage_facts_included,
            metrics: analysis.metrics.clone(),
        });
        if !self
            .output_diagnostics_cache
            .as_ref()
            .is_some_and(|(revision, entry, _)| {
                *revision == request.revision && entry == request.entry
            })
        {
            self.output_diagnostics_cache = Some((
                request.revision,
                request.entry.to_path_buf(),
                Arc::new(resolved.output_diagnostic_scope.disconnected(request.entry)),
            ));
        }
        let disconnected_output_modules = Arc::clone(
            &self
                .output_diagnostics_cache
                .as_ref()
                .expect("scoped output diagnostics")
                .2,
        );
        Ok(LuauProjectAnalysis {
            analysis,
            requires: Arc::clone(&resolved.requires),
            disconnected_output_modules,
            resolved_modules_recomputed,
            luacats_interfaces: Arc::clone(&resolved.luacats_interfaces),
            dialogue_projections: Arc::clone(&resolved.dialogue_projections),
            dialogue_diagnostics: Arc::clone(&resolved.dialogue_diagnostics),
            dialogue_links: Arc::clone(&resolved.dialogue_links),
            dialogue_config: request.workspace.config().dialogue.clone(),
            project_root: request.workspace.root().to_path_buf(),
            stock_only_sources: Arc::clone(&resolved.stock_only_sources),
            shader_catalog: Arc::clone(&resolved.shader_catalog),
            i18n_catalog: resolved.i18n_catalog.clone(),
        })
    }
}
