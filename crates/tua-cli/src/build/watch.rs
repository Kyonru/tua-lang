use super::*;
use crate::source::discover_project_files;

pub(crate) struct WatchBuildSession {
    cwd: PathBuf,
    workspace: ProjectWorkspace,
    output_guard: OutputGuard,
    out_dir: PathBuf,
    in_place: bool,
    host: AnalysisHost,
    loaded: LoadedConfig,
    unused_models: BTreeSet<PathBuf>,
}

impl WatchBuildSession {
    pub(crate) fn start(
        cwd: impl AsRef<Path>,
        loaded: LoadedConfig,
    ) -> Result<(Self, BuildOutcome), CliError> {
        let cwd = cwd.as_ref().to_path_buf();
        let workspace = ProjectWorkspace::from_loaded(&cwd, loaded.clone());
        let output_guard = OutputGuard::new(&workspace).map_err(|diagnostic| {
            CliError::from_diagnostics("unsafe build output path", vec![diagnostic])
        })?;
        let pipeline_outcome = crate::asset_pipeline::run_asset_pipelines(&cwd, &loaded.config);
        let source_dir = workspace.primary_source_root().to_path_buf();
        let out_dir = workspace.primary_output_root().to_path_buf();
        let in_place = paths_same_location(&source_dir, &out_dir);
        let source_files = discover_project_files(
            &workspace,
            false,
            &if in_place {
                vec![]
            } else {
                vec![out_dir.as_path()]
            },
        )
        .map_err(|error| {
            CliError::from_diagnostics("failed to discover source files", vec![error])
        })?;
        let mut host = AnalysisHost::with_config(workspace.config().clone());

        host.set_source_roots(workspace.source_roots().iter().cloned());
        host.set_output_roots(workspace.output_roots().iter().cloned());
        host.set_asset_roots(workspace.asset_roots());

        let mut session = Self {
            cwd,
            workspace,
            output_guard,
            out_dir,
            in_place,
            host,
            loaded,
            unused_models: BTreeSet::new(),
        };
        if session.workspace.config().language == tua_core::ProjectLanguage::Luau {
            if session.workspace.target().love_version.is_some() {
                session.host.refresh_asset_index_from_disk();
            }
            let outcome = build_project_files(
                &session.cwd,
                session.loaded.clone(),
                session.workspace.config().emit.annotation_mode,
                source_files,
                false,
                pipeline_outcome.diagnostics,
                None,
                Some(&mut session.host),
            );
            return Ok((session, outcome));
        }
        let mut diagnostics = pipeline_outcome.diagnostics;
        diagnostics.extend(load_type_libraries(&mut session.host, &session.workspace));
        let mut tua_paths = BTreeSet::new();
        let mut asset_paths = BTreeSet::new();
        let tua_output_owners = tua_output_owners_for_paths(
            &session.workspace,
            source_files
                .iter()
                .filter(|source_file| source_file.kind.is_compiled())
                .map(|source_file| source_file.path.clone()),
        );

        for source_file in source_files {
            match source_file.kind {
                SourceKind::Tua | SourceKind::Dialogue => {
                    tua_paths.insert(source_file.path.clone());
                    session.load_semantic_file(
                        &source_file.path,
                        analysis_kind_for_path(
                            &source_file.path,
                            &session.workspace.config().extension,
                        )
                        .expect("compiled source"),
                        &mut diagnostics,
                    );
                }
                SourceKind::Asset => {
                    let output_path = output_path_for_asset(&session.workspace, &source_file.path);

                    if let Some(tua_source_path) = tua_output_owners
                        .get(&output_path)
                        .and_then(|owners| owners.first())
                    {
                        diagnostics.push(output_collision_diagnostic(
                            &source_file.path,
                            tua_source_path,
                            session.in_place,
                        ));
                        continue;
                    }

                    if analysis_kind_for_path(
                        &source_file.path,
                        &session.workspace.config().extension,
                    ) == Some(AnalysisSourceKind::Lua)
                    {
                        session.load_semantic_file(
                            &source_file.path,
                            AnalysisSourceKind::Lua,
                            &mut diagnostics,
                        );
                    }

                    asset_paths.insert(source_file.path);
                }
            }
        }

        session.host.refresh_asset_index_from_disk();
        let snapshot = session.host.snapshot();
        session.unused_models = session.unused_models_in(&snapshot);
        let outcome = if has_model_pipelines(session.workspace.config()) {
            session.reconcile_models(&snapshot, diagnostics)
        } else {
            session.build_paths(&snapshot, tua_paths, asset_paths, diagnostics, true, false)
        };

        Ok((session, outcome))
    }

