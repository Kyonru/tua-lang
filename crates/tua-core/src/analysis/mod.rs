use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use full_moon::ast::{self};
use full_moon::visitors::Visitor;

use crate::asset::{self};
use crate::completion::{CompletionAdaptiveStats, CompletionSequenceRankingConfig};
use crate::folding_range::folding_ranges_source;
use crate::hir::HirModule;
use crate::inline_ignore::apply_inline_ignores;
use crate::module_index::infer_module_exports_with_optional_environment;
use crate::module_path_index::{ModulePathIndex, ProjectModuleWorkspace};
use crate::profile;
use crate::selection_range::selection_ranges_source;
use crate::source_text::{byte_for_column, line_at};
use crate::types::build_type_environment_with_diagnostics;
use crate::vfs::{
    normalize_path, ModulePathSeparator, VfsSnapshot, VfsSourceKind, VirtualFileSystem,
};
use crate::{
    check::check_parsed_source_with_environment_asset_roots_diagnostics_jit_config_and_asset_index,
    document_highlights_parsed_source, document_symbols_parsed_source_with_hir,
    lower_parsed_source, module_links_tua_source, parse_lua_source, parse_tua_source, Completion,
    Diagnostic, DocumentHighlight, DocumentSymbol, FoldingRange, Hover, ModuleExports, ModuleLink,
    ParsedSource, ProjectConfig, ProjectTypeLibrary, Reference, ScopeMap, SelectionRange,
    SemanticToken, SourcePosition, SourceSpan, TuaType, Type, TypeEnvironment, TypedFunction,
};
use crate::{scope_map_parsed_source, scope_map_parsed_source_with_globals};

mod database;
mod host;
pub mod luau_assets;
pub mod luau_audio;
pub mod luau_definitions;
mod luau_diagnostic_policy;
pub mod luau_dialogue_contracts;
mod luau_dialogue_source;
mod luau_game_graph;
pub mod luau_host_modules;
pub mod luau_i18n;
mod luau_inspectors;
pub mod luau_luacats;
pub mod luau_module_graph;
pub mod luau_project;
pub mod luau_project_config;
pub mod luau_shader;
pub mod luau_signal;
mod luau_sources;
pub mod luau_spike;
pub mod luau_sprite;
pub(crate) mod luau_sprite_schema;
pub mod luau_standalone;
pub mod luau_test_discovery;
mod recovery;
mod stock_lua_navigation;
pub use stock_lua_navigation::StockLuaLiteralBinding;

use database::*;
use recovery::*;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BuiltinCatalogs {
    pub lua: bool,
    pub love: bool,
}

