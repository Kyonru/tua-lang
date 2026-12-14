use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::asset;
use crate::completion::{CompletionAdaptiveStats, CompletionSequenceRankingConfig};
use crate::folding_range::folding_ranges_source;
use crate::module_path_index::{ModulePathIndex, ProjectModuleWorkspace};
use crate::profile;
use crate::selection_range::selection_ranges_source;
use crate::source_text::{byte_for_column, line_at};
use crate::vfs::{
    normalize_path, ModulePathSeparator, VfsSnapshot, VfsSourceKind, VirtualFileSystem,
};
use crate::{
    Completion, Diagnostic, DocumentSymbol, FoldingRange, Hover, ModuleLink, ParsedSource,
    ProjectConfig, Reference, SelectionRange, SemanticToken, SourcePosition, SourceSpan,
};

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
mod stock_lua_navigation;
pub use stock_lua_navigation::StockLuaLiteralBinding;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum AnalysisSourceKind {
    Tua,
    Lua,
    Dialogue,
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
    stock_lua_cache: RefCell<StockLuaParseCache>,
    completion_adaptive_stats: CompletionAdaptiveStats,
    completion_sequence_ranking: CompletionSequenceRankingConfig,
    inline_completion_stats: Arc<crate::inline_completion::InlineCompletionRuntimeStats>,
    project_pattern_exact_enabled: Option<bool>,
    inline_statistical_enabled: bool,
    project_pattern_corpus: Arc<crate::inline_completion::ProjectPatternCorpus>,
    project_pattern_eligibility: Arc<crate::inline_completion::ProjectPatternEligibility>,
    project_pattern_limits: crate::inline_completion::PatternCorpusLimits,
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

#[derive(Clone, Debug, Default)]
struct StockLuaParseCache {
    documents: BTreeMap<PathBuf, CachedStockLua>,
    hits: usize,
    misses: usize,
}

#[derive(Clone, Debug)]
struct CachedStockLua {
    version: crate::vfs::VfsSourceVersion,
    parsed: Result<Arc<ParsedSource>, Vec<Diagnostic>>,
}

#[derive(Clone, Debug)]
struct CachedModulePathIndex {
    revision: u64,
    index: Arc<ModulePathIndex>,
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

pub(super) fn infer_source_kind(path: &Path, config: &ProjectConfig) -> AnalysisSourceKind {
    if config.language == crate::ProjectLanguage::Luau {
        return crate::classify_source_path(path, config.language, &config.extension)
            .vfs_kind()
            .map(analysis_source_kind)
            .unwrap_or(AnalysisSourceKind::Tua);
    }
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("lua") => AnalysisSourceKind::Lua,
        Some("tdialogue") => AnalysisSourceKind::Dialogue,
        Some(extension) if extension == config.extension => AnalysisSourceKind::Tua,
        _ => AnalysisSourceKind::Tua,
    }
}

pub(super) fn vfs_source_kind(kind: AnalysisSourceKind) -> VfsSourceKind {
    match kind {
        AnalysisSourceKind::Lua => VfsSourceKind::Lua,
        AnalysisSourceKind::Dialogue => VfsSourceKind::Dialogue,
        AnalysisSourceKind::Tua => VfsSourceKind::Tua,
    }
}

pub(super) fn analysis_source_kind(kind: VfsSourceKind) -> AnalysisSourceKind {
    match kind {
        VfsSourceKind::Lua => AnalysisSourceKind::Lua,
        VfsSourceKind::Dialogue => AnalysisSourceKind::Dialogue,
        VfsSourceKind::Tua => AnalysisSourceKind::Tua,
    }
}
