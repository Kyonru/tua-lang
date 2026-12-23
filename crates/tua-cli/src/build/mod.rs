use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::asset_pipeline::AssetPipelineOutcome;
use crate::diagnostics::sorted_diagnostics;
use crate::error::CliError;
use crate::source::{io_diagnostic, paths_same_location, read_source_file, SourceFile, SourceKind};
use crate::source_map::{debugger_source_map_path_for, source_map_path_for, write_source_map};
use tua_core::path_security::reject_symlink_path;
use tua_core::{
    bundled_runtime_requirements, format_diagnostics_for_cli, AnalysisHost, BundledRuntime,
    Diagnostic, DiagnosticCode, DiagnosticSeverity, LoadedConfig, ProjectWorkspace,
    BUNDLED_RUNTIMES,
};

#[derive(Debug, Default)]
pub(crate) struct BuildOutcome {
    pub(crate) emitted: usize,
    pub(crate) removed: usize,
    pub(crate) diagnostics: Vec<Diagnostic>,
    pub(crate) shader_dependencies: Vec<ShaderDependency>,
    pub(crate) package_exclusions: BTreeSet<PathBuf>,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct ShaderDependency {
    pub(crate) shader: String,
    pub(crate) module: String,
}

mod cache;
mod luau;
pub(crate) mod ownership;
mod watch;

pub(crate) use watch::WatchBuildSession;

enum SourceUnit {
    Compiled {
        source_path: PathBuf,
        source: String,
    },
    Asset {
        source_path: PathBuf,
        output_path: PathBuf,
        lua_source: Option<String>,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct OutputGuard {
    root: PathBuf,
    cleanup_root: Option<PathBuf>,
}

impl OutputGuard {
    pub(crate) fn new(workspace: &ProjectWorkspace) -> Result<Self, Diagnostic> {
        let mut guard = Self::for_root(workspace.root());
        let output = workspace.primary_output_root();
        if !workspace
            .source_roots()
            .iter()
            .any(|source| output.starts_with(source) || source.starts_with(output))
        {
            guard.cleanup_root = Some(output.to_path_buf());
        }
        guard.check(workspace.primary_output_root())?;
        Ok(guard)
    }

    pub(crate) fn for_root(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            cleanup_root: None,
        }
    }

    pub(crate) fn check(&self, path: &Path) -> Result<(), Diagnostic> {
        reject_symlink_path(&self.root, path).map_err(|message| {
            Diagnostic::error(path, 1, 1, message).with_code(DiagnosticCode::EMIT_IO)
        })
    }
}

pub(crate) fn run_build(
    cwd: impl AsRef<Path>,
    loaded: LoadedConfig,
    emit_on_error: bool,
) -> Result<String, CliError> {
    run_build_with_cache(cwd, loaded, emit_on_error, true, false)
}

pub(crate) fn run_build_with_cache(
    cwd: impl AsRef<Path>,
    loaded: LoadedConfig,
    emit_on_error: bool,
    use_cache: bool,
    report: bool,
) -> Result<String, CliError> {
    let trace = BuildReport::new(report);
    if report {
        trace.note(&format!(
            "compiler: {}",
            serde_json::to_string(&crate::build_info()).expect("serializable build info")
        ));
    }
    let cwd = cwd.as_ref();
    let workspace = ProjectWorkspace::from_loaded(cwd, loaded.clone());
    OutputGuard::new(&workspace).map_err(|diagnostic| {
        CliError::from_diagnostics("unsafe build output path", vec![diagnostic])
    })?;
    // Importers retain their existing content cache and always run before the
    // build snapshot, so changed/generated inputs cannot be hidden by a hit.
    let phase = std::time::Instant::now();
    let pipeline = run_build_pipelines(&workspace, false, &[])?;
    trace.phase("asset pipelines", phase);
    let phase = std::time::Instant::now();
    let cache = (use_cache && !emit_on_error && !has_errors(&pipeline.diagnostics))
        .then(|| cache::BuildCache::prepare(&workspace, &pipeline.diagnostics));
    let cache = match cache {
        Some(Ok(cache)) => Some(cache),
        Some(Err(error)) => {
            trace.note(&format!("cache unavailable: {error}"));
            None
        }
        None => {
            trace.note("cache bypassed: disabled, emit-on-error or pipeline errors");
            None
        }
    };
    if let Some(cache) = &cache {
        match cache.hit() {
            Ok(message) => {
                trace.note("cache hit");
                trace.phase("cache probe", phase);
                return Ok(message);
            }
            Err(reason) => trace.note(&format!("cache miss: {reason}")),
        }
    }
    trace.phase("cache probe", phase);
    let phase = std::time::Instant::now();
    let build = || {
        build_project_after_pipelines(
            cwd,
            loaded,
            emit_on_error,
            &[],
            false,
            pipeline.diagnostics,
            None,
        )
    };
    let (outcome, reads, writes) = if cache.is_some() {
        let ((result, reads), writes) = crate::atomic_fs::with_write_digests(|| {
            tua_core::input_limits::with_input_reads(build)
        });
        (result?, reads, writes)
    } else {
        (build()?, Default::default(), Default::default())
    };
    trace.phase("discovery, analysis and emission", phase);
    if has_errors(&outcome.diagnostics) {
        Err(CliError::from_diagnostics(
            "project build failed",
            sorted_diagnostics(outcome.diagnostics),
        ))
    } else {
        if let Some(cache) = cache {
            let diagnostics =
                format_diagnostics_for_cli(&sorted_diagnostics(outcome.diagnostics.clone()));
            let diagnostics = if diagnostics.is_empty() {
                diagnostics
            } else {
                format!("{diagnostics}\n")
            };
            let phase = std::time::Instant::now();
            trace.note(&format!(
                "cache {}",
                cache.save(outcome.emitted, diagnostics, reads, writes)
            ));
            trace.phase("cache publication", phase);
        }
        Ok(format_success(
            "built",
            outcome.emitted,
            outcome.diagnostics,
        ))
    }
}

pub(crate) fn build_project_excluding(
    cwd: &Path,
    loaded: LoadedConfig,
    emit_on_error: bool,
    additional_excluded_outputs: &[&Path],
    include_tests: bool,
    authored_workspace: Option<&ProjectWorkspace>,
) -> Result<BuildOutcome, CliError> {
    let workspace = ProjectWorkspace::from_loaded(cwd, loaded.clone());
    OutputGuard::new(&workspace).map_err(|diagnostic| {
        CliError::from_diagnostics("unsafe build output path", vec![diagnostic])
    })?;
    let pipeline = run_build_pipelines(
        authored_workspace.unwrap_or(&workspace),
        include_tests,
        additional_excluded_outputs,
    )?;
    if has_errors(&pipeline.diagnostics) {
        return Ok(BuildOutcome {
            diagnostics: pipeline.diagnostics,
            ..BuildOutcome::default()
        });
    }
    if let Some(authored) = authored_workspace {
        // Tests emit to an isolated root, but authored input identity belongs
        // to the original project. In-place compiler outputs must not become
        // source files simply because the test invocation has a new out dir.
        let sources = crate::source::discover_project_files(
            authored,
            include_tests,
            additional_excluded_outputs,
        )
        .map_err(|error| {
            CliError::from_diagnostics("failed to discover test sources", vec![error])
        })?;
        return Ok(build_project_files(
            cwd,
            loaded.clone(),
            sources,
            emit_on_error,
            pipeline.diagnostics,
            None,
        ));
    }
    build_project_after_pipelines(
        cwd,
        loaded,
        emit_on_error,
        additional_excluded_outputs,
        include_tests,
        pipeline.diagnostics,
        None,
    )
}

fn build_input_exclusions<'a>(
    workspace: &'a ProjectWorkspace,
    additional: &[&'a Path],
) -> Vec<&'a Path> {
    let mut excluded = additional.to_vec();
    let out = workspace.primary_output_root();
    if !paths_same_location(workspace.primary_source_root(), out) {
        excluded.push(out);
    }
    excluded
}

fn run_build_pipelines(
    workspace: &ProjectWorkspace,
    include_tests: bool,
    additional_excluded_outputs: &[&Path],
) -> Result<AssetPipelineOutcome, CliError> {
    if workspace.config().language != tua_core::ProjectLanguage::Luau {
        let excluded = build_input_exclusions(workspace, additional_excluded_outputs);
        let sources = crate::source::discover_project_files_before_generation(
            workspace,
            include_tests,
            &excluded,
        )
        .map_err(|diagnostic| {
            CliError::from_diagnostics("failed to discover source files", vec![diagnostic])
        })?;
        if let Some(diagnostic) = sources
            .iter()
            .find_map(|source| workspace.luau_adoption_diagnostic(&source.path))
        {
            return Err(CliError::from_diagnostics(
                "typed sources require Luau adoption",
                vec![diagnostic],
            ));
        }
    }
    Ok(crate::asset_pipeline::run_admitted_asset_pipelines(
        workspace,
    ))
}

#[allow(clippy::too_many_arguments)] // Distinct input roots and emission settings.
fn build_project_after_pipelines(
    cwd: &Path,
    loaded: LoadedConfig,
    emit_on_error: bool,
    additional_excluded_outputs: &[&Path],
    include_tests: bool,
    pipeline_diagnostics: Vec<Diagnostic>,
    native_host: Option<&mut AnalysisHost>,
) -> Result<BuildOutcome, CliError> {
    if has_errors(&pipeline_diagnostics) {
        return Ok(BuildOutcome {
            diagnostics: pipeline_diagnostics,
            ..BuildOutcome::default()
        });
    }
    let workspace = ProjectWorkspace::from_loaded(cwd, loaded.clone());
    OutputGuard::new(&workspace).map_err(|diagnostic| {
        CliError::from_diagnostics("unsafe build output path", vec![diagnostic])
    })?;
    let excluded = build_input_exclusions(&workspace, additional_excluded_outputs);
    let source_files = crate::source::discover_project_files(&workspace, include_tests, &excluded)
        .map_err(|error| {
            CliError::from_diagnostics("failed to discover source files", vec![error])
        })?;

    Ok(build_project_files(
        cwd,
        loaded,
        source_files,
        emit_on_error,
        pipeline_diagnostics,
        native_host,
    ))
}

#[allow(clippy::too_many_arguments)] // Explicit output ownership and build options.
fn build_project_files(
    cwd: &Path,
    loaded: LoadedConfig,
    source_files: Vec<SourceFile>,
    emit_on_error: bool,
    initial_diagnostics: Vec<Diagnostic>,
    native_host: Option<&mut AnalysisHost>,
) -> BuildOutcome {
    let workspace = ProjectWorkspace::from_loaded(cwd, loaded);
    let output_guard = match OutputGuard::new(&workspace) {
        Ok(guard) => guard,
        Err(diagnostic) => {
            return BuildOutcome {
                emitted: 0,
                diagnostics: vec![diagnostic],
                ..BuildOutcome::default()
            };
        }
    };
    let source_dir = workspace.primary_source_root().to_path_buf();
    let out_dir = workspace.primary_output_root().to_path_buf();
    let in_place = paths_same_location(&source_dir, &out_dir);
    let mut diagnostics = initial_diagnostics;
    let authored_output_modules = {
        diagnostics.extend(
            source_files
                .iter()
                .filter_map(|source| workspace.luau_adoption_diagnostic(&source.path))
                .take(1),
        );
        if has_errors(&diagnostics) {
            return BuildOutcome {
                diagnostics,
                ..BuildOutcome::default()
            };
        }
        let modules = match crate::source::authored_output_lua_paths(&workspace) {
            Ok(modules) => modules,
            Err(diagnostic) => {
                diagnostics.push(diagnostic);
                return BuildOutcome {
                    diagnostics,
                    ..BuildOutcome::default()
                };
            }
        };
        let paths = source_files
            .iter()
            .map(|source| source.path.clone())
            .chain(modules.iter().cloned());
        preflight_luau_outputs(&workspace, &output_guard, paths, [], &mut diagnostics);
        if has_errors(&diagnostics) {
            return BuildOutcome {
                diagnostics,
                ..BuildOutcome::default()
            };
        }
        modules
    };
    let mut units = Vec::new();
    if workspace.config().i18n.enabled {
        for catalog in &workspace.config().i18n.catalogs {
            let path = source_dir.join(&catalog.path);
            if !path.is_file() {
                diagnostics.push(
                    Diagnostic::error(
                        &path,
                        1,
                        1,
                        format!("i18n catalog for `{}` does not exist", catalog.locale),
                    )
                    .with_code(DiagnosticCode::CONFIG_IO),
                );
            } else if let Err(message) = reject_symlink_path(workspace.root(), &path) {
                diagnostics.push(
                    Diagnostic::error(&path, 1, 1, message).with_code(DiagnosticCode::CONFIG_IO),
                );
            }
        }
    }

    for source_file in source_files {
        let source_path = source_file.path;
        if workspace.source_classification(&source_path)
            == tua_core::ProjectSourceKind::Configuration
        {
            continue;
        }
        let output_path = output_path_for_asset(&workspace, &source_path);

        if source_file.kind == SourceKind::Asset {
            if is_pipeline_development_output(cwd, workspace.config(), &source_path) {
                continue;
            }
            let lua_source = (source_path
                .extension()
                .and_then(|extension| extension.to_str())
                == Some("lua"))
            .then(|| read_source_file(&source_path))
            .transpose()
            .unwrap_or_else(|diagnostic| {
                diagnostics.push(diagnostic);
                None
            });
            units.push(SourceUnit::Asset {
                source_path,
                output_path,
                lua_source,
            });
            continue;
        }

        let source = match read_source_file(&source_path) {
            Ok(source) => source,
            Err(diagnostic) => {
                diagnostics.push(diagnostic);
                continue;
            }
        };

        units.push(SourceUnit::Compiled {
            source_path,
            source,
        });
    }

    let mut native = luau::prepare(
        &workspace,
        &units,
        &authored_output_modules,
        &mut diagnostics,
        native_host,
    );
    if diagnostics.iter().any(|diagnostic| {
        diagnostic.severity == DiagnosticSeverity::Error
            && diagnostic.code != Some(DiagnosticCode::TYPE_UPSTREAM_LUAU)
    }) {
        return BuildOutcome {
            diagnostics,
            ..BuildOutcome::default()
        };
    }

    if has_errors(&diagnostics) && !emit_on_error {
        return BuildOutcome {
            emitted: 0,
            diagnostics,
            ..BuildOutcome::default()
        };
    }

    let resource_manager_used = {
        let mut required = BTreeSet::new();
        for emission in native.emissions.values() {
            collect_required_bundled_runtimes(&emission.lua.code, &mut required);
        }
        for emission in native.dialogue_emissions.values() {
            collect_required_bundled_runtimes(&emission.code, &mut required);
        }
        let mut paths = authored_output_modules.clone();
        for unit in &units {
            match unit {
                SourceUnit::Compiled { source_path, .. } => paths.push(source_path.clone()),
                SourceUnit::Asset {
                    source_path,
                    lua_source,
                    ..
                } => {
                    paths.push(source_path.clone());
                    if let Some(source) = lua_source {
                        collect_required_bundled_runtimes(source, &mut required);
                    }
                }
            }
        }
        let authored_outputs = workspace
            .plan_luau_outputs(paths.clone(), [])
            .map(|plan| plan.outputs)
            .unwrap_or_default();
        let mut reservations = Vec::new();
        for runtime in BUNDLED_RUNTIMES
            .iter()
            .filter(|runtime| required.contains(runtime.module))
        {
            let output = out_dir.join(runtime.file_name);
            // A project-provided exact runtime path is an intentional
            // existing helper replacement; case/spelling collisions are not.
            if !authored_outputs.iter().any(|entry| entry.output == output) {
                reservations.push(tua_core::PlannedLuauOutput {
                    source: workspace
                        .root()
                        .join("@bundled-runtime")
                        .join(runtime.file_name),
                    output,
                });
            }
        }
        if workspace.config().i18n.enabled && required.contains("tuai18n") {
            // Unlike a replaceable runtime, configured catalog routing is
            // owned by the project config. Preflight the generated file
            // before writing any outputs, including an authored collision.
            reservations.push(tua_core::PlannedLuauOutput {
                source: workspace
                    .root()
                    .join("@bundled-runtime")
                    .join("tuai18n_config.lua"),
                output: out_dir.join("tuai18n_config.lua"),
            });
        }
        preflight_luau_outputs(
            &workspace,
            &output_guard,
            paths,
            reservations,
            &mut diagnostics,
        );
        if diagnostics.iter().any(|diagnostic| {
            diagnostic.severity == DiagnosticSeverity::Error
                && diagnostic.code != Some(DiagnosticCode::TYPE_UPSTREAM_LUAU)
        }) {
            return BuildOutcome {
                diagnostics,
                ..BuildOutcome::default()
            };
        }
        required.contains("tuaassets")
    };

    let mut emitted = 0usize;
    let mut owned_outputs = BTreeSet::new();
    let mut preserved_authored_outputs = BTreeSet::new();
    let mut required_bundled_runtimes = BTreeSet::new();

    // Native module resolution supplies the actual runtime identities.
    let unused_models: BTreeSet<_> = workspace
        .config()
        .asset_pipelines
        .iter()
        .filter(|pipeline| pipeline.builtin.as_deref() == Some("scene3d-model"))
        .map(|pipeline| workspace.root().join(&pipeline.output))
        .filter(|root| {
            !native
                .runtime_require_paths
                .contains(&root.join("model.lua"))
        })
        .collect();
    let mut package_exclusions = BTreeSet::new();
    let in_place_models = in_place && has_model_pipelines(workspace.config());
    for unit in units {
        match unit {
            SourceUnit::Compiled {
                source_path,
                source,
            } => {
                if workspace.source_classification(&source_path)
                    == tua_core::ProjectSourceKind::Typed
                {
                    let Some(emission) = native.emissions.remove(&source_path) else {
                        continue;
                    };
                    collect_required_bundled_runtimes(
                        &emission.lua.code,
                        &mut required_bundled_runtimes,
                    );
                    for output_path in output_paths_for_tua_source(&workspace, &source_path) {
                        match write_output(&output_guard, &output_path, emission.lua.code.clone()) {
                            Ok(()) => {
                                emitted += 1;
                                owned_outputs.insert(output_path.clone());
                                if workspace.config().emit_maps {
                                    if let Err(error) = crate::source_map::write_luau_source_map(
                                        output_guard.root(),
                                        cwd,
                                        &source_path,
                                        &output_path,
                                        &emission,
                                    ) {
                                        diagnostics.push(error);
                                    } else {
                                        owned_outputs.insert(source_map_path_for(&output_path));
                                        owned_outputs
                                            .insert(debugger_source_map_path_for(&output_path));
                                    }
                                }
                            }
                            Err(error) => diagnostics.push(error),
                        }
                    }
                    continue;
                }
                // Declarations do not emit, and their Lua neighbors remain
                // protected by the common ownership inventory.
                let Some(emission) = native.dialogue_emissions.remove(&source_path) else {
                    continue;
                };
                let output = emission.code;
                collect_required_bundled_runtimes(&output, &mut required_bundled_runtimes);

                for output_path in output_paths_for_tua_source(&workspace, &source_path) {
                    match write_output(&output_guard, &output_path, output.clone()) {
                        Ok(()) => {
                            emitted += 1;
                            owned_outputs.insert(output_path.clone());

                            if workspace.config().emit_maps {
                                if let Err(diagnostic) = write_source_map(
                                    output_guard.root(),
                                    cwd,
                                    &source_path,
                                    &output_path,
                                    &emission.provenance,
                                    &source,
                                    &output,
                                ) {
                                    diagnostics.push(diagnostic);
                                } else {
                                    owned_outputs.insert(source_map_path_for(&output_path));
                                    owned_outputs
                                        .insert(debugger_source_map_path_for(&output_path));
                                }
                            }
                        }
                        Err(diagnostic) => diagnostics.push(diagnostic),
                    }
                }
            }
            SourceUnit::Asset {
                source_path,
                output_path,
                lua_source,
            } => {
                // Generated model descriptors may remain unused even when
                // their textures are reachable through a resource directory.
                if unused_model_asset(&unused_models, &source_path)
                    && !(resource_manager_used
                        && matches!(
                            source_path.extension().and_then(|ext| ext.to_str()),
                            Some("png" | "jpg")
                        ))
                {
                    if in_place {
                        package_exclusions.insert(source_path);
                    }
                    continue;
                }
                if let Some(source) = lua_source {
                    // In-place builds retain earlier compiler outputs alongside authored files.
                    // A shipped helper cannot make itself a root for the next package.
                    if in_place_models
                        && BUNDLED_RUNTIMES.iter().any(|runtime| {
                            runtime.module.starts_with("tuascene3d")
                                && source_path == out_dir.join(runtime.file_name)
                                && source == (runtime.source)()
                        })
                    {
                        package_exclusions.insert(source_path);
                        continue;
                    }
                    collect_required_bundled_runtimes(&source, &mut required_bundled_runtimes);
                }
                if in_place {
                    // Include existing runtime inputs in the package inventory.
                    // Only owned outputs are eligible for stale deletion.
                    owned_outputs.insert(output_path.clone());
                    preserved_authored_outputs.insert(output_path);
                    continue;
                }
                match copy_output(&output_guard, &source_path, &output_path) {
                    Ok(()) => {
                        emitted += 1;
                        owned_outputs.insert(output_path);
                    }
                    Err(diagnostic) => diagnostics.push(diagnostic),
                }
            }
        }
    }

    if !workspace.config().i18n.enabled {
        required_bundled_runtimes.remove("tuai18n");
    }
    if !required_bundled_runtimes.contains("tuai18n") {
        required_bundled_runtimes.retain(|module| !module.starts_with("smiti18n"));
    }

    if !workspace.config().scene3d.enabled {
        required_bundled_runtimes.remove("tuascene3d_heightfield");
        required_bundled_runtimes.remove("tuascene3d_paint");
        required_bundled_runtimes.remove("tuascene3d_capsule");
        required_bundled_runtimes.remove("tuascene3d_ramp_sweep");
        required_bundled_runtimes.remove("tuascene3d_terrain_sweep");
    }

    retain_scene_extensions(
        &mut required_bundled_runtimes,
        workspace.config().scene3d.enabled,
    );
    for runtime in BUNDLED_RUNTIMES
        .iter()
        .filter(|runtime| required_bundled_runtimes.contains(runtime.module))
    {
        let path = out_dir.join(runtime.file_name);
        if authored_output_modules.binary_search(&path).is_ok() {
            owned_outputs.insert(path.clone());
            preserved_authored_outputs.insert(path);
        }
    }
    let mut runtime_writes = write_required_bundled_runtimes(
        &output_guard,
        &workspace,
        &out_dir,
        &required_bundled_runtimes,
        &owned_outputs,
        &mut emitted,
        &mut diagnostics,
    );

    runtime_writes.preserved.extend(preserved_authored_outputs);

    if required_bundled_runtimes.contains("tuai18n") && workspace.config().i18n.enabled {
        let path = out_dir.join("tuai18n_config.lua");
        match write_output(&output_guard, &path, i18n_config_lua(workspace.config())) {
            Ok(()) => {
                emitted += 1;
                owned_outputs.insert(path);
            }
            Err(diagnostic) => diagnostics.push(diagnostic),
        }
    }

    if emit_on_error && emitted != 0 && has_errors(&diagnostics) {
        // An explicitly requested partial build still owns its writes.
        // Record only those files and leave stale outputs for a clean build.
        owned_outputs.extend(runtime_writes.published);
        let written = owned_outputs
            .difference(&runtime_writes.preserved)
            .map(PathBuf::as_path)
            .collect::<Vec<_>>();
        if let Err(error) = ownership::record_written_outputs(&out_dir, &written) {
            diagnostics.push(io_diagnostic(&out_dir.join(ownership::MANIFEST), error));
        }
    }
    for runtime in BUNDLED_RUNTIMES {
        if required_bundled_runtimes.contains(runtime.module) {
            let path = out_dir.join(runtime.file_name);
            package_exclusions.remove(&path);
            owned_outputs.insert(path);
        }
    }
    let removed = if !has_errors(&diagnostics) {
        match ownership::reconcile(&out_dir, &owned_outputs, &runtime_writes.preserved) {
            Ok(removed) => removed,
            Err(error) => {
                diagnostics.push(error);
                0
            }
        }
    } else {
        0
    };

    let shader_dependencies = native.shader_dependencies.into_iter().collect();
    BuildOutcome {
        emitted,
        removed,
        diagnostics,
        package_exclusions,
        shader_dependencies,
    }
}

fn preflight_luau_outputs(
    workspace: &ProjectWorkspace,
    guard: &OutputGuard,
    sources: impl IntoIterator<Item = PathBuf>,
    reservations: impl IntoIterator<Item = tua_core::PlannedLuauOutput>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let plan = match workspace.plan_luau_outputs(sources, reservations) {
        Ok(plan) => plan,
        Err(error) => {
            diagnostics.push(
                Diagnostic::error(workspace.config_path(), 1, 1, error)
                    .with_code(DiagnosticCode::EMIT_OUTPUT_COLLISION),
            );
            return;
        }
    };
    for conflict in plan.conflicts {
        diagnostics.push(
            Diagnostic::error(
                conflict
                    .sources
                    .first()
                    .map(PathBuf::as_path)
                    .unwrap_or(workspace.config_path()),
                1,
                1,
                format!(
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
                ),
            )
            .with_code(DiagnosticCode::EMIT_OUTPUT_COLLISION),
        );
    }
    let out = workspace.primary_output_root();
    let previous = match ownership::load(out) {
        Ok(previous) => previous,
        Err(error) => {
            diagnostics.push(io_diagnostic(&out.join(ownership::MANIFEST), error));
            return;
        }
    };
    for artifact in plan.outputs {
        if let Err(error) = guard.check(&artifact.output) {
            diagnostics.push(error);
            continue;
        }
        if artifact.output.is_dir() {
            diagnostics.push(
                Diagnostic::error(&artifact.output, 1, 1, "Output path is a directory")
                    .with_code(DiagnosticCode::EMIT_OUTPUT_COLLISION),
            );
        }
        if artifact.source == artifact.output || !artifact.output.exists() {
            continue;
        }
        let overlapping = workspace
            .source_roots()
            .iter()
            .any(|root| artifact.output.starts_with(root));
        let reserved_runtime = artifact
            .source
            .starts_with(workspace.root().join("@bundled-runtime"));
        if (overlapping || reserved_runtime)
            && !ownership::is_owned_unchanged(out, &artifact.output, &previous).unwrap_or(false)
        {
            diagnostics.push(
                Diagnostic::error(
                    &artifact.output,
                    1,
                    1,
                    "Output would overwrite an unowned or edited file",
                )
                .with_code(DiagnosticCode::EMIT_OUTPUT_COLLISION),
            );
        }
    }
}

fn i18n_config_lua(config: &tua_core::ProjectConfig) -> String {
    let mut output = format!(
        "return {{\n  default_locale = {},\n  fallback_locale = {},\n  catalogs = {{\n",
        lua_quoted(&config.i18n.default_locale),
        lua_quoted(&config.i18n.fallback_locale)
    );
    for catalog in &config.i18n.catalogs {
        let module = catalog
            .path
            .with_extension("")
            .components()
            .filter_map(|part| part.as_os_str().to_str())
            .collect::<Vec<_>>()
            .join(".");
        output.push_str(&format!(
            "    {{ locale = {}, module = {} }},\n",
            lua_quoted(&catalog.locale),
            lua_quoted(&module)
        ));
    }
    output.push_str("  },\n}\n");
    output
}

fn lua_quoted(value: &str) -> String {
    let mut output = String::from("\"");
    for byte in value.bytes() {
        match byte {
            b'"' => output.push_str("\\\""),
            b'\\' => output.push_str("\\\\"),
            32..=126 => output.push(char::from(byte)),
            _ => output.push_str(&format!("\\{byte:03}")),
        }
    }
    output.push('"');
    output
}

pub(crate) fn has_model_pipelines(config: &tua_core::ProjectConfig) -> bool {
    config
        .asset_pipelines
        .iter()
        .any(|p| p.builtin.as_deref() == Some("scene3d-model"))
}

fn unused_model_asset(roots: &BTreeSet<PathBuf>, path: &Path) -> bool {
    if roots.is_empty() || !path.parent().is_some_and(|parent| roots.contains(parent)) {
        return false;
    }
    path.file_name().is_some_and(|name| name == "model.lua")
        || (matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("png" | "jpg")
        ) && path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .is_some_and(|stem| stem.len() == 64 && stem.bytes().all(|b| b.is_ascii_hexdigit())))
}

