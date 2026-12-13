use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::asset_pipeline::AssetPipelineOutcome;
use crate::diagnostics::sorted_diagnostics;
use crate::error::CliError;
use crate::source::{
    io_diagnostic, load_type_libraries, paths_same_location, read_source_file, SourceFile,
    SourceKind,
};
use crate::source_map::{debugger_source_map_path_for, source_map_path_for, write_source_map};
use tua_core::path_security::reject_symlink_path;
use tua_core::{
    bundled_runtime_requirements, emit_tua_source_with_workspace_artifact,
    emit_tua_source_with_workspace_environment_artifact, format_diagnostics_for_cli, AnalysisHost,
    AnalysisSourceKind, AnnotationMode, BundledRuntime, Diagnostic, DiagnosticCategory,
    DiagnosticCode, DiagnosticSeverity, LoadedConfig, ProjectWorkspace, BUNDLED_RUNTIMES,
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
#[cfg(feature = "luau-migration-spike")]
mod luau;
pub(crate) mod ownership;
mod watch;

pub(crate) use watch::WatchBuildSession;

enum SourceUnit {
    Tua {
        source_path: PathBuf,
        source: String,
        emit_candidate: bool,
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
    #[cfg(not(feature = "luau-migration-spike"))]
    if workspace.config().language == tua_core::ProjectLanguage::Luau {
        return Err(CliError::usage(
            "This executable was built without the pinned Luau engine",
        ));
    }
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
    #[cfg(not(feature = "luau-migration-spike"))]
    if workspace.config().language == tua_core::ProjectLanguage::Luau {
        return Err(CliError::usage(
            "This executable was built without the pinned Luau engine",
        ));
    }
    OutputGuard::new(&workspace).map_err(|diagnostic| {
        CliError::from_diagnostics("unsafe build output path", vec![diagnostic])
    })?;
    let pipeline = run_build_pipelines(
        authored_workspace.unwrap_or(&workspace),
        include_tests,
        additional_excluded_outputs,
    )?;
    if cfg!(feature = "luau-migration-spike") && has_errors(&pipeline.diagnostics) {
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
            loaded.config.emit.annotation_mode,
            sources,
            emit_on_error,
            pipeline.diagnostics,
            None,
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
    #[cfg(feature = "luau-migration-spike")]
    {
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
    #[cfg(not(feature = "luau-migration-spike"))]
    {
        let _ = (include_tests, additional_excluded_outputs);
        Ok(crate::asset_pipeline::run_asset_pipelines(
            workspace.root(),
            workspace.config(),
        ))
    }
}

#[allow(clippy::too_many_arguments)] // Same build/cache/pipeline inputs across language modes.
fn build_project_after_pipelines(
    cwd: &Path,
    loaded: LoadedConfig,
    emit_on_error: bool,
    additional_excluded_outputs: &[&Path],
    include_tests: bool,
    pipeline_diagnostics: Vec<Diagnostic>,
    existing_snapshot: Option<&tua_core::AnalysisSnapshot>,
    native_host: Option<&mut AnalysisHost>,
) -> Result<BuildOutcome, CliError> {
    if cfg!(feature = "luau-migration-spike") && has_errors(&pipeline_diagnostics) {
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
    let annotation_mode = workspace.config().emit.annotation_mode;

    Ok(build_project_files(
        cwd,
        loaded,
        annotation_mode,
        source_files,
        emit_on_error,
        pipeline_diagnostics,
        existing_snapshot,
        native_host,
    ))
}

#[allow(clippy::too_many_arguments)] // Explicit output ownership and build options.
fn build_project_files(
    cwd: &Path,
    loaded: LoadedConfig,
    annotation_mode: AnnotationMode,
    source_files: Vec<SourceFile>,
    emit_on_error: bool,
    initial_diagnostics: Vec<Diagnostic>,
    existing_snapshot: Option<&tua_core::AnalysisSnapshot>,
    #[cfg_attr(not(feature = "luau-migration-spike"), allow(unused_variables))] native_host: Option<
        &mut AnalysisHost,
    >,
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
    let native_engine = cfg!(feature = "luau-migration-spike");
    #[cfg(not(feature = "luau-migration-spike"))]
    if workspace.config().language == tua_core::ProjectLanguage::Luau {
        diagnostics.push(
            Diagnostic::error(
                workspace.config_path(),
                1,
                1,
                "This executable was built without the pinned Luau engine",
            )
            .with_code(DiagnosticCode::CONFIG_PARSE),
        );
        return BuildOutcome {
            diagnostics,
            ..BuildOutcome::default()
        };
    }
    #[cfg(feature = "luau-migration-spike")]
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
    let tua_output_owners = tua_output_owners_for_paths(
        &workspace,
        source_files
            .iter()
            .filter(|source_file| source_file.kind.is_compiled())
            .map(|source_file| source_file.path.clone()),
    );
    let tua_output_collisions = colliding_tua_outputs(&tua_output_owners);

    push_tua_output_collision_diagnostics(&mut diagnostics, &tua_output_collisions);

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
        if native_engine
            && workspace.source_classification(&source_path)
                == tua_core::ProjectSourceKind::Configuration
        {
            continue;
        }
        let output_path = output_path_for_asset(&workspace, &source_path);

        if source_file.kind == SourceKind::Asset {
            if is_pipeline_development_output(cwd, workspace.config(), &source_path) {
                continue;
            }
            if let Some(tua_source_path) = tua_output_owners
                .get(&output_path)
                .and_then(|owners| owners.first())
            {
                diagnostics.push(output_collision_diagnostic(
                    &source_path,
                    tua_source_path,
                    in_place,
                ));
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

        units.push(SourceUnit::Tua {
            source_path,
            source,
            emit_candidate: true,
        });
    }

    #[cfg(feature = "luau-migration-spike")]
    let mut native = luau::prepare(
        &workspace,
        &units,
        &authored_output_modules,
        &mut diagnostics,
        native_host,
    );
    let fresh_snapshot;
    let snapshot = if native_engine {
        None
    } else if let Some(snapshot) = existing_snapshot {
        Some(snapshot)
    } else {
        let mut host = AnalysisHost::with_config(workspace.config().clone());
        host.set_source_roots(workspace.source_roots().iter().cloned());
        host.set_output_roots(workspace.output_roots().iter().cloned());
        host.set_asset_roots(workspace.asset_roots());
        diagnostics.extend(load_type_libraries(&mut host, &workspace));

        for unit in &units {
            match unit {
                SourceUnit::Tua {
                    source_path,
                    source,
                    ..
                } => {
                    host.set_file_with_kind(
                        source_path,
                        source.clone(),
                        analysis_kind_for_path(source_path, &workspace.config().extension)
                            .expect("compiled source"),
                    );
                }
                SourceUnit::Asset {
                    source_path,
                    lua_source,
                    ..
                } => {
                    if let Some(source) = lua_source {
                        host.set_file_with_kind(
                            source_path,
                            source.clone(),
                            AnalysisSourceKind::Lua,
                        );
                    }
                }
            }
        }

        fresh_snapshot = tua_core::module_index::with_build_module_exports(|| host.snapshot());
        Some(&fresh_snapshot)
    };
    if let Some(snapshot) = snapshot {
        tua_core::module_index::with_build_module_exports(|| {
            for unit in &mut units {
                let SourceUnit::Tua {
                    source_path,
                    emit_candidate,
                    ..
                } = unit
                else {
                    continue;
                };

                let mut source_diagnostics = snapshot.pipeline_diagnostics(source_path);
                if !source_diagnostics.is_empty() {
                    let has_non_emittable_error = source_diagnostics
                        .iter()
                        .any(|diagnostic| !can_emit_after_diagnostic(diagnostic));

                    if has_non_emittable_error {
                        *emit_candidate = false;
                    }

                    diagnostics.append(&mut source_diagnostics);
                }
            }
        });

        remove_colliding_outputs(&output_guard, &tua_output_collisions, &mut diagnostics);
    }
    if native_engine
        && diagnostics.iter().any(|diagnostic| {
            diagnostic.severity == DiagnosticSeverity::Error
                && diagnostic.code != Some(DiagnosticCode::TYPE_UPSTREAM_LUAU)
        })
    {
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

    #[cfg(feature = "luau-migration-spike")]
    {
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
                SourceUnit::Tua { source_path, .. } => paths.push(source_path.clone()),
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
    }

    let mut emitted = 0usize;
    let mut owned_outputs = BTreeSet::new();
    let mut preserved_authored_outputs = BTreeSet::new();
    let mut required_bundled_runtimes = BTreeSet::new();

    let sources = units.iter().filter_map(|unit| match unit {
        SourceUnit::Tua {
            source_path,
            source,
            ..
        } => Some((source_path.as_path(), source.as_str())),
        SourceUnit::Asset {
            source_path,
            lua_source: Some(source),
            ..
        } => Some((source_path.as_path(), source.as_str())),
        _ => None,
    });
    let unused_models = if let Some(snapshot) = snapshot {
        unused_model_roots(&workspace, snapshot, sources)
    } else {
        // Native module resolution already knows actual runtime identities.
        #[cfg(feature = "luau-migration-spike")]
        {
            let required = &native.runtime_require_paths;
            workspace
                .config()
                .asset_pipelines
                .iter()
                .filter(|pipeline| pipeline.builtin.as_deref() == Some("scene3d-model"))
                .map(|pipeline| workspace.root().join(&pipeline.output))
                .filter(|root| !required.contains(&root.join("model.lua")))
                .collect()
        }
        #[cfg(not(feature = "luau-migration-spike"))]
        BTreeSet::new()
    };
    let mut package_exclusions = BTreeSet::new();
    let in_place_models = in_place && has_model_pipelines(workspace.config());
    for unit in units {
        match unit {
            SourceUnit::Tua {
                source_path,
                source,
                emit_candidate,
            } => {
                if emit_on_error && !emit_candidate {
                    continue;
                }
                if workspace.source_classification(&source_path)
                    == tua_core::ProjectSourceKind::Declaration
                {
                    if native_engine {
                        // Only prior recorded owned outputs may be removed by
                        // reconciliation. Never delete an authored Lua sibling.
                        continue;
                    }
                    remove_declaration_outputs(
                        &output_guard,
                        &workspace,
                        &source_path,
                        &mut diagnostics,
                    );
                    continue;
                }

                #[cfg(feature = "luau-migration-spike")]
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
                let environment =
                    snapshot.and_then(|snapshot| snapshot.project_type_environment(&source_path));
                let emission = if source_path
                    .extension()
                    .is_some_and(|extension| extension == "tdialogue")
                {
                    #[cfg(feature = "luau-migration-spike")]
                    {
                        let Some(emission) = native.dialogue_emissions.remove(&source_path) else {
                            continue;
                        };
                        Ok(emission)
                    }
                    #[cfg(not(feature = "luau-migration-spike"))]
                    tua_core::emit::emit_dialogue_source(&source_path, &source)
                } else {
                    match environment.as_ref() {
                        Some(environment) => emit_tua_source_with_workspace_environment_artifact(
                            &source_path,
                            source.as_str(),
                            annotation_mode,
                            &workspace,
                            environment,
                        ),
                        None => emit_tua_source_with_workspace_artifact(
                            &source_path,
                            source.as_str(),
                            annotation_mode,
                            &workspace,
                        ),
                    }
                };
                let emission = match emission {
                    Ok(output) => output,
                    Err(mut source_diagnostics) => {
                        diagnostics.append(&mut source_diagnostics);
                        continue;
                    }
                };
                let output = emission.code;
                collect_required_bundled_runtimes(&output, &mut required_bundled_runtimes);

                for output_path in output_paths_for_tua_source(&workspace, &source_path) {
                    if tua_output_collisions.contains_key(&output_path) {
                        continue;
                    }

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
                                ) {
                                    diagnostics.push(diagnostic);
                                } else {
                                    owned_outputs.insert(source_map_path_for(&output_path));
                                    owned_outputs
                                        .insert(debugger_source_map_path_for(&output_path));
                                }
                            } else {
                                remove_source_maps(&output_guard, &output_path, &mut diagnostics);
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
                if unused_model_asset(&unused_models, &source_path) {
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
                    if native_engine {
                        // Runtime inputs already live in the output tree.
                        // Include them in package inventory without claiming
                        // ownership or making them eligible for stale deletion.
                        owned_outputs.insert(output_path.clone());
                        preserved_authored_outputs.insert(output_path);
                    }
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
    #[cfg(feature = "luau-migration-spike")]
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
        native_engine.then_some(&owned_outputs),
        &mut emitted,
        &mut diagnostics,
    );

    runtime_writes.preserved.extend(preserved_authored_outputs);

    if required_bundled_runtimes.contains("tuai18n") && workspace.config().i18n.enabled {
        let path = out_dir.join("tuai18n_config.lua");
        if source_dir.join("tuai18n_config.lua").exists() || tua_output_owners.contains_key(&path) {
            diagnostics.push(Diagnostic::error(&path, 1, 1, "configured localization reserves `tuai18n_config.lua`; rename the project file").with_code(DiagnosticCode::EMIT_OUTPUT_COLLISION));
        } else {
            match write_output(&output_guard, &path, i18n_config_lua(workspace.config())) {
                Ok(()) => {
                    emitted += 1;
                    owned_outputs.insert(path);
                }
                Err(diagnostic) => diagnostics.push(diagnostic),
            }
        }
    }

    if native_engine && emit_on_error && emitted != 0 && has_errors(&diagnostics) {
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
    let overlaps_source = workspace
        .source_roots()
        .iter()
        .any(|source| out_dir.starts_with(source) || source.starts_with(&out_dir));
    let removed = if (native_engine || !overlaps_source) && !has_errors(&diagnostics) {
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

    #[cfg(feature = "luau-migration-spike")]
    let shader_dependencies = native.shader_dependencies.into_iter().collect();
    #[cfg(not(feature = "luau-migration-spike"))]
    let shader_dependencies = Vec::new();
    BuildOutcome {
        emitted,
        removed,
        diagnostics,
        package_exclusions,
        shader_dependencies,
    }
}

#[cfg(feature = "luau-migration-spike")]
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

fn unused_model_roots<'a>(
    workspace: &ProjectWorkspace,
    snapshot: &tua_core::AnalysisSnapshot,
    sources: impl Iterator<Item = (&'a Path, &'a str)>,
) -> BTreeSet<PathBuf> {
    let mut unused: BTreeSet<_> = workspace
        .config()
        .asset_pipelines
        .iter()
        .filter(|p| p.builtin.as_deref() == Some("scene3d-model"))
        .map(|p| workspace.root().join(&p.output))
        .collect();
    if unused.is_empty() {
        return unused;
    }
    // Plain Lua and in-place inputs may have no semantic graph edges.
    // Resolve their literal imports using the same project paths as the editor.
    for (path, source) in sources {
        if unused.is_empty() {
            return unused;
        }
        if unused_model_asset(&unused, path) || !source.contains("require") {
            continue;
        }
        if path.extension().is_some_and(|ext| ext == "lua")
            && path.with_extension(&workspace.config().extension).is_file()
        {
            continue;
        }
        for key in
            tua_core::module_link::lua_required_modules(source).filter(|key| key.ends_with("model"))
        {
            if let Some(path) = workspace.resolve_required_module(&key) {
                if path.file_name().is_some_and(|name| name == "model.lua") {
                    if let Some(parent) = path.parent() {
                        unused.remove(parent);
                    }
                }
            }
        }
    }
    for module in snapshot.module_graph().modules() {
        if unused.is_empty() {
            break;
        }
        if module.source_kind == AnalysisSourceKind::Lua
            || workspace.is_type_library_path(&module.path)
        {
            continue;
        }
        for edge in module.require_edges.iter().filter(|edge| !edge.type_only) {
            let path = match &edge.resolution {
                tua_core::RequireResolution::Resolved { path } => path,
                tua_core::RequireResolution::Duplicate { selected, .. } => selected,
                _ => continue,
            };
            if path.file_name().is_some_and(|name| name == "model.lua") {
                if let Some(root) = path.parent() {
                    unused.remove(root);
                }
            }
        }
    }
    unused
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

fn can_emit_after_diagnostic(diagnostic: &Diagnostic) -> bool {
    diagnostic.severity != DiagnosticSeverity::Error
        || !matches!(
            diagnostic.code.map(|code| code.category()),
            Some(DiagnosticCategory::Syntax | DiagnosticCategory::LoweringEmission)
        )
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
    provided_outputs: Option<&BTreeSet<PathBuf>>,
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
    provided_outputs: Option<&BTreeSet<PathBuf>>,
    diagnostics: &mut Vec<Diagnostic>,
) -> BundledRuntimeWrite {
    use BundledRuntimeWrite::{Preserved, Published, Skipped};
    let output_path = out_dir.join(runtime.file_name);

    if let Some(provided) = provided_outputs {
        // Only a real admitted authored input emitted/copied by this build
        // provides the runtime. A previous in-place generated helper on
        // disk is not an authored override when tests use a new output root.
        // Ownership of an authored passthrough is handled by its source unit.
        if provided.contains(&output_path) {
            return Skipped;
        }
    } else {
        let project_provides_runtime = workspace.source_roots().iter().any(|root| {
            root.join(runtime.file_name).is_file()
                || root
                    .join(format!(
                        "{}.{}",
                        runtime.module,
                        workspace.config().extension
                    ))
                    .is_file()
        });
        if project_provides_runtime {
            return if output_path.exists() {
                Preserved
            } else {
                Skipped
            };
        }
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
                if provided_outputs.is_some() {
                    diagnostics.push(
                        Diagnostic::error(
                            &output_path,
                            1,
                            1,
                            "Bundled runtime conflicts with an unowned output file",
                        )
                        .with_code(DiagnosticCode::EMIT_OUTPUT_COLLISION),
                    );
                }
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

pub(crate) fn tua_output_owners_for_paths(
    workspace: &ProjectWorkspace,
    source_paths: impl IntoIterator<Item = PathBuf>,
) -> BTreeMap<PathBuf, Vec<PathBuf>> {
    let mut owners = BTreeMap::new();

    for source_path in source_paths {
        for output_path in output_paths_for_tua_source(workspace, &source_path) {
            owners
                .entry(output_path)
                .or_insert_with(Vec::new)
                .push(source_path.clone());
        }
    }

    for sources in owners.values_mut() {
        sources.sort();
        sources.dedup();
    }

    owners
}

pub(crate) fn colliding_tua_outputs(
    owners: &BTreeMap<PathBuf, Vec<PathBuf>>,
) -> BTreeMap<PathBuf, Vec<PathBuf>> {
    owners
        .iter()
        .filter(|(_, sources)| sources.len() > 1)
        .map(|(output_path, sources)| (output_path.clone(), sources.clone()))
        .collect()
}

pub(crate) fn filter_tua_output_collisions_for_sources(
    collisions: &BTreeMap<PathBuf, Vec<PathBuf>>,
    relevant_sources: &BTreeSet<PathBuf>,
) -> BTreeMap<PathBuf, Vec<PathBuf>> {
    collisions
        .iter()
        .filter(|(_, sources)| {
            sources
                .iter()
                .any(|source_path| relevant_sources.contains(source_path))
        })
        .map(|(output_path, sources)| (output_path.clone(), sources.clone()))
        .collect()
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

pub(crate) fn remove_declaration_outputs(
    guard: &OutputGuard,
    workspace: &ProjectWorkspace,
    source_path: &Path,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Some(mirrored) = workspace.mirrored_output_path_for_source(source_path) else {
        return;
    };
    let output = mirrored.with_extension("lua");
    remove_output_if_exists(guard, &output, diagnostics);
    remove_source_maps(guard, &output, diagnostics);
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

fn analysis_kind_for_path(path: &Path, extension: &str) -> Option<AnalysisSourceKind> {
    match SourceKind::for_path(path, extension) {
        SourceKind::Tua => Some(AnalysisSourceKind::Tua),
        SourceKind::Dialogue => Some(AnalysisSourceKind::Dialogue),
        SourceKind::Asset
            if path.extension().and_then(|extension| extension.to_str()) == Some("lua") =>
        {
            Some(AnalysisSourceKind::Lua)
        }
        SourceKind::Asset => None,
    }
}

fn colliding_tua_source_for_asset(asset_path: &Path, extension: &str) -> Option<PathBuf> {
    let tua_path = asset_path.with_extension(extension);

    if tua_path != asset_path && tua_path.exists() {
        return Some(tua_path);
    }
    let dialogue_path = asset_path.with_extension("tdialogue");
    (dialogue_path != asset_path && dialogue_path.exists()).then_some(dialogue_path)
}

fn push_sibling_collision_warning(
    diagnostics: &mut Vec<Diagnostic>,
    tua_source_path: &Path,
    in_place: bool,
) {
    let lua_path = tua_source_path.with_extension("lua");

    if lua_path != tua_source_path && lua_path.exists() {
        diagnostics.push(output_collision_diagnostic(
            &lua_path,
            tua_source_path,
            in_place,
        ));
    }
}

fn output_collision_diagnostic(
    lua_source_path: &Path,
    tua_source_path: &Path,
    in_place: bool,
) -> Diagnostic {
    let message = if in_place {
        format!(
            "`{}` will be overwritten by generated Lua from `{}`",
            display_path(lua_source_path),
            display_path(tua_source_path)
        )
    } else {
        format!(
            "`{}` would overwrite generated Lua from `{}`; skipping asset copy",
            display_path(lua_source_path),
            display_path(tua_source_path)
        )
    };

    let severity = if !in_place
        && tua_source_path
            .extension()
            .is_some_and(|ext| ext == "tdialogue")
    {
        DiagnosticSeverity::Error
    } else {
        DiagnosticSeverity::Warning
    };
    Diagnostic::new(lua_source_path, 1, 1, severity, message)
        .with_code(DiagnosticCode::EMIT_OUTPUT_COLLISION)
}

pub(crate) fn push_tua_output_collision_diagnostics(
    diagnostics: &mut Vec<Diagnostic>,
    collisions: &BTreeMap<PathBuf, Vec<PathBuf>>,
) {
    for (output_path, sources) in collisions {
        for (index, source_path) in sources.iter().enumerate() {
            let other_sources = sources
                .iter()
                .enumerate()
                .filter(|(other_index, _)| *other_index != index)
                .map(|(_, other_source)| display_path(other_source))
                .collect::<Vec<_>>()
                .join(", ");
            let message = format!(
                "generated output `{}` also comes from {}; only one compiled source can emit this path",
                display_path(output_path),
                other_sources,
            );

            diagnostics.push(
                Diagnostic::new(source_path, 1, 1, DiagnosticSeverity::Error, message)
                    .with_code(DiagnosticCode::EMIT_OUTPUT_COLLISION),
            );
        }
    }
}

pub(crate) fn remove_colliding_outputs(
    guard: &OutputGuard,
    collisions: &BTreeMap<PathBuf, Vec<PathBuf>>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for output_path in collisions.keys() {
        remove_output_if_exists(guard, output_path, diagnostics);
        remove_source_maps(guard, output_path, diagnostics);
    }
}

fn remove_source_maps(guard: &OutputGuard, output_path: &Path, diagnostics: &mut Vec<Diagnostic>) {
    remove_output_if_exists(guard, &source_map_path_for(output_path), diagnostics);
    remove_output_if_exists(
        guard,
        &debugger_source_map_path_for(output_path),
        diagnostics,
    );
}

fn remove_output_if_exists(guard: &OutputGuard, path: &Path, diagnostics: &mut Vec<Diagnostic>) {
    if let Err(diagnostic) = guard.check(path) {
        diagnostics.push(diagnostic);
        return;
    }
    let Some(root) = &guard.cleanup_root else {
        return;
    };
    if let Err(source) = ownership::remove_owned(root, path) {
        diagnostics.push(io_diagnostic(path, source));
    }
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

fn display_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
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
