//! Explicit project-mode dispatch to the shared upstream semantic adapter.
//! No legacy parser/type snapshot or project runtime is invoked here.

use std::collections::BTreeMap;
use std::path::Path;

use crate::diagnostics::sorted_diagnostics;
use crate::error::CliError;
use crate::source::{discover_project_files, load_type_libraries, read_source_file};
use tua_core::analysis::luau_definitions::{generate_project_definitions, project_luau_settings};
use tua_core::analysis::luau_project_config::effective_luau_config;
use tua_core::{
    format_diagnostics_for_cli, AnalysisHost, AnalysisSourceKind, DiagnosticSeverity, LoadedConfig,
    ProjectSourceKind, ProjectWorkspace,
};

pub(super) fn run_luau_check(
    cwd: &Path,
    loaded: LoadedConfig,
    deny_warnings: bool,
) -> Result<String, CliError> {
    let workspace = ProjectWorkspace::from_loaded(cwd, loaded);
    // In this static operation, already-generated sources are inputs. Do not
    // execute user-defined asset importers from an analyzer query.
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
    let mut host = AnalysisHost::with_config(workspace.config().clone());
    host.set_source_roots(workspace.source_roots().iter().cloned());
    host.set_output_roots(workspace.output_roots().iter().cloned());
    host.set_module_path_workspaces([workspace.module_path_workspace()]);
    host.set_type_libraries(workspace.type_libraries().iter().cloned());
    let mut entries = Vec::new();
    let mut diagnostics = load_type_libraries(&mut host, &workspace);
    // In-place builds have an existing ownership/digest policy that must
    // exclude unchanged generated artifacts before collision planning.
    // M3 wires the same core plan after that ownership exclusion.
    let overlaps = workspace.source_roots().iter().any(|source| {
        workspace
            .output_roots()
            .iter()
            .any(|output| source.starts_with(output) || output.starts_with(source))
    });
    if !overlaps {
        let plan = workspace
            .plan_luau_outputs(sources.iter().map(|source| source.path.clone()), [])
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
    for source in &sources {
        let role = workspace.source_classification(&source.path);
        let kind = match role {
            ProjectSourceKind::Typed | ProjectSourceKind::Declaration => AnalysisSourceKind::Tua,
            ProjectSourceKind::Lua => AnalysisSourceKind::Lua,
            // Dialogue and asset checks have their own domain tooling; they
            // are not Luau source text.
            _ => continue,
        };
        match read_source_file(&source.path) {
            Ok(text) => {
                host.set_file_with_kind(&source.path, text, kind);
                if role.is_typed() {
                    entries.push(source.path.clone());
                }
            }
            Err(diagnostic) => diagnostics.push(diagnostic),
        }
    }
    let source_paths = host.file_paths();
    let definitions = generate_project_definitions(workspace.config()).map_err(CliError::usage)?;
    let settings = project_luau_settings(workspace.config());
    let config_sources = workspace
        .luau_config_sources(&source_paths, &BTreeMap::new())
        .map_err(|diagnostic| {
            CliError::from_diagnostics("failed to read Luau configuration", vec![diagnostic])
        })?;
    let effective = effective_luau_config(&workspace, &config_sources, &source_paths, &settings)
        .map_err(|error| CliError::usage(error.to_string()))?;
    for diagnostic in &effective.diagnostics {
        let span = diagnostic.span.and_then(|span| {
            config_sources
                .get(&diagnostic.path)
                .and_then(|source| span.to_source_span(source))
        });
        let mut error = tua_core::Diagnostic::error(&diagnostic.path, 1, 1, &diagnostic.message)
            .with_code(tua_core::DiagnosticCode::CONFIG_PARSE);
        if let Some(span) = span {
            error = error.with_range(
                span.start.line,
                span.start.column,
                span.end.line,
                span.end.column,
            );
        }
        diagnostics.push(error);
    }
    if !effective.diagnostics.is_empty() {
        return Err(CliError::from_diagnostics(
            "Luau project configuration failed",
            sorted_diagnostics(diagnostics),
        ));
    }
    // The Core session is retained across entries: upstream checks each
    // dependency closure only as it becomes needed. This is not a separate
    // per-file engine process or another project-wide solver pass.
    for entry in &entries {
        let analysis = host
            .luau_project_analysis(&workspace, entry, &[], &definitions, &effective, None)
            .map_err(|error| CliError::usage(error.to_string()))?;
        diagnostics.extend(host.luau_project_diagnostics(&analysis, &workspace));
    }
    let mut diagnostics = sorted_diagnostics(diagnostics);
    diagnostics.dedup();
    if diagnostics.iter().any(|diagnostic| {
        diagnostic.severity == DiagnosticSeverity::Error
            || deny_warnings && diagnostic.severity == DiagnosticSeverity::Warning
    }) {
        Err(CliError::from_diagnostics(
            "Luau project check failed",
            diagnostics,
        ))
    } else if diagnostics.is_empty() {
        Ok(format!("checked {} file(s)", entries.len()))
    } else {
        Ok(format!(
            "{}\nchecked {} file(s)",
            format_diagnostics_for_cli(&diagnostics),
            entries.len()
        ))
    }
}