fn is_pipeline_development_output(
    cwd: &Path,
    config: &tua_core::ProjectConfig,
    source_path: &Path,
) -> bool {
    config.asset_pipelines.iter().any(|pipeline| {
        pipeline.builtin.as_deref() == Some("audio-analysis")
            && paths_same_location(
                source_path,
                &cwd.join(&pipeline.output).join("audio-index.json"),
            )
    })
}

pub(crate) fn output_path_for(
    source_dir: &Path,
    out_dir: &Path,
    source_path: &Path,
    source_kind: SourceKind,
) -> PathBuf {
    let relative_path = source_path
        .strip_prefix(source_dir)
        .expect("discovered source file should be under source directory");
    let output_path = out_dir.join(relative_path);

    match source_kind {
        SourceKind::Tua | SourceKind::Dialogue => output_path.with_extension("lua"),
        SourceKind::Asset => output_path,
    }
}

pub(crate) fn has_errors(diagnostics: &[Diagnostic]) -> bool {
    diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == DiagnosticSeverity::Error)
}

fn write_output(guard: &OutputGuard, output_path: &Path, output: String) -> Result<(), Diagnostic> {
    guard.check(output_path)?;
    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent).map_err(|source| io_diagnostic(parent, source))?;
    }

    crate::atomic_fs::write(output_path, output)
        .map_err(|source| io_diagnostic(output_path, source))
}