    pub(crate) fn rebuild(&mut self, changed: Vec<PathBuf>, deleted: Vec<PathBuf>) -> BuildOutcome {
        if self.workspace.config().language == tua_core::ProjectLanguage::Luau {
            // Retain the same core Frontend and exact source versions.
            // The common build inventory is reconciled after success;
            // unchanged source bytes do not dirty upstream modules.
            if changed
                .iter()
                .chain(&deleted)
                .any(|path| path.file_name().is_some_and(|name| name == ".luaurc"))
            {
                self.host.invalidate_luau_project_inputs();
            }
            if self.workspace.target().love_version.is_some()
                && changed.iter().chain(&deleted).any(|path| {
                    self.workspace.source_classification(path) == tua_core::ProjectSourceKind::Other
                })
            {
                self.host.refresh_asset_index_from_disk();
            }
            return build_project_after_pipelines(
                &self.cwd,
                self.loaded.clone(),
                false,
                &[],
                false,
                Vec::new(),
                None,
                Some(&mut self.host),
            )
            .unwrap_or_else(|error| BuildOutcome {
                diagnostics: error.diagnostics,
                ..BuildOutcome::default()
            });
        }
        let catalog_paths: BTreeSet<_> = self
            .workspace
            .config()
            .i18n
            .catalogs
            .iter()
            .map(|catalog| self.workspace.primary_source_root().join(&catalog.path))
            .collect();
        let localization_changed = self.workspace.config().i18n.enabled
            && changed.iter().chain(&deleted).any(|path| {
                catalog_paths.contains(path)
                    || path.extension().is_some_and(|ext| ext == "tdialogue")
            });
        let before = self.host.snapshot();
        let extension = self.workspace.config().extension.clone();
        let mut diagnostics = Vec::new();
        let mut changed_tua = BTreeSet::new();
        let mut changed_assets = BTreeSet::new();
        let mut surface_roots = BTreeSet::new();

        for path in deleted {
            if analysis_kind_for_path(&path, &extension).is_some() {
                surface_roots.insert(path.clone());
                self.host.remove_file(&path);
            }
        }

        for path in changed {
            if !self.workspace.is_production_path(&path) {
                continue;
            }
            if self.workspace.is_type_library_path(&path) {
                match read_source_file(&path) {
                    Ok(source) => {
                        let _ =
                            self.host
                                .update_file_with_kind(&path, source, AnalysisSourceKind::Lua);
                        surface_roots.insert(path);
                    }
                    Err(diagnostic) => {
                        diagnostics.push(diagnostic);
                        surface_roots.insert(path.clone());
                        self.host.remove_file(path);
                    }
                }
                continue;
            }

            let source_kind = SourceKind::for_path(&path, &extension);

            match source_kind {
                SourceKind::Tua | SourceKind::Dialogue => {
                    changed_tua.insert(path.clone());
                }
                SourceKind::Asset => {
                    changed_assets.insert(path.clone());
                }
            }

            let Some(analysis_kind) = analysis_kind_for_path(&path, &extension) else {
                continue;
            };
            let added = before.source(&path).is_none();

            match read_source_file(&path) {
                Ok(source) => {
                    let surface_changed =
                        self.host
                            .update_file_with_kind(&path, source, analysis_kind);

                    if added || surface_changed {
                        surface_roots.insert(path);
                    }
                }
                Err(diagnostic) => {
                    diagnostics.push(diagnostic);
                    surface_roots.insert(path.clone());
                    self.host.remove_file(path);
                }
            }
        }

        if !changed_assets.is_empty() {
            self.host.refresh_asset_index_from_disk();
        }
        let snapshot = self.host.snapshot();
        let unused_models = self.unused_models_in(&snapshot);
        if self.unused_models != unused_models {
            let outcome = self.reconcile_models(&snapshot, diagnostics);
            if !has_errors(&outcome.diagnostics) {
                self.unused_models = unused_models;
            }
            return outcome;
        }
        let mut affected_tua = changed_tua;
        if localization_changed {
            affected_tua.extend(
                self.host
                    .file_paths()
                    .into_iter()
                    .filter(|path| SourceKind::for_path(path, &extension).is_compiled()),
            );
            changed_assets.extend(
                catalog_paths
                    .into_iter()
                    .filter(|path| snapshot.source(path).is_some()),
            );
        }
        if surface_roots
            .iter()
            .chain(affected_tua.iter())
            .any(|path| path.extension().is_some_and(|ext| ext == "tdialogue"))
        {
            affected_tua.extend(
                self.host
                    .file_paths()
                    .into_iter()
                    .filter(|path| path.extension().is_some_and(|ext| ext == "tdialogue")),
            );
        }

        if !surface_roots.is_empty() {
            let affected = before
                .module_graph()
                .reverse_dependency_closure(&surface_roots)
                .into_iter()
                .chain(
                    snapshot
                        .module_graph()
                        .reverse_dependency_closure(&surface_roots),
                );

            affected_tua.extend(affected.filter(|path| {
                SourceKind::for_path(path, &extension).is_compiled()
                    && snapshot.source(path).is_some()
            }));
        }

        self.build_paths(
            &snapshot,
            affected_tua,
            changed_assets,
            diagnostics,
            false,
            true,
        )
    }

