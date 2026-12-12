//! Explicit project-mode dispatch to the shared upstream semantic adapter.
//! No legacy parser/type snapshot or project runtime is invoked here.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::diagnostics::sorted_diagnostics;
use crate::error::CliError;
use crate::source::{discover_project_files, load_type_libraries, read_source_file};
use tua_core::analysis::luau_definitions::{generate_project_definitions, project_luau_settings};
use tua_core::analysis::luau_project_config::{effective_luau_config, EffectiveLuauConfig};
use tua_core::analysis::luau_spike::LuauSettings;
use tua_core::{
    format_diagnostics_for_cli, AnalysisHost, AnalysisSourceKind, Diagnostic, DiagnosticSeverity,
    LoadedConfig, ProjectConfig, ProjectLanguage, ProjectSourceKind, ProjectWorkspace,
};

pub(super) fn check_standalone(path: &Path, deny_warnings: bool) -> Result<String, CliError> {
    let root = path
        .parent()
        .ok_or_else(|| CliError::usage("standalone source needs a parent directory"))?;
    let name = path
        .file_name()
        .ok_or_else(|| CliError::usage("standalone source needs a file name"))?;
    tua_core::path_security::reject_symlink_path(root, path).map_err(CliError::usage)?;
    let source = read_source_file(path).map_err(|error| {
        CliError::from_diagnostics("failed to read standalone Luau source", vec![error])
    })?;
    let config = ProjectConfig {
        language: ProjectLanguage::Luau,
        source: ".".into(),
        main: name.into(),
        ..ProjectConfig::default()
    };
    let workspace = ProjectWorkspace::from_loaded(
        root,
        LoadedConfig {
            path: root.join(tua_core::CONFIG_FILE),
            config: config.clone(),
            found: false,
        },
    );
    let mut host = AnalysisHost::with_config(config);
    host.set_source_roots(workspace.source_roots().iter().cloned());
    host.set_module_path_workspaces([workspace.module_path_workspace()]);
    host.set_file_with_kind(path, source, AnalysisSourceKind::Tua);
    let paths = host.file_paths();
    let definitions = generate_project_definitions(workspace.config()).map_err(CliError::usage)?;
    let settings = project_luau_settings(workspace.config());
    let (effective, mut diagnostics) = check_configuration(&workspace, &paths, &settings)?;
    if diagnostics.is_empty() {
        match host.luau_project_analysis(&workspace, path, &[], &definitions, &effective, None) {
            Ok(analysis) => {
                diagnostics.extend(host.luau_project_diagnostics(&analysis, &workspace))
            }
            Err(tua_core::analysis::luau_spike::LuauError::DomainRejected(errors)) => {
                diagnostics.extend(errors)
            }
            Err(error) => return Err(CliError::usage(error.to_string())),
        }
    }
    if diagnostics.iter().any(|diagnostic| {
        diagnostic.severity == DiagnosticSeverity::Error
            || deny_warnings && diagnostic.severity == DiagnosticSeverity::Warning
    }) {
        return Err(CliError::from_diagnostics(
            "standalone Luau check failed",
            sorted_diagnostics(diagnostics),
        ));
    }
    if diagnostics.is_empty() {
        Ok("checked 1 file(s)".into())
    } else {
        Ok(format!(
            "{}\nchecked 1 file(s)",
            format_diagnostics_for_cli(&sorted_diagnostics(diagnostics))
        ))
    }
}

fn check_configuration(
    workspace: &ProjectWorkspace,
    source_paths: &[PathBuf],
    settings: &LuauSettings,
) -> Result<(EffectiveLuauConfig, Vec<Diagnostic>), CliError> {
    let config_sources = workspace
        .luau_config_sources(source_paths, &BTreeMap::new())
        .map_err(|diagnostic| {
            CliError::from_diagnostics("failed to read Luau configuration", vec![diagnostic])
        })?;
    let effective = effective_luau_config(workspace, &config_sources, source_paths, settings)
        .map_err(|error| CliError::usage(error.to_string()))?;
    let diagnostics = effective
        .diagnostics
        .iter()
        .map(|diagnostic| {
            let span = diagnostic.span.and_then(|span| {
                config_sources
                    .get(&diagnostic.path)
                    .and_then(|source| span.to_source_span(source))
            });
            let error = Diagnostic::error(&diagnostic.path, 1, 1, &diagnostic.message)
                .with_code(tua_core::DiagnosticCode::CONFIG_PARSE);
            if let Some(span) = span {
                error.with_range(
                    span.start.line,
                    span.start.column,
                    span.end.line,
                    span.end.column,
                )
            } else {
                error
            }
        })
        .collect();
    Ok((effective, diagnostics))
}

