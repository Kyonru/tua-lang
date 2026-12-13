use std::path::Path;

use crate::error::CliError;
use tua_core::{LoadedConfig, ProjectWorkspace};

mod luau;

pub(crate) fn check_standalone(
    cwd: &Path,
    path: &Path,
    select_luau: bool,
    deny_warnings: bool,
) -> Result<String, CliError> {
    let path = tua_core::normalize_path(cwd.join(path));
    if let Some(root) = tua_core::config::nearest_config_root(&path) {
        return Err(CliError::usage(format!(
            "run `tua check` from the configured project root {}",
            root.display()
        )));
    }
    if !tua_core::config::is_explicit_loose_luau(&path, select_luau) {
        return Err(CliError::usage(
            "select a standalone .luau path or use `--language luau` with a standalone .tua path",
        ));
    }
    luau::check_standalone(&path, deny_warnings)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ProjectDiagnosticMode {
    Check,
    Lint,
}

pub(crate) fn run_check(
    cwd: impl AsRef<Path>,
    loaded: LoadedConfig,
    deny_warnings: bool,
    love: Option<&Path>,
) -> Result<String, CliError> {
    run_retained_project_diagnostics(
        cwd.as_ref(),
        loaded,
        ProjectDiagnosticMode::Check,
        deny_warnings,
        false,
        love,
    )
}

pub(crate) fn run_retained_project_diagnostics(
    cwd: &Path,
    loaded: LoadedConfig,
    mode: ProjectDiagnosticMode,
    deny_warnings: bool,
    strict_lint: bool,
    love: Option<&Path>,
) -> Result<String, CliError> {
    let workspace = ProjectWorkspace::from_loaded(cwd, loaded);
    luau::run_luau_check(&workspace, mode, deny_warnings, strict_lint, love)
}
