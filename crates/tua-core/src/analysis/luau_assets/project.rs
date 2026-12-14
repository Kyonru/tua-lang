//! Exact asset move previews over current checked or stock Lua loader facts.
use super::*;
use crate::analysis::luau_project_config::EffectiveLuauConfig;
use crate::analysis::luau_spike::{
    LuauCancellation, LuauEditorOperation, LuauError, LuauQuery, LuauRequireQuote, LuauStatus,
};
use crate::source_text::SourcePositionIndex;
use crate::TextEdit;
use std::collections::BTreeSet;
use std::path::Path;

const MAX_ASSET_MOVES: usize = 4096;
const MAX_PROJECT_CHUNKS: usize = 65;

fn cancelled(cancellation: Option<&LuauCancellation>) -> Result<(), LuauError> {
    if cancellation.is_some_and(LuauCancellation::is_cancelled) {
        Err(LuauError::Cancelled)
    } else {
        Ok(())
    }
}

fn relative_path(path: &Path, root: &Path) -> Option<String> {
    let relative = path.strip_prefix(root).ok()?;
    if relative.as_os_str().is_empty() {
        return None;
    }
    relative
        .components()
        .map(|component| component.as_os_str().to_str())
        .collect::<Option<Vec<_>>>()
        .map(|parts| parts.join("/"))
}

// Preserve the authored quote form, including a long bracket literal when
// its delimiter still represents the new path exactly. No source is edited.
fn literal_text(
    source: &str,
    positions: &SourcePositionIndex,
    span: SourceSpan,
    replacement: &str,
) -> Option<String> {
    let begin = positions.byte(source, span.start)?;
    let end = positions.byte(source, span.end)?;
    let old = source.get(begin..end)?;
    match old.as_bytes().first()? {
        b'\'' if old.ends_with('\'') => Some(LuauRequireQuote::Single.literal(replacement)),
        b'"' if old.ends_with('"') => Some(LuauRequireQuote::Double.literal(replacement)),
        b'[' => {
            let level = old
                .as_bytes()
                .iter()
                .skip(1)
                .take_while(|byte| **byte == b'=')
                .count();
            let open = format!("[{}[", "=".repeat(level));
            let close = format!("]{}]", "=".repeat(level));
            if !old.starts_with(&open) || !old.ends_with(&close) {
                return None;
            }
            if replacement.contains(&close) || replacement.starts_with(['\n', '\r']) {
                Some(LuauRequireQuote::Double.literal(replacement))
            } else {
                Some(format!("{open}{replacement}{close}"))
            }
        }
        _ => None,
    }
}

impl AnalysisHost {
    pub fn adopted_empty_asset_coverage(&self, workspace: &ProjectWorkspace) -> bool {
        !self.file_paths().iter().any(|path| {
            path.starts_with(workspace.root())
                && !workspace.is_ignored(path)
                && workspace.source_classification(path) == crate::ProjectSourceKind::Dialogue
        })
    }

    pub fn has_asset_moves(
        &self,
        workspace: &ProjectWorkspace,
        pairs: &[(PathBuf, PathBuf)],
    ) -> bool {
        let Some(index) = &self.asset_index else {
            return false;
        };
        let excluded = workspace.analysis_output_roots();
        let origins: BTreeSet<_> = pairs
            .iter()
            .map(|(old, _)| crate::vfs::normalize_path(old))
            .collect();
        index.files().any(|(asset, ..)| {
            asset.starts_with(workspace.root())
                && !excluded.iter().any(|root| asset.starts_with(root))
                && asset.ancestors().any(|ancestor| origins.contains(ancestor))
        })
    }

    pub fn adopted_asset_file_rename_edits(
        &self,
        workspace: &ProjectWorkspace,
        pairs: &[(PathBuf, PathBuf)],
        definitions: &str,
        config: &EffectiveLuauConfig,
        cancellation: Option<&LuauCancellation>,
    ) -> Result<Vec<TextEdit>, LuauError> {
        if pairs.len() > MAX_ASSET_MOVES {
            return Err(LuauError::InvalidInput("Too many asset moves".into()));
        }
        if !self.has_asset_moves(workspace, pairs) {
            return Ok(Vec::new());
        }
        let Some(analysis) =
            self.luau_asset_project_analysis(workspace, definitions, config, cancellation)?
        else {
            return Ok(Vec::new());
        };
        self.adopted_asset_rename_edits(&analysis, workspace, pairs, cancellation)
    }