fn collect_required_bundled_runtimes(output: &str, required: &mut BTreeSet<&'static str>) {
    required.extend(bundled_runtime_requirements(output));
}

fn retain_scene_extensions(required: &mut BTreeSet<&'static str>, enabled: bool) {
    if !enabled || !required.contains("tuascene3d") {
        required.remove("tuascene3d_field");
        required.remove("tuascene3d_particles");
        required.remove("tuascene3d_water");
        required.remove("tuascene3d_foliage");
        required.remove("tuascene3d_lens");
        required.remove("tuascene3d_daylight");
    }
}

#[derive(Default)]
struct BundledRuntimeWrites {
    preserved: BTreeSet<PathBuf>,
    published: BTreeSet<PathBuf>,
}

enum BundledRuntimeWrite {
    Preserved,
    Published,
    Skipped,
}

fn write_required_bundled_runtimes(
    guard: &OutputGuard,
    workspace: &ProjectWorkspace,
    out_dir: &Path,
    required: &BTreeSet<&'static str>,
    provided_outputs: &BTreeSet<PathBuf>,
    emitted: &mut usize,
    diagnostics: &mut Vec<Diagnostic>,
) -> BundledRuntimeWrites {
    let mut writes = BundledRuntimeWrites::default();
    if required.is_empty() {
        return writes;
    }
    let previous = match ownership::load(out_dir) {
        Ok(previous) => previous,
        Err(error) => {
            diagnostics.push(io_diagnostic(&out_dir.join(ownership::MANIFEST), error));
            return writes;
        }
    };
    for runtime in BUNDLED_RUNTIMES
        .iter()
        .filter(|item| required.contains(item.module))
    {
        match write_bundled_runtime(
            guard,
            workspace,
            runtime,
            out_dir,
            &previous,
            provided_outputs,
            diagnostics,
        ) {
            BundledRuntimeWrite::Preserved => {
                writes.preserved.insert(out_dir.join(runtime.file_name));
            }
            BundledRuntimeWrite::Published => {
                *emitted += 1;
                writes.published.insert(out_dir.join(runtime.file_name));
            }
            BundledRuntimeWrite::Skipped => {}
        }
    }
    writes
}