    fn unused_models_in(&self, snapshot: &tua_core::AnalysisSnapshot) -> BTreeSet<PathBuf> {
        if !has_model_pipelines(self.workspace.config()) {
            return BTreeSet::new();
        }
        let paths = self.host.file_paths();
        let sources = paths
            .iter()
            .filter(|path| !self.workspace.is_type_library_path(path))
            .filter_map(|path| snapshot.source(path).map(|source| (path.as_path(), source)));
        unused_model_roots(&self.workspace, snapshot, sources)
    }

    // Refresh the owned output inventory only when model inclusion changes.
    fn reconcile_models(
        &self,
        snapshot: &tua_core::AnalysisSnapshot,
        diagnostics: Vec<Diagnostic>,
    ) -> BuildOutcome {
        let mut outcome = build_project_after_pipelines(
            &self.cwd,
            self.loaded.clone(),
            false,
            &[],
            false,
            diagnostics,
            Some(snapshot),
            None,
        )
        .unwrap_or_else(|error| BuildOutcome {
            diagnostics: error.diagnostics,
            ..BuildOutcome::default()
        });
        outcome.shader_dependencies = self.shader_dependencies(snapshot);
        outcome
    }

    fn load_semantic_file(
        &mut self,
        path: &Path,
        kind: AnalysisSourceKind,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        match read_source_file(path) {
            Ok(source) => self.host.set_file_with_kind(path, source, kind),
            Err(diagnostic) => diagnostics.push(diagnostic),
        }
    }