    /// Check only bounded dirty native asset candidates using a single
    /// retained project session. Repeated chunks release the session lock
    /// between calls for interactive cancellation and other editor work.
    pub fn luau_asset_project_analysis(
        &self,
        workspace: &ProjectWorkspace,
        definitions: &str,
        config: &EffectiveLuauConfig,
        cancellation: Option<&LuauCancellation>,
    ) -> Result<Option<LuauProjectAnalysis>, LuauError> {
        let paths = self.file_paths();
        let admitted = |path: &PathBuf| {
            path.starts_with(workspace.root())
                && !workspace.is_ignored(path)
                && !workspace.is_type_library_path(path)
                && !workspace
                    .analysis_output_roots()
                    .iter()
                    .any(|root| path.starts_with(root))
        };
        let mut entry = paths
            .iter()
            .filter(|path| admitted(path))
            .find(|path| workspace.source_classification(path).is_typed());
        if entry.is_none() {
            for path in paths.iter().filter(|path| admitted(path)) {
                if workspace.source_classification(path) == crate::ProjectSourceKind::Lua
                    && !self.needs_stock_luajit_lexical_facts(workspace, path, cancellation)?
                {
                    entry = Some(path);
                    break;
                }
            }
        }
        let Some(entry) = entry else {
            return Ok(None);
        };
        let query = LuauQuery {
            id: "asset-project".into(),
            position: SourcePosition { line: 1, column: 1 },
            operation: Some(LuauEditorOperation::AssetProject),
            options: None,
            complete: false,
        };
        for _ in 0..MAX_PROJECT_CHUNKS {
            cancelled(cancellation)?;
            let analysis = self.luau_editor_analysis(
                workspace,
                entry,
                std::slice::from_ref(&query),
                definitions,
                config,
                cancellation,
            )?;
            if analysis.analysis.status != LuauStatus::Checked {
                return Err(LuauError::InvalidInput(format!(
                    "Asset project analysis did not return checked native facts: {:?}",
                    analysis.analysis.status
                )));
            }
            if analysis.analysis.asset_project_complete {
                return Ok(Some(analysis));
            }
        }
        Err(LuauError::InvalidInput(
            "Asset project check exceeded its bounded incremental work limit".into(),
        ))
    }

    /// Preview exact authored literal edits for asset moves from the same
    /// verified project facts used by inventory and shader validation.
    pub fn adopted_asset_rename_edits(
        &self,
        analysis: &LuauProjectAnalysis,
        workspace: &ProjectWorkspace,
        pairs: &[(PathBuf, PathBuf)],
        cancellation: Option<&LuauCancellation>,
    ) -> Result<Vec<TextEdit>, LuauError> {
        if pairs.len() > MAX_ASSET_MOVES {
            return Err(LuauError::InvalidInput("Too many asset moves".into()));
        }
        if self.adopted_asset_source(analysis).is_none()
            || !analysis.analysis.asset_project_complete
        {
            return Err(LuauError::InvalidInput(
                "Asset move requires current complete candidate facts".into(),
            ));
        }
        self.asset_rename_edits_from_facts(
            workspace,
            pairs,
            self.adopted_asset_facts(analysis, workspace),
            |_| true,
            cancellation,
        )
    }

    pub fn stock_lua_asset_file_rename_edits(
        &self,
        workspace: &ProjectWorkspace,
        pairs: &[(PathBuf, PathBuf)],
        owns: impl Fn(&Path) -> bool,
        cancellation: Option<&LuauCancellation>,
    ) -> Result<Vec<TextEdit>, LuauError> {
        if pairs.len() > MAX_ASSET_MOVES {
            return Err(LuauError::InvalidInput("Too many asset moves".into()));
        }
        let Some(index) = self
            .asset_index
            .as_ref()
            .filter(|_| self.has_asset_moves(workspace, pairs))
        else {
            return Ok(Vec::new());
        };
        cancelled(cancellation)?;
        let (facts, complete) = self
            .stock_lua_asset_facts(workspace, index, &owns)
            .map_err(LuauError::Transport)?;
        if !complete {
            return Err(LuauError::InvalidInput(
                "Asset move requires complete stock Lua loader references".into(),
            ));
        }
        self.asset_rename_edits_from_facts(workspace, pairs, facts, owns, cancellation)
    }

