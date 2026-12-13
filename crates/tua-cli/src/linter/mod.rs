use std::path::Path;

use crate::check::ProjectDiagnosticMode;
use crate::error::CliError;
use tua_core::LoadedConfig;

pub(crate) fn run_lint(
    cwd: impl AsRef<Path>,
    mut loaded: LoadedConfig,
    strict: bool,
) -> Result<String, CliError> {
    loaded.config.diagnostics.rules = true;

    if strict {
        loaded.config.diagnostics.enable_all_lints();
    }

    crate::check::run_retained_project_diagnostics(
        cwd.as_ref(),
        loaded,
        ProjectDiagnosticMode::Lint,
        false,
        strict,
        None,
    )
}
