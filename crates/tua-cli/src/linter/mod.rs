use std::path::Path;

use crate::check::{run_project_diagnostics, ProjectDiagnosticMode};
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

    if loaded.config.language == tua_core::ProjectLanguage::Luau {
        #[cfg(feature = "luau-migration-spike")]
        return crate::check::luau::run_luau_check(cwd.as_ref(), loaded, false, true, strict, None);
        #[cfg(not(feature = "luau-migration-spike"))]
        return Err(CliError::usage(
            "This executable was built without the pinned Luau engine",
        ));
    }
    run_project_diagnostics(
        cwd,
        loaded,
        ProjectDiagnosticMode::Lint,
        "linted",
        "project lint failed",
        false,
        None,
    )
}