    fn asset_rename_edits_from_facts(
        &self,
        workspace: &ProjectWorkspace,
        pairs: &[(PathBuf, PathBuf)],
        facts: Vec<(PathBuf, AssetMetadata, PathBuf)>,
        owns: impl Fn(&Path) -> bool,
        cancellation: Option<&LuauCancellation>,
    ) -> Result<Vec<TextEdit>, LuauError> {
        let Some(index) = &self.asset_index else {
            return Ok(Vec::new());
        };
        let roots = workspace.asset_roots();
        let excluded = workspace.analysis_output_roots();
        let mut normalized_pairs = BTreeMap::new();
        for (old, new) in pairs {
            if normalized_pairs
                .insert(
                    crate::vfs::normalize_path(old),
                    crate::vfs::normalize_path(new),
                )
                .is_some()
            {
                return Err(LuauError::InvalidInput(
                    "Duplicate asset move origin".into(),
                ));
            }
        }
        // Indexed canonical identities, not a disk stat or a guessed path.
        let mut moves = BTreeMap::new();
        let mut destinations = BTreeSet::new();
        let indexed: BTreeSet<_> = index.files().map(|(path, ..)| path.to_path_buf()).collect();
        for asset in &indexed {
            cancelled(cancellation)?;
            if !asset.starts_with(workspace.root())
                || !owns(asset)
                || excluded.iter().any(|root| asset.starts_with(root))
            {
                continue;
            }
            let relevant: Vec<_> = asset
                .ancestors()
                .filter_map(|ancestor| normalized_pairs.get_key_value(ancestor))
                .collect();
            if relevant.len() > 1 {
                return Err(LuauError::InvalidInput("Overlapping asset moves".into()));
            }
            let Some(&(from, to)) = relevant.first() else {
                continue;
            };
            let tail = asset
                .strip_prefix(from)
                .map_err(|_| LuauError::InvalidInput("Invalid asset move origin".into()))?;
            let destination = if tail.as_os_str().is_empty() {
                to.clone()
            } else {
                to.join(tail)
            };
            if destination == *asset {
                continue;
            }
            if !destination.starts_with(workspace.root())
                || !owns(&destination)
                || excluded.iter().any(|root| destination.starts_with(root))
                || workspace.is_ignored(&destination)
            {
                return Err(LuauError::InvalidInput(format!(
                    "Asset move leaves authored workspace: {}",
                    destination.display()
                )));
            }
            if !destinations.insert(destination.clone()) {
                return Err(LuauError::InvalidInput(
                    "Conflicting asset move destinations".into(),
                ));
            }
            moves.insert(asset.clone(), destination);
        }
        for destination in moves.values() {
            if indexed.contains(destination) && !moves.contains_key(destination) {
                return Err(LuauError::InvalidInput(format!(
                    "Asset move destination already exists: {}",
                    destination.display()
                )));
            }
        }

        let mut edits = Vec::new();
        let mut position_indexes = BTreeMap::new();
        for (module, metadata, asset_path) in facts {
            cancelled(cancellation)?;
            let Some(destination) = moves.get(&asset_path) else {
                continue;
            };
            let canonical = metadata
                .canonical_path
                .as_deref()
                .unwrap_or(&metadata.relative_path);
            let replacement = roots.iter().find_map(|root| {
                (relative_path(&asset_path, root).as_deref() == Some(canonical))
                    .then(|| relative_path(destination, root))
                    .flatten()
            });
            let Some(replacement) = replacement else {
                return Err(LuauError::InvalidInput(
                    "Asset move changes the referenced runtime root".into(),
                ));
            };
            let source = self.source_text(&module).ok_or_else(|| {
                LuauError::InvalidInput("Missing current asset reference source".into())
            })?;
            let positions = position_indexes
                .entry(module.clone())
                .or_insert_with(|| SourcePositionIndex::new(source));
            let new_text = literal_text(source, positions, metadata.span, &replacement)
                .ok_or_else(|| {
                    LuauError::Transport("Asset reference has no exact authored literal".into())
                })?;
            edits.push(TextEdit {
                path: module,
                span: metadata.span,
                new_text,
            });
        }
        edits.sort_by_key(|edit| {
            (
                edit.path.clone(),
                edit.span.start.line,
                edit.span.start.column,
                edit.span.end.line,
                edit.span.end.column,
            )
        });
        edits.dedup();
        Ok(edits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn literal_replacement_preserves_quote_form_without_reparsing() {
        let single = "'old.png'";
        let span = SourceSpan {
            start: SourcePosition { line: 1, column: 1 },
            end: SourcePosition {
                line: 1,
                column: single.len() + 1,
            },
        };
        assert_eq!(
            literal_text(
                single,
                &SourcePositionIndex::new(single),
                span,
                "new'file.png"
            )
            .as_deref(),
            Some("'new\\'file.png'")
        );
        let long = "[=[old.png]=]";
        let span = SourceSpan {
            end: SourcePosition {
                line: 1,
                column: long.len() + 1,
            },
            ..span
        };
        assert_eq!(
            literal_text(long, &SourcePositionIndex::new(long), span, "new.png").as_deref(),
            Some("[=[new.png]=]")
        );
        assert_eq!(
            literal_text(long, &SourcePositionIndex::new(long), span, "new]=].png").as_deref(),
            Some("\"new]=].png\"")
        );
    }
}
