//! Source-backed asset intelligence. Only actual upstream-resolved loader
//! function identities admit a fact; the shared captured AssetIndex owns
//! validation, metadata and suggestions. No legacy semantic pass or direct
//! request-time filesystem lookup.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::luau_project::LuauProjectAnalysis;
use super::luau_spike::{AuthoredLines, LuauCancellation, LuauError, LuauSpan};

mod project;
use super::AnalysisHost;
use crate::asset::{self, AssetLoaderKind, AssetMetadata, AssetValidationStatus};
use crate::completion::context::{completion_context, CompletionContext};
use crate::{
    Completion, CompletionKind, Definition, DefinitionKind, Diagnostic, DiagnosticCode,
    DiagnosticSeverity, Hover, ProjectWorkspace, Reference, ReferenceKind, SourcePosition,
    SourceSpan,
};

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauAssetLoaderFact {
    pub kind: AssetLoaderKind,
    /// Exact native-decoded path; absent for a recovered incomplete argument
    /// or a non-UTF8 Lua byte string (distinguished by invalid_utf8).
    pub literal: Option<String>,
    pub span: LuauSpan,
    pub call_span: LuauSpan,
    pub invalid_utf8: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_member: Option<LuauResourceMember>,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct LuauResourceMember {
    pub directory: String,
    pub key: String,
}

fn contains(span: SourceSpan, position: SourcePosition) -> bool {
    let start = (span.start.line, span.start.column);
    let end = (span.end.line, span.end.column);
    let position = (position.line, position.column);
    start <= position && position <= end
}

fn asset_literal_prefix(source: &str, span: LuauSpan, position: SourcePosition) -> Option<String> {
    use super::luau_spike::LuauBytePosition;
    let cursor = LuauBytePosition::from_source_position(source, position)?;
    if cursor.0 != span.start.0 || cursor <= span.start || cursor >= span.end {
        return None;
    }
    let line = source.split('\n').nth(cursor.0 as usize)?;
    let prefix = line
        .as_bytes()
        .get(span.start.1 as usize..cursor.1 as usize)?;
    let quote = *prefix.first()?;
    if !matches!(quote, b'\'' | b'"') {
        return None;
    }
    String::from_utf8(crate::ast_utils::decode_short_string_runtime_bytes(
        &prefix[1..],
    )?)
    .ok()
}

fn diagnostic_for_metadata(path: &std::path::Path, metadata: &AssetMetadata) -> Option<Diagnostic> {
    let text = &metadata.relative_path;
    let kind = metadata.kind;
    let (code, severity, message) = match metadata.status {
        AssetValidationStatus::Valid | AssetValidationStatus::Unchecked => return None,
        AssetValidationStatus::Missing => (
            DiagnosticCode::ASSET_MISSING,
            DiagnosticSeverity::Error,
            if text.trim().is_empty() {
                format!("{} asset path is empty", kind.name())
            } else {
                format!("{} asset not found: {text}", kind.name())
            },
        ),
        AssetValidationStatus::WrongKind => (
            DiagnosticCode::ASSET_WRONG_KIND,
            DiagnosticSeverity::Error,
            format!("wrong {} asset type for `{text}`", kind.name()),
        ),
        AssetValidationStatus::UnsupportedExtension => (
            DiagnosticCode::ASSET_UNSUPPORTED_EXTENSION,
            DiagnosticSeverity::Error,
            format!(
                "unsupported {} asset extension for `{text}`; expected one of: {}",
                kind.name(),
                kind.supported_extensions().join(", ")
            ),
        ),
        AssetValidationStatus::PathCaseMismatch => (
            DiagnosticCode::ASSET_PATH_CASE,
            DiagnosticSeverity::Warning,
            format!(
                "asset path casing `{text}` does not match the filesystem path `{}`",
                metadata.canonical_path.as_deref().unwrap_or_default()
            ),
        ),
    };
    let span = metadata.span;
    Some(
        Diagnostic::new(path, span.start.line, span.start.column, severity, message)
            .with_range(
                span.start.line,
                span.start.column,
                span.end.line,
                span.end.column,
            )
            .with_code(code),
    )
}

impl AnalysisHost {
    fn adopted_asset_source<'a>(&'a self, analysis: &LuauProjectAnalysis) -> Option<&'a str> {
        let snapshot = self.vfs.snapshot();
        analysis
            .analysis
            .stamp
            .matches(self.revision, &snapshot)
            .then(|| self.source_text(&analysis.analysis.entry))
            .flatten()
    }

    fn adopted_asset_model(
        &self,
        workspace: &ProjectWorkspace,
        source: &str,
        loader: &LuauAssetLoaderFact,
    ) -> Option<AssetMetadata> {
        let index = self.asset_index.as_ref()?;
        let literal = loader.literal.as_ref()?;
        let span = loader.span.to_source_span(source)?;
        Some(asset::validate_asset_with_index(
            loader.kind,
            literal,
            span,
            &workspace.asset_roots(),
            Some(index),
        ))
    }

    pub(crate) fn adopted_asset_diagnostics(
        &self,
        analysis: &LuauProjectAnalysis,
        workspace: &ProjectWorkspace,
    ) -> Vec<Diagnostic> {
        let Some(source) = self.adopted_asset_source(analysis) else {
            return Vec::new();
        };
        let path = &analysis.analysis.entry;
        analysis
            .analysis
            .asset_loaders
            .iter()
            .filter(|loader| {
                // The source-owned Sprite geometry model publishes the
                // existing domain-specific missing/unsupported image codes.
                // Asset navigation/inventory still uses the same loader.
                !analysis.analysis.sprite_previews.iter().any(|preview| {
                    preview
                        .config
                        .field("image")
                        .is_some_and(|image| image.span == loader.span)
                        && preview.call_span == loader.call_span
                })
            })
            .filter_map(|loader| {
                if loader.invalid_utf8 {
                    let span = loader.span.to_source_span(source)?;
                    return Some(
                        Diagnostic::error(
                            path,
                            span.start.line,
                            span.start.column,
                            "Asset path is not valid UTF-8",
                        )
                        .with_range(
                            span.start.line,
                            span.start.column,
                            span.end.line,
                            span.end.column,
                        )
                        .with_code(DiagnosticCode::ASSET_MISSING),
                    );
                }
                let metadata = self.adopted_asset_model(workspace, source, loader)?;
                diagnostic_for_metadata(path, &metadata)
            })
            .collect()
    }

    pub fn adopted_asset_metadata(
        &self,
        analysis: &LuauProjectAnalysis,
        workspace: &ProjectWorkspace,
        position: SourcePosition,
    ) -> Option<AssetMetadata> {
        let source = self.adopted_asset_source(analysis)?;
        analysis.analysis.asset_loaders.iter().find_map(|loader| {
            let metadata = self.adopted_asset_model(workspace, source, loader)?;
            contains(metadata.span, position).then_some(metadata)
        })
    }

    pub fn adopted_asset_hover(
        &self,
        analysis: &LuauProjectAnalysis,
        workspace: &ProjectWorkspace,
        position: SourcePosition,
    ) -> Option<Hover> {
        let metadata = self.adopted_asset_metadata(analysis, workspace, position)?;
        Some(Hover {
            is_markdown: true,
            contents: metadata.hover_markdown(),
            span: Some(metadata.span),
            documentation: None,
            context: Vec::new(),
        })
    }

    pub fn adopted_asset_definition(
        &self,
        analysis: &LuauProjectAnalysis,
        workspace: &ProjectWorkspace,
        position: SourcePosition,
    ) -> Option<Definition> {
        if let Some(metadata) = self.adopted_asset_metadata(analysis, workspace, position) {
            return self.indexed_asset_definition(&metadata);
        }
        // LÖVE shader constructors and ShaderScan report their checked
        // literal arguments through the shader contract catalog.
        let source = self.adopted_asset_source(analysis)?;
        let index = self.asset_index.as_ref()?;
        let roots = workspace.asset_roots();
        analysis
            .analysis
            .shader_loaders
            .iter()
            .flat_map(|loader| &loader.literals)
            .find_map(|literal| {
                let span = literal.span.to_source_span(source)?;
                if !contains(span, position) {
                    return None;
                }
                let metadata = asset::validate_asset_with_index(
                    AssetLoaderKind::Shader,
                    &literal.literal,
                    span,
                    &roots,
                    Some(index),
                );
                self.indexed_asset_definition(&metadata)
            })
    }

    pub fn indexed_asset_definition(&self, metadata: &AssetMetadata) -> Option<Definition> {
        let path = self.asset_index.as_ref()?.resolved_indexed_path(metadata)?;
        let start = SourcePosition { line: 1, column: 1 };
        Some(Definition {
            path,
            kind: DefinitionKind::Asset,
            span: SourceSpan { start, end: start },
        })
    }

    pub fn stock_luajit_asset_metadata(
        &self,
        workspace: &ProjectWorkspace,
        path: &Path,
        position: SourcePosition,
        cancellation: Option<&LuauCancellation>,
    ) -> Result<Option<AssetMetadata>, LuauError> {
        let Some(index) = &self.asset_index else {
            return Ok(None);
        };
        if !self.needs_stock_luajit_lexical_facts(workspace, path, cancellation)? {
            return Ok(None);
        }
        let snapshot = self.vfs.snapshot();
        let Some(file) = snapshot.file(path) else {
            return Ok(None);
        };
        let mut cache = self
            .stock_lua_loaders
            .lock()
            .map_err(|_| LuauError::Transport("stock Lua loader cache lock poisoned".into()))?;
        let metadata = cache.asset_at_position(file, position, workspace, index);
        if cancellation.is_some_and(LuauCancellation::is_cancelled) {
            return Err(LuauError::Cancelled);
        }
        Ok(metadata)
    }

    /// Resolve source uses from the same checked loader facts as the asset inventory.
    /// The explicit project qualification runs only for a resolved asset selection.
    pub fn adopted_asset_references(
        &self,
        analysis: &LuauProjectAnalysis,
        workspace: &ProjectWorkspace,
        position: SourcePosition,
        qualify: impl FnOnce() -> Result<Option<LuauProjectAnalysis>, LuauError>,
    ) -> Result<Option<Vec<Reference>>, LuauError> {
        let Some(metadata) = self.adopted_asset_metadata(analysis, workspace, position) else {
            return Ok(None);
        };
        self.adopted_asset_references_for_metadata(workspace, &metadata, qualify)
            .map(Some)
    }

    pub fn adopted_asset_references_for_metadata(
        &self,
        workspace: &ProjectWorkspace,
        metadata: &AssetMetadata,
        qualify: impl FnOnce() -> Result<Option<LuauProjectAnalysis>, LuauError>,
    ) -> Result<Vec<Reference>, LuauError> {
        let Some(index) = &self.asset_index else {
            return Ok(Vec::new());
        };
        let Some(target) = index.resolved_indexed_path(metadata) else {
            return Ok(Vec::new());
        };
        let Some(analysis) = qualify()? else {
            return self.stock_lua_asset_references(workspace, metadata, |path| {
                path.starts_with(workspace.root())
            });
        };
        let mut facts = self.adopted_asset_facts(&analysis, workspace, true);
        if !analysis.stock_only_sources.is_empty() {
            // Runtime-only modules have no native loader facts. The
            // stock scanner uses their current authored Lua syntax and
            // does not revisit modules already covered by the checker.
            let (stock, _) = self
                .stock_lua_asset_facts(workspace, index, |path| {
                    path == target || analysis.stock_only_sources.contains(path)
                })
                .map_err(LuauError::Transport)?;
            facts.extend(stock);
        }
        Ok(references_for_asset(facts, &target))
    }

    pub fn stock_lua_asset_references(
        &self,
        workspace: &ProjectWorkspace,
        metadata: &AssetMetadata,
        owns: impl Fn(&Path) -> bool,
    ) -> Result<Vec<Reference>, LuauError> {
        let Some(index) = &self.asset_index else {
            return Ok(Vec::new());
        };
        let Some(target) = index.resolved_indexed_path(metadata) else {
            return Ok(Vec::new());
        };
        let (facts, _) = self
            .stock_lua_asset_facts(workspace, index, |path| path == target || owns(path))
            .map_err(LuauError::Transport)?;
        Ok(references_for_asset(facts, &target))
    }

    pub fn adopted_asset_completions(
        &self,
        analysis: &LuauProjectAnalysis,
        workspace: &ProjectWorkspace,
        position: SourcePosition,
    ) -> Option<Vec<Completion>> {
        let source = self.adopted_asset_source(analysis)?;
        let loader = analysis.analysis.asset_loaders.iter().find(|loader| {
            loader.resource_member.is_none()
                && !loader.invalid_utf8
                && loader
                    .span
                    .to_source_span(source)
                    .is_some_and(|span| contains(span, position))
        })?;
        let prefix = match completion_context(source, position) {
            Some(CompletionContext::StringArgument {
                active_parameter: 0,
                prefix,
                ..
            }) => prefix,
            // A checked loader may own a nested Sprite image field or
            // table-call sugar, not a positional call argument. Recover
            // the prefix from the exact native literal span, never from a
            // field spelling or an unrelated string.
            _ => asset_literal_prefix(source, loader.span, position)?,
        };
        let index = self.asset_index.as_ref()?;
        Some(
            index
                .complete_paths(loader.kind, &prefix, &workspace.analysis_output_roots())
                .into_iter()
                .map(|candidate| Completion {
                    label: candidate.path.clone(),
                    kind: CompletionKind::Value,
                    detail: Some(format!(
                        "{} asset path -> {}",
                        loader.kind.asset_label(),
                        loader.kind.return_type_name()
                    )),
                    documentation: candidate.extension.map(|extension| {
                        format!(
                            "Supported {} asset with .{extension} extension.",
                            loader.kind.asset_label()
                        )
                    }),
                    deprecation: None,
                    insert_text: Some(crate::completion::escape_completion_string(
                        source,
                        position,
                        &candidate.path,
                    )),
                    filter_text: None,
                    is_snippet: false,
                    module_path: None,
                    source_module: None,
                    additional_text_edits: Vec::new(),
                })
                .collect(),
        )
    }

    /// Retained project loader facts can feed the common inventory without
    /// rechecking clean modules or walking authored source with another parser.
    /// A caller must first qualify the project inventory of admitted modules;
    /// this method does not pretend unopened/unseen modules were checked.
    fn adopted_asset_facts(
        &self,
        analysis: &LuauProjectAnalysis,
        workspace: &ProjectWorkspace,
        resource_members: bool,
    ) -> Vec<(PathBuf, AssetMetadata, PathBuf)> {
        if self.adopted_asset_source(analysis).is_none() {
            return Vec::new();
        }
        let Some(index) = &self.asset_index else {
            return Vec::new();
        };
        let roots = workspace.asset_roots();
        let mut facts = Vec::new();
        for (module, loaders) in &analysis.analysis.asset_project_loaders {
            let Some(source) = self.source_text(module) else {
                continue;
            };
            let lines = AuthoredLines::new(source);
            for loader in loaders {
                if !resource_members && loader.resource_member.is_some() {
                    continue;
                }
                let (Some(literal), Some(span)) = (&loader.literal, lines.span(loader.span)) else {
                    continue;
                };
                let metadata = asset::validate_asset_with_index(
                    loader.kind,
                    literal,
                    span,
                    &roots,
                    Some(index),
                );
                if let Some(path) = index.resolved_indexed_path(&metadata) {
                    facts.push((module.clone(), metadata, path));
                }
            }
        }
        // Only actual file-backed shader identities authorize an asset
        // reference; inline GLSL cannot be confused with a file path.
        for (module, loaders) in &analysis.analysis.shader_project_loaders {
            let Some(source) = self.source_text(module) else {
                continue;
            };
            let lines = AuthoredLines::new(source);
            for loader in loaders {
                for literal in &loader.literals {
                    let Some(span) = lines.span(literal.span) else {
                        continue;
                    };
                    let metadata = asset::validate_asset_with_index(
                        AssetLoaderKind::Shader,
                        &literal.literal,
                        span,
                        &roots,
                        Some(index),
                    );
                    if let Some(path) = index.resolved_indexed_path(&metadata).filter(|path| {
                        loader
                            .assets
                            .iter()
                            .any(|id| std::path::Path::new(id) == path)
                    }) {
                        facts.push((module.clone(), metadata, path));
                    }
                }
            }
        }
        facts
    }

    /// Explicit inventory result. The caller may qualify all admitted typed
    /// modules using the retained frontend, then use the latest clean map.
    /// Never declare an asset unused based on an incomplete inventory.
    pub fn adopted_asset_inventory(
        &self,
        analysis: Option<&LuauProjectAnalysis>,
        workspace: &ProjectWorkspace,
        complete: bool,
    ) -> crate::AssetInventory {
        let Some(index) = &self.asset_index else {
            return crate::AssetInventory::default();
        };
        let references = crate::shader_validation::group_asset_references(
            analysis
                .into_iter()
                .flat_map(|analysis| self.adopted_asset_facts(analysis, workspace, true)),
        );
        workspace_asset_inventory(index, workspace, references, complete, |_| true)
    }

    /// Collect literal loader references using the stock Lua frontend.
    pub fn stock_lua_asset_inventory(
        &self,
        workspace: &ProjectWorkspace,
        owns: impl Fn(&Path) -> bool,
    ) -> Result<(crate::AssetInventory, bool), String> {
        let Some(index) = &self.asset_index else {
            return Ok((crate::AssetInventory::default(), true));
        };
        let (facts, complete) = self.stock_lua_asset_facts(workspace, index, &owns)?;
        let references = crate::shader_validation::group_asset_references(facts);
        let inventory = workspace_asset_inventory(index, workspace, references, complete, owns);
        Ok((inventory, complete))
    }

    fn stock_lua_asset_facts(
        &self,
        workspace: &ProjectWorkspace,
        index: &asset::AssetIndex,
        owns: impl Fn(&Path) -> bool,
    ) -> Result<(Vec<crate::shader_validation::StockLuaAssetFact>, bool), String> {
        let files = self.vfs.snapshot();
        let mut cache = self
            .stock_lua_loaders
            .lock()
            .map_err(|_| "stock Lua loader cache lock poisoned")?;
        let (facts, complete) = crate::shader_validation::collect_stock_lua_asset_facts(
            workspace, index, &mut cache, &files, &owns,
        );
        drop(cache);
        let complete = complete
            && !files.files().any(|file| {
                file.kind() == crate::VfsSourceKind::Tua
                    && owns(file.path())
                    && !workspace.is_ignored(file.path())
                    && !workspace.is_type_library_path(file.path())
                    && workspace.luau_adoption_diagnostic(file.path()).is_some()
            });
        Ok((facts, complete))
    }
}

