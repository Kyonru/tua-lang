use std::path::Path;

use crate::asset_pipeline::run_asset_pipelines;
use crate::diagnostics::sorted_diagnostics;
use crate::error::CliError;
use crate::source::{discover_project_files, load_type_libraries, read_source_file, SourceKind};
use tua_core::{format_diagnostics_for_cli, DiagnosticCategory, DiagnosticSeverity};
use tua_core::{profile, AnalysisHost, AnalysisSourceKind, LoadedConfig, ProjectWorkspace};

#[cfg(feature = "luau-migration-spike")]
pub(crate) mod luau;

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
    #[cfg(feature = "luau-migration-spike")]
    return luau::check_standalone(&path, deny_warnings);
    #[cfg(not(feature = "luau-migration-spike"))]
    {
        let _ = deny_warnings;
        Err(CliError::usage(
            "this build does not include the Luau analyzer",
        ))
    }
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
    if loaded.config.language == tua_core::ProjectLanguage::Luau {
        #[cfg(feature = "luau-migration-spike")]
        return luau::run_luau_check(cwd.as_ref(), loaded, deny_warnings, false, false, love);
        #[cfg(not(feature = "luau-migration-spike"))]
        return Err(CliError::usage(
            "This build does not contain the upstream Luau analyzer; the adopted project cannot fall back to legacy Tua",
        ));
    }
    run_project_diagnostics(
        cwd,
        loaded,
        ProjectDiagnosticMode::Check,
        "checked",
        "project check failed",
        deny_warnings,
        love,
    )
}

