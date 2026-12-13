//! Adopted project semantic and emission preparation. Retains the same host
//! across all entries and prepares every target artifact before any write.
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use tua_core::analysis::luau_definitions::{generate_project_definitions, project_luau_settings};
use tua_core::analysis::luau_project_config::effective_luau_config;
use tua_core::analysis::luau_spike::{LuauEditorOperation, LuauQuery};
use tua_core::emit::adopted::emit_luau_project_module;
use tua_core::emit::luau::LuauEmission;
use tua_core::{
    AnalysisHost, AnalysisSourceKind, Diagnostic, DiagnosticCode, ProjectSourceKind,
    ProjectWorkspace,
};

use super::SourceUnit;
use crate::source::load_type_libraries_with_paths;

#[derive(Default)]
pub(super) struct Prepared {
    pub emissions: BTreeMap<PathBuf, LuauEmission>,
    pub dialogue_emissions: BTreeMap<PathBuf, tua_core::emit::LuaEmission>,
    pub runtime_require_paths: BTreeSet<PathBuf>,
    pub shader_dependencies: BTreeSet<super::ShaderDependency>,
}

pub(super) fn prepare(
    workspace: &ProjectWorkspace,
    units: &[SourceUnit],
    output_modules: &[PathBuf],
    diagnostics: &mut Vec<Diagnostic>,
    existing_host: Option<&mut AnalysisHost>,
) -> Prepared {
    let mut result = Prepared::default();
    let mut fresh;
    let capture_assets = existing_host.is_none();
    let host = if let Some(host) = existing_host {
        host
    } else {
        fresh = AnalysisHost::with_config(workspace.config().clone());
        &mut fresh
    };
    host.set_source_roots(workspace.source_roots().iter().cloned());
    host.set_output_roots(workspace.analysis_output_roots());
    host.set_asset_roots(workspace.asset_roots());
    host.set_module_path_workspaces([workspace.module_path_workspace()]);
    host.set_authored_output_paths(output_modules.iter().cloned());
    let (library_diagnostics, mut admitted) = load_type_libraries_with_paths(host, workspace);
    diagnostics.extend(library_diagnostics);

    for path in output_modules {
        match crate::source::read_source_file(path) {
            Ok(source) => {
                admitted.insert(path.clone());
                host.set_file_with_kind(&path, source, AnalysisSourceKind::Lua);
            }
            Err(diagnostic) => diagnostics.push(diagnostic),
        }
    }
    let mut entries = Vec::new();
    for unit in units {
        match unit {
            SourceUnit::Compiled {
                source_path,
                source,
                ..
            } if workspace.source_classification(source_path).is_typed()
                || workspace.source_classification(source_path) == ProjectSourceKind::Dialogue =>
            {
                admitted.insert(source_path.clone());
                let kind = if workspace.source_classification(source_path)
                    == ProjectSourceKind::Dialogue
                {
                    AnalysisSourceKind::Dialogue
                } else {
                    AnalysisSourceKind::Tua
                };
                host.set_file_with_kind(source_path, source.clone(), kind);
                entries.push((source_path, source.as_str()));
            }
            SourceUnit::Asset {
                source_path,
                lua_source: Some(source),
                ..
            } => {
                admitted.insert(source_path.clone());
                host.set_file_with_kind(source_path, source.clone(), AnalysisSourceKind::Lua);
            }
            _ => {}
        }
    }
    for path in host.file_paths() {
        if !admitted.contains(&path) {
            host.remove_file(path);
        }
    }
    if entries.is_empty() {
        let syntax = host.stock_lua_syntax_diagnostics(workspace);
        if !syntax.is_empty() {
            diagnostics.extend(syntax);
            return result;
        }
    }
    if capture_assets && workspace.target().love_version.is_some() {
        host.refresh_asset_index_from_disk();
    }
    match host.stock_lua_shader_file_references(workspace) {
        Ok(files) => {
            for (shader, references) in files {
                if !shader.starts_with(workspace.primary_source_root()) {
                    continue;
                }
                let Some(shader) = workspace.mirrored_output_path_for_source(&shader) else {
                    continue;
                };
                for reference in references {
                    let module = workspace
                        .mirrored_output_path_for_source(&reference.path)
                        .unwrap_or(reference.path);
                    if let Some(dependency) = shader_dependency(workspace, &shader, &module) {
                        result.shader_dependencies.insert(dependency);
                    }
                }
            }
        }
        Err(error) => diagnostics.push(config_error(workspace, error)),
    }
    let definitions = match generate_project_definitions(workspace.config()) {
        Ok(definitions) => definitions,
        Err(error) => {
            diagnostics.push(config_error(workspace, error));
            return result;
        }
    };
    let settings = project_luau_settings(workspace.config());
    let paths = host.file_paths();
    let config_sources = match workspace.luau_config_sources(&paths, &BTreeMap::new()) {
        Ok(sources) => sources,
        Err(error) => {
            diagnostics.push(error);
            return result;
        }
    };
    let effective = match effective_luau_config(workspace, &config_sources, &paths, &settings) {
        Ok(config) => config,
        Err(error) => {
            diagnostics.push(config_error(workspace, error.to_string()));
            return result;
        }
    };
    for issue in &effective.diagnostics {
        let mut error = Diagnostic::error(&issue.path, 1, 1, &issue.message)
            .with_code(DiagnosticCode::CONFIG_PARSE);
        if let Some(span) = issue.span.and_then(|span| {
            config_sources
                .get(&issue.path)
                .and_then(|source| span.to_source_span(source))
        }) {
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
        return result;
    }
    if entries.is_empty() && workspace.config().i18n.enabled {
        match host.luau_localization_catalog(workspace) {
            Ok(Some(catalog)) => diagnostics.extend(
                workspace
                    .config()
                    .diagnostics
                    .apply_severity_policy(catalog.diagnostics()),
            ),
            Ok(None) => {}
            Err(error) => diagnostics.push(config_error(workspace, error.to_string())),
        }
    }
    let models = workspace
        .config()
        .asset_pipelines
        .iter()
        .filter(|pipeline| pipeline.builtin.as_deref() == Some("scene3d-model"))
        .map(|pipeline| workspace.root().join(&pipeline.output).join("model.lua"))
        .collect::<BTreeSet<_>>();
    if !models.is_empty() {
        result
            .runtime_require_paths
            .extend(host.stock_lua_required_targets(workspace, &models));
    }
    let mut checked = Vec::new();
    let annotation_queries = [LuauQuery {
        id: "emission-annotations".into(),
        position: tua_core::SourcePosition { line: 1, column: 1 },
        complete: false,
        operation: Some(LuauEditorOperation::EmissionAnnotations),
        options: None,
    }];
    for (path, source) in entries {
        let queries = if workspace.config().emit.annotation_mode
            == tua_core::AnnotationMode::Luacats
            && workspace.source_classification(path) == ProjectSourceKind::Typed
        {
            annotation_queries.as_slice()
        } else {
            &[]
        };
        let analysis = match host.luau_project_analysis(
            workspace,
            path,
            queries,
            &definitions,
            &effective,
            None,
        ) {
            Ok(analysis) => analysis,
            Err(tua_core::analysis::luau_spike::LuauError::DomainRejected(errors)) => {
                diagnostics.extend(errors);
                continue;
            }
            Err(error) => {
                diagnostics.push(config_error(workspace, error.to_string()));
                continue;
            }
        };
        diagnostics.extend(host.luau_project_semantic_diagnostics(&analysis, workspace));
        for file in analysis
            .shader_catalog
            .referenced_shader_files(&analysis.analysis.shader_loaders)
        {
            if !file.starts_with(workspace.primary_source_root()) {
                continue;
            }
            let shader = super::output_path_for_asset(workspace, &file);
            for output in super::output_paths_for_tua_source(workspace, path) {
                if let Some(dependency) = shader_dependency(workspace, &shader, &output) {
                    result.shader_dependencies.insert(dependency);
                }
            }
        }
        result.runtime_require_paths.extend(
            analysis
                .requires
                .iter()
                .filter(|require| !require.type_only)
                .filter_map(|require| require.module.runtime_path.clone()),
        );
        if workspace.source_classification(path) == ProjectSourceKind::Dialogue
            && analysis.analysis.status == tua_core::analysis::luau_spike::LuauStatus::Checked
        {
            match analysis.emit_dialogue_module(path) {
                Ok(emission) => {
                    result.dialogue_emissions.insert(path.clone(), emission);
                }
                Err(errors) => diagnostics.extend(errors),
            }
        }
        if workspace.source_classification(path) == ProjectSourceKind::Typed
            && analysis.analysis.status == tua_core::analysis::luau_spike::LuauStatus::Checked
        {
            checked.push((path, source, analysis));
        }
    }

    for (path, source, analysis) in checked {
        match emit_luau_project_module(path, source, workspace, &analysis) {
            Ok(emission) => {
                result.emissions.insert(path.clone(), emission);
            }
            Err(errors) => diagnostics.extend(errors),
        }
    }
    result
}

fn shader_dependency(
    workspace: &ProjectWorkspace,
    shader: &std::path::Path,
    module: &std::path::Path,
) -> Option<super::ShaderDependency> {
    let out = workspace.primary_output_root();
    Some(super::ShaderDependency {
        shader: shader
            .strip_prefix(out)
            .ok()?
            .to_string_lossy()
            .replace('\\', "/"),
        module: module
            .strip_prefix(out)
            .ok()?
            .to_string_lossy()
            .replace('\\', "/"),
    })
}

fn config_error(workspace: &ProjectWorkspace, message: String) -> Diagnostic {
    Diagnostic::error(workspace.config_path(), 1, 1, message)
        .with_code(DiagnosticCode::CONFIG_PARSE)
}