fn references_for_asset(
    facts: Vec<crate::shader_validation::StockLuaAssetFact>,
    target: &Path,
) -> Vec<Reference> {
    let mut references = facts
        .into_iter()
        .filter(|(_, _, asset)| asset == target)
        .map(|(path, metadata, _)| Reference {
            path,
            span: metadata.span,
            kind: ReferenceKind::Asset,
        })
        .collect();
    super::sort_and_dedup_references(&mut references);
    references
}

fn workspace_asset_inventory(
    index: &asset::AssetIndex,
    workspace: &ProjectWorkspace,
    mut references: BTreeMap<PathBuf, Vec<crate::AssetReference>>,
    complete: bool,
    owns: impl Fn(&Path) -> bool,
) -> crate::AssetInventory {
    let excluded = workspace.analysis_output_roots();
    let mut assets = index
        .files()
        .filter_map(|(path, relative, extension, dimensions)| {
            if !path.starts_with(workspace.root())
                || !owns(path)
                || excluded.iter().any(|root| path.starts_with(root))
            {
                return None;
            }
            let category = asset::asset_category_for_extension(extension)?;
            let mut references = references.remove(path).unwrap_or_default();
            references.sort_by_key(|reference| {
                (
                    reference.path.clone(),
                    reference.span.start.line,
                    reference.span.start.column,
                    reference.loader_kind,
                )
            });
            references.dedup();
            Some(crate::ProjectAsset {
                path: path.to_path_buf(),
                relative_path: relative.to_owned(),
                category,
                extension: extension.to_owned(),
                dimensions,
                references,
            })
        })
        .collect::<Vec<_>>();
    assets.sort_by(|left, right| {
        left.category
            .cmp(&right.category)
            .then_with(|| left.relative_path.cmp(&right.relative_path))
            .then_with(|| left.path.cmp(&right.path))
    });
    let diagnostics = assets
        .iter()
        .filter(|asset| complete && asset.references.is_empty())
        .map(|asset| unused_asset_diagnostic(&asset.path, &asset.relative_path))
        .collect();
    crate::AssetInventory {
        assets,
        diagnostics,
    }
}

fn unused_asset_diagnostic(path: &Path, relative_path: &str) -> Diagnostic {
    Diagnostic::new(
        path.to_path_buf(),
        1,
        1,
        crate::DiagnosticSeverity::Hint,
        format!(
            "asset `{relative_path}` has no static Tua or Lua references; dynamically loaded assets may still be used"
        ),
    )
    .with_code(crate::DiagnosticCode::ASSET_UNUSED)
}
