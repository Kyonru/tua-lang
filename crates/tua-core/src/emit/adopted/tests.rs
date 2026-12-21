use std::path::PathBuf;

use crate::analysis::luau_definitions::{generate_project_definitions, project_luau_settings};
use crate::analysis::luau_project_config::effective_luau_config;
use crate::builtin_module::{game_helper_names, helper_names};
use crate::{
    AnalysisHost, DiagnosticSeverity, LoadedConfig, ProjectConfig, ProjectLanguage,
    ProjectWorkspace,
};

use super::*;

const THING: &str = "local thing = {}\nfunction thing.new()\n    return { mine = true }\nend\nfunction thing.update(_dt) end\nreturn thing\n";

/// One retained host, so each edit exercises the persistent native session.
struct Project {
    host: AnalysisHost,
    workspace: ProjectWorkspace,
}

impl Project {
    fn new(target: &str) -> Self {
        let config = ProjectConfig {
            language: ProjectLanguage::Luau,
            target: target.to_owned(),
            ..Default::default()
        };
        let root = Path::new("owned-globals");
        let workspace = ProjectWorkspace::from_loaded(
            root,
            LoadedConfig {
                path: root.join("tua.toml"),
                config: config.clone(),
                found: true,
            },
        );
        let mut host = AnalysisHost::new();
        host.set_config(config);
        host.set_module_path_workspaces([workspace.module_path_workspace()]);
        let mut project = Self { host, workspace };
        project.set("thing.lua", THING);
        project
    }

    fn path(&self, name: &str) -> PathBuf {
        self.workspace.primary_source_root().join(name)
    }

    fn set(&mut self, name: &str, source: &str) {
        self.host.set_file(self.path(name), source);
    }

    /// The emitted module, or the type and emission errors.
    fn emit(&self, name: &str) -> Result<String, Vec<String>> {
        let path = self.path(name);
        let source = self.host.source_text(&path).unwrap();
        let definitions = generate_project_definitions(self.workspace.config()).unwrap();
        let config = effective_luau_config(
            &self.workspace,
            &Default::default(),
            &self.host.file_paths(),
            &project_luau_settings(self.workspace.config()),
        )
        .unwrap();
        let analysis = self
            .host
            .luau_project_analysis(&self.workspace, &path, &[], &definitions, &config, None)
            .unwrap();
        let mut errors = self
            .host
            .luau_project_semantic_diagnostics(&analysis, &self.workspace)
            .iter()
            .filter(|diagnostic| diagnostic.severity == DiagnosticSeverity::Error)
            .map(|diagnostic| diagnostic.message.clone())
            .collect::<Vec<_>>();
        match emit_luau_project_module(&path, source, &self.workspace, &analysis) {
            Ok(emission) if errors.is_empty() => Ok(emission.lua.code),
            Ok(_) => Err(errors),
            Err(diagnostics) => {
                errors.extend(diagnostics.into_iter().map(|diagnostic| diagnostic.message));
                Err(errors)
            }
        }
    }
}

fn injected(code: &str, name: &str) -> bool {
    code.contains(&format!("local {name} = require(\"")) || {
        code.contains(&format!("local function {name}("))
    }
}

#[test]
fn project_globals_replace_every_builtin_helper() {
    for target in ["love11-luajit", "luajit"] {
        let mut project = Project::new(target);
        for name in helper_names() {
            project.set("main.tua", &format!("{name} = require(\"thing\")\n"));
            project.set(
                "other.tua",
                &format!(
                    "local function go()\n    local view = {name}.new()\n    print(view.mine)\n    {name}(\"any\", 1)\nend\nreturn go\n"
                ),
            );
            for module in ["main.tua", "other.tua"] {
                let code = project
                    .emit(module)
                    .unwrap_or_else(|errors| panic!("{target} {name} in {module}: {errors:?}"));
                assert!(!injected(&code, name), "{target} {name}: {code}");
            }
        }
    }
}

