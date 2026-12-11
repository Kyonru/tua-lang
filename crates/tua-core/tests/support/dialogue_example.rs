//! Exercise migrated authored examples through the same retained upstream
//! project analysis and shared emitter as the CLI, without writing output.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use tua_core::analysis::luau_definitions::{generate_project_definitions, project_luau_settings};
use tua_core::analysis::luau_project_config::effective_luau_config;
use tua_core::analysis::luau_spike::LuauStatus;
use tua_core::emit::adopted::emit_luau_project_module;
use tua_core::{
    load_config_from_dir, AnalysisHost, AnalysisSourceKind, DiagnosticSeverity, ProjectLanguage,
    ProjectSourceKind, ProjectWorkspace,
};

pub struct EmittedExample {
    pub root: PathBuf,
    pub preloads: String,
    pub main: String,
}

impl EmittedExample {
    // The context lifecycle fixture deliberately runs its oracle before
    // the emitted entry, while the other integration fixtures use this.
    #[allow(dead_code)]
    pub fn script(&self) -> String {
        format!("{}\n{}\n", self.preloads, self.main)
    }
}

pub fn emit_example(name: &str, overlays: &[(&str, &str)]) -> EmittedExample {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let example = root.join("examples/dialogue").join(name);
    let workspace =
        ProjectWorkspace::from_loaded(&example, load_config_from_dir(&example).unwrap());
    assert_eq!(workspace.config().language, ProjectLanguage::Luau);
    assert!(
        workspace.type_libraries().is_empty(),
        "fixture changed source ownership"
    );

    let mut host = AnalysisHost::with_config(workspace.config().clone());
    host.set_source_roots(workspace.source_roots().iter().cloned());
    host.set_output_roots(workspace.analysis_output_roots());
    host.set_asset_roots(workspace.asset_roots());
    host.set_module_path_workspaces([workspace.module_path_workspace()]);
    let mut sources = BTreeMap::<PathBuf, (ProjectSourceKind, String)>::new();
    let mut overlays = overlays.iter().copied().collect::<BTreeMap<_, _>>();
    for entry in fs::read_dir(workspace.primary_source_root()).unwrap() {
        let path = entry.unwrap().path();
        assert!(
            path.is_file(),
            "dialogue test fixture is no longer flat: {path:?}"
        );
        let role = workspace.source_classification(&path);
        let kind = match role {
            ProjectSourceKind::Typed => AnalysisSourceKind::Tua,
            ProjectSourceKind::Dialogue => AnalysisSourceKind::Dialogue,
            _ => panic!("Unexpected authored fixture kind {role:?}: {path:?}"),
        };
        let source =
            if let Some(overlay) = overlays.remove(path.file_name().unwrap().to_str().unwrap()) {
                overlay.to_owned()
            } else {
                fs::read_to_string(&path).unwrap()
            };
        host.set_file_with_kind(&path, source.clone(), kind);
        sources.insert(path, (role, source));
    }
    assert!(
        overlays.is_empty(),
        "Overlay did not identify an authored fixture"
    );

    let definitions = generate_project_definitions(workspace.config()).unwrap();
    let settings = project_luau_settings(workspace.config());
    let paths = host.file_paths();
    let config_sources = workspace
        .luau_config_sources(&paths, &BTreeMap::new())
        .unwrap();
    let effective = effective_luau_config(&workspace, &config_sources, &paths, &settings).unwrap();
    assert!(
        effective.diagnostics.is_empty(),
        "{:?}",
        effective.diagnostics
    );

    let mut preloads = "package.path = 'vendor/runtime/?.lua;' .. package.path\n".to_owned();
    let mut main = None;
    for (path, (role, source)) in sources {
        let analysis = host
            .luau_project_analysis(&workspace, &path, &[], &definitions, &effective, None)
            .unwrap_or_else(|error| panic!("{path:?}: {error:?}"));
        let diagnostics = host.luau_project_semantic_diagnostics(&analysis, &workspace);
        assert_eq!(
            analysis.analysis.status,
            LuauStatus::Checked,
            "{path:?}: {diagnostics:?}"
        );
        assert!(
            !diagnostics
                .iter()
                .any(|diagnostic| diagnostic.severity == DiagnosticSeverity::Error),
            "{path:?}: {diagnostics:?}"
        );
        let code = match role {
            ProjectSourceKind::Typed => {
                emit_luau_project_module(&path, &source, &workspace, &analysis)
                    .unwrap_or_else(|errors| panic!("{path:?}: {errors:?}"))
                    .lua
                    .code
            }
            ProjectSourceKind::Dialogue => {
                analysis
                    .emit_dialogue_module(&path)
                    .unwrap_or_else(|errors| panic!("{path:?}: {errors:?}"))
                    .code
            }
            _ => unreachable!("Fixture source admission above"),
        };
        if path == workspace.configured_main_source_path() {
            main = Some(code);
        } else {
            let module = workspace
                .module_name_for_path(&path)
                .expect("canonical fixture module key");
            preloads.push_str(&format!(
                "package.preload[{module:?}] = function()\n{code}\nend\n"
            ));
        }
    }
    EmittedExample {
        root,
        preloads,
        main: main.expect("configured main source was checked and emitted"),
    }
}
