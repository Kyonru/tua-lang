use std::path::Path;

#[cfg(not(feature = "luau-migration-spike"))]
use crate::check::run_project_diagnostics;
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

    let cwd = cwd.as_ref();
    #[cfg(feature = "luau-migration-spike")]
    return crate::check::run_retained_project_diagnostics(
        cwd,
        loaded,
        ProjectDiagnosticMode::Lint,
        false,
        strict,
        None,
    );
    #[cfg(not(feature = "luau-migration-spike"))]
    {
        if loaded.config.language == tua_core::ProjectLanguage::Luau {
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
}