pub(crate) fn run_luau_check(
    cwd: &Path,
    loaded: LoadedConfig,
    deny_warnings: bool,
    lint: bool,
    strict_lint: bool,
    love: Option<&Path>,
) -> Result<String, CliError> {
    // The explicitly invoked CLI check owns configured asset generation,
    // as legacy check does. Lint, retained analyzer/LSP/API queries never
    // enter this generation path or execute project importers.
    let pipeline_outcome = if lint {
        Default::default()
    } else {
        crate::asset_pipeline::run_asset_pipelines(cwd, &loaded.config)
    };
    if pipeline_outcome
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == DiagnosticSeverity::Error)
    {
        return Err(CliError::from_diagnostics(
            "asset pipeline failed",
            sorted_diagnostics(pipeline_outcome.diagnostics),
        ));
    }
    let workspace = ProjectWorkspace::from_loaded(cwd, loaded);
    let excluded = workspace
        .output_roots()
        .iter()
        .filter(|output| {
            workspace
                .source_roots()
                .iter()
                .any(|source| output.starts_with(source) && *output != source)
        })
        .map(|path| path.as_path())
        .collect::<Vec<_>>();
    let sources = discover_project_files(&workspace, true, &excluded).map_err(|diagnostic| {
        CliError::from_diagnostics("failed to discover Luau project sources", vec![diagnostic])
    })?;
    let output_modules =
        crate::source::authored_output_lua_paths(&workspace).map_err(|diagnostic| {
            CliError::from_diagnostics("failed to admit authored output Lua", vec![diagnostic])
        })?;
    let mut host = AnalysisHost::with_config(workspace.config().clone());
    host.set_source_roots(workspace.source_roots().iter().cloned());
    host.set_output_roots(workspace.analysis_output_roots());
    host.set_authored_output_paths(output_modules.iter().cloned());
    host.set_asset_roots(workspace.asset_roots());
    host.set_module_path_workspaces([workspace.module_path_workspace()]);
    host.set_type_libraries(workspace.type_libraries().iter().cloned());
    let mut entries = BTreeMap::new();
    let mut diagnostics = pipeline_outcome.diagnostics;
    diagnostics.extend(load_type_libraries(&mut host, &workspace));
    // Discovery excludes only recorded unchanged generated outputs, even
    // in-place. Authored or edited Lua and sidecars still collide.
    {
        let plan = workspace
            .plan_luau_outputs(
                sources
                    .iter()
                    .map(|source| source.path.clone())
                    .chain(output_modules.iter().cloned()),
                [],
            )
            .map_err(CliError::usage)?;
        for conflict in plan.conflicts {
            let message = format!(
                "Conflicting Luau output paths: {}; sources: {}",
                conflict
                    .outputs
                    .iter()
                    .map(|path| path.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", "),
                conflict
                    .sources
                    .iter()
                    .map(|path| path.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            if let Some(source) = conflict.sources.first() {
                diagnostics.push(
                    tua_core::Diagnostic::error(source, 1, 1, message)
                        .with_code(tua_core::DiagnosticCode::EMIT_OUTPUT_COLLISION),
                );
            }
        }
    }
    // Output collision is a hard project fact. Do not force the upstream
    // source resolver to select an ambiguous module and lose this actionable
    // diagnostic before checking.
    if diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == DiagnosticSeverity::Error)
    {
        return Err(CliError::from_diagnostics(
            "Luau project output planning failed",
            sorted_diagnostics(diagnostics),
        ));
    }
    for source in &sources {
        let role = workspace.source_classification(&source.path);
        let kind = match role {
            ProjectSourceKind::Typed | ProjectSourceKind::Declaration => AnalysisSourceKind::Tua,
            ProjectSourceKind::Lua => AnalysisSourceKind::Lua,
            ProjectSourceKind::Dialogue => AnalysisSourceKind::Dialogue,
            _ => continue,
        };
        match read_source_file(&source.path) {
            Ok(text) => {
                if role.is_typed() || role == ProjectSourceKind::Dialogue {
                    entries.insert(source.path.clone(), text.clone());
                }
                host.set_file_with_kind(&source.path, text, kind);
            }
            Err(diagnostic) => diagnostics.push(diagnostic),
        }
    }
    for path in output_modules {
        match read_source_file(&path) {
            Ok(source) => {
                host.set_file_with_kind(&path, source, AnalysisSourceKind::Lua);
            }
            Err(diagnostic) => diagnostics.push(diagnostic),
        };
    }
    if workspace.target().love_version.is_some() {
        host.refresh_asset_index_from_disk();
    }
    let source_paths = host.file_paths();
    let definitions = generate_project_definitions(workspace.config()).map_err(CliError::usage)?;
    let mut settings = project_luau_settings(workspace.config());
    if lint {
        // Keep expensive/opt-in unused and style rules separate in ordinary
        // checks; lint explicitly asks Luau for its warning catalog. Strict
        // lint also enables optional symbol checks.
        let optional_symbols = (1u64 << 7) | (1u64 << 8) | (1u64 << 9);
        settings.diagnostic_policy.enabled |= if strict_lint {
            u64::MAX
        } else {
            !optional_symbols
        };
    }
    let (effective, config_diagnostics) =
        check_configuration(&workspace, &source_paths, &settings)?;
    if !config_diagnostics.is_empty() {
        diagnostics.extend(config_diagnostics);
        return Err(CliError::from_diagnostics(
            "Luau project configuration failed",
            sorted_diagnostics(diagnostics),
        ));
    }
    // The Core session is retained across entries: upstream checks each
    // dependency closure only as it becomes needed. This is not a separate
    // per-file engine process or another project-wide solver pass.
    let mut analyses = Vec::new();
    let mut shader_requests: BTreeMap<_, tua_core::shader_validation::ShaderValidationRequest> =
        BTreeMap::new();
    for (entry, source) in &entries {
        let analysis = match host.luau_project_analysis(
            &workspace,
            entry,
            &[],
            &definitions,
            &effective,
            None,
        ) {
            Ok(analysis) => analysis,
            Err(tua_core::analysis::luau_spike::LuauError::DomainRejected(errors)) => {
                diagnostics.extend(errors);
                continue;
            }
            Err(error) => return Err(CliError::usage(error.to_string())),
        };
        diagnostics.extend(host.luau_project_semantic_diagnostics(&analysis, &workspace));
        if !lint {
            for request in analysis
                .shader_catalog
                .validation_requests_for_module(
                    entry,
                    source,
                    &analysis.analysis.shader_loaders,
                    &workspace.config().shaders,
                )
                .map_err(CliError::usage)?
            {
                let key = (
                    request.asset.path.clone(),
                    request.source_origin.map(|pos| (pos.line, pos.column)),
                    request.target,
                );
                if let Some(existing) = shader_requests.get_mut(&key) {
                    existing.asset.references.extend(request.asset.references);
                } else {
                    shader_requests.insert(key, request);
                }
            }
        }
        if workspace.source_classification(entry) == ProjectSourceKind::Dialogue
            && analysis.analysis.status == tua_core::analysis::luau_spike::LuauStatus::Checked
        {
            if let Err(errors) = analysis.emit_dialogue_module(entry) {
                diagnostics.extend(errors);
            }
        }
        if workspace.source_classification(entry) == ProjectSourceKind::Typed
            && analysis.analysis.status == tua_core::analysis::luau_spike::LuauStatus::Checked
        {
            analyses.push((entry, source, analysis));
        }
    }
    for (path, source, analysis) in analyses {
        if let Err(errors) =
            tua_core::emit::adopted::emit_luau_project_module(path, source, &workspace, &analysis)
        {
            diagnostics.extend(errors);
        }
    }
    let mut note = String::new();
    if !lint {
        use tua_core::shader_validation::{
            check_request_limits, validation_diagnostics, ShaderValidator,
        };
        let requests = shader_requests.into_values().collect::<Vec<_>>();
        check_request_limits(&requests).map_err(CliError::usage)?;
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
                )));
            }
        }
    }
    let mut diagnostics = sorted_diagnostics(diagnostics);
    diagnostics.dedup();
    if lint {
        diagnostics.retain(|item| {
            item.code.is_none_or(|code| {
                matches!(
                    code.category(),
                    tua_core::DiagnosticCategory::Syntax
                        | tua_core::DiagnosticCategory::Lint
                        | tua_core::DiagnosticCategory::LoweringEmission
                        | tua_core::DiagnosticCategory::ProjectConfig
                )
            })
        });
    }
    let verb = if lint { "linted" } else { "checked" };
    if diagnostics.iter().any(|diagnostic| {
        diagnostic.severity == DiagnosticSeverity::Error
            || (deny_warnings || lint) && diagnostic.severity == DiagnosticSeverity::Warning
    }) {
        Err(CliError::from_diagnostics(
            if lint {
                "Luau project lint failed"
            } else {
                "Luau project check failed"
            },
            diagnostics,
        ))
    } else if diagnostics.is_empty() {
        Ok(format!("{note}{verb} {} file(s)", entries.len()))
    } else {
        Ok(format!(
            "{note}{}\n{verb} {} file(s)",
            format_diagnostics_for_cli(&diagnostics),
            entries.len()
        ))
    }
}