fn write_bundled_runtime(
    guard: &OutputGuard,
    workspace: &ProjectWorkspace,
    runtime: &BundledRuntime,
    out_dir: &Path,
    previous: &ownership::Manifest,
    provided_outputs: &BTreeSet<PathBuf>,
    diagnostics: &mut Vec<Diagnostic>,
) -> BundledRuntimeWrite {
    use BundledRuntimeWrite::{Preserved, Published, Skipped};
    let output_path = out_dir.join(runtime.file_name);

    // A real admitted authored input can provide a runtime replacement.
    // A generated output left by a previous build is not an authored input.
    if provided_outputs.contains(&output_path) {
        return Skipped;
    }

    if runtime.module == "tuascene3d" && !workspace.config().scene3d.enabled {
        diagnostics.push(Diagnostic::error(
            workspace.root().join("tua.toml"),
            1,
            1,
            "the project references the bundled Scene3D runtime; set enabled = true under [scene3d] in tua.toml",
        ).with_code(DiagnosticCode::CONFIG_PARSE));
        return Skipped;
    }

    if output_path.exists() {
        match ownership::is_owned_unchanged(out_dir, &output_path, previous) {
            Ok(true) => {
                if fs::read_to_string(&output_path).ok().as_deref() == Some((runtime.source)()) {
                    return Skipped;
                }
            }
            Ok(false) => {
                diagnostics.push(
                    Diagnostic::error(
                        &output_path,
                        1,
                        1,
                        "Bundled runtime conflicts with an unowned output file",
                    )
                    .with_code(DiagnosticCode::EMIT_OUTPUT_COLLISION),
                );
                return Preserved;
            }
            Err(error) => {
                diagnostics.push(io_diagnostic(&output_path, error));
                return Preserved;
            }
        }
    }

    match write_output(guard, &output_path, (runtime.source)().to_owned()) {
        Ok(()) => Published,
        Err(diagnostic) => {
            diagnostics.push(diagnostic);
            Skipped
        }
    }
}

