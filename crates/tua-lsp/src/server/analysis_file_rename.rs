//! File-move previews share the immutable project graph and stock asset facts.
use super::*;
use tua_core::analysis::luau_spike::{LuauCancellation, LuauError};
use tua_core::ProjectSourceKind;

impl AnalysisHost {
    pub(in crate::server) fn retained_file_rename_edits(
        &self,
        pairs: &[(PathBuf, PathBuf)],
        cancellation: &LuauCancellation,
    ) -> Result<Vec<TextEdit>, LuauError> {
        if let Some(error) = self.project_model_error.as_ref() {
            return Err(LuauError::InvalidInput(error.message.clone()));
        }
        if pairs.len() > 4096 {
            return Err(LuauError::InvalidInput("Too many file moves".into()));
        }
        let mut by_root = BTreeMap::<PathBuf, Vec<(PathBuf, PathBuf)>>::new();
        for (old, new) in pairs {
            let old = tua_core::normalize_path(old);
            let new = tua_core::normalize_path(new);
            match (self.owning_workspace(&old), self.owning_workspace(&new)) {
                (Some(before), Some(after)) if before.root() == after.root() => {
                    if self.luau_adoption_diagnostic(&old).is_some()
                        || self.luau_adoption_diagnostic(&new).is_some()
                    {
                        continue;
                    }
                    by_root
                        .entry(before.root().to_path_buf())
                        .or_default()
                        .push((old, new));
                }
                (before, after)
                    if before.into_iter().chain(after).any(|workspace| {
                        workspace.config().language == tua_core::ProjectLanguage::Luau
                    }) =>
                {
                    return Err(LuauError::InvalidInput(
                        "An adopted file move cannot cross workspace ownership boundaries".into(),
                    ));
                }
                _ => continue,
            }
        }
        let mut edits = Vec::new();
        for (root, pairs) in by_root {
            if cancellation.is_cancelled() {
                return Err(LuauError::Cancelled);
            }
            let Some(inputs) = self.luau_inputs.get(&root) else {
                continue;
            };
            if let Some(error) = inputs.diagnostics.first() {
                return Err(LuauError::InvalidInput(error.message.clone()));
            }
            let workspace = &inputs.workspace;
            let definitions = inputs
                .definitions
                .as_ref()
                .map_err(|error| LuauError::InvalidInput(error.clone()))?;
            let config = inputs
                .effective
                .as_ref()
                .map_err(|error| LuauError::InvalidInput(error.clone()))?;
            let source_candidate = |path: &Path| {
                !workspace.is_ignored(path)
                    && matches!(
                        workspace.source_classification(path),
                        ProjectSourceKind::Typed
                            | ProjectSourceKind::Declaration
                            | ProjectSourceKind::Lua
                    )
                    && (workspace
                        .require_roots()
                        .iter()
                        .any(|root| path.starts_with(root))
                        || workspace
                            .type_libraries()
                            .iter()
                            .any(|library| path.starts_with(library.root())))
            };
            let module_move = inputs.paths.iter().any(|path| {
                source_candidate(path) && pairs.iter().any(|(old, _)| path.starts_with(old))
            });
            if module_move {
                // Choose an admitted authored entry. Requirements for a
                // file refactor are already resolved for the entire captured
                // project by the retained frontend's source graph, not by
                // a second project check or name resolver.
                let main = workspace.configured_main_source_path();
                let entry = inputs
                    .paths
                    .iter()
                    .find(|path| {
                        **path == main
                            && source_candidate(path)
                            && workspace.source_classification(path) == ProjectSourceKind::Typed
                    })
                    .or_else(|| {
                        inputs.paths.iter().find(|path| {
                            source_candidate(path)
                                && workspace.source_classification(path) == ProjectSourceKind::Typed
                        })
                    })
                    .or_else(|| {
                        inputs.paths.iter().find(|path| {
                            source_candidate(path)
                                && workspace.source_classification(path)
                                    == ProjectSourceKind::Declaration
                        })
                    })
                    .or_else(|| inputs.paths.iter().find(|path| source_candidate(path)))
                    .ok_or_else(|| {
                        LuauError::InvalidInput("No admitted source for module move".into())
                    })?;
                let analysis = self.core.luau_editor_analysis(
                    workspace,
                    entry,
                    &[],
                    definitions,
                    config,
                    Some(cancellation),
                )?;
                edits.extend(self.core.luau_file_rename_edits(
                    workspace,
                    &analysis,
                    &pairs,
                    &inputs.config_sources,
                    Some(cancellation),
                )?);
            }
            // Asset moves use independently checked loader identity and
            // source-backed paths, supplied by the same core host. This
            // no-ops module-only moves before checking any candidates.
            if workspace.config().language == tua_core::ProjectLanguage::Luau {
                edits.extend(self.core.adopted_asset_file_rename_edits(
                    workspace,
                    &pairs,
                    definitions,
                    config,
                    Some(cancellation),
                )?);
            } else {
                let owns = |path: &Path| {
                    self.owning_workspace(path)
                        .is_some_and(|owner| owner.root() == workspace.root())
                };
                edits.extend(self.core.stock_lua_asset_file_rename_edits(
                    workspace,
                    &pairs,
                    owns,
                    Some(cancellation),
                )?);
            }
        }
        if cancellation.is_cancelled() {
            return Err(LuauError::Cancelled);
        }
        Ok(edits)
    }
}
