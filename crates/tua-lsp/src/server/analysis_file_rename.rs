//! Adopted workspace file moves share the immutable project graph. Only this
//! explicit refactoring request needs the corresponding checked source facts.
use super::*;
use tua_core::analysis::luau_spike::{LuauCancellation, LuauError};
use tua_core::ProjectSourceKind;

impl AnalysisHost {
    pub(in crate::server) fn adopted_file_rename_edits(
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
            match (
                self.luau_workspace_for_path(&old),
                self.luau_workspace_for_path(&new),
            ) {
                (None, None) => continue, // legacy adapter owns these moves.
                (Some(before), Some(after)) if before.root() == after.root() => {
                    by_root
                        .entry(before.root().to_path_buf())
                        .or_default()
                        .push((old, new));
                }
                _ => {
                    return Err(LuauError::InvalidInput(
                        "An adopted file move cannot cross workspace ownership boundaries".into(),
                    ));
                }
            }
        }
        let mut edits = Vec::new();
        for (root, pairs) in by_root {
            if cancellation.is_cancelled() {
                return Err(LuauError::Cancelled);
            }
            let inputs = self.luau_inputs.get(&root).ok_or_else(|| {
                LuauError::InvalidInput("Missing captured file move workspace".into())
            })?;
            if let Some(error) = inputs.diagnostics.first() {
                return Err(LuauError::InvalidInput(error.message.clone()));
            }
            let workspace = &inputs.workspace;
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
                let analysis = self.luau_analysis(entry, &[], cancellation)?;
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
            let definitions = inputs
                .definitions
                .as_ref()
                .map_err(|error| LuauError::InvalidInput(error.clone()))?;
            let config = inputs
                .effective
                .as_ref()
                .map_err(|error| LuauError::InvalidInput(error.clone()))?;
            edits.extend(self.core.adopted_asset_file_rename_edits(
                workspace,
                &pairs,
                definitions,
                config,
                Some(cancellation),
            )?);
        }
        if cancellation.is_cancelled() {
            return Err(LuauError::Cancelled);
        }
        Ok(edits)
    }
}