pub(crate) fn run_project_diagnostics(
    cwd: impl AsRef<Path>,
    loaded: LoadedConfig,
    mode: ProjectDiagnosticMode,
    success_verb: &str,
    error_message: &str,
    deny_warnings: bool,
    love: Option<&Path>,
) -> Result<String, CliError> {
    let cwd = cwd.as_ref();
    #[cfg(feature = "luau-migration-spike")]
    let research = tua_core::analysis::luau_spike::enabled();
    #[cfg(not(feature = "luau-migration-spike"))]
    let research = false;
    // The semantic research operation consumes existing authored/generated
    // sources only. Ordinary check still runs explicitly configured asset
    // pipelines; never run one as an implicit side effect of a Luau probe.
    let pipeline_outcome = if mode == ProjectDiagnosticMode::Check && !research {
        run_asset_pipelines(cwd, &loaded.config)
    } else {
        Default::default()
    };
    let workspace = ProjectWorkspace::from_loaded(cwd, loaded);
    let source_files = {
        let _trace = profile::diagnostics_span(profile::DiagnosticsTraceCategory::DiscoverFiles);

        discover_project_files(&workspace, true, &[]).map_err(|error| {
            CliError::from_diagnostics("failed to discover source files", vec![error])
        })?
    };
    let checked = source_files
        .iter()
        .filter(|source_file| source_file.kind.is_compiled())
        .count();
    let mut diagnostics = pipeline_outcome.diagnostics;
    let mut host = AnalysisHost::with_config(workspace.config().clone());

    host.set_source_roots(workspace.source_roots().iter().cloned());
    host.set_output_roots(workspace.output_roots().iter().cloned());
    host.set_asset_roots(workspace.asset_roots());
    diagnostics.extend(load_type_libraries(&mut host, &workspace));

    for source_file in &source_files {
        let _trace = profile::diagnostics_span(profile::DiagnosticsTraceCategory::ReadVfsUpdate);

        let Some(kind) =
            analysis_source_kind_for_path(&source_file.path, source_file.kind, &workspace)
        else {
            continue;
        };
        let source = match read_source_file(&source_file.path) {
            Ok(source) => source,
            Err(diagnostic) => {
                diagnostics.push(diagnostic);
                continue;
            }
        };

        host.set_file_with_kind(&source_file.path, source, kind);
    }

    // Explicit development-only M1 vertical slice. No normal check or build
    // changes behavior, and this does not certify project-wide target validity.
    #[cfg(feature = "luau-migration-spike")]
    if mode == ProjectDiagnosticMode::Check && research {
        if !diagnostics.is_empty() {
            return Err(CliError::from_diagnostics(
                "Luau spike input discovery failed",
                diagnostics,
            ));
        }
        let result = host
            .luau_migration_probe(&workspace.configured_main_source_path(), None, None)
            .map_err(CliError::usage)?;
        let serialized = result.to_string();
        if result["status"] == "checked"
            && result["diagnostics"].as_array().is_some_and(Vec::is_empty)
        {
            return Ok(serialized);
        }
        return Err(CliError::usage(serialized));
    }

    if mode == ProjectDiagnosticMode::Check {
        host.refresh_asset_index_from_disk();
    }
    let snapshot = host.snapshot();

    for source_file in source_files {
        if !source_file.kind.is_compiled() {
            continue;
        }

        diagnostics.extend(snapshot.pipeline_diagnostics(&source_file.path));
    }
    diagnostics.extend(snapshot.i18n_catalog_diagnostics());

    let mut note = String::new();
    if mode == ProjectDiagnosticMode::Check {
        use tua_core::shader_validation::{
            shader_validation_requests, validation_diagnostics, ShaderValidator,
        };
        let mut requests = shader_validation_requests(
            &snapshot.asset_inventory(),
            &workspace.config().shaders,
            |path| {
                tua_core::input_limits::read_source(path)
                    .map_err(|error| format!("{}: {error}", path.display()))
            },
        )
        .map_err(CliError::usage)?;
        requests.extend(
            snapshot
                .inline_shader_validation_requests(|_| workspace.config().shaders.clone())
                .map_err(CliError::usage)?,
        );
        tua_core::shader_validation::check_request_limits(&requests).map_err(CliError::usage)?;
        match crate::shaders::ProjectShaderValidator::new(love).validate(&requests) {
            Ok(outcomes) => diagnostics.extend(validation_diagnostics(&requests, &outcomes)),
            Err(error)
                if [
                    crate::love::LOVE_NOT_FOUND,
                    crate::shaders::NO_GLSLANG,
                    crate::shaders::NO_VALIDATOR,
                ]
                .contains(&error.as_str()) =>
            {
                note = format!("note: shader compilation skipped: {error}\n");
            }
            Err(error) => {
                return Err(CliError::usage(format!(
                    "shader validation failed: {error}"
                )))
            }
        }
    }

    // Snapshot diagnostics have already passed through this policy. Applying
    // it once more is idempotent and also covers CLI-owned diagnostics such as
    // source I/O and asset-pipeline results.
    diagnostics = workspace
        .config()
        .diagnostics
        .apply_severity_policy(diagnostics);

    if mode == ProjectDiagnosticMode::Lint {
        diagnostics.retain(|diagnostic| {
            diagnostic.code.is_none_or(|code| {
                matches!(
                    code.category(),
                    DiagnosticCategory::Syntax | DiagnosticCategory::Lint
                )
            })
        });
    }

    profile::report_diagnostics_trace(format!(
        "cli {success_verb} files={checked} diagnostics={}",
        diagnostics.len()
    ));

    let fails = diagnostics.iter().any(|diagnostic| match mode {
        ProjectDiagnosticMode::Check => {
            diagnostic.severity == DiagnosticSeverity::Error
                || (deny_warnings && diagnostic.severity == DiagnosticSeverity::Warning)
        }
        ProjectDiagnosticMode::Lint => matches!(
            diagnostic.severity,
            DiagnosticSeverity::Error | DiagnosticSeverity::Warning
        ),
    });

    if fails {
        Err(CliError::from_diagnostics(
            error_message,
            sorted_diagnostics(diagnostics),
        ))
    } else if diagnostics.is_empty() {
        Ok(format!("{note}{success_verb} {checked} file(s)"))
    } else {
        let diagnostics = sorted_diagnostics(diagnostics);
        Ok(format!(
            "{note}{}\n{success_verb} {checked} file(s)",
            format_diagnostics_for_cli(&diagnostics)
        ))
    }
}

fn analysis_source_kind_for_path(
    path: &Path,
    source_kind: SourceKind,
    workspace: &ProjectWorkspace,
) -> Option<AnalysisSourceKind> {
    #[cfg(feature = "luau-migration-spike")]
    if path
        .extension()
        .and_then(|value| value.to_str())
        .is_some_and(tua_core::analysis::luau_spike::typed_extension_for_spike)
    {
        return Some(AnalysisSourceKind::Tua);
    }
    match source_kind {
        SourceKind::Tua => Some(AnalysisSourceKind::Tua),
        SourceKind::Dialogue => Some(AnalysisSourceKind::Dialogue),
        SourceKind::Asset => (path.extension().and_then(|extension| extension.to_str())
            == Some("lua"))
        .then_some(AnalysisSourceKind::Lua),
    }
    .filter(|_| {
        path.extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| {
                extension == "lua"
                    || extension == "tdialogue"
                    || extension == workspace.config().extension
            })
    })
}