impl Default for BuiltinCatalogs {
    fn default() -> Self {
        Self {
            lua: true,
            love: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum AnalysisSourceKind {
    Tua,
    Lua,
    Dialogue,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AnalysisWarmPriority {
    High,
    Low,
}

#[derive(Clone, Debug)]
struct InlineStatisticalScopeEntry {
    facts: crate::inline_completion::statistical::StatisticalScopeFacts,
    source: Arc<str>,
    pinned_open_document: bool,
}

type CachedLuauVfsSnapshot = Arc<Mutex<Option<(u64, Arc<VfsSnapshot>)>>>;

#[derive(Clone, Debug, Default)]
pub struct AnalysisHost {
    luau_projects: Arc<Mutex<BTreeMap<PathBuf, luau_project::ProjectSession>>>,
    luau_vfs_snapshot: CachedLuauVfsSnapshot,
    shader_overlays: BTreeMap<PathBuf, String>,
    stock_lua_loaders: Arc<Mutex<crate::shader_validation::StockLuaLoaderCache>>,
    input_sizes: BTreeMap<PathBuf, usize>,
    input_errors: BTreeMap<PathBuf, Diagnostic>,
    config: ProjectConfig,
    workspace_configs: Vec<(PathBuf, ProjectConfig)>,
    vfs: VirtualFileSystem,
    require_path_separator: ModulePathSeparator,
    asset_roots: Vec<PathBuf>,
    asset_index: Option<asset::AssetIndex>,
    // Globally unique asset capture identity, also safe across cloned hosts.
    asset_index_generation: u64,
    builtin_catalogs: BuiltinCatalogs,
    cache: RefCell<AnalysisQueryCache>,
    completion_adaptive_stats: CompletionAdaptiveStats,
    completion_sequence_ranking: CompletionSequenceRankingConfig,
    inline_completion_stats: Arc<crate::inline_completion::InlineCompletionRuntimeStats>,
    project_pattern_exact_enabled: Option<bool>,
    inline_statistical_enabled: bool,
    inline_statistical_scopes: RefCell<Arc<BTreeMap<PathBuf, InlineStatisticalScopeEntry>>>,
    project_pattern_corpus: Arc<crate::inline_completion::ProjectPatternCorpus>,
    project_pattern_eligibility: Arc<crate::inline_completion::ProjectPatternEligibility>,
    project_pattern_limits: crate::inline_completion::PatternCorpusLimits,
    type_libraries: Vec<ProjectTypeLibrary>,
    module_path_workspaces: Vec<ProjectModuleWorkspace>,
    indexed_module_paths: BTreeSet<PathBuf>,
    module_path_revision: u64,
    module_path_index_cache: Arc<Mutex<Option<CachedModulePathIndex>>>,
    revision: u64,
}

fn config_for_path<'a>(
    default: &'a ProjectConfig,
    workspace_configs: &'a [(PathBuf, ProjectConfig)],
    path: &Path,
) -> &'a ProjectConfig {
    workspace_configs
        .iter()
        .filter(|(root, _)| path.starts_with(root))
        .max_by_key(|(root, _)| root.components().count())
        .map_or(default, |(_, config)| config)
}

#[derive(Clone, Debug)]
struct AnalysisFile(Arc<AnalysisFileData>);

impl std::ops::Deref for AnalysisFile {
    type Target = AnalysisFileData;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[derive(Debug)]
struct AnalysisFileData {
    source: String,
    kind: AnalysisSourceKind,
    parsed: Result<Arc<ParsedSource>, Vec<Diagnostic>>,
    semantics: Option<AnalysisFileSemantics>,
    degraded_semantics: Option<DegradedFileSemantics>,
    exports: Option<ModuleExports>,
    require_edges: Vec<ModuleLink>,
}

#[derive(Clone, Debug)]
struct AnalysisFileSemantics {
    hir: HirModule,
    scope: ScopeMap,
    environment: TypeEnvironment,
}

impl AnalysisFile {
    fn semantics(&self) -> Option<&AnalysisFileSemantics> {
        debug_assert_eq!(self.parsed.is_ok(), self.semantics.is_some());
        self.semantics.as_ref()
    }

    fn hir(&self) -> Option<&HirModule> {
        self.semantics().map(|semantics| &semantics.hir)
    }

    fn scope(&self) -> Option<&ScopeMap> {
        self.semantics().map(|semantics| &semantics.scope)
    }

    fn environment(&self) -> Option<&TypeEnvironment> {
        self.semantics().map(|semantics| &semantics.environment)
    }
}

#[derive(Clone, Debug)]
struct DegradedFileSemantics {
    parsed: ParsedSource,
    environment: TypeEnvironment,
}

#[derive(Clone, Copy, Debug)]
struct AnalysisBuildContext<'a> {
    config: &'a ProjectConfig,
    source_roots: &'a [PathBuf],
}

pub(super) fn is_busted_test_source(
    path: &Path,
    config: &ProjectConfig,
    source_roots: &[PathBuf],
) -> bool {
    let path = crate::normalize_path(path);
    let supported_extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension == config.extension || extension == "lua");
    if !supported_extension {
        return false;
    }

    if !config.test.source.as_os_str().is_empty()
        && source_roots
            .iter()
            .any(|root| root.ends_with(&config.test.source) && path.starts_with(root))
    {
        return true;
    }

    path.file_stem()
        .and_then(|stem| stem.to_str())
        .is_some_and(|stem| stem.ends_with("_spec"))
        && source_roots.iter().any(|root| path.starts_with(root))
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AnalysisCacheStats {
    pub parse_hits: usize,
    pub parse_misses: usize,
    pub hir_hits: usize,
    pub hir_misses: usize,
    pub scope_hits: usize,
    pub scope_misses: usize,
    pub type_environment_hits: usize,
    pub type_environment_misses: usize,
    pub diagnostics_hits: usize,
    pub diagnostics_misses: usize,
    pub module_export_hits: usize,
    pub module_export_misses: usize,
    pub require_edge_hits: usize,
    pub require_edge_misses: usize,
    pub symbol_index_hits: usize,
    pub symbol_index_misses: usize,
    pub usage_index_hits: usize,
    pub usage_index_misses: usize,
    pub completion_context_hits: usize,
    pub completion_context_misses: usize,
    pub inline_completion_requests: usize,
    pub inline_skipped_oversized: usize,
    pub inline_cache_peek_hits: usize,
    pub inline_cache_peek_misses: usize,
    pub inline_validation_attempts: usize,
    pub inline_candidate_parses: usize,
    pub inline_baseline_parses: usize,
    pub inline_edited_parse_sufficient: usize,
    pub inline_candidates_returned: usize,
    pub inline_returned_after_zero_parses: usize,
    pub inline_returned_after_one_parse: usize,
    pub inline_returned_after_two_parses: usize,
    pub inline_statistical_scope_files: usize,
    pub inline_statistical_scope_bytes: usize,
    pub invalidations: usize,
    pub dependent_invalidations: usize,
    pub require_surface_invalidations: usize,
    pub export_surface_invalidations: usize,
    pub type_surface_invalidations: usize,
}

type CachedParseResult = Arc<Result<Arc<ParsedSource>, Vec<Diagnostic>>>;

#[derive(Clone, Debug, Default)]
struct AnalysisQueryCache {
    files: BTreeMap<PathBuf, CachedAnalysisFile>,
    parsed_files: BTreeMap<ParsedCacheKey, CachedParseResult>,
    dependencies: BTreeMap<PathBuf, BTreeSet<PathBuf>>,
    importers: BTreeMap<PathBuf, BTreeSet<PathBuf>>,
    type_dependency_uses: BTreeMap<(PathBuf, PathBuf), Option<BTreeSet<String>>>,
    stats: AnalysisCacheStats,
}

#[derive(Clone, Debug)]
struct CachedAnalysisFile {
    kind: AnalysisSourceKind,
    file: AnalysisFile,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct DependencySurface {
    module: ModuleDependencySurface,
    types: TypeDependencySurface,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ModuleDependencySurface {
    exports: Option<ModuleExports>,
    require_targets: BTreeSet<PathBuf>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct TypeDependencySurface {
    aliases: BTreeMap<String, Type>,
    public_aliases: BTreeMap<String, Type>,
    reexports: BTreeMap<String, (String, String)>,
    locals: BTreeMap<String, Type>,
    functions: BTreeMap<String, TypedFunction>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct DependencyInvalidation {
    require_graph: bool,
    exports: bool,
    types: bool,
    changed_aliases: Option<BTreeSet<String>>,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
struct ParsedCacheKey {
    path: PathBuf,
    kind: AnalysisSourceKind,
    fingerprint: SourceFingerprint,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
struct SourceFingerprint {
    len: usize,
    hash: u64,
}

#[derive(Clone, Debug)]
struct CachedModulePathIndex {
    revision: u64,
    index: Arc<ModulePathIndex>,
}

impl DependencySurface {
    fn from_analysis_file(file: &AnalysisFile) -> Self {
        Self::from_parts(
            file.exports.clone(),
            file.environment(),
            file.parsed.as_ref().ok().map(Arc::as_ref),
            file.kind,
            require_targets_for_links(&file.require_edges),
        )
    }

    fn from_parsed(
        parsed: &ParsedSource,
        source_kind: AnalysisSourceKind,
        config: &ProjectConfig,
        require_targets: BTreeSet<PathBuf>,
    ) -> Self {
        let (environment, _) = build_analysis_type_environment_with_diagnostics(parsed, config);
        let exports = infer_module_exports_with_optional_environment(parsed, Some(&environment));

        Self::from_parts(
            exports,
            Some(&environment),
            Some(parsed),
            source_kind,
            require_targets,
        )
    }

    fn from_parts(
        exports: Option<ModuleExports>,
        environment: Option<&TypeEnvironment>,
        parsed: Option<&ParsedSource>,
        source_kind: AnalysisSourceKind,
        require_targets: BTreeSet<PathBuf>,
    ) -> Self {
        Self {
            module: ModuleDependencySurface {
                exports,
                require_targets,
            },
            types: TypeDependencySurface {
                aliases: environment
                    .into_iter()
                    .flat_map(TypeEnvironment::aliases)
                    .map(|(name, ty)| (name.to_owned(), ty.clone()))
                    .collect(),
                public_aliases: environment
                    .into_iter()
                    .flat_map(TypeEnvironment::aliases)
                    .filter(|(name, _)| {
                        source_kind != AnalysisSourceKind::Tua
                            || parsed.is_some_and(|parsed| {
                                parsed
                                    .type_aliases
                                    .iter()
                                    .any(|alias| alias.exported && alias.name == **name)
                                    || parsed.type_imports.iter().any(|import| {
                                        import.reexport
                                            && import
                                                .bindings
                                                .iter()
                                                .any(|binding| binding.local == **name)
                                    })
                            })
                    })
                    .map(|(name, ty)| (name.to_owned(), ty.clone()))
                    .collect(),
                reexports: parsed
                    .into_iter()
                    .flat_map(|parsed| &parsed.type_imports)
                    .filter(|import| import.reexport)
                    .flat_map(|import| {
                        import.bindings.iter().map(|binding| {
                            (
                                binding.local.clone(),
                                (import.module.clone(), binding.imported.clone()),
                            )
                        })
                    })
                    .collect(),
                locals: environment
                    .into_iter()
                    .flat_map(TypeEnvironment::locals)
                    .map(|(name, ty)| (name.to_owned(), ty.clone()))
                    .collect(),
                functions: environment
                    .into_iter()
                    .flat_map(TypeEnvironment::functions)
                    .filter_map(|function| {
                        function
                            .name
                            .as_ref()
                            .map(|name| (name.clone(), function.clone()))
                    })
                    .collect(),
            },
        }
    }

    fn invalidation_from(&self, previous: &Self) -> DependencyInvalidation {
        let changed_aliases = self
            .types
            .public_aliases
            .keys()
            .chain(previous.types.public_aliases.keys())
            .filter(|name| {
                self.types.public_aliases.get(*name) != previous.types.public_aliases.get(*name)
            })
            .cloned()
            .chain(
                self.types
                    .reexports
                    .keys()
                    .chain(previous.types.reexports.keys())
                    .filter(|name| {
                        self.types.reexports.get(*name) != previous.types.reexports.get(*name)
                    })
                    .cloned(),
            )
            .collect::<BTreeSet<_>>();
        let non_alias_types_changed = self.types.locals != previous.types.locals
            || self.types.functions != previous.types.functions;
        DependencyInvalidation {
            require_graph: self.module.require_targets != previous.module.require_targets,
            exports: self.module.exports != previous.module.exports,
            types: non_alias_types_changed || !changed_aliases.is_empty(),
            changed_aliases: (!non_alias_types_changed).then_some(changed_aliases),
        }
    }
}

impl DependencyInvalidation {
    fn all() -> Self {
        Self {
            require_graph: true,
            exports: true,
            types: true,
            changed_aliases: None,
        }
    }

    fn invalidates_importers(&self) -> bool {
        self.exports || self.types
    }
}

fn deduplicate_diagnostics(diagnostics: Vec<Diagnostic>) -> Vec<Diagnostic> {
    let mut seen = BTreeSet::new();
    let mut output = Vec::new();

    for diagnostic in diagnostics {
        let key = diagnostic_key(&diagnostic);

        if seen.insert(key) {
            output.push(diagnostic);
        }
    }

    output
}

fn diagnostic_key(diagnostic: &Diagnostic) -> (PathBuf, usize, usize, u8, Option<u16>, String) {
    if diagnostic.code == Some(crate::DiagnosticCode::LINT_MISSING_REQUIRE) {
        return (
            normalize_path(&diagnostic.file),
            diagnostic.line,
            0,
            diagnostic_severity_key(diagnostic.severity),
            diagnostic.code.map(crate::DiagnosticCode::as_u16),
            String::new(),
        );
    }

    let message = if matches!(
        diagnostic.code,
        Some(crate::DiagnosticCode::DOMAIN_SPRITE | crate::DiagnosticCode::TYPE_CLASS)
    ) {
        diagnostic.message.clone()
    } else {
        String::new()
    };

    (
        normalize_path(&diagnostic.file),
        diagnostic.line,
        diagnostic.column,
        diagnostic_severity_key(diagnostic.severity),
        diagnostic.code.map(crate::DiagnosticCode::as_u16),
        message,
    )
}

fn diagnostic_severity_key(severity: crate::DiagnosticSeverity) -> u8 {
    match severity {
        crate::DiagnosticSeverity::Error => 1,
        crate::DiagnosticSeverity::Warning => 2,
        crate::DiagnosticSeverity::Info => 3,
        crate::DiagnosticSeverity::Hint => 4,
    }
}

fn reference_key(reference: &Reference) -> (PathBuf, usize, usize, usize, usize, u8) {
    (
        reference.path.clone(),
        reference.span.start.line,
        reference.span.start.column,
        reference.span.end.line,
        reference.span.end.column,
        reference_kind_key(reference.kind),
    )
}

fn reference_kind_key(kind: crate::ReferenceKind) -> u8 {
    match kind {
        crate::ReferenceKind::Module => 0,
        crate::ReferenceKind::Asset => 1,
        crate::ReferenceKind::SignalEvent => 2,
        crate::ReferenceKind::TypeAlias => 3,
        crate::ReferenceKind::TypeParameter => 4,
        crate::ReferenceKind::Local => 5,
        crate::ReferenceKind::Function => 6,
        crate::ReferenceKind::Parameter => 7,
        crate::ReferenceKind::TableField => 8,
    }
}

fn sort_and_dedup_references(references: &mut Vec<Reference>) {
    references.sort_by_key(reference_key);
    references.dedup_by_key(|reference| reference_key(reference));
}

fn is_type_reference_position(parsed: &ParsedSource, position: SourcePosition) -> bool {
    if crate::source_text::doc_type_chain_at_position(parsed, position).is_some() {
        return true;
    }

    if parsed.class_declarations.iter().any(|class| {
        class
            .implemented_protocols
            .iter()
            .any(|(_, span)| span_contains_position(*span, position))
    }) {
        return true;
    }

    let Some(line) = line_at(&parsed.source, position.line) else {
        return false;
    };
    let cursor = byte_for_column(line, position.column).min(line.len());
    let prefix = &line[..cursor];
    let Some(marker_index) = prefix.rfind([':', '|', '=']) else {
        return false;
    };
    let marker = prefix.as_bytes()[marker_index];
    let before_marker = &prefix[..marker_index];

    match marker {
        b':' => true,
        b'|' => before_marker.contains(':') || before_marker.contains("type "),
        b'=' => before_marker.contains("type "),
        _ => false,
    }
}

pub(crate) fn generic_type_parameter_at_position(
    parsed: &ParsedSource,
    position: SourcePosition,
) -> Option<crate::parser::GenericParameter> {
    let parser_position = parsed
        .raw
        .parser_position_for_source(position)
        .unwrap_or(position);
    let identifier = crate::source_text::dotted_chain_at_position(&parsed.source, position)?
        .parts
        .into_iter()
        .last()?;
    let lua_doc_parameter =
        lua_doc_generic_function_parameter_at_position(parsed, parser_position, &identifier.text);
    let alias_parameter = parsed
        .type_aliases
        .iter()
        .filter(|alias| {
            alias
                .span
                .is_some_and(|span| span_contains_position(span, parser_position))
        })
        .flat_map(|alias| &alias.generic_parameters)
        .find(|parameter| parameter.name == identifier.text)
        .cloned();
    let is_binder = parsed
        .function_annotations
        .iter()
        .flat_map(|function| &function.generic_parameters)
        .any(|parameter| span_contains_position(parameter.name_span, parser_position));
    let is_alias_binder = parsed
        .type_aliases
        .iter()
        .flat_map(|alias| &alias.generic_parameters)
        .any(|parameter| span_contains_position(parameter.name_span, parser_position));
    let class_parameter = generic_class_parameter_at_position(parsed, position, &identifier.text);
    if !is_binder
        && !is_alias_binder
        && lua_doc_parameter.is_none()
        && alias_parameter.is_none()
        && class_parameter.is_none()
        && !is_type_reference_position(parsed, position)
    {
        return None;
    }

    let mut functions = parsed
        .function_annotations
        .iter()
        .filter(|function| {
            function
                .span
                .is_some_and(|span| span_contains_position(span, parser_position))
        })
        .collect::<Vec<_>>();
    functions.sort_by_key(|function| {
        function.span.map_or((usize::MAX, usize::MAX), |span| {
            (
                span.end.line.saturating_sub(span.start.line),
                span.end.column.saturating_sub(span.start.column),
            )
        })
    });

    for function in functions {
        if let Some(parameter) = function
            .generic_parameters
            .iter()
            .find(|parameter| parameter.name == identifier.text)
        {
            return Some(parameter.clone());
        }
    }

    lua_doc_parameter.or(class_parameter).or(alias_parameter)
}

fn generic_class_parameter_at_position(
    parsed: &ParsedSource,
    position: SourcePosition,
    identifier: &str,
) -> Option<crate::parser::GenericParameter> {
    let mut classes = parsed
        .class_declarations
        .iter()
        .filter(|class| span_contains_position(class.span, position))
        .collect::<Vec<_>>();
    classes.sort_by_key(|class| {
        (
            class.span.end.line.saturating_sub(class.span.start.line),
            class
                .span
                .end
                .column
                .saturating_sub(class.span.start.column),
        )
    });

    for class in classes {
        let parameter = class
            .generic_parameters
            .iter()
            .find(|parameter| parameter.name == identifier)?;
        if span_contains_position(parameter.name_span, position)
            || class.fields.iter().any(|field| {
                span_contains_position(field.span, position)
                    && is_type_reference_position(parsed, position)
                    && tua_type_contains_parameter(&field.parsed_ty, &parameter.id)
            })
            || class.methods.iter().chain(class.init.iter()).any(|method| {
                (span_contains_position(method.parameters_span, position)
                    || (method.return_type.is_some()
                        && position_key(method.parameters_span.end) <= position_key(position)
                        && position_key(position) <= position_key(method.body_span.start)))
                    && is_type_reference_position(parsed, position)
            })
            || class
                .parent_application
                .as_ref()
                .is_some_and(|application| {
                    application.arguments.iter().any(|argument| {
                        span_contains_position(argument.span, position)
                            && tua_type_contains_parameter(&argument.ty, &parameter.id)
                    })
                })
        {
            return Some(parameter.clone());
        }
    }

    None
}

fn tua_type_contains_parameter(
    ty: &crate::parser::TuaType,
    type_parameter: &crate::parser::TypeParameterId,
) -> bool {
    use crate::parser::TuaType;

    match ty {
        TuaType::Parameter { id, .. } => id == type_parameter,
        TuaType::Applied { arguments, .. }
        | TuaType::Union(arguments)
        | TuaType::Tuple(arguments) => arguments
            .iter()
            .any(|argument| tua_type_contains_parameter(argument, type_parameter)),
        TuaType::Table(fields) => fields
            .iter()
            .any(|field| tua_type_contains_parameter(&field.ty, type_parameter)),
        TuaType::Array(item) => tua_type_contains_parameter(item, type_parameter),
        TuaType::Dictionary { key, value } => {
            tua_type_contains_parameter(key, type_parameter)
                || tua_type_contains_parameter(value, type_parameter)
        }
        TuaType::Function {
            parameters,
            returns,
        } => {
            parameters
                .iter()
                .any(|item| tua_type_contains_parameter(&item.ty, type_parameter))
                || returns
                    .iter()
                    .any(|ty| tua_type_contains_parameter(ty, type_parameter))
        }
        TuaType::Named(_) | TuaType::StringLiteral(_) => false,
    }
}

fn lua_doc_generic_function_parameter_at_position(
    parsed: &ParsedSource,
    position: SourcePosition,
    identifier: &str,
) -> Option<crate::parser::GenericParameter> {
    use crate::parser::{
        GenericDeclarationId, GenericDeclarationKind, GenericParameter, TypeParameterId,
    };

    let is_generic_binder = parsed.lua_doc_annotations.iter().any(|annotation| {
        let crate::LuaDocAnnotationKind::Generic(generic) = &annotation.kind else {
            return false;
        };
        generic
            .parameters
            .iter()
            .any(|parameter| span_contains_position(parameter.name_span, position))
    });
    if !is_generic_binder
        && crate::source_text::doc_type_chain_at_position(parsed, position).is_none()
    {
        return None;
    }

    let groups = lua_doc_function_annotation_groups(parsed);

    for group in groups {
        let Some(generic_annotation) = group
            .annotations
            .iter()
            .find(|annotation| matches!(annotation.kind, crate::LuaDocAnnotationKind::Generic(_)))
        else {
            continue;
        };
        let generic_name_span = group.annotations.iter().any(|annotation| {
            let crate::LuaDocAnnotationKind::Generic(generic) = &annotation.kind else {
                return false;
            };
            generic
                .parameters
                .iter()
                .any(|parameter| span_contains_position(parameter.name_span, position))
        });
        let annotation_type_match = group.annotations.iter().any(|annotation| {
            lua_doc_annotation_type_spans(annotation)
                .any(|span| span_contains_position(span, position))
        });
        if !generic_name_span && !annotation_type_match {
            continue;
        }

        let mut ordinal = 0;
        let mut names = BTreeSet::new();
        for annotation in &group.annotations {
            let crate::LuaDocAnnotationKind::Generic(generic) = &annotation.kind else {
                continue;
            };
            for parameter in &generic.parameters {
                if !names.insert(parameter.name.clone()) {
                    continue;
                }
                if parameter.name == identifier {
                    return Some(GenericParameter {
                        id: TypeParameterId {
                            declaration: GenericDeclarationId {
                                module: crate::vfs::normalize_path(&parsed.path),
                                kind: GenericDeclarationKind::Function,
                                name: group.name.clone(),
                                declaration: generic_annotation.span,
                            },
                            ordinal,
                        },
                        name: parameter.name.clone(),
                        name_span: parameter.name_span,
                        protocol_bound: None,
                        protocol_bound_error: None,
                    });
                }
                ordinal += 1;
            }
        }
    }

    None
}

struct LuaDocFunctionAnnotationGroup<'a> {
    name: String,
    annotations: Vec<&'a crate::LuaDocAnnotation>,
}

fn lua_doc_function_annotation_groups(
    parsed: &ParsedSource,
) -> Vec<LuaDocFunctionAnnotationGroup<'_>> {
    let mut annotations_by_line = BTreeMap::new();
    for annotation in &parsed.lua_doc_annotations {
        annotations_by_line.insert(annotation.span.start.line, annotation);
    }

    let mut groups = Vec::new();
    let mut pending = Vec::new();
    for (index, line) in parsed.source.lines().enumerate() {
        let line_number = index + 1;
        if let Some(annotation) = annotations_by_line.get(&line_number) {
            pending.push(*annotation);
            continue;
        }

        let trimmed = line.trim_start();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with("--") {
            pending.clear();
            continue;
        }
        if !pending.is_empty() {
            if pending.iter().any(|annotation| {
                matches!(annotation.kind, crate::LuaDocAnnotationKind::Generic(_))
            }) {
                if let Some(name) = lua_doc_annotated_function_name(trimmed) {
                    groups.push(LuaDocFunctionAnnotationGroup {
                        name,
                        annotations: std::mem::take(&mut pending),
                    });
                }
            }
            pending.clear();
        }
    }
    groups
}

fn lua_doc_annotated_function_name(code: &str) -> Option<String> {
    let code = code.trim_start();
    let name = if let Some(rest) = code.strip_prefix("local function ") {
        rest
    } else if let Some(rest) = code.strip_prefix("function ") {
        rest
    } else if let Some(rest) = code.strip_prefix("local ") {
        let (name, value) = rest.split_once('=')?;
        if !value.trim_start().starts_with("function") {
            return None;
        }
        return Some(name.trim().to_owned());
    } else {
        let (name, value) = code.split_once('=')?;
        if !value.trim_start().starts_with("function") {
            return None;
        }
        return Some(name.trim().to_owned());
    };

    let end = name
        .char_indices()
        .find_map(|(index, character)| {
            (!character.is_ascii_alphanumeric() && character != '_' && character != '.')
                .then_some(index)
        })
        .unwrap_or(name.len());
    (end > 0).then(|| name[..end].to_owned())
}

pub(crate) fn lua_doc_annotation_type_spans(
    annotation: &crate::LuaDocAnnotation,
) -> impl Iterator<Item = SourceSpan> + '_ {
    use crate::LuaDocAnnotationKind as Kind;
    let spans: Vec<SourceSpan> = match &annotation.kind {
        Kind::Class(class) => class.extends_span.into_iter().collect(),
        Kind::Field(field) => vec![field.type_span],
        Kind::Alias(alias) => vec![alias.type_span],
        Kind::Type(value) => vec![value.type_span],
        Kind::Param(param) => vec![param.type_span],
        Kind::Return(value) => value.returns.iter().map(|ret| ret.type_span).collect(),
        Kind::Generic(value) => value
            .parameters
            .iter()
            .filter_map(|parameter| parameter.bound_span)
            .collect(),
        Kind::As(value) => vec![value.type_span],
        Kind::Overload(value) => vec![value.type_span],
        Kind::Vararg(value) => vec![value.type_span],
        _ => Vec::new(),
    };
    spans.into_iter()
}

fn unknown_type_name(message: &str) -> Option<&str> {
    Some(
        message
            .strip_prefix("unknown type `")?
            .strip_suffix('`')?
            .trim(),
    )
}

pub(crate) fn span_contains_position(span: SourceSpan, position: SourcePosition) -> bool {
    position_key(span.start) <= position_key(position)
        && position_key(position) <= position_key(span.end)
}

fn relative_path_parts(from_dir: &Path, target: &Path) -> Option<Vec<String>> {
    let from = normalized_component_strings(from_dir)?;
    let target = normalized_component_strings(target)?;
    let mut common = 0usize;

    while from.get(common).is_some()
        && target.get(common).is_some()
        && from[common] == target[common]
    {
        common += 1;
    }

    let mut parts = Vec::new();

    for _ in common..from.len() {
        parts.push("..".to_owned());
    }
    parts.extend(target.into_iter().skip(common));

    Some(parts)
}

fn normalized_component_strings(path: &Path) -> Option<Vec<String>> {
    let mut parts = Vec::new();

    for component in normalize_path(path).components() {
        match component {
            std::path::Component::Normal(part) => {
                parts.push(part.to_string_lossy().to_string());
            }
            std::path::Component::Prefix(prefix) => {
                parts.push(prefix.as_os_str().to_string_lossy().to_string());
            }
            std::path::Component::RootDir => {
                parts.push(String::new());
            }
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => return None,
        }
    }

    Some(parts)
}

fn position_key(position: SourcePosition) -> (usize, usize) {
    (position.line, position.column)
}

fn valid_luau_analysis_id(value: &str) -> bool {
    !value.is_empty() && value.len() <= 4096 && !value.contains('\0')
}
