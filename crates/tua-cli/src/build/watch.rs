use super::*;
use crate::source::discover_project_files;

pub(crate) struct WatchBuildSession {
    cwd: PathBuf,
    workspace: ProjectWorkspace,
    host: AnalysisHost,
    loaded: LoadedConfig,
}

impl WatchBuildSession {
    pub(crate) fn start(
        cwd: impl AsRef<Path>,
        loaded: LoadedConfig,
    ) -> Result<(Self, BuildOutcome), CliError> {
        let cwd = cwd.as_ref().to_path_buf();
        let workspace = ProjectWorkspace::from_loaded(&cwd, loaded.clone());
        OutputGuard::new(&workspace).map_err(|diagnostic| {
            CliError::from_diagnostics("unsafe build output path", vec![diagnostic])
        })?;
        let pipeline_outcome = run_build_pipelines(&workspace, false, &[])?;
        let source_files = if has_errors(&pipeline_outcome.diagnostics) {
            Vec::new()
        } else {
            discover_project_files(&workspace, false, &build_input_exclusions(&workspace, &[]))
                .map_err(|error| {
                    CliError::from_diagnostics("failed to discover source files", vec![error])
                })?
        };
        let mut host = AnalysisHost::with_config(workspace.config().clone());

        host.set_source_roots(workspace.source_roots().iter().cloned());
        host.set_output_roots(workspace.analysis_output_roots());
        host.set_asset_roots(workspace.asset_roots());

        let mut session = Self {
            cwd,
            workspace,
            host,
            loaded,
        };
        if session.workspace.target().love_version.is_some() {
            session.host.refresh_asset_index_from_disk();
        }
        let outcome = build_project_files(
            &session.cwd,
            session.loaded.clone(),
            source_files,
            false,
            pipeline_outcome.diagnostics,
            Some(&mut session.host),
        );
        Ok((session, outcome))
    }

    pub(crate) fn rebuild(&mut self, changed: Vec<PathBuf>, deleted: Vec<PathBuf>) -> BuildOutcome {
        // Retain the same core Frontend and exact source versions.
        // The common build inventory is reconciled after success;
        // unchanged source bytes do not dirty upstream modules.
        if changed
            .iter()
            .chain(&deleted)
            .any(|path| path.file_name().is_some_and(|name| name == ".luaurc"))
        {
            self.host.invalidate_luau_project_inputs();
        }
        if self.workspace.target().love_version.is_some()
            && changed.iter().chain(&deleted).any(|path| {
                self.workspace.source_classification(path) == tua_core::ProjectSourceKind::Other
            })
        {
            self.host.refresh_asset_index_from_disk();
        }
        build_project_after_pipelines(
            &self.cwd,
            self.loaded.clone(),
            false,
            &[],
            false,
            Vec::new(),
            Some(&mut self.host),
        )
        .unwrap_or_else(|error| BuildOutcome {
            diagnostics: error.diagnostics,
            ..BuildOutcome::default()
        })
    }
}

#[cfg(test)]
mod tests;