fn copy_output(
    guard: &OutputGuard,
    source_path: &Path,
    output_path: &Path,
) -> Result<(), Diagnostic> {
    guard.check(output_path)?;
    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent).map_err(|source| io_diagnostic(parent, source))?;
    }

    crate::atomic_fs::copy(source_path, output_path)
        .map_err(|source| io_diagnostic(output_path, source))
}

pub(crate) fn output_paths_for_tua_source(
    workspace: &ProjectWorkspace,
    source_path: &Path,
) -> Vec<PathBuf> {
    workspace
        .lua_output_paths_for_tua_source(source_path)
        .unwrap_or_else(|| {
            vec![output_path_for(
                workspace.primary_source_root(),
                workspace.primary_output_root(),
                source_path,
                SourceKind::Tua,
            )]
        })
}

pub(crate) fn output_path_for_asset(workspace: &ProjectWorkspace, source_path: &Path) -> PathBuf {
    workspace
        .mirrored_output_path_for_source(source_path)
        .unwrap_or_else(|| {
            output_path_for(
                workspace.primary_source_root(),
                workspace.primary_output_root(),
                source_path,
                SourceKind::Asset,
            )
        })
}

impl OutputGuard {
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }
}

pub(crate) fn format_success(verb: &str, emitted: usize, diagnostics: Vec<Diagnostic>) -> String {
    if diagnostics.is_empty() {
        return format!("{verb} {emitted} file(s)");
    }

    format!(
        "{}\n{verb} {emitted} file(s)",
        format_diagnostics_for_cli(&sorted_diagnostics(diagnostics))
    )
}

// Opt-in wall durations, not a CPU profiler. Drop also reports failed builds.
struct BuildReport {
    enabled: bool,
    start: std::time::Instant,
}
impl BuildReport {
    fn new(enabled: bool) -> Self {
        Self {
            enabled,
            start: std::time::Instant::now(),
        }
    }
    fn note(&self, message: &str) {
        if self.enabled {
            eprintln!("build report: {message}");
        }
    }
    fn phase(&self, name: &str, start: std::time::Instant) {
        self.note(&format!(
            "{name}: {:.3} ms wall",
            start.elapsed().as_secs_f64() * 1000.0
        ));
    }
}
impl Drop for BuildReport {
    fn drop(&mut self) {
        self.phase("total", self.start);
    }
}