    fn build_paths(
        &self,
        snapshot: &tua_core::AnalysisSnapshot,
        tua_paths: BTreeSet<PathBuf>,
        asset_paths: BTreeSet<PathBuf>,
        mut diagnostics: Vec<Diagnostic>,
        stop_on_any_error: bool,
        warn_on_sibling_collisions: bool,
    ) -> BuildOutcome {
        // Catalog validity depends on dialogue source placeholders too. Check the
        // complete index on either kind of edit before copying any changed asset.
        let catalog_diagnostics = snapshot.i18n_catalog_diagnostics();
        let invalid_catalogs = has_errors(&catalog_diagnostics);
        diagnostics.extend(catalog_diagnostics);
        let mut blocked = BTreeSet::new();
        let tua_output_collisions = colliding_tua_outputs(&tua_output_owners_for_paths(
            &self.workspace,
            self.host.file_paths().into_iter().filter(|path| {
                SourceKind::for_path(path, &self.workspace.config().extension).is_compiled()
                    && snapshot.source(path).is_some()
            }),
        ));
        let relevant_tua_output_collisions =
            filter_tua_output_collisions_for_sources(&tua_output_collisions, &tua_paths);

        push_tua_output_collision_diagnostics(&mut diagnostics, &relevant_tua_output_collisions);
        remove_colliding_outputs(&self.output_guard, &tua_output_collisions, &mut diagnostics);

        tua_core::module_index::with_build_module_exports(|| {
            for path in &tua_paths {
                if invalid_catalogs && path.extension().is_some_and(|ext| ext == "tdialogue") {
                    blocked.insert(path.clone());
                }
                if snapshot.source(path).is_none() {
                    continue;
                }

                let mut source_diagnostics = snapshot.pipeline_diagnostics(path);
                if !self.in_place
                    && path.extension().is_some_and(|ext| ext == "tdialogue")
                    && path.with_extension("lua").is_file()
                {
                    source_diagnostics.push(output_collision_diagnostic(
                        &path.with_extension("lua"),
                        path,
                        false,
                    ));
                }

                if has_errors(&source_diagnostics) {
                    blocked.insert(path.clone());
                }
                diagnostics.append(&mut source_diagnostics);
            }
        });

        if stop_on_any_error && has_errors(&diagnostics) {
            return BuildOutcome {
                emitted: 0,
                diagnostics,
                ..BuildOutcome::default()
            };
        }

        let mut emitted = 0;
        let mut required_bundled_runtimes = BTreeSet::new();
        let annotation_mode = self.workspace.config().emit.annotation_mode;

        for source_path in tua_paths {
            if blocked.contains(&source_path) {
                continue;
            }
            if tua_core::is_tua_declaration_path(&source_path, &self.workspace.config().extension) {
                remove_declaration_outputs(
                    &self.output_guard,
                    &self.workspace,
                    &source_path,
                    &mut diagnostics,
                );
                continue;
            }
            let Some(source) = snapshot.source(&source_path) else {
                continue;
            };
            if warn_on_sibling_collisions {
                push_sibling_collision_warning(&mut diagnostics, &source_path, self.in_place);
            }

            let environment = snapshot.project_type_environment(&source_path);
            let emission = if source_path
                .extension()
                .is_some_and(|extension| extension == "tdialogue")
            {
                tua_core::emit::emit_dialogue_source(&source_path, source)
            } else {
                match environment.as_ref() {
                    Some(environment) => emit_tua_source_with_workspace_environment_artifact(
                        &source_path,
                        source,
                        annotation_mode,
                        &self.workspace,
                        environment,
                    ),
                    None => emit_tua_source_with_workspace_artifact(
                        &source_path,
                        source,
                        annotation_mode,
                        &self.workspace,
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

            for output_path in output_paths_for_tua_source(&self.workspace, &source_path) {
                if tua_output_collisions.contains_key(&output_path) {
                    continue;
                }

                match write_output(&self.output_guard, &output_path, output.clone()) {
                    Ok(()) => {
                        emitted += 1;

                        if self.workspace.config().emit_maps {
                            if let Err(diagnostic) = write_source_map(
                                self.output_guard.root(),
                                &self.cwd,
                                &source_path,
                                &output_path,
                                &emission.provenance,
                            ) {
                                diagnostics.push(diagnostic);
                            }
                        } else {
                            remove_source_maps(&self.output_guard, &output_path, &mut diagnostics);
                        }
                    }
                    Err(diagnostic) => diagnostics.push(diagnostic),
                }
            }
        }

        for source_path in asset_paths {
            if unused_model_asset(&self.unused_models, &source_path) {
                continue;
            }
            if invalid_catalogs
                && self.workspace.config().i18n.catalogs.iter().any(|catalog| {
                    self.workspace.primary_source_root().join(&catalog.path) == source_path
                })
            {
                continue;
            }
            if source_path
                .extension()
                .and_then(|extension| extension.to_str())
                == Some("lua")
            {
                if let Some(source) = snapshot.source(&source_path) {
                    collect_required_bundled_runtimes(source, &mut required_bundled_runtimes);
                }
            }
            if self.in_place {
                continue;
            }
            let output_path = output_path_for_asset(&self.workspace, &source_path);

            if let Some(tua_source_path) =
                colliding_tua_source_for_asset(&source_path, &self.workspace.config().extension)
            {
                diagnostics.push(output_collision_diagnostic(
                    &source_path,
                    &tua_source_path,
                    self.in_place,
                ));
                continue;
            }

            match copy_output(&self.output_guard, &source_path, &output_path) {
                Ok(()) => emitted += 1,
                Err(diagnostic) => diagnostics.push(diagnostic),
            }
        }

        super::retain_scene_extensions(
            &mut required_bundled_runtimes,
            self.workspace.config().scene3d.enabled,
        );
        write_required_bundled_runtimes(
            &self.output_guard,
            &self.workspace,
            &self.out_dir,
            &required_bundled_runtimes,
            None,
            &mut emitted,
            &mut diagnostics,
        );

        BuildOutcome {
            emitted,
            diagnostics,
            shader_dependencies: self.shader_dependencies(snapshot),
            ..BuildOutcome::default()
        }
    }
    fn shader_dependencies(&self, snapshot: &tua_core::AnalysisSnapshot) -> Vec<ShaderDependency> {
        let mut dependencies = BTreeSet::new();
        for asset in snapshot.asset_inventory().assets {
            if asset.category != tua_core::AssetCategory::Shader
                || !asset.path.starts_with(self.workspace.primary_source_root())
            {
                continue;
            }
            let shader = output_path_for_asset(&self.workspace, &asset.path);
            let Ok(shader) = shader.strip_prefix(&self.out_dir) else {
                continue;
            };
            for reference in asset.references {
                if reference.loader_kind != tua_core::AssetLoaderKind::Shader
                    || !reference
                        .path
                        .starts_with(self.workspace.primary_source_root())
                {
                    continue;
                }
                let outputs =
                    if SourceKind::for_path(&reference.path, &self.workspace.config().extension)
                        == SourceKind::Tua
                    {
                        output_paths_for_tua_source(&self.workspace, &reference.path)
                    } else {
                        vec![output_path_for_asset(&self.workspace, &reference.path)]
                    };
                for output in outputs {
                    if let Ok(module) = output.strip_prefix(&self.out_dir) {
                        dependencies.insert(ShaderDependency {
                            shader: shader.to_string_lossy().replace('\\', "/"),
                            module: module.to_string_lossy().replace('\\', "/"),
                        });
                    }
                }
            }
        }
        dependencies.into_iter().collect()
    }
}

#[cfg(test)]
mod tests;