#[test]
fn builtin_helper_names_cover_every_declared_game_global() {
    let mut config = ProjectConfig {
        language: ProjectLanguage::Luau,
        target: "love11-luajit".to_owned(),
        ..Default::default()
    };
    config.scene3d.enabled = true;
    config.i18n.enabled = true;
    config.ecs.enabled = true;
    let definitions = generate_project_definitions(&config).unwrap();
    let helpers = helper_names().collect::<Vec<_>>();
    let declared = definitions
        .lines()
        .filter_map(|line| line.strip_prefix("declare "))
        .map(|line| line.strip_prefix("function ").unwrap_or(line))
        .filter_map(|line| line.split([':', '(', '<', ' ']).next())
        .filter(|name| !["love", "extern", "class"].contains(name))
        .collect::<Vec<_>>();
    assert!(declared.contains(&"Camera") && declared.contains(&"image"));
    for name in declared {
        assert!(helpers.contains(&name), "{name} is missing");
    }
    for name in game_helper_names() {
        assert!(helper_runtime_enabled(&config, name), "{name}");
    }
}

fn helper_runtime_enabled(config: &ProjectConfig, name: &str) -> bool {
    qualified_game_runtime(config, name).is_some()
}

#[test]
fn ownership_follows_edits_to_the_defining_file() {
    let mut project = Project::new("love11-luajit");
    project.set(
        "scene.tua",
        "local function step(dt: number)\n    Tween.update(dt)\nend\nreturn step\n",
    );
    for (source, builtin) in [
        ("return {}\n", true),
        ("function Tween() end\n", false),
        ("Tween = {}\n", false),
        ("local Tween = {}\nreturn Tween\n", true),
        ("_G.Tween = {}\n", false),
        ("Other = {}\n", true),
        ("Tween = Tween or require(\"thing\")\n", false),
        ("Tween.extra = 1\n", true),
        (
            "local function load()\n    Tween = {}\nend\nreturn load\n",
            false,
        ),
        ("", true),
    ] {
        project.set("globals.lua", source);
        let code = project
            .emit("scene.tua")
            .unwrap_or_else(|errors| panic!("{source}: {errors:?}"));
        assert_eq!(injected(&code, "Tween"), builtin, "{source}: {code}");
    }

    // The built-in's own contract is back once nothing in the project owns it.
    project.set(
        "scene.tua",
        "local function step()\n    Tween.missing()\nend\nreturn step\n",
    );
    let errors = project.emit("scene.tua").unwrap_err();
    assert!(
        errors.iter().any(|error| error.contains("missing")),
        "{errors:?}"
    );
    project.set("globals.lua", "Tween = require(\"thing\")\n");
    project.emit("scene.tua").unwrap();
}

#[test]
fn copying_a_helper_onto_itself_does_not_own_the_name() {
    let mut project = Project::new("love11-luajit");
    project.set("main.tua", "Camera = Camera\n");
    let errors = project.emit("main.tua").unwrap_err();
    assert!(
        errors
            .iter()
            .any(|error| error.contains("Cannot inject host helper Camera")),
        "{errors:?}"
    );
    // An asset loader is a local function, so the same copy stays harmless.
    project.set("main.tua", "font = font\n");
    assert!(injected(&project.emit("main.tua").unwrap(), "font"));
    // Neither does a computed write, whose name is unknown.
    project.set(
        "globals.lua",
        "local function set(name, value)\n    _G[name] = value\nend\nreturn set\n",
    );
    assert!(injected(&project.emit("main.tua").unwrap(), "font"));
}

#[test]
fn a_test_stand_in_does_not_take_a_helper_from_the_game() {
    let mut project = Project::new("love11-luajit");
    project.set(
        "main.tua",
        "local function load(): Font\n    return font(\"a.ttf\", 12)\nend\nreturn load\n",
    );
    project.set(
        "main_spec.tua",
        "font = function(_size)\n    return {}\nend\nCamera = {}\n",
    );
    assert!(injected(&project.emit("main.tua").unwrap(), "font"));
    project.set("main.tua", "return Camera.new()\n");
    assert!(injected(&project.emit("main.tua").unwrap(), "Camera"));
}

#[test]
fn a_project_signal_is_not_read_as_a_signal_bus() {
    let mut project = Project::new("love11-luajit");
    let scene = "local bus = signal()\nbus:on(\"hit\", function(amount: number)\n    print(amount)\nend)\nbus:emit(\"hit\", \"ten\")\nreturn bus\n";
    project.set("scene.tua", scene);
    project.set("main.tua", "return {}\n");
    let errors = project.emit("scene.tua").unwrap_err();
    assert!(!errors.is_empty(), "the built-in checks event payloads");
    project.set("main.tua", "signal = require(\"thing\")\n");
    let code = project.emit("scene.tua").unwrap();
    assert!(!injected(&code, "signal"), "{code}");
    project.set("main.tua", "return {}\n");
    assert!(project.emit("scene.tua").is_err());
}
