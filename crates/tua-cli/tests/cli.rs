mod support;

use std::ffi::OsString;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process;
use std::process::Command;
use std::process::Output;
use std::process::Stdio;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};
use tua_core::{CONFIG_FILE, DEFAULT_CONFIG_TEXT, DEFAULT_MAIN_TEXT};

fn tua() -> Command {
    support::tua()
}

fn diagnostic_project_config(config: &str) -> String {
    format!("language = \"luau\"\n{config}")
}

fn type_mismatch_code() -> &'static str {
    "TL1100"
}

struct TempDir {
    path: PathBuf,
}

struct CapturedChildStdout {
    ready: std::sync::mpsc::Receiver<()>,
    reader: thread::JoinHandle<Vec<u8>>,
}

impl CapturedChildStdout {
    fn wait_for_watch_ready(child: &mut process::Child, failure_message: &str) -> Self {
        let capture = Self::start(child, "initial build:");
        capture
            .ready
            .recv_timeout(Duration::from_secs(10))
            .unwrap_or_else(|_| panic!("{failure_message}"));
        capture
    }

    fn start(child: &mut process::Child, readiness_marker: &str) -> Self {
        let stdout = child.stdout.take().expect("child stdout should be piped");
        let readiness_marker = readiness_marker.to_owned();
        let (ready_sender, ready) = std::sync::mpsc::channel();
        let reader = thread::spawn(move || {
            let mut stdout = BufReader::new(stdout);
            let mut captured = Vec::new();
            let mut ready_sender = Some(ready_sender);

            loop {
                let mut line = Vec::new();
                let read = stdout
                    .read_until(b'\n', &mut line)
                    .expect("failed to read child stdout");
                if read == 0 {
                    break;
                }

                if ready_sender.is_some()
                    && String::from_utf8_lossy(&line).contains(&readiness_marker)
                {
                    if let Some(sender) = ready_sender.take() {
                        let _ = sender.send(());
                    }
                }
                captured.extend_from_slice(&line);
            }

            captured
        });

        Self { ready, reader }
    }

    fn finish(self) -> Vec<u8> {
        self.reader.join().expect("child stdout reader panicked")
    }
}

impl TempDir {
    fn new(name: &str) -> Self {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after Unix epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!("tua-cli-{name}-{}-{unique}", process::id()));

        fs::create_dir_all(&path).expect("failed to create temp dir");

        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[test]
fn native_table_operations_keep_record_and_grouped_index_diagnostics() {
    let temp = TempDir::new("native-table-operations");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .unwrap();
    fs::create_dir_all(temp.path().join("src")).unwrap();
    let path = temp.path().join("src/main.tua");
    let source = r#"local items = { 1, 2 }
table.insert(items, #(items), 3) -- warning
table.insert(items, (#items), 3)
table.insert(items, #(items) + 1, 3) -- warning
table.remove(items, #(items) - 1) -- warning

local record = { hp = 1 }
print(#record) -- warning
ipairs(record) -- warning

local withArray = { hp = 1 }
withArray[1] = 2
print(#withArray)
ipairs(withArray)

local withLength = { hp = 1 }
setmetatable(withLength, {
  __len = function(_self)
    return 1
  end,
})
print(#withLength)

do
  local table = { insert = function(_items, _index, _value) end }
  table.insert(items, #(items), 3)
  local function ipairs(value)
    print(value)
  end
  local custom = { hp = 1 }
  ipairs(custom)
end
"#;
    let diagnostics = |text: &str| {
        fs::write(&path, text).unwrap();
        let output = tua().arg("lint").current_dir(temp.path()).output().unwrap();
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        )
    };
    let output = diagnostics(source);
    let warnings = output
        .lines()
        .filter(|line| line.contains("TL4047:"))
        .collect::<Vec<_>>();
    let expected = source
        .lines()
        .enumerate()
        .filter(|(_, text)| text.ends_with("-- warning"));
    assert_eq!(warnings.len(), 5, "{output}");
    for (line, _) in expected {
        let location = format!("main.tua:{}:", line + 1);
        assert!(
            warnings.iter().any(|warning| warning.contains(&location)),
            "{output}"
        );
    }

    let suppressed = diagnostics(&format!("--!nolint TableOperations\n{source}"));
    assert!(!suppressed.contains("TL4047:"), "{suppressed}");
}

#[test]
fn help_prints_command_list() {
    let output = tua()
        .arg("--help")
        .output()
        .expect("failed to run tua --help");

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");

    for command in [
        "init",
        "check",
        "fmt",
        "lint",
        "build",
        "traceback",
        "watch",
        "lsp",
    ] {
        assert!(stdout.contains(command), "missing command `{command}`");
    }

    assert!(stdout.contains("--emit-on-error"));
    assert!(stdout.contains("--check"));
    assert!(stdout.contains("--strict"));
    assert!(stdout.contains("--maps"));
}

#[test]
fn unknown_command_exits_with_useful_error() {
    let output = tua()
        .arg("compile")
        .output()
        .expect("failed to run tua compile");

    assert!(!output.status.success());

    let stderr = String::from_utf8(output.stderr).expect("stderr should be valid UTF-8");

    assert!(stderr.contains("unknown command `compile`"));
    assert!(stderr.contains("tua --help"));
}

#[test]
fn invalid_flag_exits_with_useful_error() {
    let output = tua()
        .args(["check", "--emit-on-error"])
        .output()
        .expect("failed to run tua check --emit-on-error");

    assert!(!output.status.success());

    let stderr = String::from_utf8(output.stderr).expect("stderr should be valid UTF-8");

    assert!(stderr.contains("only valid with `tua build`"));
    assert!(stderr.contains("tua --help"));
}

#[test]
fn build_rejects_output_outside_project_root() {
    let temp = TempDir::new("outside-output");
    let project = temp.path().join("project");
    let outside = temp.path().join("outside");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::create_dir_all(&outside).unwrap();
    fs::write(project.join("src/main.tua"), "local value: number = 1\n").unwrap();
    fs::write(
        project.join(CONFIG_FILE),
        DEFAULT_CONFIG_TEXT.replace("out = \"build\"", "out = \"../outside\""),
    )
    .unwrap();

    let output = tua().arg("build").current_dir(&project).output().unwrap();

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("escaped the project root"));
    assert!(!outside.join("main.lua").exists());
}

#[cfg(unix)]
#[test]
fn build_rejects_symlinked_output_component() {
    use std::os::unix::fs::symlink;

    let temp = TempDir::new("symlink-output");
    let project = temp.path().join("project");
    let outside = temp.path().join("outside");
    fs::create_dir_all(project.join("src/pkg")).unwrap();
    fs::create_dir_all(project.join("build")).unwrap();
    fs::create_dir_all(&outside).unwrap();
    fs::write(
        project.join("src/pkg/main.tua"),
        "local value: number = 1\n",
    )
    .unwrap();
    fs::write(
        project.join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .unwrap();
    symlink(&outside, project.join("build/pkg")).unwrap();

    let output = tua().arg("build").current_dir(&project).output().unwrap();

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("crosses a symbolic link"));
    assert!(!outside.join("main.lua").exists());
}

#[test]
fn init_creates_default_project_files() {
    let temp = TempDir::new("init");
    let output = tua()
        .arg("init")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua init");

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");

    assert!(stdout.contains("initialized tua project"));
    assert!(stdout.contains("created tua.toml"));
    assert!(stdout.contains("created src/"));
    assert!(stdout.contains("created src/main.tua"));
    assert!(stdout.contains("created .gitignore"));
    assert_eq!(
        fs::read_to_string(temp.path().join(CONFIG_FILE)).expect("failed to read config"),
        format!("language = \"luau\"\n{DEFAULT_CONFIG_TEXT}")
    );
    assert!(DEFAULT_CONFIG_TEXT.contains("package_pipelines = []"));
    assert!(temp.path().join("src").is_dir());
    assert_eq!(
        fs::read_to_string(temp.path().join("src/main.tua")).expect("failed to read main"),
        DEFAULT_MAIN_TEXT
    );
    assert_eq!(
        fs::read_to_string(temp.path().join(".gitignore")).expect("failed to read gitignore"),
        "# Tua generated files\n/build/\n/dist/\n/.tua/\n"
    );
}

#[test]
fn actions_init_adds_a_reviewable_workflow_without_overwriting_it() {
    let temp = TempDir::new("actions-init");
    let missing = tua()
        .args(["actions", "init"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("tua init"));

    let initialized = tua().arg("init").current_dir(temp.path()).output().unwrap();
    assert!(initialized.status.success(), "{initialized:?}");
    let added = tua()
        .args(["actions", "init"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(added.status.success(), "{added:?}");
    let workflow_path = temp.path().join(".github/workflows/tua-game.yml");
    let workflow = fs::read_to_string(&workflow_path).unwrap();
    assert!(!workflow.contains("@TUA_VERSION@"));
    assert!(workflow.contains(&format!("version=\"{}\"", env!("CARGO_PKG_VERSION"))));
    assert!(workflow.contains("tua-${version}-x86_64-unknown-linux-gnu.tar.gz"));
    assert!(workflow.contains("https://github.com/Kyonru/tua/releases/download/v${version}"));
    assert!(workflow.contains("sha256sum --check \"$archive.sha256\""));
    assert!(workflow.contains("gh attestation verify"));
    assert!(workflow.contains(r#"source_repo="Kyonru/tua""#));
    assert!(workflow.contains(r#"if [[ "$version" == "1.0.0" ]]; then"#));
    assert!(workflow.contains(r#"source_repo="Kyonru/tua-lang""#));
    assert!(workflow.contains(r#"--repo "$source_repo""#));
    assert!(workflow.contains(r#"--signer-workflow "$source_repo/.github/workflows/release.yml""#));
    assert!(!workflow.contains("--source-ref"));
    assert!(workflow.contains("test \"$(\"$cli\" --version)\" = \"tua ${version}\""));
    assert!(workflow.contains("tua package --target love"));
    assert!(!workflow.contains("cargo install"));
    assert!(workflow.contains("actions/upload-artifact@"));
    assert!(workflow.contains("actions/download-artifact@"));
    assert!(workflow.contains("gh release create"));
    assert!(workflow.contains("--draft --generate-notes --verify-tag"));
    assert!(workflow.contains("if: startsWith(github.ref, 'refs/tags/v')"));
    assert!(workflow.contains("contents: read"));
    assert!(workflow.contains("attestations: read"));
    assert!(workflow.contains("contents: write"));

    fs::write(&workflow_path, "# my own workflow\n").unwrap();
    let repeated = tua()
        .args(["actions", "init"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(repeated.status.success(), "{repeated:?}");
    assert!(String::from_utf8_lossy(&repeated.stdout).contains("left unchanged"));
    assert_eq!(
        fs::read_to_string(workflow_path).unwrap(),
        "# my own workflow\n"
    );
}

#[cfg(unix)]
#[test]
fn actions_init_refuses_a_symlinked_workflow_directory() {
    use std::os::unix::fs::symlink;

    let temp = TempDir::new("actions-symlink");
    let outside = TempDir::new("actions-outside");
    assert!(tua()
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap()
        .status
        .success());
    symlink(outside.path(), temp.path().join(".github")).unwrap();
    let result = tua()
        .args(["actions", "init"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("symbolic link"));
    assert!(!outside.path().join("workflows/tua-game.yml").exists());
}

// `tua level new --terrain` gives a project an island to build on: a height
// map, ground colors, an LDtk project with starter objects over the preview,
// and the pipeline that bakes them, typed for the game.
#[test]
fn level_new_starts_a_terrain_level_that_builds() {
    let temp = TempDir::new("level-new-terrain");
    let root = temp.path();
    let initialized = tua().arg("init").current_dir(root).output().unwrap();
    assert!(initialized.status.success(), "{initialized:?}");
    let created = tua()
        .args(["level", "new", "island", "--terrain"])
        .current_dir(root)
        .output()
        .unwrap();
    assert!(created.status.success(), "{created:?}");
    let stdout = String::from_utf8_lossy(&created.stdout);
    assert!(
        stdout.contains("created maps/island-height.png")
            && stdout.contains("created maps/island-path.png"),
        "{stdout}"
    );
    assert!(
        stdout.contains("require(\"generated.island.level\")"),
        "{stdout}"
    );
    assert!(fs::read_to_string(root.join(".gitignore"))
        .unwrap()
        .contains("/src/generated/"));
    let ldtk: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("maps/island.ldtk")).unwrap()).unwrap();
    assert_eq!(
        ldtk["levels"][0]["bgRelPath"],
        "../src/generated/island/preview.png"
    );
    // Objects sit above an empty Terrain layer for painting terraces, and
    // an empty Ground layer for painting paths with the path tiles.
    let layers = &ldtk["levels"][0]["layerInstances"];
    assert_eq!(layers[0]["__identifier"], "Objects");
    assert_eq!(layers[1]["__identifier"], "Terrain");
    assert_eq!(layers[1]["intGridCsv"].as_array().unwrap().len(), 32 * 32);
    assert_eq!(layers[2]["__identifier"], "Ground");
    assert_eq!(layers[2]["autoLayerTiles"], serde_json::json!([]));
    let tileset = &ldtk["defs"]["tilesets"][0];
    assert_eq!(tileset["relPath"], "island-path.png");
    assert_eq!(layers[2]["__tilesetDefUid"], tileset["uid"]);
    assert_eq!(
        ldtk["defs"]["layers"][2]["autoRuleGroups"][0]["rules"]
            .as_array()
            .unwrap()
            .len(),
        5
    );
    let values: Vec<&str> = ldtk["defs"]["layers"][1]["intGridValues"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value["identifier"].as_str().unwrap())
        .collect();
    assert_eq!(values, ["Slope", "Ramp", "Wall"]);

    fs::write(
        root.join("src/main.tua"),
        "local island = require(\"generated.island.level\")\nlocal start: island.Placement = island.placed.start[1]\nassert(#island.placed.tree == 4 and #island.placed.rock == 2)\nassert(start.headingDegrees == 270 and start.x == 0.5 and start.z == 7.5)\nassert(island.heightMap.low == -2 and island.heightMap.high == 8 and island.water == 0)\nassert(#island.ground.bands == 5)\nassert(island.terrace.step == 1 and island.terrace.hardnessMap == \"generated/island/hardness.png\")\nassert(island.ground.paint == \"generated/island/ground.png\")\nprint(\"island ok\")\n",
    )
    .unwrap();
    let built = tua().arg("build").current_dir(root).output().unwrap();
    assert!(built.status.success(), "{built:?}");
    let info = fs::read_to_string(root.join("src/generated/island/level-info.txt")).unwrap();
    assert!(info.contains("Grid 32 x 32"), "{info}");
    assert!(
        info.contains("preview: 512 x 512 pixels, 16 per cell")
            && info.contains(
                "terrace hardness: island.ldtk [Island] Terrain, 0 of 1024 cells painted"
            )
            && info.contains("ground paint: the LDtk ground layers, 512 x 512 pixels"),
        "{info}"
    );
    let preview = png::Decoder::new(std::io::BufReader::new(
        fs::File::open(root.join("src/generated/island/preview.png")).unwrap(),
    ))
    .read_info()
    .unwrap();
    assert_eq!((preview.info().width, preview.info().height), (512, 512));
    if let Some(lua) = working_lua_runtime() {
        let run = Command::new(lua)
            .arg("main.lua")
            .current_dir(root.join("build"))
            .output()
            .unwrap();
        assert!(run.status.success(), "{run:?}");
        assert!(String::from_utf8_lossy(&run.stdout).contains("island ok"));
    }
}

// Without `--terrain`, the level's world units are LDtk's pixels, and the
// pipeline joins one the project already has.
#[test]
fn level_new_starts_a_plain_level_beside_other_pipelines() {
    let temp = TempDir::new("level-new-plain");
    let root = temp.path();
    assert!(tua()
        .arg("init")
        .current_dir(root)
        .output()
        .unwrap()
        .status
        .success());
    let config = fs::read_to_string(root.join(CONFIG_FILE)).unwrap();
    fs::write(
        root.join(CONFIG_FILE),
        config.replace(
            "asset_pipelines = []",
            "asset_pipelines = [{ name = \"art\", command = [\"true\"], inputs = [\"art/*\"], output = \"src/art\" }]",
        ),
    )
    .unwrap();
    let created = tua()
        .args(["level", "new", "cave_2"])
        .current_dir(root)
        .output()
        .unwrap();
    assert!(created.status.success(), "{created:?}");
    assert!(!root.join("maps/cave_2-height.png").exists());
    let config = fs::read_to_string(root.join(CONFIG_FILE)).unwrap();
    let art =
        "{ name = \"art\", command = [\"true\"], inputs = [\"art/*\"], output = \"src/art\" }, ";
    assert!(config.contains(art), "{config}");
    assert!(
        config.contains("{ name = \"cave_2\", builtin = \"level\""),
        "{config}"
    );
    // The art pipeline has no inputs to build from.
    fs::write(root.join(CONFIG_FILE), config.replace(art, "")).unwrap();

    fs::write(
        root.join("src/main.tua"),
        "local cave = require(\"generated.cave_2.level\")\nlocal start = cave.placed.start[1]\nassert(start.x == 72 and start.z == 152 and #cave.placed.tree == 2)\nprint(\"cave ok\")\n",
    )
    .unwrap();
    let built = tua().arg("build").current_dir(root).output().unwrap();
    assert!(built.status.success(), "{built:?}");
    if let Some(lua) = working_lua_runtime() {
        let run = Command::new(lua)
            .arg("main.lua")
            .current_dir(root.join("build"))
            .output()
            .unwrap();
        assert!(run.status.success(), "{run:?}");
        assert!(String::from_utf8_lossy(&run.stdout).contains("cave ok"));
    }
}

#[test]
fn level_new_rejects_overlapping_pipeline_roots_before_writing() {
    let temp = TempDir::new("level-new-overlap");
    let root = temp.path();
    fs::create_dir(root.join("src")).unwrap();
    for output in [
        "src/generated",
        "./src/generated/lake",
        "src/generated/lake/",
        "src/generated/lake/sub",
    ] {
        let config = format!(
            r#"source = "src"
[[asset_pipelines]]
name = "tools"
builtin = "level"
inputs = ["maps/other.json"]
output = "{output}"
"#
        );
        fs::write(root.join(CONFIG_FILE), &config).unwrap();
        let result = tua()
            .args(["level", "new", "lake"])
            .current_dir(root)
            .output()
            .unwrap();
        assert!(!result.status.success(), "{result:?}");
        assert!(
            String::from_utf8_lossy(&result.stderr).contains("overlaps"),
            "{result:?}"
        );
        assert_eq!(fs::read_to_string(root.join(CONFIG_FILE)).unwrap(), config);
        assert!(!root.join("maps").exists());
        assert!(!root.join(".gitignore").exists());
    }
}

#[test]
fn level_new_can_retry_after_an_ignore_error_and_compile_a_keyword_level() {
    let temp = TempDir::new("level-new-ignore");
    let root = temp.path();
    let config = "source = \"src\"\n";
    fs::write(root.join(CONFIG_FILE), config).unwrap();
    fs::create_dir(root.join("src")).unwrap();
    fs::create_dir(root.join(".gitignore")).unwrap();
    let create = || {
        tua()
            .args(["level", "new", "end", "--terrain"])
            .current_dir(root)
            .output()
            .unwrap()
    };
    let failed = create();
    assert!(!failed.status.success());
    assert!(String::from_utf8_lossy(&failed.stderr).contains(".gitignore"));
    assert_eq!(fs::read_to_string(root.join(CONFIG_FILE)).unwrap(), config);
    assert!(!root.join("maps").exists());

    fs::remove_dir(root.join(".gitignore")).unwrap();
    let created = create();
    assert!(created.status.success(), "{created:?}");
    let stdout = String::from_utf8(created.stdout).unwrap();
    let snippet = stdout.split('`').find(|s| s.starts_with("local ")).unwrap();
    assert!(snippet.contains("generated.end.level"));
    fs::write(root.join("src/main.tua"), format!("{snippet}\n")).unwrap();
    let built = tua().arg("build").current_dir(root).output().unwrap();
    assert!(built.status.success(), "{built:?}");
}

// A second run, or a maps folder that leads elsewhere, changes nothing.
#[test]
fn level_new_never_replaces_a_file() {
    let temp = TempDir::new("level-new-again");
    let root = temp.path();
    let missing = tua()
        .args(["level", "new", "island"])
        .current_dir(root)
        .output()
        .unwrap();
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("tua init"));
    assert!(tua()
        .arg("init")
        .current_dir(root)
        .output()
        .unwrap()
        .status
        .success());
    let bad = tua()
        .args(["level", "new", "My-Island"])
        .current_dir(root)
        .output()
        .unwrap();
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("lowercase letters"));
    assert!(tua()
        .args(["level", "new", "island"])
        .current_dir(root)
        .output()
        .unwrap()
        .status
        .success());
    fs::write(root.join("maps/island.ldtk"), "my edits").unwrap();
    let config = fs::read_to_string(root.join(CONFIG_FILE)).unwrap();
    let again = tua()
        .args(["level", "new", "island", "--terrain"])
        .current_dir(root)
        .output()
        .unwrap();
    assert!(!again.status.success());
    assert!(String::from_utf8_lossy(&again.stderr).contains("maps/island.json already exists"));
    assert_eq!(fs::read_to_string(root.join(CONFIG_FILE)).unwrap(), config);
    assert_eq!(
        fs::read_to_string(root.join("maps/island.ldtk")).unwrap(),
        "my edits"
    );
    assert!(!root.join("maps/island-height.png").exists());

    #[cfg(unix)]
    {
        let outside = TempDir::new("level-new-outside");
        fs::rename(root.join("maps"), root.join("old-maps")).unwrap();
        std::os::unix::fs::symlink(outside.path(), root.join("maps")).unwrap();
        let linked = tua()
            .args(["level", "new", "cave"])
            .current_dir(root)
            .output()
            .unwrap();
        assert!(!linked.status.success());
        assert!(String::from_utf8_lossy(&linked.stderr).contains("symbolic link"));
        assert!(fs::read_dir(outside.path()).unwrap().next().is_none());
    }
}

#[test]
fn init_updates_an_existing_gitignore() {
    let temp = TempDir::new("init-existing-gitignore");
    let gitignore_path = temp.path().join(".gitignore");
    fs::write(&gitignore_path, "node_modules/\n/dist/\n")
        .expect("failed to write existing gitignore");

    let output = tua()
        .arg("init")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua init");

    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("updated .gitignore"));
    assert_eq!(
        fs::read_to_string(gitignore_path).expect("failed to read gitignore"),
        "node_modules/\n/dist/\n\n# Tua generated files\n/build/\n/.tua/\n"
    );
}

#[test]
fn init_help_is_contextual() {
    let output = tua()
        .args(["init", "--help"])
        .output()
        .expect("failed to run tua init --help");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("tua init - create a Tua project"));
    assert!(stdout.contains("Usage:\n  tua init"));
    assert!(stdout.contains("adds generated folders to .gitignore"));
    assert!(!stdout.contains("Commands:"));
}

#[test]
fn init_does_not_overwrite_existing_config() {
    let temp = TempDir::new("init-existing");
    let config_path = temp.path().join(CONFIG_FILE);
    let existing = "source = \"custom\"\n";

    fs::write(&config_path, existing).expect("failed to write existing config");

    let output = tua()
        .arg("init")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua init");

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");

    assert!(stdout.contains("left unchanged"));
    assert_eq!(
        fs::read_to_string(config_path).expect("failed to read config"),
        existing
    );
    assert!(temp.path().join("src").is_dir());
    assert_eq!(
        fs::read_to_string(temp.path().join("src/main.tua")).expect("failed to read main"),
        DEFAULT_MAIN_TEXT
    );
}

#[test]
fn init_does_not_overwrite_existing_main() {
    let temp = TempDir::new("init-existing-main");
    let source_dir = temp.path().join("src");
    let main_path = source_dir.join("main.tua");
    let existing = "print(\"custom\")\n";

    fs::create_dir_all(&source_dir).expect("failed to create source dir");
    fs::write(&main_path, existing).expect("failed to write existing main");

    let output = tua()
        .arg("init")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua init");

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");

    assert!(stdout.contains("src/ already exists"));
    assert!(stdout.contains("src/main.tua already exists; left unchanged"));
    assert_eq!(
        fs::read_to_string(main_path).expect("failed to read main"),
        existing
    );
}

#[test]
fn builtin_tween_checks_bundles_and_yields_to_a_project_runtime() {
    let temp = TempDir::new("builtin-tween");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"local banner = { alpha = 0 }

function love.load()
  tween.to(banner, 0.5, { alpha = 1 }):ease("quadout")
end

function love.update(dt: number)
  tween.update(dt)
end
"#,
    )
    .expect("failed to write main source");

    let build = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");
    assert!(build.status.success(), "{build:?}");
    let main = fs::read_to_string(temp.path().join("build/main.lua")).expect("main.lua");
    assert!(
        main.starts_with("local tween = require(\"tuatween\")\n"),
        "{main}"
    );
    let runtime =
        fs::read_to_string(temp.path().join("build/tuatween.lua")).expect("bundled tuatween");
    assert!(runtime.contains("Copyright (c) 2016 rxi"));

    fs::write(
        temp.path().join("src/tuatween.lua"),
        "return { custom = true }\n",
    )
    .expect("failed to write project runtime");
    fs::remove_file(temp.path().join("build/tuatween.lua")).expect("remove bundled copy");
    let build = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to rebuild");
    assert!(build.status.success(), "{build:?}");
    assert_eq!(
        fs::read_to_string(temp.path().join("build/tuatween.lua")).expect("project tuatween"),
        "return { custom = true }\n"
    );

    fs::write(
        temp.path().join("src/main.tua"),
        "tween.to({ x = 0 }, 1, { x = 1 }):ease(\"bounce\")\n",
    )
    .expect("failed to write misuse");
    let check = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua check");
    assert!(!check.status.success());
    let diagnostics = String::from_utf8(check.stderr).unwrap();
    let expected = r#"main.tua:1:40 error TL1100: Type '"bounce"' could not be converted"#;
    assert!(diagnostics.contains(expected), "{diagnostics}");
}

#[test]
fn scene3d_box_example_is_typed_and_only_bundled_on_use() {
    let temp = TempDir::new("scene3d-box");
    fs::create_dir_all(temp.path().join("src")).unwrap();
    let config = format!("language = \"luau\"\n{DEFAULT_CONFIG_TEXT}");
    fs::write(temp.path().join(CONFIG_FILE), &config).unwrap();
    let main = temp.path().join("src/main.tua");
    let build = || {
        tua()
            .arg("build")
            .current_dir(temp.path())
            .output()
            .unwrap()
    };
    fs::write(&main, "print(42)\n").unwrap();
    assert!(build().status.success());
    assert!(!temp.path().join("build/tuascene3d.lua").exists());
    assert!(!temp.path().join("build/tuascene3d_ramp_sweep.lua").exists());
    assert!(!temp
        .path()
        .join("build/tuascene3d_terrain_sweep.lua")
        .exists());
    assert!(!temp
        .path()
        .join("build/tuascene3d_heightfield.lua")
        .exists());

    fs::write(
        &main,
        "local Scene3D = { value = 42 }\nassert(Scene3D.value == 42)\n",
    )
    .unwrap();
    let shadowed = build();
    assert!(
        shadowed.status.success(),
        "{}",
        String::from_utf8_lossy(&shadowed.stderr)
    );
    assert!(!String::from_utf8_lossy(&shadowed.stderr).contains("[scene3d]"));
    assert!(!temp.path().join("build/tuascene3d.lua").exists());

    support::copy_dir_all(
        &support::example_root("3d/scene3d").join("src"),
        &temp.path().join("src"),
    )
    .unwrap();
    for disabled in [
        tua()
            .arg("check")
            .current_dir(temp.path())
            .output()
            .unwrap(),
        build(),
    ] {
        assert!(!disabled.status.success());
        assert!(
            String::from_utf8_lossy(&disabled.stderr).contains("[scene3d]"),
            "disabled Scene3D needs actionable config guidance: {:?}",
            disabled
        );
    }
    assert!(!temp.path().join("build/tuascene3d.lua").exists());
    assert!(!temp.path().join("build/tuascene3d_ramp_sweep.lua").exists());
    assert!(!temp
        .path()
        .join("build/tuascene3d_terrain_sweep.lua")
        .exists());
    assert!(!temp
        .path()
        .join("build/tuascene3d_heightfield.lua")
        .exists());

    let enabled = format!("{config}\n[scene3d]\nenabled = true\n");
    fs::write(temp.path().join(CONFIG_FILE), enabled).unwrap();
    let output = build();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(temp.path().join("build/tuascene3d.lua").is_file());
    assert!(temp
        .path()
        .join("build/tuascene3d_ramp_sweep.lua")
        .is_file());
    assert!(temp
        .path()
        .join("build/tuascene3d_terrain_sweep.lua")
        .is_file());
    let water_file = temp.path().join("build/tuascene3d_water.lua");
    let foliage_file = temp.path().join("build/tuascene3d_foliage.lua");
    assert!(!foliage_file.exists());
    let daylight_file = temp.path().join("build/tuascene3d_daylight.lua");
    assert!(!daylight_file.exists());
    fs::write(
        &main,
        "local world = Scene3D.world({ lighting = 'daylight' })\n",
    )
    .unwrap();
    assert!(build().status.success());
    assert!(daylight_file.is_file());
    if let Some(lua) = working_lua_runtime() {
        let result = Command::new(lua)
            .args(["-e", include_str!("fixtures/retained_daylight.lua")])
            .current_dir(temp.path().join("build"))
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    let particles = temp.path().join("build/tuascene3d_particles.lua");
    assert!(!particles.exists());
    fs::write(
        &main,
        "local w = Scene3D.world({lighting='daylight'})\nlocal emit = w.emit\n",
    )
    .unwrap();
    assert!(build().status.success());
    assert!(particles.is_file());
    if let Some(lua) = working_lua_runtime() {
        let result = Command::new(lua)
            .args(["-e", include_str!("fixtures/scene3d_particles.lua")])
            .current_dir(temp.path().join("build"))
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    let field = temp.path().join("build/tuascene3d_field.lua");
    assert!(!field.exists());
    fs::write(
        &main,
        "local w = Scene3D.world({})\nw:addParticleField({position={x=0,y=0,z=0},count=3,lifetime=1,size=1})\n",
    )
    .unwrap();
    assert!(build().status.success());
    assert!(field.is_file());
    assert!(!particles.exists());
    assert!(!daylight_file.exists());
    if let Some(lua) = working_lua_runtime() {
        let result = Command::new(lua)
            .args(["-e", include_str!("fixtures/scene3d_field.lua")])
            .current_dir(temp.path().join("build"))
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    fs::write(&main, "local make = Scene3D.foliageMaterial\n").unwrap();
    assert!(build().status.success());
    assert!(foliage_file.is_file());
    assert!(!field.exists());
    assert!(!particles.exists());
    assert!(!daylight_file.exists());
    assert!(!water_file.exists());
    fs::write(&main, "local pond = Scene3D.waterSurface({ center = {x=0, y=0, z=0}, size = {x=4, z=4} })\nlocal wake = pond:wakeEmitter()\nwake:move(0, -0.1, 0, 0.05)\npond:update(0.05)\n").unwrap();
    let wet = build();
    assert!(
        wet.status.success(),
        "{}",
        String::from_utf8_lossy(&wet.stderr)
    );
    assert!(water_file.is_file());
    assert!(!foliage_file.exists());
    let lens_file = temp.path().join("build/tuascene3d_lens.lua");
    assert!(!lens_file.exists());
    if let Some(lua) = working_lua_runtime() {
        let output = Command::new(lua)
            .args(["-e", include_str!("fixtures/scene3d_runtime.lua")])
            .current_dir(temp.path().join("build"))
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    if let Some(love) = support::love_executable() {
        let output_dir = temp.path().join("build");
        fs::write(
            &main,
            "local leaf = Scene3D.foliageMaterial\nlocal pond = Scene3D.waterSurface\nlocal world = Scene3D.world({lighting = 'daylight'})\n",
        )
        .unwrap();
        assert!(build().status.success());
        // An emitted file belongs to the build manifest. Run the same
        // depth oracle against a disposable copy rather than overwriting
        // the project's owned output and creating a deliberate collision.
        let runtime = TempDir::new("scene3d-depth-runtime");
        support::copy_dir_all(&output_dir, runtime.path()).unwrap();
        fs::write(
            runtime.path().join("main.lua"),
            include_str!("fixtures/scene3d_depth.lua"),
        )
        .unwrap();
        let child = Command::new(love)
            .arg(runtime.path())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let result = support::wait_for_child_output(child, Duration::from_secs(10));
        assert!(result.status.success(), "{result:?}");
    }
    fs::write(
        &main,
        "local view = Scene3D.camera({ projection = 'perspective', fovY = 1 })\nview:setResolution(270)\nview:setTiltShift({ blur = 0.01 })\nview:setDepthOfField({ focus = 8 })\n",
    )
    .unwrap();
    let lens = build();
    assert!(
        lens.status.success(),
        "{}",
        String::from_utf8_lossy(&lens.stderr)
    );
    assert!(lens_file.is_file());
    assert!(!water_file.exists());
    if let Some(love) = support::love_executable() {
        let runtime = TempDir::new("scene3d-lens-runtime");
        support::copy_dir_all(&temp.path().join("build"), runtime.path()).unwrap();
        fs::write(
            runtime.path().join("main.lua"),
            include_str!("fixtures/scene3d_lens.lua"),
        )
        .unwrap();
        let child = Command::new(love)
            .arg(runtime.path())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let result = support::wait_for_child_output(child, Duration::from_secs(20));
        assert!(result.status.success(), "{result:?}");
    }
    fs::write(&main, "print(42)\n").unwrap();
    assert!(build().status.success());
    assert!(!lens_file.exists());
    assert!(!water_file.exists());
    assert!(!temp.path().join("build/tuascene3d.lua").exists());
    assert!(!temp.path().join("build/tuascene3d_ramp_sweep.lua").exists());
    assert!(!temp
        .path()
        .join("build/tuascene3d_terrain_sweep.lua")
        .exists());
    assert!(!temp
        .path()
        .join("build/tuascene3d_heightfield.lua")
        .exists());

    fs::write(&main, "local w = Scene3D.world()\nw:addBox(42)\n").unwrap();
    let invalid = build();
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("main.tua:2:"));

    fs::write(
        &main,
        "local c = Scene3D.camera({ projection = 'perspective', fovY = 1 })\nc:sphereVisible({ x = 0, y = 0, z = 0 }, 'wide')\n",
    )
    .unwrap();
    let invalid_bounds = build();
    assert!(!invalid_bounds.status.success());
    let stderr = String::from_utf8_lossy(&invalid_bounds.stderr);
    // The upstream diagnostic points at the offending radius argument
    // itself rather than reporting the LuaDoc parameter name.
    assert!(
        stderr.contains("main.tua:2:42 error TL1100")
            && stderr.contains("Type 'string' could not be converted into 'number'"),
        "sphereVisible radius must reject a string at the authored argument: {stderr}"
    );
}

#[test]
fn builtin_camera_checks_and_bundles() {
    let temp = TempDir::new("builtin-camera");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"local player = { x = 0, y = 0 }
local camera = Camera.new({ style = "platformer", smoothing = 8, zoom = 2 })

function love.update(dt: number)
  camera:follow(player.x, player.y)
  camera:update(dt)
end

function love.draw()
  camera:draw(function()
    love.graphics.circle("fill", player.x, player.y, 8)
  end)
end
"#,
    )
    .expect("failed to write main source");

    let build = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");
    assert!(build.status.success(), "{build:?}");
    let main = fs::read_to_string(temp.path().join("build/main.lua")).expect("main.lua");
    assert!(
        main.contains("local Camera = require(\"tuacamera\")"),
        "{main}"
    );
    assert!(temp.path().join("build/tuacamera.lua").exists());

    fs::write(
        temp.path().join("src/main.tua"),
        "local cam = Camera.new({ style = \"orbit\" })\ncam:shake(\"hard\")\n",
    )
    .expect("failed to write misuse");
    let check = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua check");
    let stderr = String::from_utf8_lossy(&check.stderr);
    assert!(
        stderr.contains(r#"main.tua:1:34 error TL1100: Type '"orbit"' could not be converted"#)
            && stderr.contains(
                "main.tua:2:11 error TL1100: Type 'string' could not be converted into 'number'"
            ),
        "{stderr}"
    );
}

fn stored_zip_names(bytes: &[u8]) -> Vec<String> {
    let read_u16 = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]) as usize;
    let read_u32 = |at: usize| {
        u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]) as usize
    };
    let mut names = Vec::new();
    let mut at = 0;
    while at + 4 <= bytes.len() && read_u32(at) == 0x0403_4b50 {
        let size = read_u32(at + 18);
        let name_len = read_u16(at + 26);
        let extra_len = read_u16(at + 28);
        names.push(String::from_utf8(bytes[at + 30..at + 30 + name_len].to_vec()).expect("utf-8"));
        at += 30 + name_len + extra_len + size;
    }
    names
}

fn write_packaging_project(temp: &TempDir) {
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src/assets")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "function love.draw()\n  love.graphics.print(\"hi\", 10, 10)\nend\n",
    )
    .expect("failed to write main source");
    fs::write(temp.path().join("src/assets/level.txt"), "1 2 3\n").expect("failed to write asset");
}

#[test]
fn rebuild_and_package_drop_deleted_outputs_but_preserve_unowned_files() {
    let temp = TempDir::new("stale-build");
    write_packaging_project(&temp);
    fs::write(temp.path().join("src/removed.tua"), "return 1\n").unwrap();
    assert!(tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .unwrap()
        .status
        .success());
    fs::write(temp.path().join("build/manual.txt"), "keep me").unwrap();
    fs::remove_file(temp.path().join("src/removed.tua")).unwrap();
    fs::remove_file(temp.path().join("src/assets/level.txt")).unwrap();
    let result = tua()
        .args(["package", "--name", "clean"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(!temp.path().join("build/removed.lua").exists());
    assert!(!temp.path().join("build/removed.lua.map.json").exists());
    assert!(!temp.path().join("build/assets/level.txt").exists());
    assert_eq!(
        fs::read_to_string(temp.path().join("build/manual.txt")).unwrap(),
        "keep me"
    );
    let archive = fs::read(temp.path().join("dist/clean.love")).unwrap();
    assert!(!archive
        .windows(b"removed.lua".len())
        .any(|w| w == b"removed.lua"));
    assert!(!archive
        .windows(b"manual.txt".len())
        .any(|w| w == b"manual.txt"));
}

#[test]
fn build_manifest_cannot_delete_outside_output_root() {
    let temp = TempDir::new("hostile-build-manifest");
    write_packaging_project(&temp);
    fs::create_dir_all(temp.path().join("build")).unwrap();
    fs::write(temp.path().join("victim"), "keep me").unwrap();
    fs::write(
        temp.path().join("build/.tua-build-manifest.json"),
        "{\"../victim\":0}",
    )
    .unwrap();
    assert!(!tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .unwrap()
        .status
        .success());
    assert_eq!(
        fs::read_to_string(temp.path().join("victim")).unwrap(),
        "keep me"
    );
}

#[test]
fn package_writes_a_reproducible_love_archive_without_source_maps() {
    let temp = TempDir::new("package-love");
    write_packaging_project(&temp);

    let package = tua()
        .args(["package", "--name", "Star Dust"])
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua package");
    assert!(package.status.success(), "{package:?}");
    let stdout = String::from_utf8_lossy(&package.stdout);
    let archive_path = Path::new("dist").join("Star Dust.love");
    assert!(
        stdout.contains(&format!("packaged {}", archive_path.display())),
        "{stdout}"
    );

    let archive = fs::read(temp.path().join("dist/Star Dust.love")).expect("archive");
    let names = stored_zip_names(&archive);
    assert_eq!(
        names,
        ["assets/", "assets/level.txt", "main.lua"],
        "{names:?}"
    );

    let again = tua()
        .args(["package", "--name", "Star Dust"])
        .current_dir(temp.path())
        .output()
        .expect("failed to rerun tua package");
    assert!(again.status.success());
    assert_eq!(
        fs::read(temp.path().join("dist/Star Dust.love")).expect("archive"),
        archive,
        "identical inputs should produce identical archives"
    );
}

#[test]
fn package_fuses_a_windows_build_with_the_supplied_runtime() {
    let temp = TempDir::new("package-windows");
    write_packaging_project(&temp);
    let runtime = temp.path().join("love-win64");
    fs::create_dir_all(&runtime).expect("failed to create runtime");
    fs::write(runtime.join("love.exe"), b"MZ fake love").expect("love.exe");
    fs::write(runtime.join("SDL2.dll"), b"dll").expect("dll");
    fs::write(runtime.join("license.txt"), b"zlib").expect("license");
    fs::write(runtime.join("lovec.exe"), b"console").expect("lovec");

    let missing = tua()
        .args(["package", "--target", "windows"])
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua package");
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("--love"));

    let package = tua()
        .args([
            "package",
            "--target",
            "windows",
            "--name",
            "Star Dust",
            "--love",
        ])
        .arg(&runtime)
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua package");
    assert!(package.status.success(), "{package:?}");

    let game = temp.path().join("dist/windows/Star Dust");
    let executable = fs::read(game.join("Star Dust.exe")).expect("fused exe");
    let archive = fs::read(temp.path().join("dist/Star Dust.love")).expect("archive");
    assert!(executable.starts_with(b"MZ fake love"));
    assert!(executable.ends_with(&archive));
    assert!(game.join("SDL2.dll").exists());
    assert!(game.join("license.txt").exists());
    assert!(!game.join("lovec.exe").exists());
}

#[test]
fn package_web_copies_only_player_files_and_embeds_the_game_archive() {
    let temp = TempDir::new("package-web");
    write_packaging_project(&temp);
    let missing = tua()
        .args(["package", "--target", "web"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("--web-player"));
    let player = temp.path().join("love-web");
    for file in [
        "player.js",
        "style.css",
        "license.txt",
        "11.5/love.js",
        "11.5/love.wasm",
        "11.5/license.txt",
        "lua/normalize1.lua",
        "lua/normalize2.lua",
    ] {
        let path = player.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, format!("fixture {file}")).unwrap();
    }
    fs::write(player.join("private-game.love"), b"do not copy").unwrap();
    let package = tua()
        .args([
            "package",
            "--target",
            "web",
            "--name",
            "Star Dust",
            "--web-player",
        ])
        .arg(&player)
        .current_dir(temp.path())
        .output()
        .expect("failed to package web game");
    assert!(package.status.success(), "{package:?}");
    let site = temp.path().join("dist/web/Star Dust");
    let game_files = fs::read_dir(&site)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("game-") && name.ends_with(".love"))
        .collect::<Vec<_>>();
    assert_eq!(game_files.len(), 1, "{game_files:?}");
    let game_file = &game_files[0];
    assert_eq!(
        fs::read(site.join(game_file)).unwrap(),
        fs::read(temp.path().join("dist/Star Dust.love")).unwrap()
    );
    assert!(site.join("11.5/love.wasm").exists());
    assert!(site.join("lua/normalize1.lua").exists());
    assert!(site.join("license.txt").exists());
    assert!(!site.join("private-game.love").exists());
    let headers = fs::read_to_string(site.join("_headers")).unwrap();
    assert!(headers.starts_with("/*\n"));
    assert!(headers.contains("Cross-Origin-Opener-Policy: same-origin"));
    assert!(headers.contains("Cross-Origin-Embedder-Policy: require-corp"));
    assert!(headers.contains("script-src 'self' 'unsafe-eval'"));
    let apache = fs::read_to_string(site.join(".htaccess")).unwrap();
    assert!(apache.contains("Header set Cross-Origin-Opener-Policy"));
    assert!(apache.contains("AddType application/wasm .wasm"));
    let hosting = fs::read_to_string(site.join("README.txt")).unwrap();
    assert!(hosting.contains("miniserve -i 127.0.0.1"));
    assert!(hosting.contains("SharedArrayBuffer support"));
    let html = fs::read_to_string(site.join("index.html")).unwrap();
    assert!(html.contains("<title>Star Dust</title>"), "{html}");
    assert!(
        html.contains(&format!("player.js?g={game_file}&amp;v=11.5")),
        "{html}"
    );
    fs::remove_file(player.join("11.5/love.wasm")).unwrap();
    let failed = tua()
        .args([
            "package",
            "--target",
            "web",
            "--name",
            "Star Dust",
            "--web-player",
        ])
        .arg(&player)
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(!failed.status.success());
    assert!(String::from_utf8_lossy(&failed.stderr).contains("love.wasm"));
    assert_eq!(
        fs::read(site.join(game_file)).unwrap(),
        fs::read(temp.path().join("dist/Star Dust.love")).unwrap()
    );

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(player.join("player.js"), player.join("11.5/love.wasm"))
            .unwrap();
        let linked = tua()
            .args(["package", "--target", "web", "--web-player"])
            .arg(&player)
            .current_dir(temp.path())
            .output()
            .unwrap();
        assert!(!linked.status.success());
        assert!(String::from_utf8_lossy(&linked.stderr).contains("symbolic link"));
        fs::remove_file(player.join("11.5/love.wasm")).unwrap();
    }
    fs::write(player.join("11.5/love.wasm"), b"fixture wasm").unwrap();
    fs::write(player.join(".htaccess"), "# supplied by the player\n").unwrap();
    fs::write(
        temp.path().join("src/main.tua"),
        "function love.draw()\n  love.graphics.print(\"changed\", 10, 10)\nend\n",
    )
    .unwrap();
    let updated = tua()
        .args([
            "package",
            "--target",
            "web",
            "--name",
            "Star Dust",
            "--web-player",
        ])
        .arg(&player)
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(updated.status.success(), "{updated:?}");
    assert_eq!(
        fs::read_to_string(site.join(".htaccess")).unwrap(),
        "# supplied by the player\n",
        "an upstream Apache policy must be preserved"
    );
    let updated_html = fs::read_to_string(site.join("index.html")).unwrap();
    assert!(!updated_html.contains(game_file), "{updated_html}");
    assert!(
        !site.join(game_file).exists(),
        "stale game URL must be removed"
    );
}

#[test]
fn custom_package_helper() {
    if std::env::var("TUA_TEST_PACKAGE_HELPER").ok().as_deref() != Some("1") {
        return;
    }
    let Ok(output) = std::env::var("TUA_PACKAGE_OUTPUT_DIR") else {
        return;
    };
    let mode = std::env::var("TUA_TEST_PACKAGE_MODE").unwrap_or_default();
    if mode == "timeout" {
        thread::sleep(Duration::from_secs(2));
        return;
    }
    if mode == "empty" {
        return;
    }
    let archive = std::env::var("TUA_PACKAGE_ARCHIVE").unwrap();
    let archive_bytes = fs::read(&archive).unwrap();
    assert!(archive_bytes.starts_with(b"PK"));
    let members = stored_zip_names(&archive_bytes);
    assert!(members.iter().any(|name| name == "main.lua"), "{members:?}");
    assert!(
        members
            .iter()
            .all(|name| !name.ends_with(".tua") && !name.ends_with(".luau")),
        "{members:?}"
    );
    if std::env::var_os("TUA_TEST_ADOPTED_PACKAGE").is_some() {
        assert!(
            members.iter().any(|name| name == "payload.lua"),
            "{members:?}"
        );
    }
    assert_eq!(std::env::var("TUA_PACKAGE_NAME").unwrap(), "Custom Game");
    assert_eq!(std::env::var("TUA_PACKAGE_TARGET").unwrap(), "portable");
    fs::write(
        Path::new(&output).join("result.txt"),
        format!("{} bytes", archive_bytes.len()),
    )
    .unwrap();
    if mode == "fail" {
        panic!("simulated package failure");
    }
}

#[test]
fn custom_package_targets_list_and_publish_atomically() {
    verify_custom_package_pipeline(false);
}

#[test]
fn adopted_custom_package_targets_list_and_publish_atomically() {
    verify_custom_package_pipeline(true);
}

fn verify_custom_package_pipeline(adopted: bool) {
    let temp = TempDir::new("package-custom");
    write_packaging_project(&temp);
    let executable = std::env::current_exe().unwrap();
    let program = serde_json::to_string(&executable.to_string_lossy().to_string()).unwrap();
    let pipeline = format!("[[package_pipelines]]\nname = \"portable\"\nlabel = \"Portable port\"\ncommand = [{program}, \"--exact\", \"custom_package_helper\", \"--nocapture\"]\n");
    let config_path = temp.path().join(CONFIG_FILE);
    let mut config = fs::read_to_string(&config_path)
        .unwrap()
        .replace("package_pipelines = []", &pipeline);
    if adopted {
        fs::write(
            temp.path().join("src/main.tua"),
            "local score: number = require(\"./payload\")\nprint(score)\n",
        )
        .unwrap();
        fs::write(temp.path().join("src/payload.luau"), "return 42\n").unwrap();
    } else {
        config = config.replace("language = \"luau\"\n", "");
        fs::rename(
            temp.path().join("src/main.tua"),
            temp.path().join("src/main.lua"),
        )
        .unwrap();
    }
    fs::write(&config_path, config).unwrap();

    let listed = tua()
        .args(["package", "--list-targets"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(listed.status.success(), "{listed:?}");
    let targets: Value = serde_json::from_slice(&listed.stdout).unwrap();
    assert_eq!(targets[0]["target"], "custom:portable");
    assert_eq!(targets[0]["label"], "Portable port");
    assert!(
        !temp.path().join("build/main.lua").exists(),
        "listing must not build"
    );

    let missing = tua()
        .args(["package", "--target", "custom:unknown"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(!missing.status.success());
    assert!(
        !temp.path().join("build/main.lua").exists(),
        "unknown target must fail before building"
    );
    let default = tua()
        .arg("package")
        .current_dir(temp.path())
        .env("TUA_TEST_PACKAGE_HELPER", "1")
        .output()
        .unwrap();
    assert!(default.status.success(), "{default:?}");
    assert!(
        !temp.path().join("dist/custom/portable").exists(),
        "the default target must not run the custom command"
    );

    let package = || {
        let mut command = tua();
        command
            .args([
                "package",
                "--target",
                "custom:portable",
                "--name",
                "Custom Game",
            ])
            .current_dir(temp.path())
            .env("TUA_TEST_PACKAGE_HELPER", "1");
        if adopted {
            command.env("TUA_TEST_ADOPTED_PACKAGE", "1");
        }
        command
    };
    let success = package().output().unwrap();
    assert!(success.status.success(), "{success:?}");
    let destination = temp
        .path()
        .join("dist/custom/portable/Custom Game/result.txt");
    let original = fs::read(&destination).unwrap();
    let relative_destination = PathBuf::from("dist")
        .join("custom")
        .join("portable")
        .join("Custom Game");
    assert!(
        String::from_utf8_lossy(&success.stdout)
            .contains(&format!("packaged {}", relative_destination.display())),
        "{success:?}"
    );

    for mode in ["fail", "empty"] {
        let failed = package()
            .env("TUA_TEST_PACKAGE_MODE", mode)
            .output()
            .unwrap();
        assert!(!failed.status.success(), "{mode}: {failed:?}");
        assert_eq!(
            fs::read(&destination).unwrap(),
            original,
            "{mode} must preserve the previous package"
        );
    }
    let short_timeout = fs::read_to_string(&config_path)
        .unwrap()
        .replace("command = [", "timeout_ms = 10\ncommand = [");
    fs::write(&config_path, short_timeout).unwrap();
    let timed_out = package()
        .env("TUA_TEST_PACKAGE_MODE", "timeout")
        .output()
        .unwrap();
    assert!(!timed_out.status.success());
    assert!(String::from_utf8_lossy(&timed_out.stderr).contains("timed out"));
    assert_eq!(fs::read(&destination).unwrap(), original);
}

#[cfg(unix)]
#[test]
fn dev_prepares_a_hot_reloadable_build_and_exits_with_the_game() {
    let temp = TempDir::new("dev-hot-reload");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "function love.draw()\n  love.graphics.print(\"hi\", 10, 10)\nend\n",
    )
    .expect("failed to write main source");

    // `true` stands in for LOVE: it starts and exits at once, so `tua dev`
    // stops after the initial build.
    let output = tua()
        .arg("dev")
        .env("TUA_LOVE", "true")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua dev");

    assert!(output.status.success(), "{output:?}");
    let main = fs::read_to_string(temp.path().join("build/main.lua")).expect("main.lua");
    assert!(
        main.ends_with("require(\"tuahotreload\").install()\n"),
        "{main}"
    );
    assert!(temp.path().join("build/tuahotreload.lua").exists());
    assert_eq!(
        fs::read_to_string(temp.path().join("build/.tuahotreload")).expect("signal"),
        "1\n"
    );

    let package = tua()
        .arg("package")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua package");
    assert!(package.status.success(), "{package:?}");
    let name = temp
        .path()
        .file_name()
        .expect("temp name")
        .to_string_lossy()
        .into_owned();
    let archive = fs::read(temp.path().join(format!("dist/{name}.love"))).expect("archive");
    let names = stored_zip_names(&archive);
    assert_eq!(names, ["main.lua"], "dev artifacts stay out of packages");
    let main = fs::read_to_string(temp.path().join("build/main.lua")).expect("main.lua");
    assert!(
        !main.contains("tuahotreload"),
        "a normal build drops the hook"
    );
}

// A game can end main with `return` to hand its state to a replay test.
// Lua accepts no statement after it, so the hook goes on its line, before it.
#[cfg(unix)]
#[test]
fn dev_installs_its_hook_before_a_closing_return() {
    let temp = TempDir::new("dev-closing-return");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "local score = 0\n\nfunction love.draw()\n  love.graphics.print(tostring(score), 10, 10)\nend\n\n-- The replay test reads the score.\nreturn {\n  score = score,\n}\n",
    )
    .expect("failed to write main source");
    let built = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");
    assert!(built.status.success(), "{built:?}");
    let plain = fs::read_to_string(temp.path().join("build/main.lua")).expect("main.lua");

    let output = tua()
        .arg("dev")
        .env("TUA_LOVE", "true")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua dev");
    assert!(output.status.success(), "{output:?}");
    let main = fs::read_to_string(temp.path().join("build/main.lua")).expect("main.lua");
    let plain_lines: Vec<&str> = plain.lines().collect();
    let lines: Vec<&str> = main.lines().collect();
    assert_eq!(lines.len(), plain_lines.len(), "no line moves:\n{main}");
    let closing = plain_lines
        .iter()
        .position(|line| line.starts_with("return"))
        .expect("a closing return");
    assert_eq!(
        lines[closing],
        format!(
            "require(\"tuahotreload\").install(); {}",
            plain_lines[closing]
        ),
        "{main}"
    );
    assert_eq!(main.matches(".install()").count(), 1, "{main}");
    // Preparing the same output again keeps a single hook.
    let again = tua()
        .arg("dev")
        .env("TUA_LOVE", "true")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua dev again");
    assert!(again.status.success(), "{again:?}");
    let main = fs::read_to_string(temp.path().join("build/main.lua")).expect("main.lua");
    assert_eq!(main.matches(".install()").count(), 1, "{main}");
}

#[test]
fn check_prints_config_diagnostics() {
    let temp = TempDir::new("check-invalid-config");

    fs::write(temp.path().join(CONFIG_FILE), "emit_maps = yes\n")
        .expect("failed to write invalid config");

    let output = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua check");

    assert!(!output.status.success());

    let stderr = String::from_utf8(output.stderr).expect("stderr should be valid UTF-8");

    assert!(stderr.contains(
        "tua.toml:1:13 error TL3001: string values must be quoted, expected literal string"
    ));
    assert!(!stderr.contains("panicked"));
}

#[test]
fn unmarked_check_and_lint_support_plain_lua_and_dialogue() {
    let temp = TempDir::new("check-unmarked-lua-and-dialogue");
    let root = temp.path();
    let src = root.join("src");
    fs::create_dir_all(&src).unwrap();
    let config = root.join(CONFIG_FILE);
    let unmarked = "source = 'src'\nmain = 'main.lua'\n";
    let plain = src.join("main.lua");
    let lua = "local value = 0x10ULL\nreturn value\n";
    fs::write(&plain, lua).unwrap();
    let dialogue = src.join("greeting.tdialogue");
    let greeting = "@dialogue 1\n@character Guide \"Guide\"\n\n[start]\n// @id greeting.hello\nGuide: Welcome. (end)\n";
    fs::write(&dialogue, greeting).unwrap();
    let run = |command: &str| tua().arg(command).current_dir(root).output().unwrap();
    for manifest in [
        unmarked.to_owned(),
        format!("language = 'luau'\n{unmarked}"),
    ] {
        fs::write(&config, manifest).unwrap();
        for (command, expected) in [("check", "checked 1 file(s)"), ("lint", "linted 1 file(s)")] {
            let output = run(command);
            assert!(output.status.success(), "{output:?}");
            assert!(String::from_utf8_lossy(&output.stdout).contains(expected));
        }
    }

    fs::write(&config, unmarked).unwrap();
    fs::write(root.join(".luaurc"), r#"{"languageMode":"invalid"}"#).unwrap();
    for command in ["check", "lint"] {
        let output = run(command);
        assert!(!output.status.success(), "{output:?}");
        let diagnostics = String::from_utf8(output.stderr).unwrap();
        assert!(
            diagnostics.contains(".luaurc:") && diagnostics.contains("TL3001"),
            "{diagnostics}"
        );
    }
    assert_eq!(fs::read_to_string(plain).unwrap(), lua);
    assert_eq!(fs::read_to_string(dialogue).unwrap(), greeting);
    assert!(!root.join("build").exists());
}

#[test]
fn check_and_lint_use_both_typed_suffixes_without_language_setting() {
    let temp = TempDir::new("check-default-luau");
    let root = temp.path();
    let src = root.join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(root.join(CONFIG_FILE), "source = 'src'\n").unwrap();
    fs::write(
        src.join("main.tua"),
        "local Point = require(\"./point\")\nreturn Point.x\n",
    )
    .unwrap();
    let provider = src.join("point.luau");
    fs::write(&provider, "return { x = if true then 7 else 0 }\n").unwrap();
    let run = |command: &str| tua().arg(command).current_dir(root).output().unwrap();
    for command in ["check", "lint"] {
        let output = run(command);
        assert!(output.status.success(), "{command}: {output:?}");
    }
    for filename in ["main.tua", "point.luau"] {
        let path = src.join(filename);
        let original = fs::read_to_string(&path).unwrap();
        fs::write(&path, "local x: number = \"wrong\"\nreturn x\n").unwrap();
        let output = run("check");
        assert!(!output.status.success(), "{output:?}");
        let diagnostics = String::from_utf8(output.stderr).unwrap();
        assert!(
            diagnostics
                .lines()
                .any(|line| line.contains(filename) && line.contains("TL1100")),
            "{diagnostics}"
        );
        fs::write(&path, original).unwrap();
    }
    assert!(!root.join("build").exists());
}

#[cfg(unix)]
#[test]
fn check_admits_asset_outputs_before_publication() {
    let temp = TempDir::new("check-admits-generated-project-sources");
    let root = temp.path();
    let manifest = root.join(CONFIG_FILE);
    let config = r#"source = "src"

[[asset_pipelines]]
name = "rooms"
inputs = ["mode.txt", "import.sh"]
command = ["sh", "import.sh"]
output = "src/generated"
"#;
    fs::write(&manifest, config).unwrap();
    fs::write(
        root.join("import.sh"),
        r#"set -eu
printf 'run\n' >> runs.txt
if grep -q '^typed$' mode.txt; then
    printf 'return 42\n' > "$TUA_ASSET_PIPELINE_OUTPUT_DIR/room.lua"
    printf 'export type Room = { id: number }\nreturn {}\n' > "$TUA_ASSET_PIPELINE_OUTPUT_DIR/types.d.luau"
    printf '{"version":1,"outputs":["room.lua","types.d.luau"]}\n' > "$TUA_ASSET_PIPELINE_MANIFEST"
else
    printf 'return 7\n' > "$TUA_ASSET_PIPELINE_OUTPUT_DIR/room.lua"
    printf '{"version":1,"outputs":["room.lua"]}\n' > "$TUA_ASSET_PIPELINE_MANIFEST"
fi
"#,
    )
    .unwrap();
    let mode = root.join("mode.txt");
    fs::write(&mode, "plain\n").unwrap();
    let run = |command: &str| tua().arg(command).current_dir(root).output().unwrap();
    let room = root.join("src/generated/room.lua");
    let types = root.join("src/generated/types.d.luau");
    let runs = root.join("runs.txt");
    assert!(!root.join("src").exists());
    let output = run("check");
    assert!(output.status.success(), "{output:?}");
    assert_eq!(fs::read_to_string(&room).unwrap(), "return 7\n");
    assert_eq!(fs::read_to_string(&runs).unwrap(), "run\n");

    fs::write(&mode, "typed\n").unwrap();
    fs::write(
        root.join("src/main.tua"),
        "local room: number = require(\"./generated/room\")\nreturn room\n",
    )
    .unwrap();
    assert_eq!(fs::read_to_string(&room).unwrap(), "return 7\n");
    assert!(!types.exists());
    assert_eq!(fs::read_to_string(&runs).unwrap(), "run\n");

    let output = run("check");
    assert!(output.status.success(), "{output:?}");
    assert!(types.is_file());
    assert_eq!(fs::read_to_string(&room).unwrap(), "return 42\n");
    let output = run("build");
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        fs::read_to_string(root.join("build/generated/room.lua")).unwrap(),
        "return 42\n"
    );
    assert!(!root.join("build/generated/types.d.lua").exists());
    assert_eq!(fs::read_to_string(&runs).unwrap(), "run\nrun\n");
}

#[test]
fn check_validates_catalogs_without_typed_sources() {
    let temp = TempDir::new("check-localization-without-typed-sources");
    let root = temp.path();
    let src = root.join("src");
    let locales = src.join("locales");
    fs::create_dir_all(&locales).unwrap();
    fs::write(src.join("main.lua"), "return {}\n").unwrap();
    let manifest = root.join(CONFIG_FILE);
    let config = r#"source = "src"
main = "main.lua"

[i18n]
enabled = true
default_locale = "en"
fallback_locale = "en"

[[i18n.catalogs]]
locale = "en"
path = "locales/en.lua"
"#;
    let run = |command: &str| tua().arg(command).current_dir(root).output().unwrap();
    let catalog = locales.join("en.lua");
    let valid = "return { en = { greeting = \"Hello\" } }\n";
    for marker in ["", "language = 'luau'\n"] {
        fs::write(&manifest, format!("{marker}{config}")).unwrap();
        let output = run("check");
        assert!(!output.status.success(), "{output:?}");
        let diagnostics = String::from_utf8(output.stderr).unwrap();
        let missing = "src/locales/en.lua:1:1 error TL5010";
        assert!(diagnostics.contains(missing), "{diagnostics}");
        assert_eq!(diagnostics.matches("TL5010").count(), 1, "{diagnostics}");
        assert!(run("lint").status.success());

        fs::write(
            &manifest,
            format!("{marker}{config}\n[diagnostics.severity]\nTL5010 = 'warning'\n"),
        )
        .unwrap();
        let output = run("check");
        assert!(output.status.success(), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stdout).contains("warning TL5010"));
        fs::write(&manifest, format!("{marker}{config}")).unwrap();

        fs::write(&catalog, valid).unwrap();
        let output = run("check");
        assert!(output.status.success(), "{output:?}");
        assert!(!String::from_utf8_lossy(&output.stdout).contains("TL5010"));
        assert_eq!(fs::read_to_string(&catalog).unwrap(), valid);
        fs::remove_file(&catalog).unwrap();
    }
    assert!(!root.join("build").exists());
}

#[test]
fn check_exits_successfully_for_clean_project() {
    let temp = TempDir::new("check-clean");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"
type Player = {
  hp: number,
}

local player: Player = { hp = 10 }
player.hp = 9
"#,
    )
    .expect("failed to write source");

    let output = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua check");

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");

    assert!(stdout.contains("checked 1 file(s)"));
}

#[test]
fn check_accepts_project_aware_types_from_tua_and_lua_modules() {
    let temp = TempDir::new("check-project-types");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"
local Types = require("types")
local LuaDocTypes = require("lua_doc_types")

local player: Types.Player = { hp = 10 }
local enemy: LuaDocTypes.Enemy = { hp = 20 }

return {
  playerHP = player.hp,
  enemyHP = enemy.hp,
}
"#,
    )
    .expect("failed to write main source");
    fs::write(
        temp.path().join("src/types.tua"),
        r#"
export type Player = { hp: number }

return {}
"#,
    )
    .expect("failed to write tua type provider");
    fs::write(
        temp.path().join("src/lua_doc_types.lua"),
        r#"
---@class Enemy
---@field hp number
local Enemy = {}

return {
  Enemy = Enemy,
}
"#,
    )
    .expect("failed to write lua type provider");

    let output = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua check");

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");

    assert!(stdout.contains("checked 2 file(s)"));
}

#[test]
fn generic_array_invariance_blocks_a_runtime_type_corruption() {
    let Some(lua) = working_lua_runtime() else {
        return;
    };
    let (source, invalid_write, valid_write) = (
        r#"type Animal = { name: string }
type Cat = { name: string, meow: () -> string }

local function overwrite<T>(items: {T}, value: T)
items[1] = value
end

local cats: {Cat} = { { name = "Momo", meow = function() return "meow" end } }
local animal: Animal = { name = "animal" }
overwrite(cats, animal)
local cat: Cat = cats[1]
assert(cat.meow() == "meow")
"#,
        "local animal: Animal = { name = \"animal\" }\noverwrite(cats, animal)",
        "overwrite(cats, { name = \"Momo\", meow = function() return \"meow\" end })",
    );
    let temp = TempDir::new("generic-array-invariance");
    let config = diagnostic_project_config(DEFAULT_CONFIG_TEXT);
    fs::write(temp.path().join(CONFIG_FILE), &config).expect("write config");
    fs::create_dir_all(temp.path().join("src")).expect("create source directory");
    fs::write(temp.path().join("src/main.tua"), source).expect("write source");

    let checked = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .expect("run check");
    assert!(
        !checked.status.success(),
        "unsafe generic write was accepted"
    );
    let diagnostics = String::from_utf8(checked.stderr).unwrap();
    assert!(
        diagnostics.contains("error TL1100")
            && diagnostics
                .contains("No valid instantiation could be inferred for generic type parameter T"),
        "{diagnostics}"
    );

    // Explicit diagnostic emission preserves the runtime operation so both
    // the unsafe Lua write and the subsequent repair can be exercised.
    let output = tua()
        .args(["build", "--emit-on-error"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(!output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("error TL1100"));
    let emitted_path = temp.path().join("build/main.lua");
    let runtime = Command::new(&lua)
        .arg(&emitted_path)
        .output()
        .expect("run emitted Lua oracle");
    assert!(
        !runtime.status.success(),
        "the emitted unsafe program unexpectedly kept the Cat invariant"
    );
    let runtime_stderr = String::from_utf8_lossy(&runtime.stderr);
    assert!(
        runtime_stderr.contains("meow") || runtime_stderr.contains("nil"),
        "unexpected runtime failure: {runtime_stderr}"
    );

    assert!(source.contains(invalid_write));
    let safe_source = source.replace(invalid_write, valid_write);
    fs::write(temp.path().join("src/main.tua"), safe_source).expect("write safe source");
    let built = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("build safe generic write");
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let safe_runtime = Command::new(&lua)
        .arg(temp.path().join("build/main.lua"))
        .output()
        .expect("run safe emitted Lua");
    assert!(
        safe_runtime.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&safe_runtime.stdout),
        String::from_utf8_lossy(&safe_runtime.stderr)
    );
}

#[test]
fn generic_multiple_return_slots_preserve_lua_runtime_values() {
    let Some(lua) = working_lua_runtime() else {
        return;
    };
    let temp = TempDir::new("generic-multiple-return-runtime");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("write config");
    fs::create_dir_all(temp.path().join("src")).expect("create source directory");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"
local function split<T, U>(left: T, right: U): (T, U)
  return left, right
end

local text, count = split("enemy", 3)
assert(text == "enemy")
assert(count == 3)
"#,
    )
    .expect("write source");

    let build = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("run Tua build");
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let emitted = fs::read_to_string(temp.path().join("build/main.lua")).expect("read emitted Lua");
    assert!(!emitted.contains("<T, U>"));
    assert!(emitted.contains("local text, count = split(\"enemy\", 3)"));

    let runtime = Command::new(&lua)
        .arg(temp.path().join("build/main.lua"))
        .output()
        .expect("run emitted Lua");
    assert!(
        runtime.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&runtime.stdout),
        String::from_utf8_lossy(&runtime.stderr)
    );
}

#[test]
fn structural_dispatch_preserves_runtime_receiver_identity() {
    let Some(lua) = working_lua_runtime() else {
        return;
    };
    let temp = TempDir::new("structural-dispatch-runtime");
    fs::write(
        temp.path().join(CONFIG_FILE),
        format!("language = \"luau\"\n{DEFAULT_CONFIG_TEXT}"),
    )
    .expect("write config");
    fs::create_dir_all(temp.path().join("src")).expect("create source directory");
    let source = include_str!("../../../examples/features/src/protocols.tua");
    let main = temp.path().join("src/main.tua");
    fs::write(&main, source).expect("write structural dispatch example");

    let build = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("run Tua build");
    assert!(
        build.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr)
    );
    let emitted = fs::read_to_string(temp.path().join("build/main.lua")).expect("read emitted Lua");
    assert!(!emitted.contains("Updatable") && !emitted.contains("implements"));
    assert!(emitted.contains("item.update(dt)"));

    let runtime = Command::new(&lua)
        .arg(temp.path().join("build/main.lua"))
        .output()
        .expect("run emitted structural dispatch example");
    assert!(
        runtime.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&runtime.stdout),
        String::from_utf8_lossy(&runtime.stderr)
    );

    let invalid = source.replace(
        "return { items = items, updateAll = updateAll }",
        "local incomplete: Updatable = {}\nreturn { items = items, updateAll = updateAll }",
    );
    fs::write(&main, invalid).expect("write missing-method negative case");
    let check = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .expect("check missing-method negative case");
    assert!(
        !check.status.success(),
        "a nonconforming value was accepted"
    );
    let stderr = String::from_utf8_lossy(&check.stderr);
    assert!(
        stderr.contains("error TL1100")
            && stderr.contains("Updatable")
            && stderr.contains("missing fields")
            && stderr.contains("'update'")
            && stderr.contains("'progress'"),
        "both missing structural members should be reported:\n{stderr}"
    );
}

#[test]
fn imported_generic_contracts_keep_project_conformance_diagnostics() {
    let temp = TempDir::new("imported-generic-contract");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("write config");
    fs::create_dir_all(temp.path().join("src")).expect("create source directory");
    let fixtures = [
        (
            "src/contracts.luau",
            r#"export type Updatable = { kind: "actor", update: (number) -> () }
return {}
"#,
        ),
        (
            "src/relay.tua",
            r#"local Contracts = require("./contracts")
export type Updatable = Contracts.Updatable
return {}
"#,
        ),
        (
            "src/api.tua",
            r#"local Relay = require("./relay")
local function tick<T>(value: T & Relay.Updatable): T
value.update(1)
return value
end
return { tick = tick }
"#,
        ),
        (
            "src/actors.luau",
            r#"export type Actor = { kind: "actor", update: (number) -> (), value: number }
local function new(): Actor
return { kind = "actor", update = function(_delta) end, value = 7 }
end
return { new = new }
"#,
        ),
        (
            "src/lookalike.tua",
            r#"local function new()
return { update = function(_delta: number) end }
end
return { new = new }
"#,
        ),
        (
            "src/main.tua",
            r#"local api = require("./api")
local actors = require("./actors")
local updated = api.tick(actors.new())
local value: number = updated.value
local lookalike = require("./lookalike")
return value, api.tick(lookalike.new())
"#,
        ),
    ];
    for (path, source) in fixtures {
        fs::write(temp.path().join(path), source).expect("write project fixture");
    }

    let check = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .expect("run project check");
    assert!(!check.status.success(), "the nonconforming class must fail");
    let stderr = String::from_utf8_lossy(&check.stderr);
    assert!(
        stderr.contains("main.tua:6:24 error TL1100")
            && stderr.contains("could not be converted into 'Updatable'"),
        "{stderr}"
    );
    assert_eq!(stderr.matches("error TL").count(), 1, "{stderr}");
}

#[test]
fn concrete_generic_specialization_preserves_emitted_lua_behavior() {
    let Some(lua) = working_lua_runtime() else {
        return;
    };
    let temp = TempDir::new("generic-parent-specialization-runtime");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("write config");
    fs::create_dir_all(temp.path().join("src")).expect("create source directory");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"
type Box<T> = {
  value: T,
  get: (Box<T>) -> T,
}

local function get<T>(self: Box<T>): T
  return self.value
end

local function newBox<T>(value: T): Box<T>
  return { value = value, get = get }
end

local function newNumericBox(value: number): Box<number>
  return newBox(value)
end

local box = newNumericBox(42)
assert(box.value == 42)
assert(box:get() == 42)
box.value = 43
assert(box:get() == 43)
"#,
    )
    .expect("write source");

    let build = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("build specialized generic record");
    assert!(
        build.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr)
    );
    let emitted = fs::read_to_string(temp.path().join("build/main.lua")).expect("read emitted Lua");
    assert!(!emitted.contains("Box<number>"));
    assert!(!emitted.contains("type Box"));

    let runtime = Command::new(lua)
        .arg(temp.path().join("build/main.lua"))
        .output()
        .expect("run emitted Lua");
    assert!(
        runtime.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&runtime.stdout),
        String::from_utf8_lossy(&runtime.stderr)
    );
}

#[test]
fn emitted_lua_preserves_imported_generic_structural_dispatch() {
    let Some(lua) = working_lua_runtime() else {
        return;
    };
    let temp = TempDir::new("generic-structural-multimodule-runtime");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("write config");
    fs::create_dir_all(temp.path().join("src")).expect("create source directory");
    for (path, source) in [
        (
            "src/contracts.tua",
            r#"
export type Updatable = {
  update: (number) -> (),
  progress: () -> number,
}

local function interface(): { Updatable: Updatable }
  error("analysis-only type contract")
end
return interface()
"#,
        ),
        (
            "src/actor.tua",
            r#"
type Updatable = index<typeof(require("./contracts")), "Updatable">
export type ActorInstance = {
  kind: "actor",
  update: (number) -> (),
  progress: () -> number,
}

local function new(start: number): ActorInstance
  local elapsed = start
  local actor: ActorInstance = {
    kind = "actor",
    update = function(dt: number)
      elapsed += dt
    end,
    progress = function()
      return elapsed
    end,
  }
  local _contract: Updatable = actor
  return actor
end

return { new = new }
"#,
        ),
        (
            "src/box.tua",
            r#"
export type BoxInstance<T> = {
  get: (BoxInstance<T>) -> T,
}

local function new<T>(value: T): BoxInstance<T>
  return {
    get = function(_self)
      return value
    end,
  }
end

return { new = new }
"#,
        ),
        (
            "src/main.tua",
            r#"
type Updatable = index<typeof(require("./contracts")), "Updatable">
local Actor = require("./actor")
local Box = require("./box")
local evaluation_order = ""

local function make_actor(): Actor.ActorInstance
  evaluation_order = evaluation_order .. "A"
  return Actor.new(0)
end

local function make_delta(): number
  evaluation_order = evaluation_order .. "D"
  return 0.25
end

local function pair<T, U>(first: T, second: U): (T, U)
  return first, second
end

local actor, delta = pair(make_actor(), make_delta())
assert(evaluation_order == "AD")

local box = Box.new(actor)
local function update_one<T>(value: T & Updatable, dt: number): T
  value.update(dt)
  return value
end

local updated: Actor.ActorInstance = update_one(box:get(), delta)
assert(updated == actor)
assert(box:get().progress() == 0.25)

local function identity<T>(value: T): T
  return value
end
local function apply_number(callback: (number) -> number): number
  return callback(9)
end
assert(apply_number(identity) == 9)
assert(identity(false) == false)

local function with_nil<T>(value: T): (T, nil)
  return value, nil
end
local same_box, missing = with_nil(box)
assert(same_box == box and missing == nil)

local function first<T>(head: T, ...: T): T
  return head
end
local first_text: string = "first"
local second_text: string = "second"
assert(first(first_text, second_text) == "first")

local function make_clock(start: number): Updatable
  local elapsed = start
  return {
    update = function(dt: number)
      elapsed += dt
    end,
    progress = function()
      return elapsed
    end,
  }
end

local function update_all(items: { Updatable }, dt: number)
  for _, item in ipairs(items) do
    item.update(dt)
  end
end

local items: { Updatable } = { updated, make_clock(1) }
update_all(items, 0.5)
assert(items[1].progress() == 0.75)
assert(items[2].progress() == 1.5)
"#,
        ),
    ] {
        fs::write(temp.path().join(path), source).expect("write runtime project source");
    }

    let build = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("build imported generic structural contract project");
    assert!(
        build.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr)
    );

    let main = fs::read_to_string(temp.path().join("build/main.lua")).expect("read emitted main");
    let actor =
        fs::read_to_string(temp.path().join("build/actor.lua")).expect("read emitted actor");
    let box_module =
        fs::read_to_string(temp.path().join("build/box.lua")).expect("read emitted box");
    for emitted in [&main, &actor, &box_module] {
        assert!(!emitted.contains("import type"));
        assert!(!emitted.contains("implements"));
        assert!(!emitted.contains("Updatable"));
        assert!(!emitted.contains("BoxInstance"));
    }
    assert!(main.contains("require(\"actor\")"));
    assert!(main.contains("require(\"box\")"));
    assert!(!main.contains("require(\"contracts\")"));
    assert!(!actor.contains("require(\"contracts\")"));

    let runtime = Command::new(lua)
        .arg("main.lua")
        .current_dir(temp.path().join("build"))
        .output()
        .expect("run emitted project entry point");
    assert!(
        runtime.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&runtime.stdout),
        String::from_utf8_lossy(&runtime.stderr)
    );
}

#[test]
fn runtime_prototype_checks_use_identity_across_modules() {
    let Some(lua) = working_lua_runtime() else {
        return;
    };
    let temp = TempDir::new("cross-module-class-is-runtime");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("write config");
    fs::create_dir_all(temp.path().join("src")).expect("create source directory");
    fs::write(
        temp.path().join("src/foreign.tua"),
        "local prototype = {}\nreturn setmetatable({}, prototype)\n",
    )
    .expect("write foreign class");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"
local foreign = require("./foreign")
local Base = {}
local Child = setmetatable({}, { __index = Base })
local child = setmetatable({}, Child)

assert(not rawequal(getmetatable(foreign), Base))
assert(not rawequal(getmetatable(foreign), Child))
assert(rawequal(getmetatable(child), Child))
assert(rawequal(getmetatable(getmetatable(child)).__index, Base))
"#,
    )
    .expect("write class checks");

    let build = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("build cross-module class fixture");
    assert!(
        build.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr)
    );

    let runtime = Command::new(lua)
        .arg("main.lua")
        .current_dir(temp.path().join("build"))
        .output()
        .expect("run emitted class fixture");
    assert!(
        runtime.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&runtime.stdout),
        String::from_utf8_lossy(&runtime.stderr)
    );
}

#[test]
fn emitted_lua_preserves_generic_override_and_initialization_order() {
    let Some(lua) = working_lua_runtime() else {
        return;
    };
    let temp = TempDir::new("generic-inheritance-runtime-order");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("write config");
    fs::create_dir_all(temp.path().join("src")).expect("create source directory");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"
type Stored<T> = { value: T }
local Base = {}
local order = ""

function Base.init<T>(value: T): Stored<T>
  order ..= "B"
  return { value = value }
end

function Base.get<T>(self: Stored<T>): T
  return self.value
end

function Base.name(_self: Stored<number>): string
  return "base"
end

local Child = setmetatable({}, { __index = Base })
Child.__index = Child

function Child.name(_self: Stored<number>): string
  return "child"
end

local function defaultMarker(initial: number): number
  assert(initial == 5)
  order ..= "D"
  return 9
end

function Child.new(value: number)
  local initialized = Base.init(value)
  order ..= "C"
  local marker = defaultMarker(value)
  return setmetatable({ value = initialized.value, marker = marker }, Child)
end

local child = Child.new(5)
assert(order == "BCD")
assert(child.marker == 9)
assert(child:get() == 5)

local base = child
assert(base:name() == "child")
"#,
    )
    .expect("write generic inheritance source");

    let build = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("build generic inheritance runtime fixture");
    assert!(
        build.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr)
    );

    let emitted = fs::read_to_string(temp.path().join("build/main.lua")).expect("read emitted Lua");
    assert!(!emitted.contains("Stored<number>"));
    assert!(!emitted.contains("type Stored"));
    assert!(emitted.contains("setmetatable({}, { __index = Base })"));
    assert!(emitted.contains("setmetatable({ value = initialized.value, marker = marker }, Child)"));

    let runtime = Command::new(lua)
        .arg(temp.path().join("build/main.lua"))
        .output()
        .expect("run emitted generic inheritance Lua");
    assert!(
        runtime.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&runtime.stdout),
        String::from_utf8_lossy(&runtime.stderr)
    );
}

#[test]
fn check_exits_nonzero_for_parse_errors() {
    let temp = TempDir::new("check-parse-error");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(temp.path().join("src/main.tua"), "local hp = \n").expect("failed to write source");

    let output = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua check");

    assert!(!output.status.success());

    let stderr = String::from_utf8(output.stderr).expect("stderr should be valid UTF-8");

    let expected =
        "main.tua:2:1 error TL0001: Expected identifier when parsing expression, got <eof>";
    assert!(stderr.contains(expected), "{stderr}");
    assert!(!stderr.contains("panicked"));
}

#[test]
fn check_exits_nonzero_for_type_errors() {
    let temp = TempDir::new("check-type-error");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"
local hp: number = "full"
"#,
    )
    .expect("failed to write source");

    let output = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua check");

    assert!(!output.status.success());

    let stderr = String::from_utf8(output.stderr).expect("stderr should be valid UTF-8");

    let expected = "Type 'string' could not be converted into 'number'";
    assert!(
        stderr.contains(&format!(
            "main.tua:2:20 error {}: {expected}",
            type_mismatch_code()
        )),
        "{stderr}"
    );
    assert!(!stderr.contains("panicked"));
}

#[test]
fn check_keeps_inner_arity_for_method_calls_on_required_module_results() {
    let temp = TempDir::new("check-chained-module-method");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "local Things = require(\"things\")\n\nThings.make(1):go()\nThings.make(1):go():go()\nThings.make()\n",
    )
    .expect("failed to write main source");
    fs::write(
        temp.path().join("src/things.lua"),
        r#"---@class Thing
---@field go fun(self: Thing): Thing

---@param seed number
---@return Thing
local function make(seed)
  return {}
end

return { make = make }
"#,
    )
    .expect("failed to write Lua module");

    let output = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua check");

    let stderr = String::from_utf8(output.stderr).expect("stderr should be valid UTF-8");

    // A later `:go()` must not make `make(1)` look like a method call that
    // also receives `Things` as `self`.
    assert!(!stderr.contains("main.tua:3:1"), "{stderr}");
    assert!(!stderr.contains("main.tua:4:1"), "{stderr}");
    let expected =
        "TL1100: Argument count mismatch. Function expects 1 argument, but none are specified";
    assert!(
        stderr.contains(&format!("main.tua:5:1 error {expected}")),
        "{stderr}"
    );
}

#[test]
fn check_keeps_literal_parameter_contracts_across_module_boundaries() {
    let temp = TempDir::new("check-module-literal-params");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "local Easing = require(\"easing\")\n\nEasing.set(\"linear\")\nEasing.set(\"bounce\")\n",
    )
    .expect("failed to write main source");
    fs::write(
        temp.path().join("src/easing.lua"),
        r#"---@alias EasingName "linear" | "quadout"

---@param name EasingName
local function set(name) end

return { set = set }
"#,
    )
    .expect("failed to write Lua module");

    let output = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua check");

    let stderr = String::from_utf8(output.stderr).expect("stderr should be valid UTF-8");

    assert!(!stderr.contains("main.tua:3:"), "{stderr}");
    let expected = r#"Type '"bounce"' could not be converted into '"linear" | "quadout"'"#;
    assert!(
        stderr.contains(&format!(
            "main.tua:4:12 error {}: {expected}",
            type_mismatch_code()
        )),
        "{stderr}"
    );
}

#[test]
fn build_checks_luacats_function_bodies_and_copies_original_runtime_lua() {
    let temp = TempDir::new("lua-cats-original-function-body");
    fs::write(
        temp.path().join(CONFIG_FILE),
        format!("language = 'luau'\n{DEFAULT_CONFIG_TEXT}"),
    )
    .unwrap();
    let source = temp.path().join("src");
    fs::create_dir_all(&source).unwrap();
    let provider = r#"---@param value number
---@param increment? number
---@return number
---@return boolean
local function advance(value, increment)
  local nextValue = value + (increment or 1)
  return nextValue, true
end

---@generic Value
---@param value Value
---@return Value
local function retain(value)
  return value
end

return { advance = advance, retain = retain }
"#;
    fs::write(source.join("counter.lua"), provider).unwrap();
    fs::write(
        source.join("main.tua"),
        r#"local Counter = require("./counter")
local value: number, updated: boolean = Counter.advance(1)
local name: string = Counter.retain("ember")
local quantity: number = Counter.retain(2)
assert(value == 2 and updated)
assert(name == "ember" and quantity == 2)
"#,
    )
    .unwrap();

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let build = temp.path().join("build");
    assert_eq!(
        fs::read(build.join("counter.lua")).unwrap(),
        provider.as_bytes()
    );
    if let Some(lua) = working_lua_runtime() {
        let runtime = Command::new(lua)
            .arg("main.lua")
            .current_dir(build)
            .output()
            .unwrap();
        assert!(runtime.status.success(), "{runtime:?}");
    }
}

#[test]
fn check_and_build_reject_incomplete_stock_lua_even_when_the_editor_can_recover() {
    let temp = TempDir::new("stock-lua-strict-incomplete-member");
    fs::create_dir(temp.path().join("src")).unwrap();
    fs::write(
        temp.path().join(CONFIG_FILE),
        "language = 'luau'\nsource = 'src'\nout = 'build'\nmain = 'main.lua'\n",
    )
    .unwrap();
    fs::write(
        temp.path().join("src/main.lua"),
        "local State = require(\"./state\")\nreturn State.\n",
    )
    .unwrap();
    fs::write(
        temp.path().join("src/state.lua"),
        "return { score = 42, paused = false }\n",
    )
    .unwrap();

    for command in ["check", "build"] {
        let output = tua()
            .arg(command)
            .current_dir(temp.path())
            .output()
            .unwrap();
        assert!(!output.status.success(), "{command}: {output:?}");
        let diagnostics = String::from_utf8_lossy(&output.stderr);
        assert!(
            diagnostics.contains("main.lua:2:") && diagnostics.contains("TL0001"),
            "{command}: {diagnostics}"
        );
    }
    assert!(!temp.path().join("build/main.lua").exists());
}

#[test]
fn check_lets_callers_omit_optional_lua_doc_parameters() {
    let temp = TempDir::new("check-optional-lua-doc-params");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "local Camera = require(\"camera\")\n\nCamera.new()\nCamera.new({ zoom = 2 })\nCamera.shake(1)\nCamera.shake()\nCamera.shake(1, \"long\")\n",
    )
    .expect("failed to write main source");
    fs::write(
        temp.path().join("src/camera.lua"),
        r#"---@param options? { zoom?: number }
local function new(options) end

---@param amount number
---@param seconds number?
local function shake(amount, seconds) end

return { new = new, shake = shake }
"#,
    )
    .expect("failed to write Lua module");

    let output = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua check");

    let stderr = String::from_utf8(output.stderr).expect("stderr should be valid UTF-8");

    for line in [3, 4, 5] {
        assert!(!stderr.contains(&format!("main.tua:{line}:")), "{stderr}");
    }
    let expected = {
        assert!(
            stderr.contains(
                "main.tua:7:17 error TL1100: Type 'string' could not be converted into 'number?'"
            ),
            "{stderr}"
        );
        "TL1100: Argument count mismatch. Function expects 1 to 2 arguments, but none are specified"
    };
    assert!(
        stderr.contains(&format!("main.tua:6:1 error {expected}")),
        "{stderr}"
    );
}

#[test]
fn check_reports_bad_arguments_in_calls_assigned_to_unannotated_locals() {
    let temp = TempDir::new("check-local-call-arguments");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "local M = require(\"m\")\n\nlocal one = M.double(\"x\")\nlocal two, three = M.double(\"y\")\nlocal fine = M.double(2)\nprint(one, two, three, fine)\n",
    )
    .expect("failed to write main source");
    fs::write(
        temp.path().join("src/m.lua"),
        r#"---@param n number
---@return number
local function double(n) return n * 2 end

return { double = double }
"#,
    )
    .expect("failed to write Lua module");

    let output = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua check");

    let stderr = String::from_utf8(output.stderr).expect("stderr should be valid UTF-8");

    for position in ["3:22", "4:29"] {
        let expected = format!(
            "main.tua:{position} error TL1100: Type 'string' could not be converted into 'number'"
        );
        assert!(stderr.contains(&expected), "{stderr}");
    }
    assert!(
        stderr.contains(
            "main.tua:4:12 error TL1100: Function only returns 1 value, but 2 are required here"
        ),
        "{stderr}"
    );
    assert!(!stderr.contains("main.tua:5:"), "{stderr}");
}

#[test]
fn check_enables_standard_lints_by_default() {
    let temp = TempDir::new("check-default-lints");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "local first, first = 1, 2\nreturn first\n",
    )
    .expect("failed to write source");

    let output = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua check");

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");

    assert!(stdout.contains("main.tua:1:14 warning TL4043"), "{stdout}");
    let expected = "Variable 'first' already defined on column 7";
    assert!(stdout.contains(expected), "{stdout}");
}

#[test]
fn check_counts_type_alias_uses_in_function_return_packs() {
    let temp = TempDir::new("check-type-alias-return-packs");
    let root = temp.path();
    let src = root.join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(
        root.join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .unwrap();
    let source = r#"type Contract = { hp: number }
type Payload = { score: number }
type Factory = () -> Payload
type NeverUsed = number

local function create(): (Contract, boolean)
    return { hp = 1 }, true
end

local factory: Factory = function()
    return { score = 2 }
end

local item, ok = create()
return { hp = item.hp, ok = ok, score = factory().score }
"#;
    for path in ["main.tua", "types.d.luau"] {
        fs::write(src.join(path), source).unwrap();
    }
    let output = tua().arg("check").current_dir(root).output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let diagnostics = String::from_utf8(output.stdout).unwrap();
    for path in ["main.tua", "types.d.luau"] {
        let expected = format!("{path}:4:6 warning TL4075: type `NeverUsed` is never used");
        assert!(diagnostics.contains(&expected), "{diagnostics}");
    }
    assert_eq!(
        diagnostics.matches("warning TL4075").count(),
        2,
        "{diagnostics}"
    );
}

#[test]
fn check_keeps_duplicate_parameter_policy_and_module_overrides() {
    let temp = TempDir::new("check-duplicate-lint-policy");
    let root = temp.path();
    let config = root.join(CONFIG_FILE);
    let base = "language = \"luau\"\n";
    fs::create_dir(root.join("src")).unwrap();
    fs::write(
        root.join("src/main.luau"),
        r#"local repeated, repeated = 1, 2
local _, _ = 1, 2

local function duplicate(argument, argument)
  return argument
end

local object = {}
function object:method(self)
  return self
end

return repeated, duplicate(1, 2), object:method("value")
"#,
    )
    .unwrap();
    let check = || {
        let output = tua().arg("check").current_dir(root).output().unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };

    fs::write(&config, base).unwrap();
    let default = check();
    assert_eq!(default.matches("warning TL4043").count(), 3, "{default}");
    assert!(
        default.contains("main.luau:1:17 warning TL4043"),
        "{default}"
    );
    assert!(default.contains("already defined on column 7"), "{default}");
    assert!(
        default.contains("'self' already defined implicitly"),
        "{default}"
    );

    fs::write(&config, format!("{base}\n[diagnostics]\nrules = false\n")).unwrap();
    assert!(!check().contains("TL4043"));
    fs::write(
        config,
        format!("{base}\n[diagnostics]\nrules = false\nduplicate_parameters = true\n"),
    )
    .unwrap();
    let parameters = check();
    assert_eq!(
        parameters.matches("warning TL4043").count(),
        2,
        "{parameters}"
    );
    assert!(!parameters.contains("main.luau:1:17"), "{parameters}");
    assert!(
        parameters.contains("'self' already defined implicitly"),
        "{parameters}"
    );

    let policy = root.join("src/.luaurc");
    fs::write(&policy, r#"{"lint":{"DuplicateLocal":true}}"#).unwrap();
    let enabled = check();
    assert_eq!(enabled.matches("warning TL4043").count(), 3, "{enabled}");
    fs::write(policy, r#"{"lint":{"DuplicateLocal":false}}"#).unwrap();
    assert!(!check().contains("TL4043"));
}

#[test]
fn check_reports_used_preferred_game_module_shadows() {
    let temp = TempDir::new("check-game-module-shadows");
    let root = temp.path();
    let src = root.join("src");
    fs::create_dir_all(&src).unwrap();
    let manifest = root.join(CONFIG_FILE);
    let config = "language = 'luau'\nsource = 'src'\ntarget = 'luajit'\n";
    fs::write(&manifest, config).unwrap();
    fs::write(src.join("mock.lua"), "return { score = 1 }\n").unwrap();
    let main = src.join("main.luau");
    let source = r#"local ECS = { score = 1 }
local Tween = { score = 2 }
local I18n = { score = 3 }
local Save = { score = 4 }
Save = { score = 5 }
do
    local Camera = require("./mock")
    print(Camera.score)
end
local function sample(Camera)
    return Camera.score
end
return ECS.score + Tween.score + I18n.score + sample({ score = 1 })
"#;
    fs::write(&main, source).unwrap();
    let check = || {
        let output = tua().arg("check").current_dir(root).output().unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    let diagnostics = check();
    for (position, module) in [("1:7", "ECS"), ("2:7", "Tween"), ("10:23", "Camera")] {
        let expected =
            format!("main.luau:{position} warning TL4035: local `{module}` hides Tua's built-in");
        assert!(diagnostics.contains(&expected), "{diagnostics}");
    }
    assert_eq!(
        diagnostics.matches("warning TL4035").count(),
        3,
        "{diagnostics}"
    );

    fs::write(&manifest, format!("{config}\n[ecs]\nenabled = false\n")).unwrap();
    let diagnostics = check();
    assert!(!diagnostics.contains("built-in `ECS`"), "{diagnostics}");
    assert_eq!(
        diagnostics.matches("warning TL4035").count(),
        2,
        "{diagnostics}"
    );

    fs::write(
        &manifest,
        format!("{config}\n[diagnostics.severity]\nTL4035 = 'allow'\n"),
    )
    .unwrap();
    assert!(!check().contains("TL4035"));

    fs::write(&manifest, config).unwrap();
    let rc = root.join(".luaurc");
    fs::write(&rc, r#"{"lint":{"LocalShadow":false}}"#).unwrap();
    assert!(!check().contains("TL4035"));
    fs::remove_file(rc).unwrap();
    fs::write(&main, format!("--!nolint LocalShadow\n{source}")).unwrap();
    assert!(!check().contains("TL4035"));
}

#[test]
fn check_reports_qualified_upstream_lints_without_overrides() {
    let temp = TempDir::new("check-standard-native-lints");
    let root = temp.path();
    let manifest = root.join(CONFIG_FILE);
    let config = "language = \"luau\"\ntarget = \"luajit\"\n";
    fs::write(&manifest, config).unwrap();
    fs::create_dir(root.join("src")).unwrap();
    fs::write(
        root.join("src/main.luau"),
        r#"--!nonstrict
local extent = math.max(1,
math.min(2, 3))

local _ = 5
local retained = _

local function repeated()
  return 1
end
local previous = repeated()
local function repeated()
  return 2
end

local flag = true
local misleading = flag and false or 42
local negated = not flag == flag
local huge = 9007199254740993

local function scratch()
  Scratch = 1
  return Scratch
end

return extent, retained, previous, repeated(), misleading, negated, huge, scratch()
"#,
    )
    .unwrap();
    let check = || {
        let output = tua().arg("check").current_dir(root).output().unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    let diagnostics = check();
    for expected in [
        "3:1 warning TL4037",
        "6:18 warning TL4039",
        "12:16 warning TL4046",
        "17:20 warning TL4048",
        "18:17 warning TL4051",
        "19:14 warning TL4050",
        "22:3 warning TL4052",
    ] {
        assert!(
            diagnostics.contains(&format!("main.luau:{expected}")),
            "{diagnostics}"
        );
    }
    assert_eq!(diagnostics.matches("warning TL").count(), 7);

    fs::write(
        manifest,
        format!("{config}\n[diagnostics]\nrules = false\n"),
    )
    .unwrap();
    assert!(!check().contains("warning TL"));
}

#[test]
fn check_reports_suspicious_for_ranges_at_the_bounds() {
    let temp = TempDir::new("check-native-for-range-lint");
    let root = temp.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join(CONFIG_FILE),
        "language = 'luau'\ntarget = 'love11-luajit'\nsource = 'src'\n",
    )
    .unwrap();
    fs::write(
        root.join("src/main.tua"),
        r#"local items = { 1, 2, 3 }
for index = #items, 0 do
    print(index)
end
for index = 7.5, 8 do
    print(index)
end
for index = 0x10, 0x0a do
    print(index)
end
for index = #items, 1, -1 do
    print(index)
end
for index = 7.5, 8, 0.5 do
    print(index)
end
"#,
    )
    .unwrap();
    let output = tua().arg("check").current_dir(root).output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let diagnostics = String::from_utf8(output.stdout).unwrap();
    for expected in [
        "2:13 warning TL4042: For loop should iterate backwards; did you forget to specify -1 as step? Also consider changing 0 to 1 since arrays start at 1",
        "5:13 warning TL4042: For loop ends at 7.5 instead of 8; did you forget to specify step?",
        "8:13 warning TL4042: For loop should iterate backwards; did you forget to specify -1 as step?",
    ] {
        assert!(diagnostics.contains(expected), "{expected}\n{diagnostics}");
    }
    assert_eq!(diagnostics.matches("warning TL4042").count(), 3);
}

#[test]
fn check_validates_stock_string_literals_at_authored_ranges() {
    let temp = TempDir::new("check-stock-string-lints");
    let root = temp.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join(CONFIG_FILE),
        "language = 'luau'\ntarget = 'love11-luajit'\nsource = 'src'\n",
    )
    .unwrap();
    let main = root.join("src/main.tua");
    let source = r#"local subject = "A12"
local _ = string.format("%a %p", 6, subject)
local _ = string.match(subject, "%f[%a]")
local _ = string.gsub(subject, "(%d)", "%x")
local _ = os.date("%e %F %Q")
local _ = string.find(subject, "[", 1, true)
local _ = string.format("\x25")
local _ = ("%100d"):format(1)
local _ = string.find(subject, "[", 1, false)
local _ = string.gsub(subject, "(%d)", "%2")
local _ = string.match(subject, "\xff%")
do
    local string = {
        format = function(_value: string): string
            return "custom"
        end,
    }
    local _ = string.format("%")
end
"#;
    fs::write(&main, source).unwrap();
    let check = || {
        let output = tua().arg("check").current_dir(root).output().unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    let diagnostics = check();
    for expected in [
        "7:25 warning TL4044: invalid format string: unfinished format specifier",
        "8:11 warning TL4044: invalid format string: format width or precision exceeds two digits",
        "9:32 warning TL4044: invalid match pattern: character class is missing a closing `]`",
        "10:40 warning TL4044: invalid match replacement: capture reference `%2` does not exist",
        "11:33 warning TL4044: invalid match pattern: unfinished character class",
    ] {
        assert!(diagnostics.contains(expected), "{expected}\n{diagnostics}");
    }
    assert_eq!(diagnostics.matches("warning TL4044").count(), 5);

    fs::write(&main, format!("--!nolint FormatString\n{source}")).unwrap();
    assert!(!check().contains("TL4044"));
    fs::write(&main, source).unwrap();
    let luau_config = root.join(".luaurc");
    fs::write(&luau_config, r#"{"lint":{"FormatString":false}}"#).unwrap();
    assert!(!check().contains("TL4044"));
    fs::remove_file(luau_config).unwrap();

    fs::write(
        root.join("src/overrides.luau"),
        "--!nonstrict\nstring.format = function(value)\n    return value\nend\n",
    )
    .unwrap();
    let diagnostics = check();
    assert!(!diagnostics.contains("main.tua:7:"), "{diagnostics}");
    assert!(
        diagnostics.contains("main.tua:8:11 warning TL4044"),
        "{diagnostics}"
    );
    assert_eq!(diagnostics.matches("warning TL4044").count(), 4);
}

#[test]
fn check_validates_runtime_type_names_on_stock_values() {
    let temp = TempDir::new("check-runtime-type-names");
    let root = temp.path();
    fs::create_dir_all(root.join("src")).unwrap();
    let manifest = root.join(CONFIG_FILE);
    let config = "language = 'luau'\ntarget = 'love11-luajit'\nsource = 'src'\n";
    fs::write(&manifest, config).unwrap();
    let main = root.join("src/main.tua");
    let source = r#"local canvas = love.graphics.newCanvas()
local function inspect(value)
    local _ = type(value) == "String"
    local _ = type(value) == "cdata"
    local _ = "vector" ~= type(value)
    local _ = canvas:type() == "Canavs"
    local _ = canvas:typeOf("Drawable")
    local _ = canvas:typeOf "image"
    return canvas:typeOf("Drawble")
end
return inspect
"#;
    fs::write(&main, source).unwrap();
    fs::write(
        root.join("src/custom.luau"),
        "local function type(_value)\n    return 'String'\nend\nreturn type(1) == 'String'\n",
    )
    .unwrap();
    let check = || {
        let output = tua().arg("check").current_dir(root).output().unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    let diagnostics = check();
    for expected in [
        "3:30 warning TL4041: unknown LuaJIT runtime type name `String`; did you mean `string`?",
        "5:15 warning TL4041: unknown LuaJIT runtime type name `vector`; expected a value returned by the built-in `type(...)`",
        "6:32 warning TL4041: unknown LOVE object type name `Canavs`; expected a LOVE 11.x object type name",
        "8:29 warning TL4041: unknown LOVE object type name `image`; did you mean `Image`?",
        "9:26 warning TL4041: unknown LOVE object type name `Drawble`; expected a LOVE 11.x object type name",
    ] {
        assert!(diagnostics.contains(expected), "{expected}\n{diagnostics}");
    }
    assert_eq!(diagnostics.matches("warning TL4041").count(), 5);

    fs::write(
        &manifest,
        format!("{config}\n[diagnostics]\nglobals = ['type']\n"),
    )
    .unwrap();
    let diagnostics = check();
    assert!(!diagnostics.contains("unknown LuaJIT runtime type"));
    assert_eq!(diagnostics.matches("warning TL4041").count(), 3);

    fs::write(&manifest, config).unwrap();
    fs::write(&main, format!("--!nolint UnknownType\n{source}")).unwrap();
    assert!(!check().contains("TL4041"));
    fs::write(&main, source).unwrap();
    fs::write(root.join(".luaurc"), r#"{"lint":{"UnknownType":false}}"#).unwrap();
    assert!(!check().contains("TL4041"));
}

#[test]
fn check_preserves_stock_and_unscoped_global_write_guidance() {
    let temp = TempDir::new("check-stock-global-writes");
    let root = temp.path();
    fs::create_dir_all(root.join("src")).unwrap();
    let manifest = root.join(CONFIG_FILE);
    let config = "language = 'luau'\ntarget = 'love11-luajit'\nsource = 'src'\n";
    fs::write(
        &manifest,
        format!("{config}\n[diagnostics]\nglobals = ['ConfiguredExternal']\n"),
    )
    .unwrap();
    let main = root.join("src/main.tua");
    let source = r#"--!nonstrict
Project = {}
Project = {}
function update()
    Nested = true
end
function love.load()
    update()
end
ConfiguredExternal = true
math = math
jit = jit
os = os
do
    local print = function(_value)
        return true
    end
    print = print
end
return Project
"#;
    fs::write(&main, source).unwrap();
    let check = || {
        let output = tua().arg("check").current_dir(root).output().unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    let diagnostics = check();
    for (line, name) in [(11, "math"), (12, "jit"), (13, "os")] {
        assert!(
            diagnostics.contains(&format!(
                "main.tua:{line}:1 warning TL4038: built-in global `{name}`"
            )),
            "{diagnostics}"
        );
    }
    assert!(
        diagnostics.contains("main.tua:2:1 warning TL4063"),
        "{diagnostics}"
    );
    assert!(
        diagnostics.contains("main.tua:4:10 warning TL4063"),
        "{diagnostics}"
    );
    assert_eq!(diagnostics.matches("warning TL4038").count(), 3);
    assert_eq!(diagnostics.matches("warning TL4063").count(), 2);

    fs::write(&main, format!("--!nolint BuiltinGlobalWrite\n{source}")).unwrap();
    let diagnostics = check();
    assert!(!diagnostics.contains("TL4038"));
    assert_eq!(diagnostics.matches("warning TL4063").count(), 2);
    fs::write(&main, source).unwrap();
    fs::write(
        &manifest,
        format!("{config}\n[diagnostics]\nrules = false\n"),
    )
    .unwrap();
    fs::write(
        root.join(".luaurc"),
        r#"{"lint":{"BuiltinGlobalWrite":true}}"#,
    )
    .unwrap();
    let diagnostics = check();
    assert_eq!(diagnostics.matches("warning TL4038").count(), 3);
    assert!(!diagnostics.contains("TL4063"));

    fs::write(&main, source.replace("os = os", "ECS = ECS")).unwrap();
    let output = tua().arg("check").current_dir(root).output().unwrap();
    assert!(!output.status.success(), "{output:?}");
    let diagnostics = String::from_utf8(output.stderr).unwrap();
    assert!(
        diagnostics.contains("main.tua:13:1 warning TL4038: built-in global `ECS`"),
        "{diagnostics}"
    );
    assert!(
        diagnostics.contains("error TL2010: Cannot inject host helper ECS"),
        "{diagnostics}"
    );
}

#[test]
fn build_uses_a_project_global_instead_of_the_helper_of_the_same_name() {
    let temp = TempDir::new("project-global-helper-names");
    let root = temp.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join(CONFIG_FILE),
        "language = 'luau'\ntarget = 'love11-luajit'\nsource = 'src'\nout = 'build'\n",
    )
    .unwrap();
    fs::write(
        root.join("src/thing.lua"),
        "return {\n    new = function()\n        return { mine = \"project\" }\n    end,\n}\n",
    )
    .unwrap();
    fs::write(
        root.join("src/other.tua"),
        r#"local function mine(): string
    local view = Camera.new()
    local bus = signal.new()
    return view.mine .. bus.mine
end
return mine
"#,
    )
    .unwrap();
    let main = root.join("src/main.tua");
    let build = |source: &str| {
        fs::write(&main, source).unwrap();
        tua().arg("build").current_dir(root).output().unwrap()
    };
    let emitted = || fs::read_to_string(root.join("build/other.lua")).unwrap();

    // Build order and the cache must both follow a change in another file.
    for _ in 0..2 {
        let output = build(
            "Camera = require(\"thing\")\nsignal = require(\"thing\")\nlocal mine = require(\"other\")\nassert(mine() == \"projectproject\")\n",
        );
        assert!(output.status.success(), "{output:?}");
        let diagnostics = String::from_utf8(output.stdout).unwrap();
        assert!(
            diagnostics.contains("main.tua:1:1 warning TL4038: built-in global `Camera`"),
            "{diagnostics}"
        );
        assert!(!emitted().contains("require(\"tua"), "{}", emitted());
        assert!(!root.join("build/tuacamera.lua").exists());
        if let Some(lua) = working_lua_runtime() {
            let run = Command::new(lua)
                .args(["-e", "package.path = './?.lua'; dofile('main.lua')"])
                .current_dir(root.join("build"))
                .output()
                .unwrap();
            assert!(run.status.success(), "{run:?}");
        }

        let output = build("local mine = require(\"other\")\nprint(mine)\n");
        assert!(
            !output.status.success(),
            "the built-in camera has no `mine`"
        );
        let diagnostics = String::from_utf8(output.stderr).unwrap();
        assert!(diagnostics.contains("other.tua"), "{diagnostics}");
    }
}

#[test]
fn build_qualifies_defining_stock_writes_and_checks_actual_reads() {
    let temp = TempDir::new("qualify-stock-write-targets");
    let root = temp.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join(CONFIG_FILE),
        "language = 'luau'\ntarget = 'love11-luajit'\nsource = 'src'\nout = 'build'\n",
    )
    .unwrap();
    let main = root.join("src/main.tua");
    fs::write(
        &main,
        r#"--!nocheck
warn = function(_value)
    return 3
end
table.tuaAdded = true
function string.tuaAdded(_value)
    return "owned"
end
local key = "tuaComputed"
local library = table
library[key] = 42
return 1
"#,
    )
    .unwrap();
    let build = || {
        tua()
            .args(["build", "--no-cache", "--emit-on-error"])
            .current_dir(root)
            .output()
            .unwrap()
    };
    let output = build();
    assert!(output.status.success(), "{output:?}");
    let artifact = root.join("build/main.lua");
    let emitted = fs::read_to_string(&artifact).unwrap();
    for source in [
        "warn = function",
        "table.tuaAdded = true",
        "library[key] = 42",
    ] {
        assert!(emitted.contains(source), "{emitted}");
    }

    for (source, unavailable) in [
        ("warn('missing')", "global: warn"),
        ("table.clone = nil\ntable.other += 1", "member: table.other"),
        ("table.missing.child = true", "member: table.missing"),
        ("table[buffer.create(4)] = true", "global: buffer"),
    ] {
        fs::write(&main, format!("--!nocheck\n{source}\n")).unwrap();
        let output = build();
        assert!(!output.status.success(), "{output:?}");
        let diagnostics = String::from_utf8(output.stderr).unwrap();
        assert!(
            diagnostics.contains(&format!("error TL2010: Unavailable runtime {unavailable}")),
            "{diagnostics}"
        );
        assert_eq!(fs::read_to_string(&artifact).unwrap(), emitted);
    }
}

#[test]
fn build_requires_stock_lua_interfaces_only_for_typed_dependencies() {
    let temp = TempDir::new("stock-lua-interface-scope");
    let root = temp.path();
    let src = root.join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(
        root.join(CONFIG_FILE),
        "language = 'luau'\nsource = 'src'\nout = 'build'\ntarget = 'love11-luajit'\n",
    )
    .unwrap();
    let host = src.join("runtime.lua");
    let runtime =
        "local value = 0x10ULL\nlocal function get()\n    return value\nend\nreturn get()\n";
    fs::write(&host, runtime).unwrap();
    let main = src.join("main.tua");
    fs::write(&main, "return 7\n").unwrap();
    let check = || tua().arg("check").current_dir(root).output().unwrap();
    let build = || {
        tua()
            .args(["build", "--emit-on-error", "--no-cache"])
            .current_dir(root)
            .output()
            .unwrap()
    };
    let output = check();
    assert!(output.status.success(), "{output:?}");
    let output = build();
    assert!(output.status.success(), "{output:?}");
    let artifact = root.join("build/main.lua");
    let before = fs::read_to_string(&artifact).unwrap();
    assert_eq!(
        fs::read_to_string(root.join("build/runtime.lua")).unwrap(),
        runtime
    );

    fs::write(
        &main,
        "local runtime = require('./runtime')\nreturn runtime\n",
    )
    .unwrap();
    for output in [check(), build()] {
        assert!(!output.status.success(), "{output:?}");
        let diagnostic = String::from_utf8(output.stderr).unwrap();
        assert!(
            diagnostic.contains("runtime.lua:")
                && diagnostic.contains("LuaCATS interface is not qualified"),
            "{diagnostic}"
        );
        assert!(
            diagnostic.contains("main.tua:1:25 error TL1013: cannot check module `./runtime`"),
            "{diagnostic}"
        );
    }
    assert_eq!(fs::read_to_string(&artifact).unwrap(), before);
}

#[test]
fn check_applies_default_inline_ignores() {
    let temp = TempDir::new("check-inline-ignores");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(
            r#"source = "src"
out = "build"
target = "love11-luajit"
extension = "tua"
emit_maps = true
"#,
        ),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        format!(
            r#"
-- tua-ignore-next-line {}
local hp: number = "full"
print(hp)
"#,
            type_mismatch_code()
        ),
    )
    .expect("failed to write source");

    let output = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua check");

    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");

    assert!(stdout.contains("checked 1 file(s)"));
}

#[test]
fn build_compiles_nested_source_tree_to_matching_output_tree() {
    let temp = TempDir::new("build-nested");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src/systems/player")).expect("failed to create source");
    fs::create_dir_all(temp.path().join("src/assets")).expect("failed to create ignored source");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"
local Player = require("systems.player.core")

return Player
"#,
    )
    .expect("failed to write main.tua");
    fs::write(
        temp.path().join("src/systems/player/core.tua"),
        r#"
type Player = {
  hp: number,
}

local function damage(player: Player, amount: number): Player
  player.hp -= amount
  return player
end

return {
  damage = damage,
}
"#,
    )
    .expect("failed to write nested source");
    fs::write(
        temp.path().join("src/assets/ignored.lua"),
        "return { ignored = true }\n",
    )
    .expect("failed to write ignored lua");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");

    assert!(stdout.contains("built 3 file(s)"));

    let main_output =
        fs::read_to_string(temp.path().join("build/main.lua")).expect("failed to read main output");
    let nested_output = fs::read_to_string(temp.path().join("build/systems/player/core.lua"))
        .expect("failed to read nested output");
    let lua_output = fs::read_to_string(temp.path().join("build/assets/ignored.lua"))
        .expect("failed to read copied lua output");

    assert!(main_output.contains(r#"require("systems.player.core")"#));
    assert!(!main_output.contains(": Player"));
    assert!(!nested_output.contains("-="));
    assert!(!nested_output.contains("type Player"));
    assert_eq!(lua_output, "return { ignored = true }\n");
    if let Some(lua) = working_lua_runtime() {
        let runtime = Command::new(lua)
            .args([
                "-e",
                "assert(require('main').damage({ hp = 7 }, 2).hp == 5)",
            ])
            .current_dir(temp.path().join("build"))
            .output()
            .unwrap();
        assert!(runtime.status.success(), "{runtime:?}");
    }

    let nested_map = fs::read_to_string(temp.path().join("build/systems/player/core.lua.map.json"))
        .expect("failed to read nested source map");
    let nested_map: Value = serde_json::from_str(&nested_map).expect("source map should be JSON");

    assert_eq!(nested_map["version"], 1);
    assert_eq!(nested_map["generated"], "build/systems/player/core.lua");
    assert_eq!(nested_map["source"], "src/systems/player/core.tua");
    assert!(nested_map["lineMappings"]
        .as_array()
        .is_some_and(|mappings| !mappings.is_empty()));

    let debugger_map = fs::read_to_string(temp.path().join("build/systems/player/core.lua.map"))
        .expect("failed to read debugger source map");
    let debugger_map: Value =
        serde_json::from_str(&debugger_map).expect("debugger source map should be JSON");

    assert_eq!(debugger_map["version"], 3);
    assert_eq!(debugger_map["file"], "core.lua");
    assert_eq!(debugger_map["sourceRoot"], "../../..");
    assert_eq!(
        debugger_map["sources"],
        json!(["src/systems/player/core.tua"])
    );
    assert!(debugger_map["mappings"]
        .as_str()
        .is_some_and(|mappings| !mappings.is_empty()));
}

#[test]
fn build_emits_configured_main_source_as_root_main_lua() {
    let temp = TempDir::new("build-configured-main");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(
            r#"
source = "src"
out = "build"
main = "love/boot.tua"
target = "love11-luajit"
extension = "tua"
emit_maps = true
"#,
        ),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src/love")).expect("failed to create source");
    fs::write(
        temp.path().join("src/love/boot.tua"),
        "local ready: boolean = true\nreturn ready\n",
    )
    .expect("failed to write boot source");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let mirrored = fs::read_to_string(temp.path().join("build/love/boot.lua")).unwrap();
    let entry = fs::read_to_string(temp.path().join("build/main.lua")).unwrap();
    assert_eq!(mirrored, entry);
    assert_eq!(
        entry.split_whitespace().collect::<Vec<_>>().join(" "),
        "local ready = true return ready"
    );

    let map: Value = serde_json::from_str(
        &fs::read_to_string(temp.path().join("build/main.lua.map.json"))
            .expect("failed to read configured main source map"),
    )
    .expect("configured main source map should be JSON");

    assert_eq!(map["generated"], "build/main.lua");
    assert_eq!(map["source"], "src/love/boot.tua");
}

#[test]
fn build_reports_duplicate_root_main_output_for_configured_main_source() {
    let temp = TempDir::new("build-configured-main-collision");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(
            r#"
source = "src"
out = "build"
main = "love/boot.tua"
target = "love11-luajit"
extension = "tua"
emit_maps = true
"#,
        ),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src/love")).expect("failed to create love source");
    fs::write(temp.path().join("src/main.tua"), "return \"default\"\n")
        .expect("failed to write default main");
    fs::write(temp.path().join("src/love/boot.tua"), "return \"boot\"\n")
        .expect("failed to write configured main");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(!output.status.success());

    let stderr = String::from_utf8(output.stderr)
        .expect("stderr should be valid UTF-8")
        .replace('\\', "/");

    assert!(
        stderr.contains("error TL2003: Conflicting Luau output paths"),
        "{stderr}"
    );
    assert!(stderr.contains("build/main.lua"));
    assert!(stderr.contains("src/main.tua"));
    assert!(stderr.contains("src/love/boot.tua"));
    assert!(!temp.path().join("build/main.lua").exists());
    assert!(!temp.path().join("build/love/boot.lua").exists());
}

#[test]
fn build_emit_on_error_leaves_output_untouched_when_entry_paths_collide() {
    let temp = TempDir::new("build-configured-main-collision-emit");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(
            r#"
source = "src"
out = "build"
main = "love/boot.tua"
target = "love11-luajit"
extension = "tua"
emit_maps = true
"#,
        ),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src/love")).expect("failed to create love source");
    fs::write(temp.path().join("src/main.tua"), "return \"default\"\n")
        .expect("failed to write default main");
    fs::write(temp.path().join("src/love/boot.tua"), "return \"boot\"\n")
        .expect("failed to write configured main");

    let output = tua()
        .args(["build", "--emit-on-error"])
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build --emit-on-error");

    assert!(!output.status.success());

    let stderr = String::from_utf8(output.stderr)
        .expect("stderr should be valid UTF-8")
        .replace('\\', "/");

    assert!(stderr.contains("build/main.lua"));
    assert!(stderr.contains("error TL2003"), "{stderr}");
    assert!(!temp.path().join("build/love/boot.lua").exists());
    assert!(!temp.path().join("build/main.lua").exists());
    assert!(!temp.path().join("build/main.lua.map.json").exists());
    assert!(!temp.path().join("build/main.lua.map").exists());
}

#[test]
fn build_respects_disabled_source_maps() {
    let temp = TempDir::new("build-no-source-maps");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(
            r#"
source = "src"
out = "build"
target = "love11-luajit"
extension = "tua"
emit_maps = false
"#,
        ),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(temp.path().join("src/main.tua"), "return 1\n").expect("failed to write source");
    fs::create_dir_all(temp.path().join("build")).expect("failed to create stale output");
    fs::write(temp.path().join("build/main.lua.map.json"), "{}\n")
        .expect("failed to write stale Tua source map");
    fs::write(temp.path().join("build/main.lua.map"), "{}\n")
        .expect("failed to write stale debugger source map");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(output.status.success());
    assert!(temp.path().join("build/main.lua").is_file());
    assert_eq!(
        fs::read_to_string(temp.path().join("build/main.lua.map.json")).unwrap(),
        "{}\n"
    );
    assert_eq!(
        fs::read_to_string(temp.path().join("build/main.lua.map")).unwrap(),
        "{}\n"
    );
}

#[test]
fn declaration_modules_are_checked_but_never_emitted() {
    let temp = TempDir::new("declaration-module-output");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(
            r#"source = "src"
out = "build"
main = "main.tua"
extension = "tua"
"#,
        ),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::create_dir_all(temp.path().join("build")).expect("failed to create build");
    fs::write(
        temp.path().join("src/main.tua"),
        "type Player = index<typeof(require(\"./types\")), \"Player\">\nlocal player: Player = { hp = 1 }\nreturn player\n",
    )
    .expect("failed to write main");
    fs::write(
        temp.path().join("src/types.d.tua"),
        "export type Player = { hp: number }\nlocal function interface(): { Player: Player }\n  error(\"analysis-only type interface\")\nend\nreturn interface()\n",
    )
    .expect("failed to write declarations");
    fs::write(temp.path().join("build/types.d.lua"), "stale\n")
        .expect("failed to write stale declaration output");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(temp.path().join("build/main.lua").is_file());
    assert!(!fs::read_to_string(temp.path().join("build/main.lua"))
        .unwrap()
        .contains("require"));
    assert_eq!(
        fs::read_to_string(temp.path().join("build/types.d.lua")).unwrap(),
        "stale\n"
    );
}

#[test]
fn declaration_modules_type_check_erased_bodies() {
    let temp = TempDir::new("declaration-module-runtime");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(temp.path().join("src/main.tua"), "return {}\n").expect("failed to write main");
    fs::write(
        temp.path().join("src/bad.d.tua"),
        "local value: string = 1\n",
    )
    .expect("failed to write declaration");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(!output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains(&format!("bad.d.tua:1:23 error {}", type_mismatch_code())));
    assert!(!temp.path().join("build/bad.d.lua").exists());
}

#[test]
fn asset_pipeline_caches_typed_generated_modules_and_invalidates_by_content() {
    let temp = TempDir::new("asset-pipeline-cache");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::create_dir_all(temp.path().join("assets")).expect("failed to create assets");
    fs::create_dir_all(temp.path().join("tools")).expect("failed to create tools");
    fs::write(temp.path().join("assets/world.txt"), "first\n")
        .expect("failed to write pipeline input");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(
            r#"source = "src"
out = "build"
main = "main.tua"
extension = "tua"

[[asset_pipelines]]
name = "world"
inputs = ["assets/**/*.txt", "tools/import.sh"]
command = ["sh", "tools/import.sh"]
output = "src/generated/world"
version = "1"
"#,
        ),
    )
    .expect("failed to write config");
    let (main, declaration) = (
        r#"type Room = index<typeof(require("./generated/world/types")), "Room">
local room: Room = { name = "start" }
return room
"#,
        r#"export type Room = { name: string }

type TypeExports = { Room: Room }

local function interface(): TypeExports
error("analysis-only type interface")
end

return interface()
"#,
    );
    fs::write(temp.path().join("src/main.tua"), main).expect("failed to write main");
    fs::write(
        temp.path().join("tools/import.sh"),
        format!(
            r#"set -eu
count_file="$TUA_ASSET_PIPELINE_PROJECT_ROOT/runs.txt"
count=0
if [ -f "$count_file" ]; then count=$(sed -n '1p' "$count_file"); fi
count=$((count + 1))
printf '%s\n' "$count" > "$count_file"
mkdir -p "$TUA_ASSET_PIPELINE_OUTPUT_DIR"
cat > "$TUA_ASSET_PIPELINE_OUTPUT_DIR/types.d.tua" <<'TUA_TYPES'
{declaration}TUA_TYPES
printf '{{"version":1,"outputs":["types.d.tua"],"diagnostics":[]}}\n' > "$TUA_ASSET_PIPELINE_MANIFEST"
"#,
        ),
    )
    .expect("failed to write importer");

    let first = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .expect("failed to run first check");
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert_eq!(
        fs::read_to_string(temp.path().join("runs.txt")).expect("missing importer count"),
        "1\n"
    );
    assert!(temp
        .path()
        .join("src/generated/world/types.d.tua")
        .is_file());

    let cached = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .expect("failed to run cached check");
    assert!(cached.status.success());
    assert_eq!(
        fs::read_to_string(temp.path().join("runs.txt")).expect("missing importer count"),
        "1\n",
        "unchanged inputs should reuse the content-addressed cache"
    );

    fs::write(temp.path().join("assets/world.txt"), "second\n")
        .expect("failed to update pipeline input");
    let rebuilt = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to build after input edit");
    assert!(
        rebuilt.status.success(),
        "{}",
        String::from_utf8_lossy(&rebuilt.stderr)
    );
    assert_eq!(
        fs::read_to_string(temp.path().join("runs.txt")).expect("missing importer count"),
        "2\n"
    );
    assert!(temp.path().join("build/main.lua").is_file());
    assert!(!temp
        .path()
        .join("build/generated/world/types.d.lua")
        .exists());
    let emitted = fs::read_to_string(temp.path().join("build/main.lua")).unwrap();
    assert!(!emitted.contains("require("), "{emitted}");
}

#[test]
fn asset_pipeline_surfaces_structured_importer_diagnostics() {
    let temp = TempDir::new("asset-pipeline-diagnostic");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::create_dir_all(temp.path().join("assets")).expect("failed to create assets");
    fs::create_dir_all(temp.path().join("tools")).expect("failed to create tools");
    fs::write(temp.path().join("src/main.tua"), "return {}\n").expect("failed to write main");
    fs::write(temp.path().join("assets/world.txt"), "good room\n").expect("failed to write input");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(
            r#"source = "src"
out = "build"

[[asset_pipelines]]
name = "world"
inputs = ["assets/world.txt", "tools/import.sh"]
command = ["sh", "tools/import.sh"]
output = "src/generated/world"
"#,
        ),
    )
    .expect("failed to write config");
    fs::write(
        temp.path().join("tools/import.sh"),
        r#"set -eu
if grep -q '^good room$' assets/world.txt; then
    echo 'return 42' > "$TUA_ASSET_PIPELINE_OUTPUT_DIR/room.lua"
    echo '{"version":1,"outputs":["room.lua"]}' > "$TUA_ASSET_PIPELINE_MANIFEST"
    exit 0
fi
printf '{"version":1,"outputs":[],"diagnostics":[{"severity":"error","message":"unknown room symbol","path":"assets/world.txt","line":1,"column":5}]}\n' > "$TUA_ASSET_PIPELINE_MANIFEST"
"#,
    )
    .expect("failed to write importer");

    let check = || {
        tua()
            .arg("check")
            .current_dir(temp.path())
            .output()
            .unwrap()
    };
    assert!(check().status.success());
    fs::write(temp.path().join("assets/world.txt"), "bad room\n").unwrap();
    let generated = temp.path().join("src/generated/world/room.lua");
    for _ in 0..2 {
        let output = check();
        assert!(!output.status.success());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("assets/world.txt:1:5 error TL2011"),
            "{stderr}"
        );
        assert!(stderr.contains("asset pipeline `world`: unknown room symbol"));
        assert_eq!(fs::read_to_string(&generated).unwrap(), "return 42\n");
    }
}

#[cfg(unix)]
#[test]
fn asset_pipeline_times_out_and_removes_staging_output() {
    let temp = TempDir::new("asset-pipeline-timeout");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::create_dir_all(temp.path().join("assets")).expect("failed to create assets");
    fs::create_dir_all(temp.path().join("tools")).expect("failed to create tools");
    fs::write(temp.path().join("src/main.tua"), "return {}\n").expect("failed to write main");
    fs::write(temp.path().join("assets/world.txt"), "world\n").expect("failed to write input");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(
            r#"source = "src"
out = "build"

[[asset_pipelines]]
name = "world"
inputs = ["assets/world.txt", "tools/import.sh"]
command = ["sh", "tools/import.sh"]
output = "src/generated/world"
timeout_ms = 20
"#,
        ),
    )
    .expect("failed to write config");
    fs::write(temp.path().join("tools/import.sh"), "exec sleep 30\n")
        .expect("failed to write importer");
    let child = tua()
        .arg("check")
        .current_dir(temp.path())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to run check");
    // The focused importer test times cancellation without CLI startup.
    let output = wait_for_child_output(child, Duration::from_secs(10));
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("importer timed out after 20 ms"),
        "{stderr}"
    );
    let cache = temp.path().join(".tua/cache/asset-pipelines/world");
    assert!(
        fs::read_dir(cache)
            .expect("pipeline cache directory should exist")
            .next()
            .is_none(),
        "timed-out importer staging directory should be removed"
    );
}

#[cfg(unix)]
#[test]
fn asset_pipeline_rejects_oversized_manifest_and_removes_staging_output() {
    let temp = TempDir::new("asset-pipeline-manifest-limit");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::create_dir_all(temp.path().join("assets")).expect("failed to create assets");
    fs::create_dir_all(temp.path().join("tools")).expect("failed to create tools");
    fs::write(temp.path().join("src/main.tua"), "return {}\n").expect("failed to write main");
    fs::write(temp.path().join("assets/world.txt"), "world\n").expect("failed to write input");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(
            r#"source = "src"
out = "build"

[[asset_pipelines]]
name = "world"
inputs = ["assets/world.txt", "tools/import.sh"]
command = ["sh", "tools/import.sh"]
output = "src/generated/world"
max_manifest_bytes = 64
"#,
        ),
    )
    .expect("failed to write config");
    fs::write(
        temp.path().join("tools/import.sh"),
        "printf '%0128d' 0 > \"$TUA_ASSET_PIPELINE_MANIFEST\"\n",
    )
    .expect("failed to write importer");

    let output = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .expect("failed to run check");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("manifest exceeds the 64-byte limit"),
        "{stderr}"
    );
    let cache = temp.path().join(".tua/cache/asset-pipelines/world");
    assert!(
        fs::read_dir(cache)
            .expect("pipeline cache directory should exist")
            .next()
            .is_none(),
        "invalid importer staging directory should be removed"
    );
}

#[cfg(unix)]
#[test]
fn asset_pipeline_bounds_failed_importer_stderr() {
    let temp = TempDir::new("asset-pipeline-stderr-limit");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::create_dir_all(temp.path().join("assets")).expect("failed to create assets");
    fs::create_dir_all(temp.path().join("tools")).expect("failed to create tools");
    fs::write(temp.path().join("src/main.tua"), "return {}\n").expect("failed to write main");
    fs::write(temp.path().join("assets/world.txt"), "world\n").expect("failed to write input");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(
            r#"source = "src"
out = "build"

[[asset_pipelines]]
name = "world"
inputs = ["assets/world.txt", "tools/import.sh"]
command = ["sh", "tools/import.sh"]
output = "src/generated/world"
max_stderr_bytes = 8
"#,
        ),
    )
    .expect("failed to write config");
    fs::write(
        temp.path().join("tools/import.sh"),
        "printf 'abcdefghSHOULD_NOT_APPEAR' >&2\nexit 7\n",
    )
    .expect("failed to write importer");

    let output = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .expect("failed to run check");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("abcdefgh… [stderr truncated]"), "{stderr}");
    assert!(!stderr.contains("SHOULD_NOT_APPEAR"), "{stderr}");
}

#[test]
fn pgm_import_and_optional_decoder_preserve_integer_samples() {
    let temp = TempDir::new("pgm");
    let root = temp.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("height.pgm"), b"P5\n2 1\n65535\n\x01\x00\xab\xcd").unwrap();
    fs::write(
        root.join(CONFIG_FILE),
        diagnostic_project_config(
            r#"source = "src"
out = "build"
[[asset_pipelines]]
name = "terrain"
builtin = "pgm"
inputs = ["height.pgm"]
output = "src/generated/terrain"
"#,
        ),
    )
    .unwrap();
    fs::write(
        root.join("src/main.tua"),
        r#"local map = require("generated.terrain.map")
assert(map:get(0, 0) == 256 and map:get(1, 0) == 43981)
"#,
    )
    .unwrap();
    let build = || tua().arg("build").current_dir(root).output().unwrap();
    let built = build();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let out = root.join("build");
    assert!(out.join("generated/terrain/map.lua").is_file());
    assert!(!out.join("tuapgm.lua").exists() && !out.join("height.pgm").exists());
    if let Some(lua) = working_lua_runtime() {
        assert!(Command::new(lua)
            .arg("main.lua")
            .current_dir(&out)
            .status()
            .unwrap()
            .success());
    }
    fs::write(root.join("height.pgm"), "P2\n2 1\n65535\n9 11\n").unwrap();
    fs::write(
        root.join("src/main.tua"),
        r#"local bytes = "P2 2 1 65535 9 11"
local map = PGM.decode(bytes)
local baked = require("generated.terrain.map")
assert(map:get(1, 0) == baked:get(1, 0))
"#,
    )
    .unwrap();
    let built = build();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    assert!(out.join("tuapgm.lua").is_file());
    if let Some(lua) = working_lua_runtime() {
        for args in [
            vec!["main.lua"],
            vec!["-e", include_str!("fixtures/pgm.lua")],
        ] {
            assert!(Command::new(&lua)
                .args(args)
                .current_dir(&out)
                .status()
                .unwrap()
                .success());
        }
    }
    fs::write(root.join("height.pgm"), "P2 1 1 255 256").unwrap();
    let bad = build();
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("sample exceeds maximum"));
    fs::write(root.join("height.pgm"), "P2 1 1 1 1").unwrap();
    fs::write(root.join("src/main.tua"), "print(1)\n").unwrap();
    assert!(build().status.success());
    assert!(!out.join("tuapgm.lua").exists());
}

#[test]
fn builtin_audio_analysis_generates_typed_cached_catalog() {
    let temp = TempDir::new("builtin-audio-analysis");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::create_dir_all(temp.path().join("assets/audio")).expect("failed to create assets");
    fs::write(
        temp.path().join("src/main.tua"),
        "local catalog = require(\"generated.audio.catalog\")\nreturn catalog\n",
    )
    .expect("failed to write main");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(
            r#"source = "src"
out = "build"
main = "main.tua"
extension = "tua"

[[asset_pipelines]]
name = "audio"
builtin = "audio-analysis"
inputs = ["assets/audio/*.wav"]
output = "src/generated/audio"
version = "1"

[asset_pipelines.options]
envelope_hz = 20
tempo_min = 60
tempo_max = 180
confidence_warning = 0
"#,
        ),
    )
    .expect("failed to write config");
    let rate = 8000_u32;
    let frames = rate * 4;
    let data_bytes = frames * 2;
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16_u32.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes());
    wav.extend_from_slice(&rate.to_le_bytes());
    wav.extend_from_slice(&(rate * 2).to_le_bytes());
    wav.extend_from_slice(&2_u16.to_le_bytes());
    wav.extend_from_slice(&16_u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for index in 0..frames {
        let pulse: i16 = if index % (rate / 2) < 80 { 16000 } else { 0 };
        wav.extend_from_slice(&pulse.to_le_bytes());
    }
    fs::write(temp.path().join("assets/audio/pulse.wav"), wav).expect("failed to write wav");

    let first = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .expect("failed to run check");
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    for output in ["catalog.tua", "catalog_data.lua", "audio-index.json"] {
        assert!(
            temp.path()
                .join("src/generated/audio")
                .join(output)
                .is_file(),
            "missing {output}"
        );
    }
    let index: Value = serde_json::from_slice(
        &fs::read(temp.path().join("src/generated/audio/audio-index.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(index[0]["channels"], 1);
    assert_eq!(index[0]["sampleRate"], rate);
    assert!(index[0]["energy"]
        .as_array()
        .is_some_and(|values| !values.is_empty()));
    assert!(index[0]["tempoCandidates"].is_array());
    assert!(index[0]["tempoAmbiguity"].is_number());
    assert!(index[0]["boundaryInfluence"].is_number());
    let cached = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .expect("failed to run cached check");
    assert!(
        cached.status.success(),
        "{}",
        String::from_utf8_lossy(&cached.stderr)
    );

    let built = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to build analyzed audio project");
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    assert!(temp
        .path()
        .join("build/generated/audio/catalog.lua")
        .is_file());
    assert!(temp
        .path()
        .join("build/generated/audio/catalog_data.lua")
        .is_file());
    assert!(!temp
        .path()
        .join("build/generated/audio/audio-index.json")
        .exists());
}

#[test]
fn audio_runtime_priority_fades_pooling_and_snapshots() {
    let Some(lua) = working_lua_runtime() else {
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = Command::new(&lua)
        .arg(root.join("crates/tua-cli/tests/fixtures/audio_runtime.lua"))
        .arg(&root)
        .output()
        .expect("failed to run audio runtime fixture");
    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn signal_runtime_uses_copy_on_write_listener_versions() {
    let Some(lua) = working_lua_runtime() else {
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = Command::new(&lua)
        .arg(root.join("crates/tua-cli/tests/fixtures/signal_runtime.lua"))
        .arg(&root)
        .output()
        .expect("failed to run signal runtime fixture");
    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn object_pool_runtime_uses_explicit_counts_and_one_state_map() {
    let Some(lua) = working_lua_runtime() else {
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = Command::new(&lua)
        .arg(root.join("crates/tua-cli/tests/fixtures/object_pool_runtime.lua"))
        .arg(&root)
        .output()
        .expect("failed to run object pool runtime fixture");
    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn sprite_runtime_draws_leaves_directly_and_preserves_nested_transforms() {
    let Some(lua) = working_lua_runtime() else {
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = Command::new(&lua)
        .arg(root.join("crates/tua-cli/tests/fixtures/sprite_runtime.lua"))
        .arg(&root)
        .output()
        .expect("failed to run sprite runtime fixture");
    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn fused_vec2_arithmetic_matches_brinevector_results() {
    let temp = TempDir::new("vec2-fusion-runtime");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/fused.tua"),
        r#"local function cases(p: Vec2, v: Vec2, g: Vec2, dt: number, k: number)
  local moved = p
  moved += v * dt
  local scaled = vec2(p.x, p.y)
  scaled *= k + 1
  local halved = v
  halved /= 2
  return {
    p + v * dt,
    -(p - v) * 2,
    p + (v + g),
    (p * v) / 2,
    0.5 * dt * v,
    vec2(1, 2) * k,
    p - -v,
    p + v * dt + g * (0.5 * dt * dt),
    v * k / 4,
    moved,
    scaled,
    halved,
  }
end

return { cases = cases }
"#,
    )
    .expect("failed to write source");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");
    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let emitted =
        fs::read_to_string(temp.path().join("build/fused.lua")).expect("failed to read output");
    assert!(
        emitted.contains("__tua_vecfusion_ctor_1((p.x + (v.x * dt)), (p.y + (v.y * dt)))"),
        "expected fused Vec2 arithmetic:\n{emitted}"
    );
    assert!(
        !emitted.contains("v * dt"),
        "every expression should be fused:\n{emitted}"
    );

    let Some(lua) = working_lua_runtime() else {
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = Command::new(&lua)
        .arg(root.join("crates/tua-cli/tests/fixtures/vec2_fusion_check.lua"))
        .arg(temp.path().join("build"))
        .output()
        .expect("failed to run Vec2 fusion fixture");
    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn vec2_fusion_uses_types_inferred_from_required_modules() {
    let temp = TempDir::new("vec2-fusion-required-module");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/points.tua"),
        r#"local function origin(): Vec2
  return vec2(10, 20)
end

return { origin = origin }
"#,
    )
    .expect("failed to write typed module");
    fs::write(
        temp.path().join("src/lua_points.lua"),
        r#"local Vector = require("brinevector")

---@return Vec2
local function origin()
  return Vector(30, 40)
end

return { origin = origin }
"#,
    )
    .expect("failed to write annotated Lua module");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"local points = require("points")
local luaPoints = require("lua_points")
local position = points.origin()
local other = luaPoints.origin()
local doubled = position + position
local mixed = doubled + other
return mixed
"#,
    )
    .expect("failed to write consumer");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");
    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let consumer =
        fs::read_to_string(temp.path().join("build/main.lua")).expect("failed to read consumer");
    assert!(
        consumer.contains(
            "local doubled = __tua_vecfusion_ctor_1((position.x + position.x), (position.y + position.y))"
        ),
        "required-module Vec2 should fuse without spelling vec2 or Vec2 in the consumer:\n{consumer}"
    );
    assert!(
        consumer.contains(
            "local mixed = __tua_vecfusion_ctor_1((doubled.x + other.x), (doubled.y + other.y))"
        ),
        "annotated Lua Vec2 should feed the same project-aware fusion:\n{consumer}"
    );
}

#[test]
fn hoisted_vec2_reads_happen_once_and_match_brinevector() {
    let temp = TempDir::new("vec2-hoisting-runtime");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/hoisted.tua"),
        r#"type Body = {
  pos: Vec2,
  vel: Vec2,
  speed: number,
}

local function integrate(body: Body, dt: number)
  body.pos += body.vel * dt
end

local function advance(positions: { Vec2 }, velocities: { Vec2 }, i: number, dt: number)
  positions[i] = positions[i] + velocities[i] * dt
end

local function predict(body: Body, dt: number): Vec2
  local predicted = body.pos + body.vel * (body.speed * dt)
  return predicted
end

local function offset(body: Body, extra: Vec2): Vec2
  return -body.pos + extra * 2
end

local function failAfterReads(body: Body): Vec2
  return body.pos + body.vel
end

return {
  integrate = integrate,
  advance = advance,
  predict = predict,
  offset = offset,
  failAfterReads = failAfterReads,
}
"#,
    )
    .expect("failed to write source");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");
    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let emitted =
        fs::read_to_string(temp.path().join("build/hoisted.lua")).expect("failed to read output");
    for expected in [
        " = body.vel;",
        " = positions[i];",
        " = velocities[i];",
        "local predicted; do",
        "return __tua_vecfusion_ctor_1(",
    ] {
        assert!(
            emitted.contains(expected),
            "expected `{expected}` in:\n{emitted}"
        );
    }

    let Some(lua) = working_lua_runtime() else {
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = Command::new(&lua)
        .arg(root.join("crates/tua-cli/tests/fixtures/vec2_hoisting_check.lua"))
        .arg(temp.path().join("build"))
        .output()
        .expect("failed to run Vec2 hoisting fixture");
    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn ecs_runtime_iteration_semantics_and_allocations() {
    let Some(lua) = working_lua_runtime() else {
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = Command::new(&lua)
        .arg(root.join("crates/tua-cli/tests/fixtures/ecs_runtime.lua"))
        .arg(&root)
        .output()
        .expect("failed to run ECS runtime fixture");
    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn store_runtime_notification_semantics_and_allocations() {
    let Some(lua) = working_lua_runtime() else {
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = Command::new(&lua)
        .arg(root.join("crates/tua-cli/tests/fixtures/store_runtime.lua"))
        .arg(&root)
        .output()
        .expect("failed to run store runtime fixture");
    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn build_emits_audio_runtime_and_transitive_helpers_on_demand() {
    let temp = TempDir::new("audio-runtime-build");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::write(temp.path().join("src/main.tua"), "local audio = audioSystem({ buses = { master = {} }, cues = {}, music = {} })\nreturn audio\n").expect("failed to write main");
    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to build");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    for runtime in ["tuaaudio.lua", "tuasignal.lua", "tuastore.lua"] {
        assert!(
            temp.path().join("build").join(runtime).is_file(),
            "missing {runtime}"
        );
    }
    assert!(fs::read_to_string(temp.path().join("build/main.lua"))
        .unwrap()
        .contains("require(\"tuaaudio\")"));
}

#[test]
fn traceback_remaps_generated_lua_locations_from_source_maps() {
    let temp = TempDir::new("traceback-source-map");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"type Player = {
  hp: number,
}

local player: Player = { hp = 10 }
player.hp += 1
"#,
    )
    .expect("failed to write source");

    let build = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(
        build.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr)
    );

    let generated = emitted_line(temp.path(), "] + ( 1)");
    fs::write(
        temp.path().join("sentry-traceback.txt"),
        format!("build/main.lua:{generated}: attempt to index nil\nstack traceback:\n"),
    )
    .expect("failed to write traceback");

    let output = tua()
        .args(["traceback", "--maps", "build", "sentry-traceback.txt"])
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua traceback");

    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");

    assert_eq!(
        stdout,
        format!("src/main.tua:6 (generated build/main.lua:{generated}): attempt to index nil\nstack traceback:\n")
    );
}

fn emitted_line(project: &Path, text: &str) -> u64 {
    let lua = fs::read_to_string(project.join("build/main.lua")).unwrap();
    lua.lines()
        .position(|line| line.contains(text))
        .unwrap_or_else(|| panic!("missing generated text {text:?} in:\n{lua}")) as u64
        + 1
}

#[test]
fn traceback_remaps_mixed_lowering_from_compiler_provenance() {
    let temp = TempDir::new("traceback-mixed-lowering");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"type Count = number

local function tick(value: Count?)
  local current = if value == nil then 1 else value
  local position = vec2(1, 2)
  local events = signal()
  current += 2
  if type(current) == "number" then
    events:emit("tick", position)
  end
  return current
end

tick()
"#,
    )
    .expect("failed to write source");

    let build = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");
    assert!(
        build.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr)
    );

    let map = fs::read_to_string(temp.path().join("build/main.lua.map.json"))
        .expect("failed to read source map");
    let map: Value = serde_json::from_str(&map).expect("source map should be JSON");
    let mappings = map["lineMappings"]
        .as_array()
        .expect("source map should contain line mappings");
    let source_line_for = |generated_line: u64| {
        mappings
            .iter()
            .find(|mapping| mapping["generatedLine"] == generated_line)
            .and_then(|mapping| mapping["sourceLine"].as_u64())
    };

    let runtime = emitted_line(temp.path(), "require(\"tuasignal\")");
    let arithmetic = emitted_line(temp.path(), "current +");
    assert_eq!(source_line_for(runtime), Some(6));
    assert_eq!(
        source_line_for(emitted_line(temp.path(), "local function tick")),
        Some(3)
    );
    assert_eq!(source_line_for(arithmetic), Some(7));
    assert_eq!(
        source_line_for(emitted_line(temp.path(), "type(current)")),
        Some(8)
    );

    fs::write(
        temp.path().join("mixed-traceback.txt"),
        format!("build/main.lua:{runtime}: runtime setup failed\nbuild/main.lua:{arithmetic}: arithmetic failed\n"),
    )
    .expect("failed to write traceback");

    let output = tua()
        .args(["traceback", "--maps", "build", "mixed-traceback.txt"])
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua traceback");
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).expect("stdout should be UTF-8"),
        format!("src/main.tua:6 (generated build/main.lua:{runtime}): runtime setup failed\nsrc/main.tua:7 (generated build/main.lua:{arithmetic}): arithmetic failed\n")
    );
}

#[test]
fn traceback_remaps_an_actual_emitted_lua_runtime_error() {
    let Some(lua) = working_lua_runtime() else {
        eprintln!("skipping runtime traceback test; no Lua executable was found");
        return;
    };
    let temp = TempDir::new("traceback-runtime");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"type Message = {
  text: string,
}

local greeting: string = "Olá"
local player: any = nil
print(player.name)
"#,
    )
    .expect("failed to write runtime traceback source");

    let build = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");
    assert!(
        build.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr)
    );

    let runtime = Command::new(lua)
        .arg("build/main.lua")
        .current_dir(temp.path())
        .output()
        .expect("failed to execute emitted Lua");
    assert!(
        !runtime.status.success(),
        "emitted Lua should fail at the intentional nil field access"
    );
    let traceback = String::from_utf8(runtime.stderr).expect("Lua traceback should be UTF-8");
    let generated = emitted_line(temp.path(), "print(player.name)");
    assert!(
        traceback.contains(&format!("build/main.lua:{generated}:")),
        "unexpected runtime traceback:\n{traceback}"
    );
    fs::write(temp.path().join("runtime-traceback.txt"), &traceback)
        .expect("failed to write captured runtime traceback");

    let remapped = tua()
        .args(["traceback", "--maps", "build", "runtime-traceback.txt"])
        .current_dir(temp.path())
        .output()
        .expect("failed to remap captured runtime traceback");
    assert!(
        remapped.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&remapped.stdout),
        String::from_utf8_lossy(&remapped.stderr)
    );
    let remapped = String::from_utf8(remapped.stdout).expect("remapped traceback should be UTF-8");

    assert!(
        remapped.contains(&format!(
            "src/main.tua:7 (generated build/main.lua:{generated})"
        )),
        "unexpected remapped traceback:\n{remapped}"
    );
}

#[test]
fn traceback_remaps_runtime_errors_inside_generic_record_methods() {
    let Some(lua) = working_lua_runtime() else {
        eprintln!("skipping generic method traceback test; no Lua executable was found");
        return;
    };
    let temp = TempDir::new("traceback-generic-method");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    let source = r#"type Box<T> = {
  value: T,
  fail: (Box<T>) -> never,
}

local function new<T>(value: T): Box<T>
  return {
    value = value,
    fail = function(_self: Box<T>): never
      error("generic method failure")
    end,
  }
end

local box = new("value")
box:fail()
"#;
    fs::write(temp.path().join("src/main.tua"), source)
        .expect("failed to write generic class source");

    let build = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to build generic class source");
    assert!(
        build.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr)
    );

    let runtime = Command::new(lua)
        .arg("build/main.lua")
        .current_dir(temp.path())
        .output()
        .expect("failed to execute emitted Lua");
    assert!(
        !runtime.status.success(),
        "the generic class method should raise its intentional runtime error"
    );
    let traceback = String::from_utf8(runtime.stderr).expect("Lua traceback should be UTF-8");
    assert!(
        traceback.contains("generic method failure"),
        "unexpected runtime traceback:\n{traceback}"
    );
    fs::write(temp.path().join("generic-class-traceback.txt"), &traceback)
        .expect("failed to save runtime traceback");

    let remapped = tua()
        .args([
            "traceback",
            "--maps",
            "build",
            "generic-class-traceback.txt",
        ])
        .current_dir(temp.path())
        .output()
        .expect("failed to remap generic class traceback");
    assert!(
        remapped.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&remapped.stdout),
        String::from_utf8_lossy(&remapped.stderr)
    );
    let remapped = String::from_utf8(remapped.stdout)
        .expect("remapped generic class traceback should be UTF-8");
    assert!(
        remapped.contains("src/main.tua:10 (generated build/main.lua:"),
        "runtime failure should map to the error expression inside Box.fail:\n{remapped}"
    );
}

#[test]
fn build_lowers_static_imports_to_require_calls() {
    let temp = TempDir::new("build-relative-import");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src/entities")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"
local Player = require("./entities/player")

return Player
"#,
    )
    .expect("failed to write main.tua");
    fs::write(
        temp.path().join("src/entities/player.tua"),
        r#"
return {
  name = "Ada",
}
"#,
    )
    .expect("failed to write player.tua");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let main_output =
        fs::read_to_string(temp.path().join("build/main.lua")).expect("failed to read main output");

    assert!(main_output.contains(r#"local Player = require("entities.player")"#));
    assert!(!main_output.contains("import("));
}

#[test]
fn build_emits_luacats_annotations_when_configured() {
    let temp = TempDir::new("build-luacats");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(
            r#"
source = "src"
out = "build"
target = "love11-luajit"
extension = "tua"
emit_maps = true

[emit]
annotation_mode = "luacats"
"#,
        ),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"
type Player = {
  hp: number,
}

local player: Player = { hp = 10 }

local function make_player(name: string): Player
  player.hp = #name
  return player
end

return {
  player = player,
  make_player = make_player,
}
"#,
    )
    .expect("failed to write source");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(output.status.success());

    let emitted =
        fs::read_to_string(temp.path().join("build/main.lua")).expect("failed to read output");

    assert!(emitted.contains("---@alias Player { hp: number }"));
    assert!(
        emitted.contains("---@type Player\nlocal player  = { hp = 10 }"),
        "{emitted}"
    );
    assert!(emitted.contains("---@param name string\n---@return Player"));
    assert!(emitted.contains("---@field player Player"));
    assert!(emitted.contains("---@field make_player fun(name: string): Player"));
    assert!(!emitted.contains("local player: Player"));
}

#[test]
fn build_makes_imported_luacats_aliases_self_contained() {
    let temp = TempDir::new("build-imported-luacats");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(
            "source = \"src\"\nout = \"build\"\n\n[emit]\nannotation_mode = \"luacats\"\n",
        ),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/types.d.luau"),
        r#"export type Kind = "I" | "O"
export type Game = { score: number, next: Kind }

local function interface(): { Kind: Kind, Game: Game }
  error("analysis-only type interface")
end
return interface()
"#,
    )
    .expect("failed to write types");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"type Game = index<typeof(require("./types")), "Game">
type PieceKind = index<typeof(require("./types")), "Kind">
local game: Game = { score = 0, next = "I" }
local function set_next(kind: PieceKind): Game
  print(kind)
  return game
end
return { game = game, set_next = set_next }
"#,
    )
    .expect("failed to write source");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");
    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let emitted =
        fs::read_to_string(temp.path().join("build/main.lua")).expect("failed to read output");

    assert!(
        emitted.contains("---@alias Game { next: (\"I\" | \"O\"), score: number }"),
        "{emitted}"
    );
    assert!(
        emitted.contains("---@alias PieceKind (\"I\" | \"O\")"),
        "{emitted}"
    );
    assert!(emitted.contains("---@param kind PieceKind"), "{emitted}");
    assert!(!emitted
        .lines()
        .any(|line| !line.starts_with("--") && line.contains("require")));
    assert!(!temp.path().join("build/types.d.lua").exists());

    // The consumer only receives Lua and emitted metadata.
    let consumer = TempDir::new("emitted-luacats-consumer");
    fs::create_dir_all(consumer.path().join("src")).unwrap();
    fs::write(
        consumer.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .unwrap();
    fs::write(consumer.path().join("src/game.lua"), emitted).unwrap();
    let main = consumer.path().join("src/main.tua");
    let supplied = r#"local exports = require("./game")
local game = exports.set_next("I")
local kind: "I" | "O" = game.next
return kind
"#;
    let check = || {
        tua()
            .arg("check")
            .current_dir(consumer.path())
            .output()
            .unwrap()
    };
    fs::write(&main, supplied).unwrap();
    let positive = check();
    assert!(positive.status.success(), "{positive:?}");
    fs::write(
        &main,
        supplied.replace("set_next(\"I\")", "set_next(\"X\")"),
    )
    .unwrap();
    let negative = check();
    assert!(!negative.status.success(), "{negative:?}");
    assert!(String::from_utf8_lossy(&negative.stderr).contains("error TL1100"));
}

#[test]
fn build_accepts_project_aware_types_from_tua_and_lua_modules() {
    let temp = TempDir::new("build-project-types");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"
local Types = require("types")
local LuaDocTypes = require("lua_doc_types")

local player: Types.Player = { hp = 10 }
local enemy: LuaDocTypes.Enemy = { hp = 20 }

return {
  player = player,
  enemy = enemy,
}
"#,
    )
    .expect("failed to write main source");
    fs::write(
        temp.path().join("src/types.tua"),
        r#"
export type Player = { hp: number }

return {}
"#,
    )
    .expect("failed to write tua type provider");
    fs::write(
        temp.path().join("src/lua_doc_types.lua"),
        r#"
---@class Enemy
---@field hp number
local Enemy = {}

return {
  Enemy = Enemy,
}
"#,
    )
    .expect("failed to write lua type provider");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(output.status.success(), "{output:?}");

    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");
    let emitted =
        fs::read_to_string(temp.path().join("build/main.lua")).expect("failed to read output");

    assert!(stdout.contains("built 3 file(s)"));
    assert!(!emitted.contains("Types.Player"));
    assert!(!emitted.contains("LuaDocTypes.Enemy"));
    assert!(temp.path().join("build/lua_doc_types.lua").is_file());
}

#[test]
fn build_indexes_type_libraries_without_copying_or_emitting_them() {
    let temp = TempDir::new("build-type-library");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(
            r#"
source = "src"
out = "build"

[[type_libraries]]
path = "src/vendor-types"
declaration_prefix = "feel"
runtime_prefix = "lib.feel"
"#,
        ),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src/vendor-types"))
        .expect("failed to create type library");
    fs::write(
        temp.path().join("src/main.tua"),
        "type Feel = typeof(require(\"lib.feel\"))\nlocal _define: index<Feel, \"define\"> = function() end\nreturn true\n",
    )
    .expect("failed to write source");
    fs::write(
        temp.path().join("src/vendor-types/feel.lua"),
        "---@meta feel\nreturn { define = function() end }\n",
    )
    .expect("failed to write declaration");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).expect("stdout should be UTF-8"),
        "built 1 file(s)\n"
    );
    assert!(temp.path().join("build/main.lua").is_file());
    assert!(!temp.path().join("build/vendor-types").exists());
}

#[test]
fn build_preserves_custom_relative_paths_with_only_extension_changed() {
    let temp = TempDir::new("build-custom-layout");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(
            r#"
source = "game"
out = "dist/lua"
target = "love11-luajit"
extension = "tua"
emit_maps = true
"#,
        ),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("game/client/ui")).expect("failed to create source");
    fs::write(
        temp.path().join("game/client/ui/menu.tua"),
        r#"
local Menu = {}
return Menu
"#,
    )
    .expect("failed to write source");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(output.status.success());
    assert!(temp.path().join("dist/lua/client/ui/menu.lua").is_file());
    assert!(!temp.path().join("dist/lua/client/ui/menu.tua").exists());
}

#[test]
fn build_copies_non_tua_files_without_compiling_them() {
    let temp = TempDir::new("build-copies-assets");

    fs::write(temp.path().join(CONFIG_FILE), DEFAULT_CONFIG_TEXT).expect("failed to write config");
    fs::create_dir_all(temp.path().join("src/lib")).expect("failed to create source");
    fs::create_dir_all(temp.path().join("src/assets")).expect("failed to create assets");
    fs::write(
        temp.path().join("src/lib/legacy.lua"),
        "local value = 1\nvalue = value + 1\nreturn value\n",
    )
    .expect("failed to write lua source");
    fs::write(
        temp.path().join("src/assets/player.png"),
        [0x89, b'P', b'N', b'G'],
    )
    .expect("failed to write asset");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");
    let copied = fs::read_to_string(temp.path().join("build/lib/legacy.lua"))
        .expect("failed to read copied lua output");
    let copied_asset =
        fs::read(temp.path().join("build/assets/player.png")).expect("failed to read copied asset");

    assert!(stdout.contains("built 2 file(s)"));
    assert_eq!(copied, "local value = 1\nvalue = value + 1\nreturn value\n");
    assert_eq!(copied_asset, [0x89, b'P', b'N', b'G']);
}

#[test]
fn build_writes_brinevector_runtime_when_vec2_is_used() {
    let temp = TempDir::new("build-vec2-runtime");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "local position: Vec2 = vec2(100, 200)\nreturn { position = position }\n",
    )
    .expect("failed to write source");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");
    let emitted =
        fs::read_to_string(temp.path().join("build/main.lua")).expect("failed to read output");
    let runtime = fs::read_to_string(temp.path().join("build/brinevector.lua"))
        .expect("failed to read BrineVector runtime");

    assert!(stdout.contains("built 2 file(s)"));
    assert!(emitted.contains(r#"local vec2 = require("brinevector")"#));
    assert!(emitted.contains("= vec2(100, 200)"));
    assert!(runtime.contains("BrineVector: a luajit ffi-accelerated vector library"));
}

#[test]
fn build_bundles_runtimes_required_only_by_lua_sources() {
    let temp = TempDir::new("lua-explicit-runtime-imports");

    fs::write(temp.path().join(CONFIG_FILE), DEFAULT_CONFIG_TEXT).expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    let source = r#"local store = require('tuastore')
local audioSystem = require("tuaaudio")

return {
  store = store,
  audioSystem = audioSystem,
}
"#;
    fs::write(temp.path().join("src/main.lua"), source).expect("failed to write Lua source");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read_to_string(temp.path().join("build/main.lua"))
            .expect("failed to read copied Lua source"),
        source
    );
    for runtime in ["tuastore.lua", "tuaaudio.lua", "tuasignal.lua"] {
        assert!(
            temp.path().join("build").join(runtime).is_file(),
            "expected {runtime} to be bundled"
        );
    }
}

#[test]
fn build_bundles_audio_design_only_for_its_explicit_import() {
    let temp = TempDir::new("audio-design-opt-in");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("config");
    fs::create_dir_all(temp.path().join("src")).expect("source directory");
    fs::write(
        temp.path().join("src/main.tua"),
        "local hit: Source = AudioDesign.render({waveform='noise',duration=0.1})\nreturn hit\n",
    )
    .expect("source");
    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("build");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(temp.path().join("build/tua/audio/design.lua").is_file());
    assert!(!temp.path().join("build/tuaaudio.lua").exists());
    let emitted = fs::read_to_string(temp.path().join("build/main.lua")).expect("emitted Lua");
    assert!(
        emitted.starts_with("local AudioDesign = require(\"tua.audio.design\")"),
        "{emitted}"
    );
    fs::write(temp.path().join("src/main.tua"), "return 1\n").expect("remove import");
    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("rebuild");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        !temp.path().join("build/tua/audio/design.lua").exists(),
        "owned helper removed after import disappears"
    );
}

#[test]
fn in_place_build_bundles_runtimes_required_only_by_lua_sources() {
    let temp = TempDir::new("lua-explicit-runtime-imports-in-place");

    fs::write(
        temp.path().join(CONFIG_FILE),
        r#"
source = "game"
out = "game"
target = "love11-luajit"
extension = "tua"
"#,
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("game")).expect("failed to create source");
    let source = "local Store = require('tuastore')\nreturn Store({ score = 0 })\n";
    fs::write(temp.path().join("game/main.lua"), source).expect("failed to write Lua source");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read_to_string(temp.path().join("game/main.lua"))
            .expect("failed to read original Lua source"),
        source
    );
    assert!(temp.path().join("game/tuastore.lua").is_file());
}

#[test]
fn build_does_not_overwrite_project_brinevector_runtime() {
    let temp = TempDir::new("build-custom-vec2-runtime");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "local position = vec2(100, 200)\nreturn { position = position }\n",
    )
    .expect("failed to write source");
    fs::write(
        temp.path().join("src/brinevector.lua"),
        "return function(x, y) return { x = x, y = y, custom = true } end\n",
    )
    .expect("failed to write custom runtime");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(output.status.success());

    let runtime = fs::read_to_string(temp.path().join("build/brinevector.lua"))
        .expect("failed to read custom runtime");

    assert_eq!(
        runtime,
        "return function(x, y) return { x = x, y = y, custom = true } end\n"
    );
}

#[test]
fn build_writes_state_machine_runtime_when_helper_is_used() {
    let temp = TempDir::new("build-state-machine-runtime");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"local light = stateMachine({
  initial = "green",
  events = {
    { name = "warn", from = "green", to = "yellow" },
  },
})
return light
"#,
    )
    .expect("failed to write source");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");
    let emitted =
        fs::read_to_string(temp.path().join("build/main.lua")).expect("failed to read output");
    let runtime = fs::read_to_string(temp.path().join("build/tuastatemachine.lua"))
        .expect("failed to read state machine runtime");

    assert!(stdout.contains("built 2 file(s)"));
    assert!(emitted.contains(r#"local stateMachine = require("tuastatemachine").create"#));
    assert!(emitted.contains("local light = stateMachine({"));
    assert!(runtime.contains("Copyright (c) 2012 Kyle Conroy"));
    assert!(runtime.contains("function machine.create(options)"));
}

#[test]
fn state_machine_runtime_preserves_sync_async_and_cancel_semantics() {
    let Some(lua) = working_lua_runtime() else {
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = Command::new(&lua)
        .arg(root.join("crates/tua-cli/tests/fixtures/state_machine_runtime.lua"))
        .arg(&root)
        .output()
        .expect("failed to run state machine runtime fixture");
    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn build_does_not_overwrite_project_state_machine_runtime() {
    let temp = TempDir::new("build-custom-state-machine-runtime");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"local light = stateMachine({
  initial = "green",
  events = {
    { name = "warn", from = "green", to = "yellow" },
  },
})
return light
"#,
    )
    .expect("failed to write source");
    fs::write(
        temp.path().join("src/tuastatemachine.lua"),
        "return { create = function(options) return { custom = true } end }\n",
    )
    .expect("failed to write custom runtime");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(output.status.success());

    let runtime = fs::read_to_string(temp.path().join("build/tuastatemachine.lua"))
        .expect("failed to read custom runtime");

    assert_eq!(
        runtime,
        "return { create = function(options) return { custom = true } end }\n"
    );
}

#[test]
fn build_writes_anim8_runtime_when_sprite_sheet_helper_is_used() {
    let temp = TempDir::new("build-sprite-runtime");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src/assets")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"local Player = spriteSheet({
  image = "assets/player.png",
  frame = { width = 16, height = 16 },
  animations = {
    idle = { from = 0, to = 3, fps = 8 },
  },
})

return Player
"#,
    )
    .expect("failed to write source");
    fs::write(
        temp.path().join("src/assets/player.png"),
        [0x89, b'P', b'N', b'G'],
    )
    .expect("failed to write asset");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");
    let emitted =
        fs::read_to_string(temp.path().join("build/main.lua")).expect("failed to read output");
    let runtime =
        fs::read_to_string(temp.path().join("build/anim8.lua")).expect("failed to read anim8");

    assert!(stdout.contains("built "), "{stdout}");
    assert!(temp.path().join("build/assets/player.png").is_file());
    assert!(emitted.contains(r#"local spriteSheet = require("tuaspritesheet")"#));
    assert!(emitted.contains(r#"}, {"idle"}, {})"#));
    let sheet_runtime = fs::read_to_string(temp.path().join("build/tuaspritesheet.lua")).unwrap();
    assert!(sheet_runtime.contains(r#"require("anim8")"#));
    assert!(runtime.contains("_VERSION     = 'anim8 v2.3.1'"));
    assert!(runtime.contains("_URL         = 'https://github.com/kikito/anim8'"));
    let player_runtime = fs::read_to_string(temp.path().join("build/tuasprite.lua"))
        .expect("failed to read sprite player runtime");
    assert!(player_runtime.contains("function SpritePlayer:gotoAndPlay"));
    assert!(player_runtime.contains("function SpritePlayer:seekFrame"));
}

#[test]
fn build_does_not_overwrite_project_anim8_runtime() {
    let temp = TempDir::new("build-custom-sprite-runtime");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src/assets")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"local Player = spriteSheet({
  image = "assets/player.png",
  frame = { width = 16, height = 16 },
  animations = {
    idle = { from = 0, to = 3, fps = 8 },
  },
})

return Player
"#,
    )
    .expect("failed to write source");
    fs::write(
        temp.path().join("src/assets/player.png"),
        [0x89, b'P', b'N', b'G'],
    )
    .expect("failed to write asset");
    fs::write(
        temp.path().join("src/anim8.lua"),
        "return { custom = true }\n",
    )
    .expect("failed to write custom runtime");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(output.status.success());

    let runtime =
        fs::read_to_string(temp.path().join("build/anim8.lua")).expect("failed to read anim8");

    assert_eq!(runtime, "return { custom = true }\n");
}

#[test]
fn build_does_not_overwrite_project_tuasprite_runtime() {
    let temp = TempDir::new("build-custom-sprite-player-runtime");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src/assets")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"local Player = spriteSheet({
  image = "assets/player.png",
  frame = { width = 16, height = 16 },
  animations = {
    idle = { from = 0, to = 3, fps = 8 },
  },
})

return Player:player("idle")
"#,
    )
    .expect("failed to write source");
    fs::write(
        temp.path().join("src/assets/player.png"),
        [0x89, b'P', b'N', b'G'],
    )
    .expect("failed to write asset");
    fs::write(
        temp.path().join("src/tuasprite.lua"),
        "return { new = function(sheet) return { custom = sheet } end }\n",
    )
    .expect("failed to write custom runtime");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(output.status.success());
    let runtime = fs::read_to_string(temp.path().join("build/tuasprite.lua"))
        .expect("failed to read sprite player runtime");
    assert_eq!(
        runtime,
        "return { new = function(sheet) return { custom = sheet } end }\n"
    );
}

#[test]
fn build_writes_tuasignal_runtime_when_signal_helper_is_used() {
    let temp = TempDir::new("build-signal-runtime");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"local events = signal()
events:on("player.hit", function(player, damage)
  print(player, damage)
end)
events:emit("player.hit", "ada", 4)
"#,
    )
    .expect("failed to write source");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");
    let emitted =
        fs::read_to_string(temp.path().join("build/main.lua")).expect("failed to read output");
    let runtime = fs::read_to_string(temp.path().join("build/tuasignal.lua"))
        .expect("failed to read tuasignal");

    assert!(stdout.contains("built 2 file(s)"));
    assert!(emitted.contains(r#"local signal = require("tuasignal")"#));
    assert!(emitted.contains("local events = signal()"));
    assert!(runtime.contains("function SignalBus:emit(name, ...)"));
}

#[test]
fn build_refreshes_unchanged_owned_bundled_runtime() {
    let temp = TempDir::new("refresh-owned-signal-runtime");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("write config");
    fs::create_dir_all(temp.path().join("src")).expect("create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "local events = signal()\nevents:declare(\"ready\", function() end)\nreturn events\n",
    )
    .expect("write source");

    let first = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("first build");
    assert!(first.status.success(), "{first:?}");

    // Model a helper emitted by an older Tua binary: its recorded fingerprint
    // still matches the file, but the bundled source has changed.
    let old_runtime = "return function() return {} end\n";
    fs::write(temp.path().join("build/tuasignal.lua"), old_runtime).expect("write old helper");
    let old_fingerprint = old_runtime
        .bytes()
        .fold(0xcbf29ce484222325u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        });
    let manifest_path = temp.path().join("build/.tua-build-manifest.json");
    let mut manifest: Value =
        serde_json::from_slice(&fs::read(&manifest_path).expect("read manifest"))
            .expect("parse manifest");
    manifest["tuasignal.lua"] = json!(old_fingerprint);
    fs::write(
        &manifest_path,
        serde_json::to_vec(&manifest).expect("serialize manifest"),
    )
    .expect("record previous helper ownership");

    let second = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("second build");
    assert!(second.status.success(), "{second:?}");
    assert_eq!(
        fs::read_to_string(temp.path().join("build/tuasignal.lua")).expect("read refreshed helper"),
        tua_core::tuasignal_runtime_source(),
    );
    let manifest: Value =
        serde_json::from_slice(&fs::read(&manifest_path).expect("read updated manifest"))
            .expect("parse updated manifest");
    assert!(
        manifest["tuasignal.lua"].is_u64(),
        "refreshed helper must stay owned"
    );
}

#[test]
fn build_preserves_manually_changed_bundled_runtime_output() {
    let temp = TempDir::new("preserve-changed-signal-runtime");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("write config");
    fs::create_dir_all(temp.path().join("src")).expect("create source");
    fs::write(temp.path().join("src/main.tua"), "return signal()\n").expect("write source");

    let first = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("first build");
    assert!(first.status.success(), "{first:?}");
    let custom = "return function() return { custom = true } end\n";
    let runtime_path = temp.path().join("build/tuasignal.lua");
    fs::write(&runtime_path, custom).expect("change output helper");

    let second = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("second build");
    assert!(second.status.success(), "{second:?}");
    assert_eq!(
        fs::read_to_string(runtime_path).expect("read custom helper"),
        custom
    );
}

#[test]
fn build_does_not_overwrite_project_tuasignal_runtime() {
    let temp = TempDir::new("build-custom-signal-runtime");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "local events = signal()\nreturn events\n",
    )
    .expect("failed to write source");
    fs::write(
        temp.path().join("src/tuasignal.lua"),
        "return function() return { custom = true } end\n",
    )
    .expect("failed to write custom runtime");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(output.status.success());

    let runtime = fs::read_to_string(temp.path().join("build/tuasignal.lua"))
        .expect("failed to read tuasignal");

    assert_eq!(runtime, "return function() return { custom = true } end\n");
}

#[test]
fn build_writes_tuaecs_runtime_when_builtin_ecs_is_used() {
    let temp = TempDir::new("build-ecs-runtime");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"local Position = ecs.component("Position", { x = "number" })
local world = ecs.world()
local entity = world:create()
world:add(entity, Position, { x = 10 })
"#,
    )
    .expect("failed to write source");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");
    let emitted =
        fs::read_to_string(temp.path().join("build/main.lua")).expect("failed to read output");
    let runtime =
        fs::read_to_string(temp.path().join("build/tuaecs.lua")).expect("failed to read tuaecs");

    assert!(stdout.contains("built 2 file(s)"));
    assert!(emitted.contains(r#"local ecs = require("tuaecs")"#));
    assert!(runtime.contains("function World:query(components)"));
    assert!(runtime.contains("function ecs.system(world, components, update)"));
}

#[test]
fn build_preferred_ecs_and_tween_names_bundle_and_run() {
    let temp = TempDir::new("build-preferred-game-modules");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("write config");
    fs::create_dir_all(temp.path().join("src")).expect("create source directory");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"local Position = ECS.component("Position", { x = "number" })
local world = ECS.world()
local entity = world:create()
world:add(entity, Position, { x = 10 })
local read = world:reader(Position)
local position = read(entity)
if position then
  assert(position.x == 10)
else
  error("missing position")
end
world:clear()
assert(read(entity) == nil)
local replacement = world:create()
world:add(replacement, Position, { x = 12 })
local fresh = read(replacement)
assert(fresh ~= nil)
if fresh then assert(fresh.x == 12) end
local marker = { x = 0 }
Tween.to(marker, 1, { x = 4 })
Tween.update(1)
assert(marker.x == 4)
"#,
    )
    .expect("write source");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let build = temp.path().join("build");
    let emitted = fs::read_to_string(build.join("main.lua")).expect("read emitted Lua");
    assert!(
        emitted.contains("local ECS = require(\"tuaecs\")"),
        "{emitted}"
    );
    assert!(
        emitted.contains("local Tween = require(\"tuatween\")"),
        "{emitted}"
    );
    assert!(build.join("tuaecs.lua").is_file());
    assert!(build.join("tuatween.lua").is_file());

    if Command::new("lua")
        .arg("-v")
        .output()
        .is_ok_and(|out| out.status.success())
    {
        let runtime = Command::new("lua")
            .args([
                "-e",
                "package.path = './?.lua;' .. package.path; dofile('main.lua')",
            ])
            .current_dir(&build)
            .output()
            .expect("run emitted Lua");
        assert!(runtime.status.success(), "{runtime:?}");
    }
}

#[test]
fn build_writes_tuaobjectpool_runtime_when_builtin_pool_is_used() {
    let temp = TempDir::new("build-object-pool-runtime");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"local bullets = objectPool({
  create = function()
    return { active = false }
  end,
  initial = 8,
})
return bullets
"#,
    )
    .expect("failed to write source");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(output.status.success());

    let emitted =
        fs::read_to_string(temp.path().join("build/main.lua")).expect("failed to read output");
    let runtime = fs::read_to_string(temp.path().join("build/tuaobjectpool.lua"))
        .expect("failed to read tuaobjectpool");

    assert!(emitted.contains(r#"local objectPool = require("tuaobjectpool")"#));
    assert!(runtime.contains("function pool:acquire()"));
    assert!(runtime.contains("function pool:release(object)"));
}

#[test]
fn build_writes_tuastore_runtime_when_store_is_used() {
    let temp = TempDir::new("build-store-runtime");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"local game = store({ score = 0 })
game:update(function(state)
  state.score += 1
end)
return game
"#,
    )
    .expect("failed to write source");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(output.status.success());

    let emitted =
        fs::read_to_string(temp.path().join("build/main.lua")).expect("failed to read output");
    let runtime = fs::read_to_string(temp.path().join("build/tuastore.lua"))
        .expect("failed to read tuastore");

    assert!(emitted.contains(r#"local store = require("tuastore")"#));
    assert!(runtime.contains("function Store:update(mutator)"));
    assert!(runtime.contains("function Store:watch(key, listener)"));
}

#[test]
fn build_does_not_overwrite_project_tuastore_runtime() {
    let temp = TempDir::new("build-custom-store-runtime");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "local game = store({ score = 0 })\nreturn game\n",
    )
    .expect("failed to write source");
    fs::write(
        temp.path().join("src/tuastore.lua"),
        "return function(initial) return { custom = initial } end\n",
    )
    .expect("failed to write custom runtime");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(output.status.success());

    let runtime = fs::read_to_string(temp.path().join("build/tuastore.lua"))
        .expect("failed to read custom tuastore");

    assert_eq!(
        runtime,
        "return function(initial) return { custom = initial } end\n"
    );
}

#[test]
fn save_runtime_follows_module_values_but_not_matching_property_names() {
    let temp = TempDir::new("build-save-module-value");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .unwrap();
    fs::create_dir_all(temp.path().join("src")).unwrap();
    fs::write(
        temp.path().join("src/main.tua"),
        "local serializer = Save\nassert(type(serializer.number) == 'function')\n",
    )
    .unwrap();
    let built = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let out = temp.path().join("build");
    assert!(fs::read_to_string(out.join("main.lua"))
        .unwrap()
        .starts_with("local Save = require(\"tuasave\")\n"));
    assert!(out.join("tuasave.lua").is_file());
    if let Some(lua) = working_lua_runtime() {
        let run = Command::new(lua)
            .arg("main.lua")
            .current_dir(&out)
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
    }

    fs::write(
        temp.path().join("src/main.tua"),
        "local metadata = {Save = {value = 3}}\nassert(metadata.Save.value == 3)\n",
    )
    .unwrap();
    let built = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    assert!(!fs::read_to_string(out.join("main.lua"))
        .unwrap()
        .contains("tuasave"));
    assert!(!out.join("tuasave.lua").exists());
    assert!(!out.join("tuasave_json.lua").exists());
}

#[test]
fn build_includes_save_runtime_only_when_used() {
    let temp = TempDir::new("build-save-runtime");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .unwrap();
    fs::create_dir_all(temp.path().join("src")).unwrap();
    fs::write(temp.path().join("src/main.tua"), "return {score = 0}\n").unwrap();
    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!temp.path().join("build/tuasave.lua").exists());

    fs::write(temp.path().join("src/main.tua"), "local Profile = Save.contract({slot = 'profile', version = 1, schema = Save.record({score = Save.number(0)})})\nreturn Profile\n").unwrap();
    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let emitted = fs::read_to_string(temp.path().join("build/main.lua")).unwrap();
    assert!(
        emitted.starts_with("local Save = require(\"tuasave\")\n"),
        "{emitted}"
    );
    assert!(temp.path().join("build/tuasave.lua").is_file());
    assert!(temp.path().join("build/tuasave_json.lua").is_file());

    fs::write(
        temp.path().join("src/tuasave.lua"),
        "return {contract = function(options) return options end}\n",
    )
    .unwrap();
    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read_to_string(temp.path().join("build/tuasave.lua")).unwrap(),
        "return {contract = function(options) return options end}\n"
    );

    fs::create_dir_all(temp.path().join("build/__tua_saves")).unwrap();
    fs::write(
        temp.path().join("build/__tua_saves/profile.a"),
        b"private player data",
    )
    .unwrap();
    let output = tua()
        .args(["package", "--name", "save-contract"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let archive = fs::read(temp.path().join("dist/save-contract.love")).unwrap();
    assert!(archive
        .windows(b"tuasave.lua".len())
        .any(|bytes| bytes == b"tuasave.lua"));
    assert!(!archive
        .windows(b"__tua_saves".len())
        .any(|bytes| bytes == b"__tua_saves"));
    assert!(!archive
        .windows(b"private player data".len())
        .any(|bytes| bytes == b"private player data"));
}

#[test]
fn build_writes_baton_runtime_when_input_helper_is_used() {
    let temp = TempDir::new("build-baton-runtime");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"local controls = input({
  controls = { confirm = { "key:return", "button:a" } },
})
controls:keypressed("return", "return", false)
controls:keyreleased("return", "return")
controls:attach()
controls:mousepressed(1)
controls:mousereleased(1)
controls:wheelmoved(1, 0)
controls:detach()
return controls
"#,
    )
    .expect("failed to write source");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");
    let emitted =
        fs::read_to_string(temp.path().join("build/main.lua")).expect("failed to read output");
    let runtime =
        fs::read_to_string(temp.path().join("build/baton.lua")).expect("failed to read baton");

    assert!(stdout.contains("built 2 file(s)"));
    assert!(emitted.contains(r#"local input = require("baton").new"#));
    assert!(emitted.contains("local controls = input({"));
    assert!(runtime.contains("_VERSION = 'Baton v1.0.2'"));
    assert!(runtime.contains("function Player:pressed(name)"));
    assert!(runtime.contains("function Player:keypressed("));
    assert!(runtime.contains("function Player:keyreleased("));
    for method in [
        "attach",
        "detach",
        "mousepressed",
        "mousereleased",
        "gamepadpressed",
        "gamepadreleased",
        "joystickpressed",
        "joystickreleased",
        "wheelmoved",
        "wheelDelta",
    ] {
        assert!(
            runtime.contains(&format!("function Player:{method}(")),
            "{method}"
        );
    }
}

#[test]
fn build_does_not_overwrite_project_baton_runtime() {
    let temp = TempDir::new("build-custom-baton-runtime");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "local controls = input({ controls = {} })\nreturn controls\n",
    )
    .expect("failed to write source");
    fs::write(
        temp.path().join("src/baton.lua"),
        "return { new = function(config) return { custom = config } end }\n",
    )
    .expect("failed to write custom runtime");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(output.status.success());

    let runtime = fs::read_to_string(temp.path().join("build/baton.lua"))
        .expect("failed to read custom baton");
    assert_eq!(
        runtime,
        "return { new = function(config) return { custom = config } end }\n"
    );
}

#[test]
fn build_does_not_inject_tuaecs_when_ecs_support_is_disabled() {
    let temp = TempDir::new("build-disabled-ecs-runtime");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(
            r#"source = "src"
out = "build"

[ecs]
enabled = false
"#,
        ),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "local ecs = { world = function() return {} end }\nreturn ecs.world()\n",
    )
    .expect("failed to write source");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(output.status.success());

    let emitted =
        fs::read_to_string(temp.path().join("build/main.lua")).expect("failed to read output");

    assert!(!emitted.contains("tuaecs"));
    assert!(!temp.path().join("build/tuaecs.lua").exists());
}

#[test]
fn build_excludes_output_directory_when_source_is_project_root() {
    let temp = TempDir::new("build-root-excludes-dist");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(
            r#"
source = "."
out = "dist"
target = "love11-luajit"
extension = "tua"
emit_maps = true
"#,
        ),
    )
    .expect("failed to write config");
    fs::write(temp.path().join("main.tua"), "return 1\n").expect("failed to write source");
    fs::create_dir_all(temp.path().join("dist")).expect("failed to create previous dist");
    fs::write(temp.path().join("dist/old.lua"), "return 'old'\n")
        .expect("failed to write previous dist file");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(output.status.success());
    assert!(temp.path().join("dist/main.lua").is_file());
    assert!(!temp.path().join("dist/dist/old.lua").exists());
}

#[test]
fn build_skips_nested_git_metadata_directories() {
    let temp = TempDir::new("build-skips-git-metadata");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(
            r#"
source = "src"
out = "build"
target = "love11-luajit"
extension = "tua"
"#,
        ),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src/vendor/love.js/.git/objects/pack"))
        .expect("failed to create nested git metadata");
    fs::write(temp.path().join("src/main.tua"), "return 1\n").expect("failed to write source");
    fs::write(
        temp.path().join("src/vendor/love.js/index.html"),
        "<!doctype html>\n",
    )
    .expect("failed to write asset");
    fs::write(
        temp.path()
            .join("src/vendor/love.js/.git/objects/pack/pack.pack"),
        "pack\n",
    )
    .expect("failed to write git pack");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(output.status.success());
    assert!(temp.path().join("build/main.lua").is_file());
    assert!(temp
        .path()
        .join("build/vendor/love.js/index.html")
        .is_file());
    assert!(!temp.path().join("build/vendor/love.js/.git").exists());
}

#[test]
fn build_refuses_to_replace_authored_lua_with_colliding_typed_output() {
    let temp = TempDir::new("build-collision");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/player.tua"),
        "local hp: number = 1\nreturn hp\n",
    )
    .expect("failed to write tua source");
    fs::write(temp.path().join("src/player.lua"), "return 'handwritten'\n")
        .expect("failed to write lua source");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(!output.status.success(), "{output:?}");
    let stderr = String::from_utf8(output.stderr)
        .expect("stderr should be valid UTF-8")
        .replace('\\', "/");
    assert!(stderr.contains("error TL2003"), "{stderr}");
    assert!(stderr.contains("src/player.tua") && stderr.contains("src/player.lua"));
    assert!(!temp.path().join("build/player.lua").exists());
    assert_eq!(
        fs::read_to_string(temp.path().join("src/player.lua")).unwrap(),
        "return 'handwritten'\n"
    );
}

#[test]
fn build_can_transpile_tua_in_place_without_copying_assets() {
    let temp = TempDir::new("build-in-place");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(
            r#"
source = "game"
out = "game"
target = "love11-luajit"
extension = "tua"
emit_maps = true
"#,
        ),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("game/assets")).expect("failed to create source");
    fs::write(
        temp.path().join("game/main.tua"),
        "local hp: number = 2\nhp += 3\nreturn hp\n",
    )
    .expect("failed to write tua source");
    fs::write(temp.path().join("game/assets/player.png"), [1, 2, 3, 4])
        .expect("failed to write asset");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");
    let emitted =
        fs::read_to_string(temp.path().join("game/main.lua")).expect("failed to read output");
    let asset = fs::read(temp.path().join("game/assets/player.png")).expect("asset should remain");

    assert!(stdout.contains("built 1 file(s)"));
    assert!(emitted
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .contains("local hp = 2"));
    assert!(emitted.contains("hp = hp + ( 3)"), "{emitted}");
    assert_eq!(asset, [1, 2, 3, 4]);
}

#[test]
fn build_blocks_type_errors_by_default() {
    let temp = TempDir::new("build-blocks-type-errors");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"
local hp: number = "full"
return hp
"#,
    )
    .expect("failed to write source");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(!output.status.success());

    let stderr = String::from_utf8(output.stderr).expect("stderr should be valid UTF-8");

    assert!(stderr.contains(&format!("main.tua:2:20 error {}", type_mismatch_code())));
    assert!(
        stderr.contains("could not be converted into 'number'"),
        "{stderr}"
    );
    assert!(!temp.path().join("build/main.lua").exists());
}

#[test]
fn build_emit_on_error_writes_parseable_files_and_exits_nonzero() {
    let temp = TempDir::new("build-emit-on-error");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"
local hp: number = "full"
hp += 1
return hp
"#,
    )
    .expect("failed to write source");

    let output = tua()
        .args(["build", "--emit-on-error"])
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build --emit-on-error");

    assert!(!output.status.success());

    let stderr = String::from_utf8(output.stderr).expect("stderr should be valid UTF-8");

    assert!(stderr.contains(&format!("main.tua:2:20 error {}", type_mismatch_code())));

    let emitted =
        fs::read_to_string(temp.path().join("build/main.lua")).expect("failed to read output");

    let tokens = emitted.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(tokens.contains(r#"local hp = "full""#), "{emitted}");
    assert!(emitted.contains("hp = hp + ( 1)"), "{emitted}");
    assert!(!emitted.contains(": number"));
}

#[test]
fn build_emit_on_error_records_outputs_for_a_clean_retry() {
    for had_previous_build in [false, true] {
        let temp = TempDir::new("retry-partial-luau-emission");
        let root = temp.path();
        let src = root.join("src");
        let build = root.join("build");
        fs::create_dir_all(&src).unwrap();
        fs::write(
            root.join(CONFIG_FILE),
            "language = 'luau'\nsource = 'src'\nout = 'build'\ntarget = 'luajit'\nemit_maps = true\n",
        )
        .unwrap();
        let run = |args: &[&str]| tua().args(args).current_dir(root).output().unwrap();
        let stale_artifact = build.join("old.lua");
        if had_previous_build {
            let old = src.join("old.luau");
            fs::write(&old, "return 3\n").unwrap();
            let output = run(&["build"]);
            assert!(output.status.success(), "{output:?}");
            fs::remove_file(old).unwrap();
        }

        let main = src.join("main.tua");
        let source = "local hp: number = \"full\"\nreturn { hp = hp, position = vec2(2, 3) }\n";
        fs::write(&main, source).unwrap();
        let output = run(&["build", "--emit-on-error"]);
        assert!(!output.status.success(), "{output:?}");
        let diagnostics = String::from_utf8(output.stderr).unwrap();
        assert!(
            diagnostics.contains("main.tua:1:20 error TL1100"),
            "{diagnostics}"
        );
        assert_eq!(stale_artifact.exists(), had_previous_build);
        let manifest = build.join(".tua-build-manifest.json");
        let ownership: Value = serde_json::from_slice(&fs::read(manifest).unwrap()).unwrap();
        for name in ["main.lua", "main.lua.map", "brinevector.lua"] {
            assert!(ownership[name].is_u64(), "{ownership}");
        }

        fs::write(&main, source.replace("\"full\"", "42")).unwrap();
        for command in ["check", "build"] {
            let output = run(&[command]);
            assert!(output.status.success(), "{output:?}");
        }
        assert!(!stale_artifact.exists());
        let artifact = build.join("main.lua");
        assert!(fs::read_to_string(&artifact).unwrap().contains("42"));

        let authored = "return 'user edit'\n";
        fs::write(&artifact, authored).unwrap();
        let output = run(&["build", "--emit-on-error"]);
        assert!(!output.status.success(), "{output:?}");
        let diagnostics = String::from_utf8(output.stderr).unwrap();
        assert!(diagnostics.contains("error TL2003"), "{diagnostics}");
        assert_eq!(fs::read_to_string(&artifact).unwrap(), authored);
    }
}

#[test]
fn build_rejects_unavailable_luau_runtime_features() {
    let temp = TempDir::new("build-rejects-unlowered-luau");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "--!nocheck\nreturn buffer.create(8)\n",
    )
    .expect("failed to write source");

    let output = tua()
        .args(["build", "--emit-on-error"])
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build --emit-on-error");

    assert!(!output.status.success());

    let stderr = String::from_utf8(output.stderr).expect("stderr should be valid UTF-8");

    assert!(stderr.contains("main.tua:2:8 error TL2010: Unavailable runtime global: buffer"));
    assert!(!temp.path().join("build/main.lua").exists());
}

#[test]
fn build_accepts_native_array_types_and_erases_them_from_lua() {
    let temp = TempDir::new("build-native-arrays");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"
type Values = { number }

local function first(values: { number }): number
  return values[1]
end

local values: Values = { 1, 2 }
return first(values)
"#,
    )
    .expect("failed to write source");

    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua build");

    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let emitted =
        fs::read_to_string(temp.path().join("build/main.lua")).expect("failed to read output");
    let tokens = emitted.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        tokens.contains("local function first(values )"),
        "{emitted}"
    );
    assert!(tokens.contains("local values = { 1, 2 }"), "{emitted}");
    assert!(!emitted.contains("{ number }"));
    assert!(!emitted.contains("Values"));
}

#[test]
fn fmt_formats_project_files_in_place() {
    let temp = TempDir::new("fmt-in-place");

    fs::write(
        temp.path().join(CONFIG_FILE),
        format!("language = \"luau\"\n{DEFAULT_CONFIG_TEXT}"),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "\nlocal value=1\n\n\nlocal other=2\n\n",
    )
    .expect("failed to write source");

    let output = tua()
        .arg("fmt")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua fmt");

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");
    let formatted =
        fs::read_to_string(temp.path().join("src/main.tua")).expect("failed to read source");

    assert!(stdout.contains("formatted 1 file(s)"));
    assert_eq!(formatted, "local value = 1\n\nlocal other = 2\n");
}

#[test]
fn fmt_check_reports_unformatted_files_without_writing() {
    let temp = TempDir::new("fmt-check");
    let original = "local value=1\n";

    fs::write(
        temp.path().join(CONFIG_FILE),
        format!("language = \"luau\"\n{DEFAULT_CONFIG_TEXT}"),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(temp.path().join("src/main.tua"), original).expect("failed to write source");

    let output = tua()
        .args(["fmt", "--check"])
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua fmt --check");

    assert!(!output.status.success());

    let stderr = String::from_utf8(output.stderr).expect("stderr should be valid UTF-8");
    let current =
        fs::read_to_string(temp.path().join("src/main.tua")).expect("failed to read source");

    assert!(stderr.contains("format check failed"));
    assert!(stderr.contains("would reformat src/main.tua"));
    assert_eq!(current, original);
}

#[cfg(unix)]
#[test]
fn fmt_rejects_symlinked_source_files() {
    use std::os::unix::fs::symlink;

    let temp = TempDir::new("fmt-symlink");
    let outside = TempDir::new("fmt-symlink-outside");
    let victim = outside.path().join("main.tua");
    let original = "local value=1\n";

    fs::write(
        temp.path().join(CONFIG_FILE),
        format!("language = \"luau\"\n{DEFAULT_CONFIG_TEXT}"),
    )
    .expect("failed to write config");
    fs::write(&victim, original).expect("failed to write victim");
    symlink(outside.path(), temp.path().join("src")).expect("failed to create source symlink");

    let output = tua()
        .arg("fmt")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua fmt");

    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).expect("stderr should be valid UTF-8");
    assert!(stderr.contains("crosses a symbolic link"), "{stderr}");
    assert_eq!(fs::read_to_string(&victim).unwrap(), original);
}

#[test]
fn lint_respects_project_config() {
    let temp = TempDir::new("lint-config");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(
            r#"source = "src"

[diagnostics]
self_assignments = true
"#,
        ),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "local hp = 10\nhp = hp\nreturn hp\n",
    )
    .expect("failed to write source");

    let output = tua()
        .arg("lint")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua lint");

    assert!(!output.status.success());

    let stderr = String::from_utf8(output.stderr).expect("stderr should be valid UTF-8");

    assert!(stderr.contains("main.tua:2"));
    assert!(stderr.contains("warning TL4003"));
    assert!(stderr.contains("self-assignment of `hp`"));
}

#[test]
fn native_lint_preserves_optional_self_assignment_policy() {
    let temp = TempDir::new("native-self-assignment-policy");
    let root = temp.path();
    fs::create_dir_all(root.join("src")).unwrap();
    let manifest = root.join(CONFIG_FILE);
    let config = "language = 'luau'\nsource = 'src'\n";
    fs::write(&manifest, config).unwrap();
    fs::write(
        root.join("src/main.tua"),
        r#"local flags = { count = 1 }
local hp = 10
hp = (hp)
flags.count = flags.count
flags["count"] = flags["count"]
return hp + flags.count
"#,
    )
    .unwrap();
    let run = |args: &[&str]| tua().args(args).current_dir(root).output().unwrap();
    assert!(run(&["lint"]).status.success());

    let output = run(&["lint", "--strict"]);
    assert!(!output.status.success(), "{output:?}");
    let diagnostics = String::from_utf8(output.stderr).unwrap();
    assert!(diagnostics.contains("main.tua:3:1 warning TL4003: self-assignment of `hp`"));
    assert!(diagnostics.contains("main.tua:4:1 warning TL4003: self-assignment of `flags.count`"));
    assert_eq!(diagnostics.matches("warning TL4003").count(), 2);

    fs::write(
        &manifest,
        format!("{config}\n[diagnostics]\nrules = false\nself_assignments = true\n"),
    )
    .unwrap();
    let output = run(&["check"]);
    assert!(output.status.success(), "{output:?}");
    let diagnostics = String::from_utf8(output.stdout).unwrap();
    assert_eq!(diagnostics.matches("warning TL4003").count(), 2);
}

#[test]
fn check_reports_configured_warnings_without_failing() {
    let temp = TempDir::new("check-warning-policy");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(&format!(
            r#"source = "src"

[diagnostics.severity]
{} = "warning"
"#,
            type_mismatch_code()
        )),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "local value: number = \"wrong\"\nreturn value\n",
    )
    .expect("failed to write source");

    let output = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua check");

    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");
    assert!(
        stdout.contains(&format!("warning {}", type_mismatch_code())),
        "{stdout}"
    );
    assert!(stdout.contains("checked 1 file(s)"), "{stdout}");
}

#[test]
fn check_deny_warnings_enforces_configured_warning_policy() {
    let temp = TempDir::new("check-deny-warnings");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(&format!(
            r#"source = "src"

[diagnostics.severity]
{} = "warning"
"#,
            type_mismatch_code()
        )),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "local value: number = \"wrong\"\nreturn value\n",
    )
    .expect("failed to write source");

    let output = tua()
        .args(["check", "--deny-warnings"])
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua check --deny-warnings");

    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).expect("stderr should be valid UTF-8");
    assert!(
        stderr.contains(&format!("warning {}", type_mismatch_code())),
        "{stderr}"
    );
}

#[test]
fn exact_code_allow_policy_suppresses_a_diagnostic() {
    let temp = TempDir::new("check-allow-policy");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(&format!(
            r#"source = "src"

[diagnostics.severity]
{} = "allow"
"#,
            type_mismatch_code()
        )),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "local value: number = \"wrong\"\nreturn value\n",
    )
    .expect("failed to write source");

    let output = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua check");

    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");
    assert!(!stdout.contains(type_mismatch_code()), "{stdout}");
}

#[test]
fn lint_reports_unused_functions_with_their_own_code() {
    let temp = TempDir::new("lint-unused-function");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "function unusedGlobal()\nend\nlocal function unusedLocal()\nend\n",
    )
    .expect("failed to write source");

    let output = tua()
        .arg("lint")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua lint");

    assert!(!output.status.success());

    let stderr = String::from_utf8(output.stderr).expect("stderr should be valid UTF-8");

    assert_eq!(stderr.matches("warning TL4055").count(), 2, "{stderr}");
    for (position, name) in [("1:10", "unusedGlobal"), ("3:16", "unusedLocal")] {
        let message = format!("Function '{name}' is never used");
        assert!(
            stderr.contains(&format!("main.tua:{position} warning TL4055: {message}")),
            "{stderr}"
        );
    }
}

#[test]
fn lint_reports_dynamic_require_bindings_as_unused_imports() {
    let temp = TempDir::new("lint-unused-dynamic-require");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "local moduleName = \"runtime\"\nlocal Dynamic = require(moduleName)\n",
    )
    .expect("failed to write source");

    let output = tua()
        .arg("lint")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua lint");

    assert!(!output.status.success());

    let stderr = String::from_utf8(output.stderr).expect("stderr should be valid UTF-8");

    assert_eq!(stderr.matches("warning TL4054").count(), 1, "{stderr}");
    let message = "Import 'Dynamic' is never used; prefix with '_' to silence";
    assert!(
        stderr.contains(&format!("main.tua:2:7 warning TL4054: {message}")),
        "{stderr}"
    );
    assert!(
        !stderr.lines().any(|line| line.contains("moduleName")),
        "{stderr}"
    );
}

#[test]
fn native_lint_preserves_unused_functions_and_dynamic_imports() {
    let temp = TempDir::new("native-unused-functions-and-imports");
    let root = temp.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join(CONFIG_FILE),
        "language = 'luau'\nsource = 'src'\n",
    )
    .unwrap();
    fs::write(
        root.join("src/main.luau"),
        r#"--!nonstrict
function print(_value)
end
function unusedGlobal()
end
local function print(_value)
end
local function callback()
    return true
end
local function invoke(fn)
    return fn()
end
local moduleName = "runtime"
local Dynamic = require(moduleName)
return invoke(callback)
"#,
    )
    .unwrap();
    let lint = || {
        let output = tua().arg("lint").current_dir(root).output().unwrap();
        assert!(!output.status.success(), "{output:?}");
        String::from_utf8(output.stderr).unwrap()
    };
    let diagnostics = lint();
    for expected in [
        "main.luau:2:10 warning TL4038: built-in global `print`",
        "main.luau:4:10 warning TL4055: Function 'unusedGlobal' is never used",
        "main.luau:6:16 warning TL4055: Function 'print' is never used",
        "main.luau:15:7 warning TL4054: Import 'Dynamic' is never used",
    ] {
        assert!(diagnostics.contains(expected), "{expected}\n{diagnostics}");
    }
    assert_eq!(diagnostics.matches("warning TL4055").count(), 2);
    assert_eq!(diagnostics.matches("warning TL4054").count(), 1);
    assert!(!diagnostics.contains("main.luau:2:10 warning TL4055"));

    fs::write(root.join(".luaurc"), r#"{"lint":{"FunctionUnused":false}}"#).unwrap();
    let diagnostics = lint();
    assert!(!diagnostics.contains("TL4055"));
    assert!(diagnostics.contains("TL4054"));
}

#[test]
fn lint_ignores_formatting_differences() {
    let temp = TempDir::new("lint-empty-lines");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "local first = 1\n\n\nlocal second = 2\nreturn first + second\n",
    )
    .expect("failed to write source");

    let output = tua()
        .arg("lint")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua lint");

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");
    assert!(stdout.contains("linted 1 file(s)"));
}

#[test]
fn lint_does_not_report_type_errors() {
    let temp = TempDir::new("lint-no-typecheck");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "local value: number = \"wrong\"\nreturn value\n",
    )
    .expect("failed to write source");

    let output = tua()
        .arg("lint")
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua lint");

    assert!(output.status.success());
}

#[test]
fn lint_strict_enables_all_lints() {
    let temp = TempDir::new("lint-strict");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "local hp = 10\nhp = hp\nreturn hp\n",
    )
    .expect("failed to write source");

    let output = tua()
        .args(["lint", "--strict"])
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua lint --strict");

    assert!(!output.status.success());

    let stderr = String::from_utf8(output.stderr).expect("stderr should be valid UTF-8");

    assert!(stderr.contains("warning TL4003"));
    assert!(stderr.contains("self-assignment of `hp`"));
}

#[test]
fn lint_strict_keeps_direct_call_only_function_guidance_opt_in() {
    let temp = TempDir::new("lint-strict-callback");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "local function callback()\n  return true\nend\nprint(callback)\n",
    )
    .expect("failed to write source");

    let output = tua()
        .args(["lint", "--strict"])
        .current_dir(temp.path())
        .output()
        .expect("failed to run tua lint --strict");

    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");
    assert!(stdout.contains("linted 1 file(s)"), "{stdout}");
}

#[test]
fn watch_rebuilds_after_debounced_source_change() {
    let _guard = watch_test_guard();
    let temp = TempDir::new("watch-rebuild");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"
local hp: number = 1
return hp
"#,
    )
    .expect("failed to write initial source");

    let mut child = tua()
        .arg("watch")
        .current_dir(temp.path())
        .env("TUA_INTERNAL_WATCH_POLL_MS", "20")
        .env("TUA_INTERNAL_WATCH_DEBOUNCE_MS", "40")
        .env("TUA_INTERNAL_WATCH_RECONCILE_MS", "100")
        .env("TUA_INTERNAL_WATCH_EXIT_AFTER_REBUILDS", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to run tua watch");
    let stdout_capture = CapturedChildStdout::wait_for_watch_ready(
        &mut child,
        "watch did not finish its initial build",
    );

    assert!(temp.path().join("build/main.lua").is_file());

    fs::write(
        temp.path().join("src/main.tua"),
        r#"
local hp: number = 2
hp += 3
return hp
"#,
    )
    .expect("failed to write changed source");

    let mut output = wait_for_child_output(child, Duration::from_secs(5));
    output.stdout = stdout_capture.finish();

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");
    let stderr = String::from_utf8(output.stderr).expect("stderr should be valid UTF-8");

    assert!(stderr.is_empty(), "unexpected watch stderr:\n{stderr}");
    assert!(stdout.contains("watching src/**/*"));
    assert!(stdout.contains("initial build: built 1 file(s)"));
    assert_eq!(stdout.matches("changed 1 file(s)").count(), 1);
    assert_eq!(stdout.matches("rebuild: rebuilt 1 file(s)").count(), 1);

    let emitted =
        fs::read_to_string(temp.path().join("build/main.lua")).expect("failed to read output");

    assert!(emitted
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .contains("local hp = 2"));
    assert!(emitted.contains("hp = hp + ( 3)"), "{emitted}");
    assert!(!emitted.contains(": number"));
}

#[test]
fn watch_bundles_a_runtime_added_to_a_lua_source() {
    let _guard = watch_test_guard();
    let temp = TempDir::new("watch-lua-runtime-import");

    fs::write(temp.path().join(CONFIG_FILE), DEFAULT_CONFIG_TEXT).expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(temp.path().join("src/main.lua"), "return {}\n")
        .expect("failed to write initial source");

    let mut child = tua()
        .arg("watch")
        .current_dir(temp.path())
        .env("TUA_INTERNAL_WATCH_POLL_MS", "20")
        .env("TUA_INTERNAL_WATCH_DEBOUNCE_MS", "40")
        .env("TUA_INTERNAL_WATCH_RECONCILE_MS", "100")
        .env("TUA_INTERNAL_WATCH_EXIT_AFTER_REBUILDS", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to run tua watch");
    let stdout_capture = CapturedChildStdout::wait_for_watch_ready(
        &mut child,
        "watch did not finish its initial build",
    );

    assert!(!temp.path().join("build/tuastore.lua").exists());
    fs::write(
        temp.path().join("src/main.lua"),
        "local Store = require('tuastore')\nreturn Store({ score = 0 })\n",
    )
    .expect("failed to add runtime import");

    let mut output = wait_for_child_output(child, Duration::from_secs(5));
    output.stdout = stdout_capture.finish();

    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(temp.path().join("build/tuastore.lua").is_file());
}

#[test]
fn watch_polling_fallback_reloads_configuration() {
    let _guard = watch_test_guard();
    let temp = TempDir::new("watch-config");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "local hp: number = 1\nreturn hp\n",
    )
    .expect("failed to write source");

    let mut child = tua()
        .arg("watch")
        .current_dir(temp.path())
        .env("TUA_INTERNAL_WATCH_FORCE_POLL", "1")
        .env("TUA_INTERNAL_WATCH_POLL_MS", "20")
        .env("TUA_INTERNAL_WATCH_DEBOUNCE_MS", "40")
        .env("TUA_INTERNAL_WATCH_RECONCILE_MS", "100")
        .env("TUA_INTERNAL_WATCH_EXIT_AFTER_REBUILDS", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to run tua watch");
    let stdout_capture = CapturedChildStdout::wait_for_watch_ready(
        &mut child,
        "watch did not finish its initial build",
    );

    assert!(temp.path().join("build/main.lua").is_file());

    let reconfigured =
        diagnostic_project_config(DEFAULT_CONFIG_TEXT).replace("out = \"build\"", "out = \"dist\"");
    fs::write(temp.path().join(CONFIG_FILE), reconfigured).expect("failed to update config");

    let mut output = wait_for_child_output(child, Duration::from_secs(5));
    output.stdout = stdout_capture.finish();

    assert!(output.status.success());
    assert!(temp.path().join("dist/main.lua").is_file());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");
    let stderr = String::from_utf8(output.stderr).expect("stderr should be valid UTF-8");

    assert!(stderr.is_empty(), "unexpected watch stderr:\n{stderr}");
    assert!(stdout.contains("using polling file watcher"));
    assert!(stdout.contains("changed 1 file(s)"));
    assert!(stdout.contains("configuration rebuild: rebuilt 1 file(s)"));
}

#[test]
fn watch_keeps_source_changes_when_configuration_reload_fails() {
    let _guard = watch_test_guard();
    let temp = TempDir::new("watch-invalid-config-batch");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/main.tua"),
        "local hp: number = 1\nreturn hp\n",
    )
    .expect("failed to write source");

    let mut child = tua()
        .arg("watch")
        .current_dir(temp.path())
        .env("TUA_INTERNAL_WATCH_FORCE_POLL", "1")
        .env("TUA_INTERNAL_WATCH_POLL_MS", "100")
        .env("TUA_INTERNAL_WATCH_DEBOUNCE_MS", "80")
        .env("TUA_INTERNAL_WATCH_RECONCILE_MS", "100")
        .env("TUA_INTERNAL_WATCH_EXIT_AFTER_REBUILDS", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to run tua watch");
    let stdout_capture = CapturedChildStdout::wait_for_watch_ready(
        &mut child,
        "watch did not finish its initial build",
    );

    assert!(temp.path().join("build/main.lua").is_file());

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config("[build\n"),
    )
    .expect("failed to invalidate config");
    fs::write(
        temp.path().join("src/main.tua"),
        "local hp: number = 2\nreturn hp\n",
    )
    .expect("failed to update source");

    let mut output = wait_for_child_output(child, Duration::from_secs(5));
    output.stdout = stdout_capture.finish();

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");
    let stderr = String::from_utf8(output.stderr).expect("stderr should be valid UTF-8");
    let emitted =
        fs::read_to_string(temp.path().join("build/main.lua")).expect("failed to read output");

    assert!(
        stdout.contains("configuration reload failed; keeping previous configuration"),
        "{stdout}"
    );
    assert!(stdout.contains("rebuild: rebuilt 1 file(s)"), "{stdout}");
    assert!(stderr.contains("tua.toml"), "{stderr}");
    assert!(
        emitted
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .contains("local hp = 2"),
        "{emitted}"
    );
}

#[test]
fn watch_handles_asset_create_rename_and_remove_in_uniform_batches() {
    let _guard = watch_test_guard();
    let temp = TempDir::new("watch-assets");
    let source_assets = temp.path().join("src/assets");
    let output_assets = temp.path().join("build/assets");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(&source_assets).expect("failed to create assets");
    fs::write(
        temp.path().join("src/main.tua"),
        "local hp: number = 1\nreturn hp\n",
    )
    .expect("failed to write source");
    fs::write(source_assets.join("original.txt"), "original").expect("failed to write asset");

    let mut child = tua()
        .arg("watch")
        .current_dir(temp.path())
        .env("TUA_INTERNAL_WATCH_FORCE_POLL", "1")
        .env("TUA_INTERNAL_WATCH_POLL_MS", "20")
        .env("TUA_INTERNAL_WATCH_DEBOUNCE_MS", "40")
        .env("TUA_INTERNAL_WATCH_RECONCILE_MS", "100")
        .env("TUA_INTERNAL_WATCH_EXIT_AFTER_REBUILDS", "3")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to run tua watch");
    let stdout_capture = CapturedChildStdout::wait_for_watch_ready(
        &mut child,
        "watch did not finish its initial build",
    );
    assert!(output_assets.join("original.txt").is_file());

    // Publish one complete input: a polled create-then-write can otherwise
    // consume two of the three rebuilds before the rename/delete steps.
    let staged_asset = temp.path().join("created.txt");
    fs::write(&staged_asset, "created").expect("failed to stage asset");
    fs::rename(&staged_asset, source_assets.join("created.txt")).expect("failed to publish asset");
    wait_until(
        || output_assets.join("created.txt").is_file(),
        Duration::from_secs(10),
        "watch did not copy the created asset",
    );

    fs::rename(
        source_assets.join("original.txt"),
        source_assets.join("renamed.txt"),
    )
    .expect("failed to rename asset");
    wait_until(
        || {
            output_assets.join("renamed.txt").is_file()
                && !output_assets.join("original.txt").exists()
        },
        Duration::from_secs(10),
        "watch did not apply the asset rename",
    );

    fs::remove_file(source_assets.join("created.txt")).expect("failed to remove asset");
    wait_until(
        || !output_assets.join("created.txt").exists(),
        Duration::from_secs(10),
        "watch did not remove the deleted asset output",
    );

    let mut output = wait_for_child_output(child, Duration::from_secs(5));
    output.stdout = stdout_capture.finish();

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");
    let stderr = String::from_utf8(output.stderr).expect("stderr should be valid UTF-8");

    assert!(stderr.is_empty(), "unexpected watch stderr:\n{stderr}");
    assert_eq!(stdout.matches("changed ").count(), 3, "{stdout}");
    assert_eq!(stdout.matches("rebuild: rebuilt").count(), 3, "{stdout}");
    assert!(stdout.contains("changed 2 file(s)"), "{stdout}");
    assert!(stdout.contains("removed 1 output file(s)"), "{stdout}");
}

#[test]
fn watch_rechecks_unchanged_importers_after_exported_type_changes() {
    let _guard = watch_test_guard();
    let temp = TempDir::new("watch-dependent-types");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::write(
        temp.path().join("src/types.tua"),
        r#"
local function accept(value: number): number
  return value
end

return { accept = accept }
"#,
    )
    .expect("failed to write initial type provider");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"
local Types = require("types")
local value: number = Types.accept(10)

return value
"#,
    )
    .expect("failed to write unchanged importer");

    let mut child = tua()
        .arg("watch")
        .current_dir(temp.path())
        .env("TUA_INTERNAL_WATCH_POLL_MS", "20")
        .env("TUA_INTERNAL_WATCH_DEBOUNCE_MS", "40")
        .env("TUA_INTERNAL_WATCH_RECONCILE_MS", "100")
        .env("TUA_INTERNAL_WATCH_EXIT_AFTER_REBUILDS", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to run tua watch");
    let stdout_capture = CapturedChildStdout::wait_for_watch_ready(
        &mut child,
        "watch did not finish its initial dependency-aware build",
    );

    assert!(temp.path().join("build/main.lua").is_file());
    assert!(temp.path().join("build/types.lua").is_file());

    fs::write(
        temp.path().join("src/types.tua"),
        r#"
local function accept(value: string): string
  return value
end

return { accept = accept }
"#,
    )
    .expect("failed to change exported type");

    let mut output = wait_for_child_output(child, Duration::from_secs(5));
    output.stdout = stdout_capture.finish();

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");
    let stderr = String::from_utf8(output.stderr).expect("stderr should be valid UTF-8");

    assert!(
        stdout.contains("initial build: built 2 file(s)"),
        "unexpected stdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert!(
        stdout.contains("changed 1 file(s)"),
        "unexpected stdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert!(
        stdout.contains("rebuild: 0 file(s) emitted with errors"),
        "unexpected stdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert!(
        stderr.contains("src/main.tua"),
        "unexpected stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("Type 'number' could not be converted into 'string'"),
        "unexpected stderr:\n{stderr}"
    );
}

#[test]
fn watch_reruns_asset_pipelines_when_external_inputs_change() {
    let _guard = watch_test_guard();
    let temp = TempDir::new("watch-asset-pipeline");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::create_dir_all(temp.path().join("assets")).expect("failed to create assets");
    fs::create_dir_all(temp.path().join("tools")).expect("failed to create tools");
    fs::write(temp.path().join("assets/world.txt"), "first\n").expect("failed to write input");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(
            r#"source = "src"
out = "build"

[[asset_pipelines]]
name = "world"
inputs = ["assets/**/*.txt", "tools/import.sh"]
command = ["sh", "tools/import.sh"]
output = "src/generated/world"
"#,
        ),
    )
    .expect("failed to write config");
    fs::write(
        temp.path().join("src/main.tua"),
        "type Room = index<typeof(require(\"./generated/world/types\")), \"Room\">\nlocal _room: Room = { name = \"start\" }\n",
    )
    .expect("failed to write main");
    fs::write(
        temp.path().join("tools/import.sh"),
        r#"set -eu
count_file="$TUA_ASSET_PIPELINE_PROJECT_ROOT/runs.txt"
count=0
if [ -f "$count_file" ]; then count=$(sed -n '1p' "$count_file"); fi
printf '%s\n' "$((count + 1))" > "$count_file"
mkdir -p "$TUA_ASSET_PIPELINE_OUTPUT_DIR"
printf 'type Room = { name: string }\nlocal function interface(): { Room: Room }\n  error("analysis-only type interface")\nend\nreturn interface()\n' > "$TUA_ASSET_PIPELINE_OUTPUT_DIR/types.d.tua"
printf '{"version":1,"outputs":["types.d.tua"],"diagnostics":[]}\n' > "$TUA_ASSET_PIPELINE_MANIFEST"
"#,
    )
    .expect("failed to write importer");

    let mut child = tua()
        .arg("watch")
        .current_dir(temp.path())
        .env("TUA_INTERNAL_WATCH_FORCE_POLL", "1")
        .env("TUA_INTERNAL_WATCH_POLL_MS", "20")
        .env("TUA_INTERNAL_WATCH_DEBOUNCE_MS", "40")
        .env("TUA_INTERNAL_WATCH_RECONCILE_MS", "100")
        .env("TUA_INTERNAL_WATCH_EXIT_AFTER_REBUILDS", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to run tua watch");
    let stdout_capture = CapturedChildStdout::wait_for_watch_ready(
        &mut child,
        "watch did not finish its initial asset pipeline build",
    );

    assert_eq!(
        fs::read_to_string(temp.path().join("runs.txt")).expect("missing importer count"),
        "1\n"
    );
    assert!(temp.path().join("build/main.lua").is_file());
    fs::write(temp.path().join("assets/world.txt"), "second\n").expect("failed to change input");

    let mut output = wait_for_child_output(child, Duration::from_secs(5));
    output.stdout = stdout_capture.finish();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        fs::read_to_string(temp.path().join("runs.txt")).expect("missing importer count"),
        "2\n"
    );
    assert!(
        stdout.contains("asset pipeline rebuild: rebuilt"),
        "{stdout}"
    );
    assert!(stderr.is_empty(), "{stderr}");
}

fn wait_until(mut predicate: impl FnMut() -> bool, timeout: Duration, failure_message: &str) {
    let deadline = Instant::now() + timeout;

    while Instant::now() < deadline {
        if predicate() {
            return;
        }

        thread::sleep(Duration::from_millis(20));
    }

    panic!("{failure_message}");
}

fn watch_test_guard() -> MutexGuard<'static, ()> {
    static WATCH_TEST_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

    WATCH_TEST_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[test]
fn watch_rechecks_importers_after_declaration_library_changes() {
    let _guard = watch_test_guard();
    let temp = TempDir::new("watch-declaration-types");

    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(
            r#"source = "src"

[[type_libraries]]
path = "lib/feel/types"
declaration_prefix = "feel"
runtime_prefix = "lib.feel"
"#,
        ),
    )
    .expect("failed to write config");
    fs::create_dir_all(temp.path().join("src")).expect("failed to create source");
    fs::create_dir_all(temp.path().join("lib/feel/types"))
        .expect("failed to create declaration library");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"local feel = require("lib.feel")
local value: number = feel.accept(10)
return value
"#,
    )
    .expect("failed to write importer");
    fs::create_dir_all(temp.path().join("src/lib")).unwrap();
    fs::write(
        temp.path().join("src/lib/feel.lua"),
        "return { accept = function(value) return value end }\n",
    )
    .unwrap();
    let declaration_path = temp.path().join("lib/feel/types/feel.lua");
    fs::write(
        &declaration_path,
        r#"---@meta feel
local feel = {}
---@param value number
---@return number
function feel.accept(value) return value end
return feel
"#,
    )
    .expect("failed to write initial declarations");

    let mut child = tua()
        .arg("watch")
        .current_dir(temp.path())
        .env("TUA_INTERNAL_WATCH_FORCE_POLL", "1")
        .env("TUA_INTERNAL_WATCH_POLL_MS", "20")
        .env("TUA_INTERNAL_WATCH_DEBOUNCE_MS", "40")
        .env("TUA_INTERNAL_WATCH_RECONCILE_MS", "100")
        .env("TUA_INTERNAL_WATCH_EXIT_AFTER_REBUILDS", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to run tua watch");
    let stdout_capture = CapturedChildStdout::wait_for_watch_ready(
        &mut child,
        "watch did not finish its initial declaration-aware build",
    );

    assert!(temp.path().join("build/main.lua").is_file());

    fs::write(
        declaration_path,
        r#"---@meta feel
local feel = {}
---@param value string
---@return string
function feel.accept(value) return value end
return feel
"#,
    )
    .expect("failed to change declarations");

    let mut output = wait_for_child_output(child, Duration::from_secs(5));
    output.stdout = stdout_capture.finish();

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");
    let stderr = String::from_utf8(output.stderr).expect("stderr should be valid UTF-8");

    assert!(
        stdout.contains("initial build: built 2 file(s)"),
        "{stdout}"
    );
    assert!(stdout.contains("changed 1 file(s)"), "{stdout}");
    assert!(
        stdout.contains("rebuild: 0 file(s) emitted with errors"),
        "{stdout}"
    );
    assert!(stderr.contains("src/main.tua"), "{stderr}");
    assert!(
        stderr.contains("Type 'number' could not be converted into 'string'"),
        "{stderr}"
    );
    assert!(!temp.path().join("build/lib/feel/types/feel.lua").exists());
}

fn wait_for_child_output(mut child: process::Child, timeout: Duration) -> Output {
    let deadline = Instant::now() + timeout;

    loop {
        match child.try_wait() {
            Ok(Some(_)) => {
                return child.wait_with_output().expect("failed to read output");
            }
            Ok(None) if Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(20));
            }
            Ok(None) => {
                let _ = child.kill();
                let output = child
                    .wait_with_output()
                    .expect("failed to read timed out output");
                let stdout = String::from_utf8_lossy(&output.stdout);
                let stderr = String::from_utf8_lossy(&output.stderr);

                panic!("child did not exit before timeout\nstdout:\n{stdout}\nstderr:\n{stderr}");
            }
            Err(error) => panic!("failed to wait for child process: {error}"),
        }
    }
}

fn working_lua_runtime() -> Option<OsString> {
    // CI pins the LuaJIT target runtime; a pinned interpreter that does not
    // run must fail the test instead of falling back or skipping.
    if let Some(luajit) = std::env::var_os("TUA_LUAJIT_BIN").filter(|value| !value.is_empty()) {
        assert!(
            lua_version_works(&luajit),
            "TUA_LUAJIT_BIN={} is not a working Lua interpreter",
            luajit.to_string_lossy()
        );
        return Some(luajit);
    }

    [
        std::env::var_os("TUA_LUA_BIN"),
        Some(OsString::from("luajit")),
        Some(OsString::from("lua5.1")),
        Some(OsString::from("lua")),
        Some(OsString::from("lua5.4")),
        Some(OsString::from("lua5.3")),
        Some(OsString::from("lua5.2")),
    ]
    .into_iter()
    .flatten()
    .find(lua_version_works)
}

#[test]
fn compound_lowering_matches_bounded_integer_runtime_oracle() {
    let Some(lua) = working_lua_runtime() else {
        return;
    };
    let temp = TempDir::new("lowering-oracle");
    fs::create_dir_all(temp.path().join("src")).unwrap();
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .unwrap();
    let mut source = String::new();
    let mut expected = String::new();
    for a in -8..=8 {
        for b in 1..=4 {
            source.push_str(&format!(
                "do local x: number = {a}; x += {b}; x *= 3; x -= 2; print(x) end\n"
            ));
            expected.push_str(&format!("{}\n", (a + b) * 3 - 2));
        }
    }
    fs::write(temp.path().join("src/main.tua"), source).unwrap();
    let build = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new(lua)
        .arg("build/main.lua")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        String::from_utf8(run.stdout).unwrap().replace("\r\n", "\n"),
        expected
    );
}

fn lua_version_works(candidate: &OsString) -> bool {
    Command::new(candidate)
        .arg("-v")
        .output()
        .is_ok_and(|output| output.status.success())
}

#[cfg(unix)]
#[test]
fn check_validates_referenced_shaders_via_love_and_respects_off() {
    use std::os::unix::fs::PermissionsExt;
    let temp = TempDir::new("shader-validation");
    fs::create_dir_all(temp.path.join("src")).unwrap();
    let config = diagnostic_project_config(DEFAULT_CONFIG_TEXT);
    fs::write(temp.path.join(CONFIG_FILE), &config).unwrap();
    fs::write(
        temp.path.join("src/main.tua"),
        "local effect = shader \"effect.glsl\"\nprint(effect)\n",
    )
    .unwrap();
    fs::write(
        temp.path.join("src/effect.glsl"),
        "vec4 effect() { broken }",
    )
    .unwrap();
    let fake = temp.path.join("fake-love");
    fs::write(&fake, "#!/bin/sh\nprintf 'READY 11.5.0\\n'\nwhile read -r command id target size; do\n dd bs=1 count=\"$size\" >/dev/null 2>&1\n printf 'RESULT %s invalid ERROR: 0:3: syntax error\\n' \"$id\"\ndone\n").unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o700)).unwrap();
    let output = tua()
        .arg("check")
        .current_dir(&temp.path)
        .env("TUA_LOVE", &fake)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let diagnostics = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(diagnostics.contains("TL2016"), "{diagnostics}");
    assert!(diagnostics.contains("effect.glsl:3:1"), "{diagnostics}");
    assert!(diagnostics.contains("main.tua:1:"), "{diagnostics}");
    fs::write(
        temp.path.join(CONFIG_FILE),
        config.replace("validate = \"auto\"", "validate = \"off\""),
    )
    .unwrap();
    let output = tua()
        .arg("check")
        .current_dir(&temp.path)
        .env("TUA_LOVE", "/no/such/love")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(!String::from_utf8_lossy(&output.stdout).contains("skipped"));
}

#[cfg(unix)]
#[test]
fn adopted_check_validates_stock_lua_shaders_and_merges_shared_files() {
    use std::os::unix::fs::PermissionsExt;

    let temp = TempDir::new("stock-lua-shader-validation");
    let root = temp.path();
    let src = root.join("src");
    fs::create_dir_all(&src).unwrap();
    let config = "language = 'luau'\nsource = 'src'\nmain = 'main.lua'\ntarget = 'love11-luajit'\n";
    fs::write(root.join(CONFIG_FILE), config).unwrap();
    let plain = src.join("main.lua");
    let source = r#"local counter = 0x10ULL
local file = love.graphics.newShader("effect.glsl")
local inline = love.graphics.newShader([[
vec4 effect() {
    broken
}
]])
return { counter = counter, file = file, inline = inline }
"#;
    fs::write(&plain, source).unwrap();
    fs::write(src.join("effect.glsl"), "vec4 effect() { broken }\n").unwrap();
    fs::write(
        src.join("overlay.luau"),
        "return love.graphics.newShader(\"effect.glsl\")\n",
    )
    .unwrap();
    let fake = root.join("fake-love");
    fs::write(
        &fake,
        r#"#!/bin/sh
printf 'READY 11.5.0\n'
while read -r command id target size; do
    dd bs=1 count="$size" >/dev/null 2>&1
    printf '%s\n' "$id" >> "$TUA_TEST_SHADER_REQUESTS"
    printf 'RESULT %s invalid ERROR: 0:2: syntax error\n' "$id"
done
"#,
    )
    .unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o700)).unwrap();
    let requests = root.join("requests.log");
    let check = || {
        tua()
            .arg("check")
            .current_dir(root)
            .env("TUA_LOVE", &fake)
            .env("TUA_TEST_SHADER_REQUESTS", &requests)
            .output()
            .unwrap()
    };
    let output = check();
    assert!(!output.status.success(), "{output:?}");
    let diagnostics = String::from_utf8(output.stderr).unwrap();
    for expected in [
        "main.lua:2:38 error TL2016",
        "main.lua:5:1 error TL2016",
        "effect.glsl:2:1 error TL2016",
        "overlay.luau:1:",
    ] {
        assert!(diagnostics.contains(expected), "{expected}\n{diagnostics}");
    }
    assert_eq!(fs::read_to_string(&requests).unwrap().lines().count(), 2);
    fs::remove_file(&requests).unwrap();
    fs::write(
        root.join(CONFIG_FILE),
        format!("{config}\n[shaders]\nvalidate = 'off'\n"),
    )
    .unwrap();
    let output = check();
    assert!(output.status.success(), "{output:?}");
    assert!(!requests.exists());
    assert_eq!(fs::read_to_string(&plain).unwrap(), source);
}

#[test]
fn dev_without_launch_publishes_ready_output_and_reloads() {
    let _guard = watch_test_guard();
    let temp = TempDir::new("dev-without-launch");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .unwrap();
    fs::create_dir_all(temp.path().join("src")).unwrap();
    fs::write(
        temp.path().join("src/main.tua"),
        "local value = 1\nprint(value)\n",
    )
    .unwrap();
    let mut child = tua()
        .args([
            "dev",
            "--no-launch",
            "--love",
            "missing-love-must-not-be-launched",
        ])
        .current_dir(temp.path())
        .env("TUA_INTERNAL_WATCH_POLL_MS", "20")
        .env("TUA_INTERNAL_WATCH_DEBOUNCE_MS", "40")
        .env("TUA_INTERNAL_WATCH_RECONCILE_MS", "100")
        .env("TUA_INTERNAL_WATCH_EXIT_AFTER_REBUILDS", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let capture = CapturedChildStdout::start(&mut child, "dev: ready ");
    capture
        .ready
        .recv_timeout(Duration::from_secs(10))
        .expect("dev did not prepare initial output");
    assert!(temp.path().join("build/tuahotreload.lua").is_file());
    assert!(fs::read_to_string(temp.path().join("build/main.lua"))
        .unwrap()
        .contains("require(\"tuahotreload\").install()"));
    let signal = temp.path().join("build/.tuahotreload");
    assert_eq!(fs::read_to_string(&signal).unwrap(), "1\n");
    fs::write(
        temp.path().join("src/main.tua"),
        "local value = 2\nprint(value)\n",
    )
    .unwrap();
    let output = wait_for_child_output(child, Duration::from_secs(5));
    let stdout = String::from_utf8(capture.finish()).unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(stdout.matches("dev: ready ").count(), 1);
    assert!(stdout.contains("dev: sent reload 2"));
    assert_eq!(fs::read_to_string(signal).unwrap(), "2\n");
}

#[cfg(unix)]
#[test]
fn check_shader_glslang_fallback_and_missing_tools() {
    use std::os::unix::fs::PermissionsExt;
    let temp = TempDir::new("shader-glslang");
    fs::create_dir_all(temp.path.join("src")).unwrap();
    let config = diagnostic_project_config(DEFAULT_CONFIG_TEXT);
    fs::write(temp.path.join(CONFIG_FILE), &config).unwrap();
    fs::write(
        temp.path.join("src/main.tua"),
        "local effect = shader \"effect.glsl\"\nprint(effect)\n",
    )
    .unwrap();
    fs::write(
        temp.path.join("src/effect.glsl"),
        "vec4 effect(vec4 c, Image t, vec2 u, vec2 p) { return missing; }\n",
    )
    .unwrap();
    let fake = temp.path.join("fake-glslang");
    fs::write(
        &fake,
        "#!/bin/sh\necho 'ERROR: 1:1: undeclared identifier'; exit 2\n",
    )
    .unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o700)).unwrap();
    for mode in ["auto", "glslang"] {
        fs::write(
            temp.path.join(CONFIG_FILE),
            config.replace("validate = \"auto\"", &format!("validate = \"{mode}\"")),
        )
        .unwrap();
        let output = tua()
            .arg("check")
            .current_dir(&temp.path)
            .env("TUA_LOVE", "/no/such/love")
            .env("TUA_GLSLANG", &fake)
            .output()
            .unwrap();
        assert!(!output.status.success());
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            text.contains("TL2016") && text.contains("effect.glsl:1:1"),
            "{text}"
        );
    }
    fs::write(temp.path.join(CONFIG_FILE), &config).unwrap();
    let output = tua()
        .args(["check", "--deny-warnings"])
        .current_dir(&temp.path)
        .env("TUA_LOVE", "/no/such/love")
        .env("TUA_GLSLANG", "/no/such/glslang")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stdout).contains("shader compilation skipped"));
}

#[cfg(unix)]
#[test]
fn shader_tools_probes_without_loading_project() {
    use std::os::unix::fs::PermissionsExt;
    let temp = TempDir::new("shader-tools");
    // Invalid project config must never be read by the tool probe.
    fs::write(temp.path.join("tua.toml"), "invalid configuration !!!").unwrap();
    let fake = temp.path.join("glslang");
    fs::write(&fake, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o700)).unwrap();
    for (command, works) in [(&fake, true), (&temp.path.join("missing"), false)] {
        let output = tua()
            .arg("shader-tools")
            .current_dir(&temp.path)
            .env("TUA_LOVE", "/no/such/love")
            .env("TUA_GLSLANG", command)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["love"]["canValidate"], false);
        assert_eq!(report["glslang"]["canValidate"], works);
        assert_eq!(report["preferred"], "love");
    }
}

#[cfg(unix)]
#[test]
fn check_maps_inline_shader_errors_into_the_source_string() {
    use std::os::unix::fs::PermissionsExt;
    let temp = TempDir::new("inline-shader");
    fs::create_dir_all(temp.path.join("src")).unwrap();
    let config = diagnostic_project_config(DEFAULT_CONFIG_TEXT);
    fs::write(temp.path.join(CONFIG_FILE), &config).unwrap();
    fs::write(temp.path.join("src/main.tua"), "local effect = love.graphics.newShader([[\nvec4 effect() {\nbroken\n}\n]])\nprint(effect)\n").unwrap();
    let fake = temp.path.join("glslang");
    fs::write(&fake, "#!/bin/sh\necho 'ERROR: 1:2: bad GLSL'; exit 2\n").unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o700)).unwrap();
    let output = tua()
        .arg("check")
        .current_dir(&temp.path)
        .env("TUA_LOVE", "/missing/love")
        .env("TUA_GLSLANG", &fake)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        text.contains("main.tua:3:1") && text.contains("TL2016"),
        "{text}"
    );
}

#[test]
fn check_skips_unreadable_shaders_instead_of_aborting() {
    let temp = TempDir::new("latin1-shader");
    fs::create_dir_all(temp.path.join("src")).unwrap();
    let config = diagnostic_project_config(DEFAULT_CONFIG_TEXT);
    fs::write(temp.path.join(CONFIG_FILE), &config).unwrap();
    // A Latin-1 comment is not UTF-8; LOVE accepts it, so it must not hide other diagnostics.
    fs::write(
        temp.path.join("src/latin.glsl"),
        b"// caf\xe9\nvec4 effect(vec4 c, Image t, vec2 u, vec2 p) { return c; }\n",
    )
    .unwrap();
    fs::write(
        temp.path.join("src/main.tua"),
        "local s = love.graphics.newShader(\"latin.glsl\")\nlocal x: number = \"oops\"\nprint(s, x)\n",
    )
    .unwrap();
    let output = tua()
        .arg("check")
        .current_dir(&temp.path)
        .env("TUA_LOVE", "/missing/love")
        .env("TUA_GLSLANG", "/missing/glslang")
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        text.contains("main.tua:2:") && text.contains(type_mismatch_code()),
        "{text}"
    );
    assert!(!text.contains("invalid utf-8"), "{text}");
}

fn unit_test_project(temp: &TempDir) {
    fs::create_dir_all(temp.path().join("src/spec")).unwrap();
    fs::write(
        temp.path().join("tua.toml"),
        diagnostic_project_config("source = 'src'\nout = 'build'\nemit_maps = false\n"),
    )
    .unwrap();
    fs::write(temp.path().join("src/mathlib.tua"), "local function double(value: number): number\n return value * 2\nend\nreturn {double = double}\n").unwrap();
    fs::write(temp.path().join("src/spec/math_spec.tua"), "local mathlib = require('mathlib')\ndescribe('typed arithmetic', function()\n it('doubles', function()\n  assert.equals(6, mathlib.double(3))\n end)\nend)\n").unwrap();
}

#[test]
fn unit_test_command_rejects_empty_and_escaping_selections() {
    let temp = TempDir::new("test-selection");
    unit_test_project(&temp);
    for selector in ["missing", "../src/spec"] {
        let output = tua()
            .args(["test", selector])
            .current_dir(temp.path())
            .output()
            .unwrap();
        assert!(!output.status.success());
    }
    assert!(!temp.path().join(".tua").exists());
}

#[test]
fn unit_test_command_reports_missing_backend_and_cleans_output() {
    let temp = TempDir::new("test-missing-backend");
    unit_test_project(&temp);
    let output = tua()
        .args(["test", "--busted"])
        .arg(temp.path().join("absent-busted"))
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("Install Busted"),
        "{output:?}"
    );
    assert_eq!(fs::read_dir(temp.path().join(".tua")).unwrap().count(), 0);
    assert!(!temp.path().join("build").exists());
}

#[test]
fn unit_test_command_runs_real_busted_and_maps_failures() {
    if !Command::new("busted")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        eprintln!("skipping real Busted test: install busted to exercise this integration");
        return;
    }
    let temp = TempDir::new("test-real-busted");
    unit_test_project(&temp);
    let passed = tua().arg("test").current_dir(temp.path()).output().unwrap();
    assert!(passed.status.success(), "{passed:?}");
    assert!(String::from_utf8_lossy(&passed.stdout).contains("1 success"));
    let spec = temp.path().join("src/spec/math_spec.tua");
    fs::write(
        &spec,
        fs::read_to_string(&spec)
            .unwrap()
            .replace("assert.equals(6", "assert.equals(7"),
    )
    .unwrap();
    let failed = tua()
        .args(["test", "spec/math_spec.tua"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(!failed.status.success());
    assert!(
        String::from_utf8_lossy(&failed.stderr).contains("src/spec/math_spec.tua:4"),
        "{failed:?}"
    );
    assert_eq!(fs::read_dir(temp.path().join(".tua")).unwrap().count(), 0);
}

#[test]
fn unit_test_command_supports_selected_lua_with_project_module_paths() {
    if !Command::new("busted")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
        || !Command::new("lua")
            .arg("-v")
            .output()
            .is_ok_and(|output| output.status.success())
    {
        eprintln!("skipping selected Lua integration: install Busted and Lua to exercise it");
        return;
    }

    let temp = TempDir::new("test-selected-lua");
    unit_test_project(&temp);
    let output = tua()
        .args(["test", "--busted", "busted", "--lua", "lua"])
        .current_dir(temp.path())
        .output()
        .unwrap();

    assert!(output.status.success(), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("1 success"),
        "{output:?}"
    );
}

#[cfg(unix)]
#[test]
fn unit_test_build_errors_never_start_backend_or_modify_production_output() {
    use std::os::unix::fs::PermissionsExt;
    let temp = TempDir::new("test-build-errors");
    unit_test_project(&temp);
    fs::create_dir_all(temp.path().join("build")).unwrap();
    fs::write(temp.path().join("build/sentinel"), "keep").unwrap();
    let backend = temp.path().join("backend");
    fs::write(
        &backend,
        format!("#!/bin/sh\ntouch '{}'\n", temp.path().join("ran").display()),
    )
    .unwrap();
    fs::set_permissions(&backend, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(
        temp.path().join("src/mathlib.tua"),
        "local wrong: number = 'bad'\n",
    )
    .unwrap();
    let output = tua()
        .args(["test", "--busted"])
        .arg(backend)
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains(type_mismatch_code()));
    assert!(!temp.path().join("ran").exists());
    assert_eq!(
        fs::read_to_string(temp.path().join("build/sentinel")).unwrap(),
        "keep"
    );
    assert_eq!(fs::read_dir(temp.path().join(".tua")).unwrap().count(), 0);
}

#[cfg(unix)]
#[test]
fn unit_test_output_rejects_symlinked_state_directory() {
    use std::os::unix::fs::symlink;
    let temp = TempDir::new("test-state-link");
    let outside = TempDir::new("test-state-target");
    unit_test_project(&temp);
    symlink(outside.path(), temp.path().join(".tua")).unwrap();
    let output = tua().arg("test").current_dir(temp.path()).output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("symbolic link"));
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
}

#[cfg(unix)]
#[test]
fn unit_test_source_root_ignores_production_and_abandoned_test_output() {
    use std::os::unix::fs::PermissionsExt;
    let temp = TempDir::new("test-root-source");
    fs::write(
        temp.path().join("tua.toml"),
        diagnostic_project_config("source = '.'\nout = 'build'\n"),
    )
    .unwrap();
    fs::write(
        temp.path().join("one_spec.tua"),
        "it('works', function() assert(true) end)\n",
    )
    .unwrap();
    for dir in ["build", ".tua/abandoned"] {
        fs::create_dir_all(temp.path().join(dir)).unwrap();
        fs::write(
            temp.path().join(dir).join("bad_spec.tua"),
            "this is not valid syntax ???",
        )
        .unwrap();
    }
    let backend = temp.path().join("backend");
    fs::write(
        &backend,
        "#!/bin/sh\nprintf '%s\\n' \"$@\"\ntest -f one_spec.lua\n",
    )
    .unwrap();
    fs::set_permissions(&backend, fs::Permissions::from_mode(0o700)).unwrap();
    let result = tua()
        .args(["test", "--busted"])
        .arg(backend)
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    let report = String::from_utf8_lossy(&result.stdout);
    assert!(report.contains("one_spec.lua"));
    assert!(!report.contains("bad_spec.lua"));
    assert!(temp.path().join(".tua/abandoned/bad_spec.tua").exists());
    assert_eq!(fs::read_dir(temp.path().join(".tua")).unwrap().count(), 1);
}

#[cfg(unix)]
#[test]
fn unit_test_dedicated_root_checks_builds_and_excludes_production_specs() {
    use std::os::unix::fs::PermissionsExt;
    let temp = TempDir::new("dedicated-test-root");
    unit_test_project(&temp);
    fs::rename(temp.path().join("src/spec"), temp.path().join("tests")).unwrap();
    fs::write(
        temp.path().join("tua.toml"),
        diagnostic_project_config("source='src'\nout='build'\n[test]\nsource='tests'\n"),
    )
    .unwrap();
    fs::write(
        temp.path().join("tests/helper.tua"),
        "return { value = 3 }\n",
    )
    .unwrap();
    fs::write(temp.path().join("tests/math_spec.tua"), "local mathlib = require('mathlib')\nlocal helper = require('helper')\nassert(mathlib.double(helper.value) == 6)\n").unwrap();
    // In-source specs are excluded by default too, even if malformed.
    fs::write(temp.path().join("src/unused_spec.tua"), "bad syntax !!!").unwrap();
    let production = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(production.status.success(), "{production:?}");
    assert!(temp.path().join("build/mathlib.lua").exists());
    assert!(!temp.path().join("build/unused_spec.lua").exists());
    assert!(!temp.path().join("build/__tua_tests__").exists());
    fs::remove_file(temp.path().join("src/unused_spec.tua")).unwrap();
    let backend = temp.path().join("backend");
    fs::write(&backend, "#!/bin/sh\nset -e\ntest -f mathlib.lua\ntest -f __tua_tests__/math_spec.lua\ntest -f __tua_tests__/helper.lua\nprintf '%s\\n' \"$@\"\n").unwrap();
    fs::set_permissions(&backend, fs::Permissions::from_mode(0o700)).unwrap();
    let test = tua()
        .args(["test", "math_spec.tua", "--busted"])
        .arg(&backend)
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(test.status.success(), "{test:?}");
    assert!(String::from_utf8_lossy(&test.stdout).contains("__tua_tests__/math_spec.lua"));
    let checked = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(checked.status.success(), "{checked:?}");
    assert!(String::from_utf8_lossy(&checked.stdout).contains("checked 3 file(s)"));
    fs::write(
        temp.path().join("tests/helper.tua"),
        "local bad: number = 'text'\nreturn bad\n",
    )
    .unwrap();
    assert!(!tua()
        .arg("check")
        .current_dir(temp.path())
        .status()
        .unwrap()
        .success());
    assert!(tua()
        .arg("build")
        .current_dir(temp.path())
        .status()
        .unwrap()
        .success());
}

#[test]
fn unit_test_spec_exclusion_can_be_disabled_and_cleans_owned_output() {
    let temp = TempDir::new("spec-exclusion");
    fs::create_dir_all(temp.path().join("src")).unwrap();
    fs::write(temp.path().join("src/main.tua"), "print('main')\n").unwrap();
    fs::write(temp.path().join("src/demo_spec.tua"), "print('spec')\n").unwrap();
    fs::write(
        temp.path().join("tua.toml"),
        diagnostic_project_config("[test]\nexclude_specs=false\n"),
    )
    .unwrap();
    assert!(tua()
        .arg("build")
        .current_dir(temp.path())
        .status()
        .unwrap()
        .success());
    assert!(temp.path().join("build/demo_spec.lua").exists());
    fs::write(
        temp.path().join("tua.toml"),
        diagnostic_project_config("[test]\nexclude_specs=true\n"),
    )
    .unwrap();
    assert!(tua()
        .arg("build")
        .current_dir(temp.path())
        .status()
        .unwrap()
        .success());
    assert!(!temp.path().join("build/demo_spec.lua").exists());
    assert!(!temp.path().join("build/demo_spec.lua.map").exists());
}

#[test]
fn unit_test_discovery_is_static_and_reports_invalid_files() {
    let temp = TempDir::new("test-discovery");
    unit_test_project(&temp);
    fs::write(
        temp.path().join("src/spec/invalid_spec.tua"),
        "local broken =\n",
    )
    .unwrap();
    fs::write(
        temp.path().join("src/spec/static_spec.tua"),
        "error('must not execute')\ndescribe('suite', function() it('case', function() end) end)\n",
    )
    .unwrap();
    let result = tua()
        .args(["test", "--list", "--busted", "/no/backend"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    let json: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    let files = json["files"].as_array().unwrap();
    assert_eq!(files.len(), 3);
    assert!(files.iter().any(|file| file["error"].as_str().is_some()));
    assert!(files
        .iter()
        .any(|file| file["cases"][0]["full_name"] == "suite case"));
    let suite_file = files
        .iter()
        .find(|file| file["suites"][0]["full_name"] == "suite")
        .unwrap();
    assert_eq!(suite_file["suites"][0]["line"], 2);
    assert_eq!(suite_file["cases"][0]["suite"], "suite");
    assert!(!temp.path().join(".tua").exists());
}

#[test]
fn unit_test_json_report_keeps_stdout_and_maps_native_and_lua_locations() {
    if !Command::new("busted")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        return;
    }
    let temp = TempDir::new("test-report");
    unit_test_project(&temp);
    fs::rename(temp.path().join("src/spec"), temp.path().join("tests")).unwrap();
    fs::write(
        temp.path().join("tua.toml"),
        diagnostic_project_config("[test]\nsource='tests'\n"),
    )
    .unwrap();
    fs::write(
        temp.path().join("tests/plain_spec.lua"),
        "it('lua failure', function() assert(false, 'failure') end)\n",
    )
    .unwrap();
    fs::write(temp.path().join("tests/report_spec.tua"), "print('stdout noise')\nit('native failure', function() assert.equals(1, 2) end)\npending('later')\n").unwrap();
    let run = tua()
        .args(["test", "--report", "report.json"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(!run.status.success());
    let report: serde_json::Value =
        serde_json::from_slice(&fs::read(temp.path().join("report.json")).unwrap()).unwrap();
    assert_eq!(report["completed"], true, "{report}");
    assert_eq!(report["success"], false);
    assert!(report["output"].as_str().unwrap().contains("stdout noise"));
    let tests = report["tests"].as_array().unwrap();
    let native = tests
        .iter()
        .find(|case| case["name"] == "native failure")
        .unwrap();
    assert!(
        native["file"]
            .as_str()
            .unwrap()
            .ends_with("tests/report_spec.tua"),
        "{native}"
    );
    assert_eq!(native["line"], 2);
    let lua = tests
        .iter()
        .find(|case| case["name"] == "lua failure")
        .unwrap();
    assert!(
        lua["file"]
            .as_str()
            .unwrap()
            .ends_with("tests/plain_spec.lua"),
        "{lua}"
    );
    fs::write(temp.path().join("tests/report_spec.tua"), "invalid ???").unwrap();
    assert!(!tua()
        .args(["test", "--report", "report.json"])
        .current_dir(temp.path())
        .status()
        .unwrap()
        .success());
    let incomplete: serde_json::Value =
        serde_json::from_slice(&fs::read(temp.path().join("report.json")).unwrap()).unwrap();
    assert_eq!(incomplete["completed"], false);
    assert!(incomplete["tests"].as_array().unwrap().is_empty());
}

#[test]
fn unit_test_coverage_maps_native_lines_and_includes_unloaded_lua() {
    if !Command::new("lua")
        .args(["-e", "require('luacov.runner'); require('busted')"])
        .current_dir(std::env::temp_dir())
        .output()
        .is_ok_and(|o| o.status.success())
    {
        return;
    }
    let temp = TempDir::new("test-coverage");
    unit_test_project(&temp);
    fs::write(
        temp.path().join("src/unused.lua"),
        "-- comment\nlocal function unused()\n  return 42\nend\nreturn unused\n",
    )
    .unwrap();
    let result = tua()
        .args([
            "test",
            "--coverage",
            "coverage.json",
            "--report",
            "report.json",
        ])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let report: serde_json::Value =
        serde_json::from_slice(&fs::read(temp.path().join("coverage.json")).unwrap()).unwrap();
    assert_eq!(report["completed"], true, "{report}");
    let files = report["files"].as_array().unwrap();
    assert!(
        files
            .iter()
            .all(|file| !file["path"].as_str().unwrap().contains(".tua/test-")),
        "{report}"
    );
    let native = files
        .iter()
        .find(|file| file["path"].as_str().unwrap().ends_with("src/mathlib.tua"))
        .unwrap();
    assert!(
        native["lines"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["line"] == 2 && row["hits"].as_u64().unwrap() > 0),
        "{report}"
    );
    let unused = files
        .iter()
        .find(|file| file["path"].as_str().unwrap().ends_with("src/unused.lua"))
        .unwrap();
    assert_eq!(unused["covered"], 0);
    assert!(unused["total"].as_u64().unwrap() > 0);
    assert!(
        !unused["lines"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["line"] == 1),
        "{report}"
    );
    fs::write(temp.path().join("src/mathlib.tua"), "invalid ???").unwrap();
    let result = tua()
        .args(["test", "--coverage", "coverage.json"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(!result.status.success());
    let report: serde_json::Value =
        serde_json::from_slice(&fs::read(temp.path().join("coverage.json")).unwrap()).unwrap();
    assert_eq!(report["completed"], false);
    assert_eq!(report["files"], serde_json::json!([]));
}

#[test]
fn in_place_declarations_preserve_handwritten_lua() {
    let temp = TempDir::new("in-place-declaration-owner");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config("source = \"src\"\nout = \"src\"\n"),
    )
    .unwrap();
    fs::create_dir_all(temp.path().join("src")).unwrap();
    fs::write(
        temp.path().join("src/types.d.tua"),
        "export type Point = {x: number}\n",
    )
    .unwrap();
    fs::write(
        temp.path().join("src/types.d.lua"),
        "return { handwritten = true }\n",
    )
    .unwrap();
    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read_to_string(temp.path().join("src/types.d.lua")).unwrap(),
        "return { handwritten = true }\n"
    );
}

#[cfg(unix)]
#[test]
fn test_report_preserves_backend_startup_error() {
    use std::os::unix::fs::PermissionsExt;
    let temp = TempDir::new("test-report-backend-error");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config("source = \"src\"\n"),
    )
    .unwrap();
    fs::create_dir_all(temp.path().join("src")).unwrap();
    fs::write(
        temp.path().join("src/main_spec.tua"),
        "describe(\"suite\", function() end)\n",
    )
    .unwrap();
    let backend = temp.path().join("broken-busted");
    fs::write(
        &backend,
        "#!/bin/sh\necho 'missing Lua backend dependency' >&2\nexit 2\n",
    )
    .unwrap();
    fs::set_permissions(&backend, fs::Permissions::from_mode(0o755)).unwrap();
    let output = tua()
        .args(["test", "--busted"])
        .arg(&backend)
        .args(["--report", "results.json"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("missing Lua backend dependency"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn dev_output_root_change_prepares_new_location() {
    let _guard = watch_test_guard();
    let temp = TempDir::new("dev-output-root-change");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .unwrap();
    fs::create_dir_all(temp.path().join("src")).unwrap();
    fs::write(
        temp.path().join("src/main.tua"),
        "local value = 1\nprint(value)\n",
    )
    .unwrap();
    let mut child = tua()
        .args([
            "dev",
            "--no-launch",
            "--love",
            "missing-love-must-not-be-launched",
        ])
        .current_dir(temp.path())
        .env("TUA_INTERNAL_WATCH_POLL_MS", "20")
        .env("TUA_INTERNAL_WATCH_DEBOUNCE_MS", "40")
        .env("TUA_INTERNAL_WATCH_RECONCILE_MS", "100")
        .env("TUA_INTERNAL_WATCH_EXIT_AFTER_REBUILDS", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let capture = CapturedChildStdout::start(&mut child, "dev: ready ");
    capture
        .ready
        .recv_timeout(Duration::from_secs(10))
        .expect("dev did not prepare initial output");
    assert!(temp.path().join("build/tuahotreload.lua").is_file());
    assert!(fs::read_to_string(temp.path().join("build/main.lua"))
        .unwrap()
        .contains("require(\"tuahotreload\").install()"));
    let signal = temp.path().join("build/.tuahotreload");
    assert_eq!(fs::read_to_string(&signal).unwrap(), "1\n");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(
            &DEFAULT_CONFIG_TEXT.replace("out = \"build\"", "out = \"other-build\""),
        ),
    )
    .unwrap();
    let output = wait_for_child_output(child, Duration::from_secs(5));
    let stdout = String::from_utf8(capture.finish()).unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(stdout.matches("dev: ready ").count(), 2);
    assert!(temp.path().join("other-build/tuahotreload.lua").is_file());
    assert!(fs::read_to_string(temp.path().join("other-build/main.lua"))
        .unwrap()
        .contains("require(\"tuahotreload\").install()"));
    assert_eq!(fs::read_to_string(signal).unwrap(), "1\n");
    assert_eq!(
        fs::read_to_string(temp.path().join("other-build/.tuahotreload")).unwrap(),
        "2\n"
    );
}

#[test]
fn indexed_compound_lowering_evaluates_targets_once_in_lua_order() {
    let Some(lua) = working_lua_runtime() else {
        eprintln!("skipping indexed compound runtime oracle: no Lua interpreter available");
        return;
    };
    let temp = TempDir::new("indexed-compound-oracle");
    fs::create_dir_all(temp.path().join("src")).unwrap();
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .unwrap();
    let source = r#"
local log = ""
local value = 10
local object: any = setmetatable({}, {
  __index = function(_, key) assert(key == "age"); log = log .. "R"; return value end,
  __newindex = function(_, key, nextValue) assert(key == "age"); log = log .. "W"; value = nextValue end,
})
local function receiver(): any log = log .. "T"; return object end
local function key(): string log = log .. "K"; return "age" end
local function rhs(): number log = log .. "V"; object = {}; return 2 end
local __tua_compound_1 = 100
receiver()[key()] += rhs() + 1
assert(log == "TKRVW" and value == 13 and __tua_compound_1 == 100)
local rows = { { age = 8 }, { age = 100 } }
local calls = 0
local function nextIndex(): number calls += 1; return calls end
rows[nextIndex()].age /= 2
assert(calls == 1 and rows[1].age == 4 and rows[2].age == 100)
for i = 1, 2 do rows[i].age *= 2; rows[i].age -= 1; rows[i].age %= 4 end
assert(rows[1].age == 3 and rows[2].age == 3)
local function add(...: number) rows[1].age += ... end
add(5)
assert(rows[1].age == 8)
local nested = { age = 2 }
;(function() local counts = {0}; counts[1] += 1; assert(counts[1] == 1); return nested end)().age += 2
assert(nested.age == 4)
local function awaitNumber(): number
  local result = coroutine.yield("ready")
  assert(type(result) == "number")
  return result
end
local co = coroutine.create(function()
  rows[1].age += awaitNumber()
end)
local ok, message = coroutine.resume(co)
assert(ok and message == "ready" and rows[1].age == 8)
assert(coroutine.resume(co, 2))
assert(rows[1].age == 10)
print("indexed compound oracle passed")
"#;
    fs::write(temp.path().join("src/main.tua"), source).unwrap();
    let build = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new(lua)
        .arg("build/main.lua")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(String::from_utf8_lossy(&run.stdout).contains("indexed compound oracle passed"));
}

#[test]
fn bounded_queue_runtime_preserves_reentrant_drain_boundaries() {
    let Some(lua) = working_lua_runtime() else {
        return;
    };
    let temp = TempDir::new("bounded-queue");
    fs::create_dir_all(temp.path().join("src")).unwrap();
    fs::write(
        temp.path().join("tua.toml"),
        diagnostic_project_config("source = \"src\"\nout = \"build\"\n"),
    )
    .unwrap();
    fs::write(temp.path().join("src/main.tua"), "local Queue = require(\"tuaboundedqueue\")\nlocal initial: { number } = {}\nlocal queue = Queue.new(3, initial)\nassert(queue.push(5))\nassert(queue.pop() == 5)\n").unwrap();
    let build = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    assert!(temp.path().join("build/tuaboundedqueue.lua").exists());
    fs::write(
        temp.path().join("build/oracle.lua"),
        include_str!("fixtures/bounded_queue_runtime.lua"),
    )
    .unwrap();
    let typed = Command::new(&lua)
        .arg("main.lua")
        .current_dir(temp.path().join("build"))
        .output()
        .unwrap();
    assert!(
        typed.status.success(),
        "{}",
        String::from_utf8_lossy(&typed.stderr)
    );
    let output = Command::new(&lua)
        .arg("oracle.lua")
        .current_dir(temp.path().join("build"))
        .output()
        .expect("failed to run emitted bounded queue runtime fixture");
    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn shove_is_packaged_on_reference_and_removed_after_last_use() {
    let temp = TempDir::new("shove-opt-in");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .unwrap();
    fs::create_dir_all(temp.path().join("src")).unwrap();
    let main = temp.path().join("src/main.tua");
    for (source, expected) in [
        ("return Shove.getViewportWidth()\n", true),
        ("local Shove = { width = 12 }\nreturn Shove.width\n", false),
        ("return require('shove')\n", true),
        ("return 1\n", false),
    ] {
        fs::write(&main, source).unwrap();
        let build = tua()
            .arg("build")
            .current_dir(temp.path())
            .output()
            .unwrap();
        assert!(build.status.success(), "{build:?}");
        for file in ["shove.lua", "shove-profiler.lua", "shove.LICENSE"] {
            assert_eq!(
                temp.path().join("build").join(file).is_file(),
                expected,
                "{source}: {file}"
            );
        }
    }
}

#[test]
fn bounded_queue_is_opt_in_and_preserves_project_replacements() {
    let temp = TempDir::new("queue-opt-in");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .unwrap();
    fs::create_dir_all(temp.path().join("src")).unwrap();
    fs::write(temp.path().join("src/main.tua"), "return 1\n").unwrap();
    let unused = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(unused.status.success(), "{unused:?}");
    assert!(!temp.path().join("build/tuaboundedqueue.lua").exists());
    let custom = "return { custom = true }\n";
    fs::write(
        temp.path().join("src/main.tua"),
        "return require(\"tuaboundedqueue\")\n",
    )
    .unwrap();
    fs::write(temp.path().join("src/tuaboundedqueue.lua"), custom).unwrap();
    let replaced = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(replaced.status.success(), "{replaced:?}");
    assert_eq!(
        fs::read_to_string(temp.path().join("build/tuaboundedqueue.lua")).unwrap(),
        custom
    );
}

#[test]
fn readonly_contracts_erase_without_copying_or_freezing_aliases() {
    let Some(lua) = working_lua_runtime() else {
        return;
    };
    let temp = TempDir::new("readonly-erasure");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .unwrap();
    fs::create_dir_all(temp.path().join("src")).unwrap();
    fs::write(
        temp.path().join("src/main.tua"),
        r#"
type Item = { value: number }
local item: Item = { value = 1 }
local view: Readonly<Item> = item
item.value = 2
assert(view.value == 2)
assert(rawequal(item, view))
local rows: Readonly<{ Item }> = { item }
for _, row in ipairs(rows) do assert(row.value == 2) end
print("readonly erasure passed")
"#,
    )
    .unwrap();
    let built = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(built.status.success(), "{built:?}");
    let emitted = fs::read_to_string(temp.path().join("build/main.lua")).unwrap();
    assert!(!emitted.contains("Readonly"), "{emitted}");
    let result = Command::new(lua)
        .arg("build/main.lua")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert!(String::from_utf8_lossy(&result.stdout).contains("readonly erasure passed"));
}

#[test]
fn structured_version_identifies_the_actual_executable_without_a_project() {
    use sha2::{Digest, Sha256};
    let output = tua().args(["--version", "--json"]).output().unwrap();
    assert!(output.status.success());
    let info: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(info["schemaVersion"], 1);
    assert_eq!(info["version"], env!("CARGO_PKG_VERSION"));
    assert!(info["target"]
        .as_str()
        .is_some_and(|target| !target.is_empty()));
    let hash = format!(
        "{:x}",
        Sha256::digest(fs::read(support::tua_binary()).unwrap())
    );
    assert_eq!(info["executableSha256"], hash);
    let ordinary = tua().arg("--version").output().unwrap();
    assert_eq!(
        String::from_utf8(ordinary.stdout).unwrap(),
        format!("tua {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn busted_assertions_accept_imported_records_and_reject_nil_at_runtime() {
    if !Command::new("busted")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        eprintln!("skipping real Busted assertion test: backend unavailable");
        return;
    }
    let temp = TempDir::new("test-assertion-record");
    fs::create_dir_all(temp.path().join("src")).unwrap();
    fs::create_dir_all(temp.path().join("tests")).unwrap();
    fs::write(
        temp.path().join("tua.toml"),
        diagnostic_project_config(
            "source = \"src\"\nout = \"build\"\n[test]\nsource = \"tests\"\n",
        ),
    )
    .unwrap();
    fs::write(temp.path().join("src/records.tua"), "export type Record = { value: number }\nlocal function capture(present: boolean): Record | nil\n if present then return { value = 7 } end\n return nil\nend\nlocal function consume(record: Record): number return record.value end\nreturn { capture = capture, consume = consume }\n").unwrap();
    let source = "local api = require(\"records\")\ndescribe(\"records\", function()\n it(\"narrows\", function()\n  local first, second = api.capture(true), api.capture(true)\n  assert(first and second)\n  assert.are.equal(14, api.consume(first) + api.consume(second))\n end)\nend)\n";
    let spec = temp.path().join("tests/records_spec.tua");
    fs::write(&spec, source).unwrap();
    let output = tua().arg("test").current_dir(temp.path()).output().unwrap();
    assert!(output.status.success(), "{output:?}");
    fs::write(
        &spec,
        source.replace("api.capture(true)", "api.capture(false)"),
    )
    .unwrap();
    let output = tua().arg("test").current_dir(temp.path()).output().unwrap();
    assert!(!output.status.success());
    assert!(
        !String::from_utf8_lossy(&output.stderr).contains("TL1003"),
        "{output:?}"
    );
}

#[test]
fn fmt_explicit_paths_use_project_settings_and_leave_unselected_files_untouched() {
    let temp = TempDir::new("fmt-explicit");
    fs::write(
        temp.path().join(CONFIG_FILE),
        "source = \"src\"\n[format]\nindent_width = 4\n",
    )
    .unwrap();
    fs::create_dir_all(temp.path().join("scripts")).unwrap();
    fs::create_dir_all(temp.path().join("src")).unwrap();
    let original = "if ready then\nprint(1)\nend\n";
    fs::write(temp.path().join("scripts/probe.lua"), original).unwrap();
    fs::write(temp.path().join("src/other.tua"), "local x=1\n").unwrap();
    let checked = tua()
        .args(["fmt", "--check", "scripts/probe.lua"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(!checked.status.success());
    assert_eq!(
        fs::read_to_string(temp.path().join("scripts/probe.lua")).unwrap(),
        original
    );
    let formatted = tua()
        .args(["fmt", "scripts/probe.lua", "scripts/probe.lua"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(formatted.status.success(), "{formatted:?}");
    assert!(String::from_utf8_lossy(&formatted.stdout).contains("formatted 1 file"));
    assert_eq!(
        fs::read_to_string(temp.path().join("scripts/probe.lua")).unwrap(),
        "if ready then\n    print(1)\nend\n"
    );
    assert_eq!(
        fs::read_to_string(temp.path().join("src/other.tua")).unwrap(),
        "local x=1\n"
    );
}

#[test]
fn fmt_standalone_luau_uses_its_explicit_suffix_and_respects_project_boundaries() {
    let temp = TempDir::new("fmt-standalone-luau");
    let loose = temp.path().join("loose.luau");
    let source = "local score:number=if true then 1 else 0\n";
    let formatted = "local score: number = if true then 1 else 0\n";
    fs::write(&loose, source).unwrap();
    let stdin = fmt_stdin(
        &temp,
        &["fmt", "--stdin-filepath", "loose.luau"],
        source.as_bytes(),
    );
    assert!(stdin.status.success(), "{stdin:?}");
    assert_eq!(stdin.stdout, formatted.as_bytes());
    assert_eq!(fs::read_to_string(&loose).unwrap(), source);
    let output = tua()
        .args(["fmt", "loose.luau"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(fs::read_to_string(&loose).unwrap(), formatted);

    let configured = temp.path().join("configured");
    fs::create_dir(&configured).unwrap();
    fs::write(configured.join(CONFIG_FILE), "source = \".\"\n").unwrap();
    fs::write(configured.join("loose.luau"), source).unwrap();
    let output = tua()
        .args(["fmt", "configured/loose.luau"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(!output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("configured project root"));
    let output = tua()
        .args(["fmt", "loose.luau"])
        .current_dir(&configured)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        fs::read_to_string(configured.join("loose.luau")).unwrap(),
        formatted
    );
}

fn fmt_stdin(temp: &TempDir, args: &[&str], source: &[u8]) -> Output {
    use std::io::Write;
    let mut child = tua()
        .args(args)
        .current_dir(temp.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(source).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn fmt_stdin_emits_exact_source_without_touching_disk() {
    let temp = TempDir::new("fmt-stdin");
    fs::write(
        temp.path().join(CONFIG_FILE),
        "[format]\nfinal_newline = false\n",
    )
    .unwrap();
    fs::write(temp.path().join("probe.lua"), "unchanged").unwrap();
    let output = fmt_stdin(
        &temp,
        &["fmt", "--stdin-filepath", "probe.lua"],
        b"local value=1\n",
    );
    assert!(output.status.success(), "{output:?}");
    assert_eq!(output.stdout, b"local value = 1");
    assert!(output.stderr.is_empty());
    assert_eq!(
        fs::read_to_string(temp.path().join("probe.lua")).unwrap(),
        "unchanged"
    );
    let check = fmt_stdin(
        &temp,
        &["fmt", "--check", "--stdin-filepath", "missing.lua"],
        b"local value = 1",
    );
    assert!(check.status.success() && check.stdout.is_empty());
    assert!(!temp.path().join("missing.lua").exists());
    let changed = fmt_stdin(
        &temp,
        &["fmt", "--check", "--stdin-filepath", "missing.lua"],
        b"local value=1",
    );
    assert!(!changed.status.success() && changed.stdout.is_empty());
    let invalid = fmt_stdin(
        &temp,
        &["fmt", "--stdin-filepath", "missing.lua"],
        b"local =",
    );
    assert!(!invalid.status.success() && invalid.stdout.is_empty());
}

#[test]
fn fmt_explicit_paths_reject_traversal_missing_and_non_source_files() {
    let temp = TempDir::new("fmt-rejected-paths");
    fs::write(temp.path().join("data.txt"), "keep").unwrap();
    for path in ["../escape.lua", "missing.lua", "data.txt", "."] {
        let output = tua()
            .args(["fmt", path])
            .current_dir(temp.path())
            .output()
            .unwrap();
        assert!(!output.status.success(), "accepted {path}");
    }
    assert_eq!(
        fs::read_to_string(temp.path().join("data.txt")).unwrap(),
        "keep"
    );
}

#[cfg(unix)]
#[test]
fn fmt_explicit_and_stdin_paths_reject_symlinks() {
    let temp = TempDir::new("fmt-explicit-symlink");
    let outside = TempDir::new("fmt-outside");
    let target = outside.path().join("probe.lua");
    fs::write(&target, "local value=1\n").unwrap();
    std::os::unix::fs::symlink(&target, temp.path().join("link.lua")).unwrap();
    let output = tua()
        .args(["fmt", "link.lua"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(!output.status.success());
    // Stdin checks the named path before consuming input; send an empty input.
    let output = fmt_stdin(&temp, &["fmt", "--stdin-filepath", "link.lua"], b"");
    assert!(!output.status.success());
    assert_eq!(fs::read_to_string(&target).unwrap(), "local value=1\n");
}

#[test]
fn nullable_ecs_wrappers_build_and_run_across_modules() {
    let temp = TempDir::new("nullable-ecs-wrappers");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .unwrap();
    fs::create_dir_all(temp.path().join("src")).unwrap();
    fs::write(
        temp.path().join("src/components.tua"),
        r#"local Position = ECS.component("Position", { x = "number" })
return { Position = Position }
"#,
    )
    .unwrap();
    fs::write(
        temp.path().join("src/access.tua"),
        r#"local C = require("components")
local world = ECS.world()
local read = world:reader(C.Position)
local function lookup(id: number)
  local value = read(id)
  return if value and value.x < 0 then nil else value
end
local function direct(id: number)
  local value = world:get(id, C.Position)
  return if value and value.x < 0 then nil else value
end
return { world = world, lookup = lookup, direct = direct }
"#,
    )
    .unwrap();
    fs::write(
        temp.path().join("src/main.tua"),
        r#"local C = require("components")
local access = require("access")
local world = access.world
local id = world:create()
assert(access.lookup(id) == nil)
world:add(id, C.Position, { x = 12 })
local value = access.lookup(id)
assert(value)
assert(value.x == 12)
world:add(id, C.Position, { x = -1 })
assert(access.lookup(id) == nil)
assert(access.direct(id) == nil)
world:remove(id, C.Position)
assert(access.lookup(id) == nil)
world:clear()
local fresh = world:create()
world:add(fresh, C.Position, { x = 42 })
local current = access.direct(fresh)
assert(current)
assert(current.x == 42)
world:destroy(fresh)
assert(access.lookup(fresh) == nil)
"#,
    )
    .unwrap();
    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    if Command::new("lua")
        .arg("-v")
        .output()
        .is_ok_and(|out| out.status.success())
    {
        let result = Command::new("lua")
            .arg("main.lua")
            .current_dir(temp.path().join("build"))
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
    }
}

#[test]
fn negative_else_guards_execute_emitted_lua() {
    let temp = TempDir::new("negative-else-runtime");
    fs::create_dir_all(temp.path().join("src")).unwrap();
    fs::write(
        temp.path().join("tua.toml"),
        diagnostic_project_config(
            "source = 'src'\nout = 'build'\nmain = 'main.tua'\ntarget = 'lua51'\n",
        ),
    )
    .unwrap();
    fs::write(
        temp.path().join("src/main.tua"),
        r#"type Point = { x: number }
local function sum(a: Point | nil, b: Point | nil): number
  if not a or not b then return 0 else return a.x + b.x end
end
assert(sum({ x = 2 }, { x = 3 }) == 5)
assert(sum(nil, { x = 3 }) == 0)
assert(sum({ x = 2 }, nil) == 0)
"#,
    )
    .unwrap();
    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    if Command::new("lua")
        .arg("-v")
        .output()
        .is_ok_and(|out| out.status.success())
    {
        let output = Command::new("lua")
            .arg("main.lua")
            .current_dir(temp.path().join("build"))
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    }
}

#[test]
fn historical_save_schemas_validate_emitted_runtime() {
    let temp = TempDir::new("historical-save-runtime");
    fs::create_dir_all(temp.path().join("src")).unwrap();
    fs::write(
        temp.path().join("tua.toml"),
        diagnostic_project_config(
            "source = 'src'\nout = 'build'\nmain = 'main.tua'\ntarget = 'lua51'\n",
        ),
    )
    .unwrap();
    fs::write(
        temp.path().join("src/main.tua"),
        "local _schema = Save.record({ score = Save.number(0) })\ndofile('oracle.lua')\n",
    )
    .unwrap();
    fs::write(
        temp.path().join("src/oracle.lua"),
        include_str!("../../../vendor/tests/save_migrations_test.lua"),
    )
    .unwrap();
    let output = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(temp.path().join("build/tuasave.lua").is_file());
    if Command::new("lua")
        .arg("-v")
        .output()
        .is_ok_and(|out| out.status.success())
    {
        let output = Command::new("lua")
            .arg("main.lua")
            .current_dir(temp.path().join("build"))
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    }
}

#[test]
fn dialogue_is_opt_in_and_preserves_project_replacements() {
    let temp = TempDir::new("dialogue-opt-in");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .unwrap();
    fs::create_dir_all(temp.path().join("src")).unwrap();
    fs::write(temp.path().join("src/main.tua"), "return 1\n").unwrap();
    let unused = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(unused.status.success(), "{unused:?}");
    assert!(!temp.path().join("build/tuadialogue.lua").exists());
    let custom = "return { custom = true }\n";
    fs::write(
        temp.path().join("src/main.tua"),
        "return require(\"tuadialogue\")\n",
    )
    .unwrap();
    fs::write(temp.path().join("src/tuadialogue.lua"), custom).unwrap();
    let replaced = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(replaced.status.success(), "{replaced:?}");
    assert_eq!(
        fs::read_to_string(temp.path().join("build/tuadialogue.lua")).unwrap(),
        custom
    );
}

#[test]
fn dialogue_contract_checks_types_and_emits_executable_runtime() {
    let temp = TempDir::new("dialogue-contract");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .unwrap();
    fs::create_dir_all(temp.path().join("src")).unwrap();
    let source = r#"package.path = "./?.lua"
local Dialogue = require("tuadialogue")
local player = Dialogue.new({ entry = "hello", nodes = {
  hello = { kind = "line", text = "Hello", next = "done" },
  done = { kind = "end" },
} })
player:start()
local snapshot = player:snapshot()
assert(snapshot.state == "awaiting_advance")
local node = snapshot.node
if node then
  local text: string = node.text
  assert(text == "Hello")
end
assert(player:advance())
assert(player:snapshot().state == "completed")
player:dispose()
dofile("oracle.lua")
"#;
    fs::write(temp.path().join("src/main.tua"), source).unwrap();
    fs::write(
        temp.path().join("src/oracle.lua"),
        include_str!("../../../vendor/tests/dialogue_test.lua"),
    )
    .unwrap();
    let result = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert!(temp.path().join("build/tuadialogue.lua").exists());
    assert!(temp.path().join("build/tuadialogue/reveal.lua").exists());
    assert!(!temp.path().join("build/tuadialogue_reveal.lua").exists());
    if let Some(lua) = working_lua_runtime() {
        let result = Command::new(lua)
            .arg("main.lua")
            .current_dir(temp.path().join("build"))
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
    }
    for (invalid, native_error) in [
        (
            source.replace("player:start()", "player:start(42)"),
            "Type 'number' could not be converted into 'string?'",
        ),
        (
            source.replace("local text: string", "local text: number"),
            "Type 'string' could not be converted into 'number'",
        ),
        (
            source.replace("kind = \"end\"", "kind = \"unknown\""),
            "error TL5012: Unknown Dialogue node kind 'unknown'",
        ),
    ] {
        fs::write(temp.path().join("src/main.tua"), invalid).unwrap();
        let result = tua()
            .arg("check")
            .current_dir(temp.path())
            .output()
            .unwrap();
        assert!(
            !result.status.success(),
            "accepted invalid contract: {result:?}"
        );
        let diagnostics = String::from_utf8(result.stderr).unwrap();
        assert!(diagnostics.contains(native_error), "{diagnostics}");
    }
}

#[test]
fn check_validates_unannotated_dialogue_node_members() {
    let temp = TempDir::new("check-dialogue-node-members");
    let root = temp.path();
    let src = root.join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(
        root.join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .unwrap();
    let main = src.join("main.luau");
    for (node, expected) in [
        (r#"{ kind = "end" }"#, None),
        (
            r#"{ kind = "line", text = "Welcome", next = "finish" }"#,
            None,
        ),
        (
            r#"{ kind = "unknown" }"#,
            Some("Unknown Dialogue node kind 'unknown'"),
        ),
        (
            r#"{ kind = "line", next = "finish" }"#,
            Some("needs field 'text'"),
        ),
        (
            r#"{ kind = "line", text = 42, next = "finish" }"#,
            Some("Type 'number' could not be converted into 'string'"),
        ),
    ] {
        let document = format!(r#"{{ entry = "finish", nodes = {{ finish = {node} }} }}"#);
        for source in [
            format!("return Dialogue.new({document})\n"),
            format!("local document = {document}\nreturn Dialogue.new(document)\n"),
            format!(
                "local document = {document}\nprint(document.entry)\nreturn Dialogue.new(document), Dialogue.new(document)\n"
            ),
            format!(
                "local document = {document}\ndo\n    local Dialogue = {{ new = function(_document, options) return options end }}\n    Dialogue.new(document, {{}})\nend\nreturn Dialogue.new(document)\n"
            ),
        ] {
            fs::write(&main, source).unwrap();
            let output = tua().arg("check").current_dir(root).output().unwrap();
            match expected {
                Some(error) => {
                    assert!(!output.status.success(), "{output:?}");
                    let diagnostics = String::from_utf8(output.stderr).unwrap();
                    assert!(
                        diagnostics.contains("main.luau:1:"),
                        "{diagnostics}"
                    );
                    assert!(diagnostics.contains(error), "{diagnostics}");
                }
                None => assert!(output.status.success(), "{output:?}"),
            }
        }
    }
    fs::write(
        &main,
        r#"local document = { entry = "finish", nodes = { finish = { kind = "end" } } }
document.nodes.finish.kind = "unknown"
return Dialogue.new(document)
"#,
    )
    .unwrap();
    let output = tua().arg("check").current_dir(root).output().unwrap();
    assert!(!output.status.success(), "{output:?}");
}

#[test]
fn dialogue_and_queue_builtins_are_typed_opt_in_and_shadowable() {
    let temp = TempDir::new("dialogue-queue-builtins");
    fs::write(
        temp.path().join(CONFIG_FILE),
        diagnostic_project_config(DEFAULT_CONFIG_TEXT),
    )
    .unwrap();
    fs::create_dir_all(temp.path().join("src")).unwrap();
    let source = r#"local initial: number[] = {}
local pending = BoundedQueue.new(2, initial)
assert(pending.push(7))
assert(pending.pop() == 7)
local player = Dialogue.new({ entry = "done", nodes = { done = { kind = "end" } } })
player:start()
assert(player:snapshot().state == "completed")
"#;
    let source = source.replace("number[]", "{ number }");
    let main = temp.path().join("src/main.tua");
    fs::write(&main, &source).unwrap();
    let result = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    let emitted = fs::read_to_string(temp.path().join("build/main.lua")).unwrap();
    for runtime in ["tuadialogue", "tuaboundedqueue"] {
        assert!(
            emitted.contains(&format!("require(\"{runtime}\")")),
            "{emitted}"
        );
        assert!(temp.path().join(format!("build/{runtime}.lua")).exists());
    }
    if let Some(lua) = working_lua_runtime() {
        let result = Command::new(lua)
            .arg("main.lua")
            .current_dir(temp.path().join("build"))
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
    }
    fs::write(
        &main,
        source.replace("pending.push(7)", "pending.push(\"wrong\")"),
    )
    .unwrap();
    assert!(!tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .unwrap()
        .status
        .success());
    fs::write(&main, "local Dialogue = { value = 1 }\nlocal BoundedQueue = { value = 2 }\nreturn Dialogue.value + BoundedQueue.value\n").unwrap();
    let result = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    let emitted = fs::read_to_string(temp.path().join("build/main.lua")).unwrap();
    assert!(!emitted.contains("require("), "{emitted}");
    assert!(!temp.path().join("build/tuadialogue.lua").exists());
    assert!(!temp.path().join("build/tuaboundedqueue.lua").exists());
    fs::write(
        temp.path().join("src/tuadialogue.lua"),
        "return { new = function(document) return document end }\n",
    )
    .unwrap();
    fs::write(
        &main,
        "return Dialogue.new({ entry = 'done', nodes = { done = { kind = 'end' } } })\n",
    )
    .unwrap();
    let result = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert!(
        fs::read_to_string(temp.path().join("build/tuadialogue.lua"))
            .unwrap()
            .contains("return document")
    );
}

#[test]
fn fmt_dialogue_supports_project_explicit_stdin_and_parse_failure() {
    let temp = TempDir::new("fmt-dialogue");
    fs::write(temp.path().join(CONFIG_FILE), "source = 'src'\n").unwrap();
    fs::create_dir_all(temp.path().join("src")).unwrap();
    let path = temp.path().join("src/scene.tdialogue");
    let source = "  @dialogue 1\n  [start]\n  // @id hello\n  :  é🦆  Hello (end)\n";
    let expected = "@dialogue 1\n[start]\n// @id hello\n:  é🦆  Hello (end)\n";
    fs::write(&path, source).unwrap();
    let check = tua()
        .args(["fmt", "--check"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(!check.status.success());
    assert_eq!(fs::read_to_string(&path).unwrap(), source);
    let write = tua().arg("fmt").current_dir(temp.path()).output().unwrap();
    assert!(write.status.success(), "{write:?}");
    assert_eq!(fs::read_to_string(&path).unwrap(), expected);
    let check = tua()
        .args(["fmt", "--check", "src/scene.tdialogue"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(check.status.success(), "{check:?}");
    let stdin = fmt_stdin(
        &temp,
        &["fmt", "--stdin-filepath", "buffer.tdialogue"],
        source.as_bytes(),
    );
    assert!(stdin.status.success(), "{stdin:?}");
    assert_eq!(stdin.stdout, expected.as_bytes());
    assert!(!temp.path().join("buffer.tdialogue").exists());
    let invalid = "@dialogue 1\n[start]\n// @id unfinished\n";
    fs::write(&path, invalid).unwrap();
    let output = tua().arg("fmt").current_dir(temp.path()).output().unwrap();
    assert!(!output.status.success());
    assert_eq!(fs::read_to_string(&path).unwrap(), invalid);
}

#[test]
fn dialogue_entry_warnings_agree_with_check_and_preserve_emission() {
    let temp = TempDir::new("dialogue-reachability");
    fs::write(temp.path().join(CONFIG_FILE), "source = 'src'\n").unwrap();
    fs::create_dir_all(temp.path().join("src")).unwrap();
    let path = temp.path().join("src/scene.tdialogue");
    let source = "@dialogue 1\n[start]\n// @id hello\n: Hello (end)\n[external]\n// @id external.text\n: External (end)\n";
    fs::write(&path, source).unwrap();
    let check = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(check.status.success(), "{check:?}");
    let output = format!(
        "{}{}",
        String::from_utf8_lossy(&check.stdout),
        String::from_utf8_lossy(&check.stderr)
    );
    assert!(output.contains("unreachable"), "{output}");
    fs::write(
        &path,
        source.replace("@dialogue 1", "@dialogue 1\n@entry external"),
    )
    .unwrap();
    let check = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(check.status.success(), "{check:?}");
    assert!(!String::from_utf8_lossy(&check.stdout).contains("unreachable"));
    assert!(!String::from_utf8_lossy(&check.stderr).contains("unreachable"));
    let build = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(build.status.success(), "{build:?}");
    let emitted = fs::read_to_string(temp.path().join("build/scene.lua")).unwrap();
    assert!(emitted.contains("entry = \"start\""));
    assert!(emitted.contains("External"));
    assert!(!emitted.contains("external_entries"));
}

#[test]
fn fmt_luajit_files_and_stdin_keep_runtime_values_and_dialect_boundaries() {
    let temp = TempDir::new("fmt-luajit");
    fs::write(temp.path().join(CONFIG_FILE), "source = \"src\"\n").unwrap();
    fs::create_dir_all(temp.path().join("src")).unwrap();
    let typed_project = TempDir::new("fmt-luajit-typed-boundary");
    fs::write(
        typed_project.path().join(CONFIG_FILE),
        "language = \"luau\"\n",
    )
    .unwrap();
    let lua = support::lua_executable().filter(|candidate| {
        Command::new(candidate)
            .args(["-e", "assert(jit)"])
            .output()
            .is_ok_and(|output| output.status.success())
    });
    if std::env::var_os("TUA_LUAJIT_BIN").is_some_and(|value| !value.is_empty()) {
        assert!(lua.is_some(), "the pinned interpreter must be LuaJIT");
    }
    if lua.is_none() {
        eprintln!("SKIP formatter runtime comparison: LuaJIT interpreter unavailable");
    }
    for source in [
        "local value=9007199254740993LL\nprint(tostring(value))\n",
        "local value=0xffffffffffffffffULL\nprint(tostring(value))\n",
        "local value=1i\nprint(tostring(value))\n",
        "local value=0x1.fp3\nprint(value)\n",
        "local value=0\ngoto done\nvalue=1\n::done::\nprint(value)\n",
    ] {
        let file = temp.path().join("src/legacy.lua");
        fs::write(&file, source).unwrap();
        let before = lua
            .as_ref()
            .map(|lua| Command::new(lua).arg(&file).output().unwrap());
        let stdin = fmt_stdin(
            &temp,
            &["fmt", "--stdin-filepath", "src/legacy.lua"],
            source.as_bytes(),
        );
        assert!(stdin.status.success(), "{stdin:?}");
        let written = tua()
            .args(["fmt", "src/legacy.lua"])
            .current_dir(temp.path())
            .output()
            .unwrap();
        assert!(written.status.success(), "{written:?}");
        assert_eq!(fs::read(&file).unwrap(), stdin.stdout);
        let checked = tua()
            .args(["fmt", "--check", "src/legacy.lua"])
            .current_dir(temp.path())
            .output()
            .unwrap();
        assert!(checked.status.success(), "{checked:?}");
        let typed = fmt_stdin(
            &typed_project,
            &["fmt", "--stdin-filepath", "src/legacy.tua"],
            source.as_bytes(),
        );
        assert!(
            !typed.status.success(),
            "accepted LuaJIT-only syntax: {typed:?}"
        );
        assert!(!String::from_utf8_lossy(&typed.stderr).contains("explicit Luau adoption"));
        if let (Some(lua), Some(before)) = (&lua, before) {
            let after = Command::new(lua).arg(&file).output().unwrap();
            assert!(before.status.success(), "{before:?}");
            assert!(after.status.success(), "{after:?}");
            assert_eq!(before.stdout, after.stdout);
        }
    }
}

#[test]
fn fmt_rejects_formerly_typed_lua_without_rewriting_it() {
    let temp = TempDir::new("fmt-typed-lua");
    fs::write(
        temp.path().join(CONFIG_FILE),
        "source = \"src\"\nextension = \"lua\"\n",
    )
    .unwrap();
    fs::create_dir_all(temp.path().join("src")).unwrap();
    let source = "local value: number=1\n";
    fs::write(temp.path().join("src/main.lua"), source).unwrap();
    let stdin = fmt_stdin(
        &temp,
        &["fmt", "--stdin-filepath", "src/main.lua"],
        source.as_bytes(),
    );
    assert!(!stdin.status.success(), "{stdin:?}");
    assert!(stdin.stdout.is_empty());
    assert!(String::from_utf8_lossy(&stdin.stderr).contains("Luau typed extensions"));
    let written = tua().arg("fmt").current_dir(temp.path()).output().unwrap();
    assert!(!written.status.success(), "{written:?}");
    assert!(String::from_utf8_lossy(&written.stderr).contains("Luau typed extensions"));
    assert_eq!(
        fs::read_to_string(temp.path().join("src/main.lua")).unwrap(),
        source
    );
}

#[test]
fn painted_level_edits_are_local_and_failed_edits_preserve_output() {
    let dir = TempDir::new("painted-level-edits");
    let root = dir.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::create_dir_all(root.join("maps")).unwrap();
    fs::write(root.join(CONFIG_FILE), diagnostic_project_config("source='src'\nout='build'\nmain='main.tua'\n[[asset_pipelines]]\nname='lane'\nbuiltin='level'\ninputs=['maps/*']\noutput='src/generated/lane'\n")).unwrap();
    fs::write(
        root.join("src/main.tua"),
        "local lane = require('generated.lane.level')\nassert(lane:corner(2, 1).y == 9)\n",
    )
    .unwrap();
    fs::write(
        root.join("maps/lane.json"),
        r##"{
        "version":1, "width":2, "height":1, "origin":{"x":-1,"z":2}, "unitsPerCell":2, "seed":73,
        "props":{"source":"props.png","palette":{"#156B37":{"prefab":"oak"}}},
        "cover":{"source":"cover.png","palette":{"#F5BB42":{"prefab":"wheat","count":3}}},
        "heightMap":{"source":"height.pgm","min":-1,"max":9}
    }"##,
    )
    .unwrap();
    fs::write(root.join("maps/height.pgm"), b"P5\n3 2\n10\n\0\0\0\0\0\x0a").unwrap();
    let draw = |name: &str, cells: [[u8; 4]; 2]| {
        let file = fs::File::create(root.join("maps").join(name)).unwrap();
        let mut encoder = png::Encoder::new(file, 2, 1);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&cells.concat())
            .unwrap();
    };
    let build = || tua().arg("build").current_dir(root).output().unwrap();
    let good = || {
        let result = build();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        fs::read_to_string(root.join("src/generated/lane/level.tua")).unwrap()
    };
    let empty = [99, 0, 0, 0];
    let wheat = [245, 187, 66, 255];
    let oak = [21, 107, 55, 255];
    draw("props.png", [empty, empty]);
    draw("cover.png", [wheat, wheat]);
    let before = good();
    assert_eq!(before.matches("id = \"cover:").count(), 6);
    draw("props.png", [oak, empty]);
    draw("cover.png", [empty, wheat]);
    let after = good();
    assert!(after.contains("id = \"props:0:0\", x = 0, z = 3"));
    assert_eq!(after.matches("id = \"cover:").count(), 3);
    for row in before.lines().filter(|s| s.contains("id = \"cover:1:0:")) {
        assert!(after.contains(row));
    }
    let legend = fs::read_to_string(root.join("src/generated/lane/palette.txt")).unwrap();
    assert!(legend.contains("cover #F5BB42 wheat x3"));
    let report_path = root.join("src/generated/lane/level-info.txt");
    let report = fs::read_to_string(&report_path).unwrap();
    assert!(report.contains("Placements: 4\n  oak: 1\n  wheat: 3"));
    let emitted_path = root.join("build/generated/lane/level.lua");
    let emitted = fs::read(&emitted_path).unwrap();
    if let Some(lua) = working_lua_runtime() {
        assert!(Command::new(lua)
            .arg("main.lua")
            .current_dir(root.join("build"))
            .status()
            .unwrap()
            .success());
    }
    for invalid in [[21, 107, 55, 128], [21, 107, 56, 255]] {
        draw("props.png", [empty, invalid]);
        let result = build();
        assert!(!result.status.success());
        let error = String::from_utf8_lossy(&result.stderr);
        assert!(
            error.contains("props.png: pixel (1, 0)")
                && error.contains(&format!(
                    "RGBA ({}, {}, {}, {})",
                    invalid[0], invalid[1], invalid[2], invalid[3]
                )),
            "{error}"
        );
        assert_eq!(
            after,
            fs::read_to_string(root.join("src/generated/lane/level.tua")).unwrap()
        );
        assert_eq!(report, fs::read_to_string(&report_path).unwrap());
        assert_eq!(
            legend,
            fs::read_to_string(root.join("src/generated/lane/palette.txt")).unwrap()
        );
        assert_eq!(emitted, fs::read(&emitted_path).unwrap());
    }
}

// A PNG height map gives the grid its size, and the game decodes it at load
// from beside the generated module, with the ground's colors and paint. The
// preview draws the same ground from above.
#[test]
fn a_png_height_map_ships_beside_the_level_module() {
    let dir = TempDir::new("png-height-level");
    let root = dir.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::create_dir_all(root.join("maps")).unwrap();
    fs::write(root.join(CONFIG_FILE), diagnostic_project_config("source='src'\nout='build'\nmain='main.tua'\n[[asset_pipelines]]\nname='isle'\nbuiltin='level'\ninputs=['maps/*']\noutput='src/generated/isle'\n")).unwrap();
    fs::write(
        root.join("src/main.tua"),
        "local isle = require('generated.isle.level')\nlocal map = isle.heightMap\nassert(map.image == 'generated/isle/height.png', map.image)\nassert(map.low == -2 and map.high == 6)\nassert(isle.width == 4 and isle.height == 2)\nassert(isle.origin.x == -2 and isle.origin.z == -1)\nlocal ok, message = pcall(isle.corner, isle, 0, 0)\nassert(not ok and string.find(tostring(message), 'Scene3D.heightmap', 1, true))\nlocal ground = isle.ground\nassert(ground.paint == 'generated/isle/ground.png' and #ground.bands == 2)\nassert(ground.bands[1].top == 0.5 and ground.bands[1].color[1] == 1 and ground.bands[2].top == nil)\nassert(math.abs(assert(ground.cliffAngle) - math.rad(52)) < 1e-12 and isle.water == 0)\nprint('png level ok')\n",
    )
    .unwrap();
    fs::write(
        root.join("maps/isle.json"),
        r##"{"version":1,"unitsPerCell":1,"heightMap":{"source":"height.png","min":-2,"max":6},
        "water":0,"preview":{"pixelsPerCell":8},
        "ground":{"bands":[{"top":0.5,"color":"#FFDDAA"},{"color":"#88CC66","cliff":"#999999"}],"cliffAngle":52,"paint":"trail.png"}}"##,
    )
    .unwrap();
    let file = fs::File::create(root.join("maps/height.png")).unwrap();
    let mut encoder = png::Encoder::new(file, 5, 3);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Sixteen);
    let samples: Vec<u8> = (0..15u16).flat_map(|i| (i * 4369).to_be_bytes()).collect();
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&samples)
        .unwrap();
    let file = fs::File::create(root.join("maps/trail.png")).unwrap();
    let mut encoder = png::Encoder::new(file, 1, 1);
    encoder.set_color(png::ColorType::Rgba);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&[200, 150, 100, 255])
        .unwrap();

    let result = tua().arg("build").current_dir(root).output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        fs::read(root.join("maps/height.png")).unwrap(),
        fs::read(root.join("build/generated/isle/height.png")).unwrap(),
        "the build ships the height image beside the module"
    );
    assert_eq!(
        fs::read(root.join("maps/trail.png")).unwrap(),
        fs::read(root.join("build/generated/isle/ground.png")).unwrap(),
        "and the ground paint"
    );
    let preview =
        png::Decoder::new(fs::File::open(root.join("src/generated/isle/preview.png")).unwrap())
            .read_info()
            .unwrap();
    assert_eq!((preview.info().width, preview.info().height), (32, 16));
    let report = fs::read_to_string(root.join("src/generated/isle/level-info.txt")).unwrap();
    assert!(
        report.contains("Grid 4 x 2, 1 world units/cell, origin (-2, -1)")
            && report.contains("heightMap: height.png, 16-bit PNG (-2 to 6)"),
        "{report}"
    );
    if let Some(lua) = working_lua_runtime() {
        let run = Command::new(lua)
            .arg("main.lua")
            .current_dir(root.join("build"))
            .output()
            .unwrap();
        assert!(run.status.success(), "{run:?}");
        assert!(String::from_utf8_lossy(&run.stdout).contains("png level ok"));
    }
}

// Terrace hardness painted on an LDtk IntGrid layer bakes into a grayscale
// image beside the module: each grid corner averages the cells around it,
// and unpainted cells count as the terrace's own hardness unless value 0
// is mapped.
#[test]
fn an_ldtk_terrain_layer_bakes_terrace_hardness() {
    let dir = TempDir::new("terrain-level");
    let root = dir.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::create_dir_all(root.join("maps")).unwrap();
    fs::write(root.join(CONFIG_FILE), diagnostic_project_config("source='src'\nout='build'\nmain='main.tua'\n[[asset_pipelines]]\nname='isle'\nbuiltin='level'\ninputs=['maps/*']\noutput='src/generated/isle'\n")).unwrap();
    let manifest = |terrace: &str| {
        format!(
            r#"{{"version":1,"unitsPerCell":1,"heightMap":{{"source":"height.png","min":-2,"max":6}},
            "preview":{{}},{terrace}
            "ldtk":{{"source":"isle.ldtk","level":"Isle","terrace":{{"layer":"Terrain",
              "values":{{"1":"slope","2":"ramp","3":"wall"}}}}}}}}"#
        )
    };
    fs::write(
        root.join("maps/isle.json"),
        manifest(r#""terrace":{"step":1,"hardness":0.6},"#),
    )
    .unwrap();
    let file = fs::File::create(root.join("maps/height.png")).unwrap();
    let mut encoder = png::Encoder::new(file, 5, 3);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Sixteen);
    let samples: Vec<u8> = (0..15u16).flat_map(|i| (i * 4369).to_be_bytes()).collect();
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&samples)
        .unwrap();
    let ldtk = |cells: &str| {
        format!(
            r#"{{"jsonVersion":"1.5.3","levels":[{{"identifier":"Isle","iid":"level","pxWid":64,"pxHei":32,
              "layerInstances":[{{"__identifier":"Terrain","__type":"IntGrid","__gridSize":16,
                "__cWid":4,"__cHei":2,"__pxTotalOffsetX":0,"__pxTotalOffsetY":0,
                "intGridCsv":[{cells}]}}]}}]}}"#
        )
    };
    fs::write(root.join("maps/isle.ldtk"), ldtk("3,3,0,1,3,3,0,1")).unwrap();
    fs::write(
        root.join("src/main.tua"),
        "local isle = require('generated.isle.level')\nlocal terrace = isle.terrace\nassert(terrace.hardnessMap == 'generated/isle/hardness.png', terrace.hardnessMap)\nassert(terrace.step == 1 and terrace.hardness == 0.6 and terrace.base == -2 and terrace.detail == 4)\nprint('terrain ok')\n",
    )
    .unwrap();

    let result = tua().arg("build").current_dir(root).output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let mut reader =
        png::Decoder::new(fs::File::open(root.join("build/generated/isle/hardness.png")).unwrap())
            .read_info()
            .unwrap();
    let mut hardness = vec![0; reader.output_buffer_size()];
    reader.next_frame(&mut hardness).unwrap();
    // Wall, wall, unpainted (0.6) and slope cells, in both rows.
    let row = [255, 255, 204, 77, 0];
    assert_eq!(hardness, [row, row, row].concat());
    let report = fs::read_to_string(root.join("src/generated/isle/level-info.txt")).unwrap();
    assert!(
        report.contains("terrace: step 1 above -2, hardness 0.6, detail 4")
            && report.contains("terrace hardness: isle.ldtk [Isle] Terrain, 6 of 8 cells painted")
            && report.contains("preview: 64 x 32 pixels"),
        "{report}"
    );
    if let Some(lua) = working_lua_runtime() {
        let run = Command::new(lua)
            .arg("main.lua")
            .current_dir(root.join("build"))
            .output()
            .unwrap();
        assert!(run.status.success(), "{run:?}");
        assert!(String::from_utf8_lossy(&run.stdout).contains("terrain ok"));
    }

    // Mapping value 0 keeps unpainted ground smooth.
    let smooth = manifest(r#""terrace":{"step":1,"hardness":0.6},"#)
        .replace(r#"{"1":"slope""#, r#"{"0":"slope","1":"slope""#);
    fs::write(root.join("maps/isle.json"), smooth).unwrap();
    let result = tua().arg("build").current_dir(root).output().unwrap();
    assert!(result.status.success(), "{result:?}");
    let mut reader =
        png::Decoder::new(fs::File::open(root.join("build/generated/isle/hardness.png")).unwrap())
            .read_info()
            .unwrap();
    reader.next_frame(&mut hardness).unwrap();
    let row = [255, 255, 128, 0, 0];
    assert_eq!(hardness, [row, row, row].concat());

    for (manifest_text, cells, message) in [
        (
            manifest(r#""terrace":{"step":1,"hardness":0.6},"#),
            "3,3,0,1,3,4,0,1",
            "the cell at column 1, row 1 has IntGrid value 4, which ldtk.terrace.values does not map",
        ),
        (
            manifest(""),
            "3,3,0,1,3,3,0,1",
            "ldtk.terrace needs a terrace block with step and hardness",
        ),
        (
            manifest(r#""terrace":{"step":1,"hardness":0.6,"hardnessMap":"height.png"},"#),
            "3,3,0,1,3,3,0,1",
            "choose one source of terrace hardness",
        ),
    ] {
        fs::write(root.join("maps/isle.json"), manifest_text).unwrap();
        fs::write(root.join("maps/isle.ldtk"), ldtk(cells)).unwrap();
        let result = tua().arg("build").current_dir(root).output().unwrap();
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(!result.status.success() && stderr.contains(message), "{stderr}");
    }
}

// LDtk layers that hold tiles draw the ground's texture: a Tiles layer's
// tiles and the tiles an IntGrid layer's rules laid, in LDtk's layer order,
// over the base paint. The game gets the result as ground.png.
#[test]
fn ldtk_tile_layers_paint_the_ground() {
    let dir = TempDir::new("ldtk-ground-paint");
    let root = dir.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::create_dir_all(root.join("maps")).unwrap();
    fs::write(root.join(CONFIG_FILE), diagnostic_project_config("source='src'\nout='build'\nmain='main.tua'\n[[asset_pipelines]]\nname='isle'\nbuiltin='level'\ninputs=['maps/*']\noutput='src/generated/isle'\n")).unwrap();
    let manifest = |ground: &str, layers: &str| {
        format!(
            r#"{{"version":1,"unitsPerCell":1,"heightMap":{{"source":"height.png","min":-2,"max":6}},{ground}
            "ldtk":{{"source":"isle.ldtk","level":"Isle","paint":{{"layers":[{layers}]}}}}}}"#
        )
    };
    let ground = r##""ground":{"bands":[{"color":"#88CC66"}],"paint":"base.png"},"##;
    fs::write(
        root.join("maps/isle.json"),
        manifest(ground, r#""Ground","Drawing""#),
    )
    .unwrap();
    let png = |name: &str, width: u32, height: u32, rgba: &[u8]| {
        let file = fs::File::create(root.join("maps").join(name)).unwrap();
        let mut encoder = png::Encoder::new(file, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(rgba)
            .unwrap();
    };
    let file = fs::File::create(root.join("maps/height.png")).unwrap();
    let mut encoder = png::Encoder::new(file, 5, 3);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Sixteen);
    let samples: Vec<u8> = (0..15u16).flat_map(|i| (i * 4369).to_be_bytes()).collect();
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&samples)
        .unwrap();
    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    const GREEN: [u8; 4] = [0, 255, 0, 255];
    const CLEAR: [u8; 4] = [0, 0, 0, 0];
    // Two 2-pixel tiles: red with a clear upper right pixel, then blue.
    png(
        "tiles.png",
        4,
        2,
        &[[RED, CLEAR, BLUE, BLUE], [RED, RED, BLUE, BLUE]]
            .concat()
            .concat(),
    );
    // Half the level's size: each base pixel covers 2 x 2 level pixels.
    png("base.png", 4, 2, &GREEN.repeat(8));
    // LDtk lists the top layer first: Drawing covers Ground. Its second
    // tile is mirrored across X. Terrain has no tileset.
    let ldtk = |ground_tiles: &str| {
        format!(
            r#"{{"jsonVersion":"1.5.3",
              "defs":{{"tilesets":[{{"uid":7,"identifier":"Tiles","relPath":"tiles.png","embedAtlas":null,"tileGridSize":2}}]}},
              "levels":[{{"identifier":"Isle","iid":"level","pxWid":8,"pxHei":4,"layerInstances":[
                {{"__identifier":"Drawing","__type":"Tiles","__gridSize":2,"__tilesetDefUid":7,
                  "__pxTotalOffsetX":0,"__pxTotalOffsetY":0,"gridTiles":[
                  {{"px":[0,0],"src":[0,0],"f":0,"t":0,"d":[0],"a":1}},
                  {{"px":[2,0],"src":[0,0],"f":1,"t":0,"d":[1],"a":1}}]}},
                {{"__identifier":"Ground","__type":"IntGrid","__gridSize":2,"__tilesetDefUid":7,
                  "__pxTotalOffsetX":0,"__pxTotalOffsetY":0,"intGridCsv":[1,0,0,0,0,0,0,0]{ground_tiles}}},
                {{"__identifier":"Terrain","__type":"IntGrid","__gridSize":1,"__tilesetDefUid":null,
                  "__pxTotalOffsetX":0,"__pxTotalOffsetY":0,"intGridCsv":[]}}]}}]}}"#
        )
    };
    let laid = r#","autoLayerTiles":[{"px":[0,0],"src":[2,0],"f":0,"t":1,"d":[3,0],"a":1}]"#;
    fs::write(root.join("maps/isle.ldtk"), ldtk(laid)).unwrap();
    fs::write(
        root.join("src/main.tua"),
        "local isle = require('generated.isle.level')\nassert(isle.ground.paint == 'generated/isle/ground.png', isle.ground.paint)\nprint('ground paint ok')\n",
    )
    .unwrap();

    let result = tua().arg("build").current_dir(root).output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let mut reader =
        png::Decoder::new(fs::File::open(root.join("build/generated/isle/ground.png")).unwrap())
            .read_info()
            .unwrap();
    let mut pixels = vec![0; reader.output_buffer_size()];
    reader.next_frame(&mut pixels).unwrap();
    assert_eq!((reader.info().width, reader.info().height), (8, 4));
    let rows = [
        [RED, BLUE, GREEN, RED, GREEN, GREEN, GREEN, GREEN],
        [RED, RED, RED, RED, GREEN, GREEN, GREEN, GREEN],
        [GREEN; 8],
        [GREEN; 8],
    ];
    assert_eq!(pixels, rows.concat().concat());
    let report = fs::read_to_string(root.join("src/generated/isle/level-info.txt")).unwrap();
    assert!(
        report.contains("ground layers: isle.ldtk [Isle] Ground, Drawing")
            && report.contains("ground paint: the LDtk ground layers over base.png, 8 x 4 pixels"),
        "{report}"
    );
    if let Some(lua) = working_lua_runtime() {
        let run = Command::new(lua)
            .arg("main.lua")
            .current_dir(root.join("build"))
            .output()
            .unwrap();
        assert!(run.status.success(), "{run:?}");
        assert!(String::from_utf8_lossy(&run.stdout).contains("ground paint ok"));
    }

    for (manifest_text, ground_tiles, base, message) in [
        (
            manifest(ground, r#""Ground""#),
            "",
            4,
            "Ground: LDtk has not laid this layer's tiles yet: open the project in LDtk and save it",
        ),
        (
            manifest(ground, r#""Terrain""#),
            laid,
            4,
            "Terrain: the layer has no tileset, so it holds no tiles",
        ),
        (
            manifest("", r#""Ground""#),
            laid,
            4,
            "ldtk.paint needs a ground block with bands",
        ),
        (
            manifest(ground, r#""Ground""#),
            laid,
            3,
            "ground.paint is 3 x 2 pixels and the LDtk level is 8 x 4",
        ),
    ] {
        fs::write(root.join("maps/isle.json"), manifest_text).unwrap();
        fs::write(root.join("maps/isle.ldtk"), ldtk(ground_tiles)).unwrap();
        png("base.png", base, 2, &GREEN.repeat(base as usize * 2));
        let result = tua().arg("build").current_dir(root).output().unwrap();
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(!result.status.success() && stderr.contains(message), "{stderr}");
    }
}

// Each prefab key the manifest maps to is a field of `level.placed`, placed or
// not, so a misspelled key fails the type check and names the closest key.
// `placements` still takes keys known only at run time.
#[test]
fn prefab_keys_are_typed_fields_of_placed() {
    let dir = TempDir::new("typed-prefab-keys");
    let root = dir.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::create_dir_all(root.join("maps")).unwrap();
    fs::write(root.join(CONFIG_FILE), diagnostic_project_config("source='src'\nout='build'\nmain='main.tua'\n[[asset_pipelines]]\nname='isle'\nbuiltin='level'\ninputs=['maps/*']\noutput='src/generated/isle'\n")).unwrap();
    fs::write(
        root.join("maps/isle.json"),
        r##"{"version":1,"width":2,"height":1,"unitsPerCell":1,
        "markers":[{"id":"a","prefab":"tree","column":0,"row":0},{"id":"b","prefab":"sea-glass","column":1,"row":0}],
        "cover":{"source":"cover.png","palette":{"#2F9058":{"prefab":"reed"}}}}"##,
    )
    .unwrap();
    let file = fs::File::create(root.join("maps/cover.png")).unwrap();
    let mut encoder = png::Encoder::new(file, 2, 1);
    encoder.set_color(png::ColorType::Rgba);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&[0; 8])
        .unwrap();
    let main = "local isle = require('generated.isle.level')\nlocal function column(placement: isle.Placement): number\n  return placement.x + 1\nend\nlocal trees: isle.Placements = isle.placed.tree\nassert(#trees == 1 and trees[1].id == 'a' and trees == isle:placements('tree'))\nassert(column(isle.placed['sea-glass'][1]) == 1.5)\nassert(#isle.placed.reed == 0)\nlocal key: string = 'tree'\nassert(isle:placements(key) == trees and #isle:placements('missing') == 0)\nprint('typed keys ok')\n";
    fs::write(
        root.join("src/main.tua"),
        main.replace("placed.reed", "placed.reeds"),
    )
    .unwrap();
    let result = tua().arg("build").current_dir(root).output().unwrap();
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        !result.status.success()
            && stderr.contains("Key 'reeds' not found")
            && stderr.contains("Did you mean 'reed'?"),
        "{stderr}"
    );

    fs::write(root.join("src/main.tua"), main).unwrap();
    let result = tua().arg("build").current_dir(root).output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    if let Some(lua) = working_lua_runtime() {
        let run = Command::new(lua)
            .arg("main.lua")
            .current_dir(root.join("build"))
            .output()
            .unwrap();
        assert!(run.status.success(), "{run:?}");
        assert!(String::from_utf8_lossy(&run.stdout).contains("typed keys ok"));
    }
}

// A hot reload keeps the data already in a module's tables and replaces its
// functions. `placed` reads through a function, so after a level edit both
// lookups serve the new placements to code that kept the module.
#[test]
fn a_hot_reloaded_level_serves_the_new_placements() {
    let Some(lua) = working_lua_runtime() else {
        return;
    };
    let dir = TempDir::new("level-hot-reload");
    let root = dir.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::create_dir_all(root.join("maps")).unwrap();
    fs::write(root.join(CONFIG_FILE), diagnostic_project_config("source='src'\nout='build'\nmain='main.tua'\n[[asset_pipelines]]\nname='isle'\nbuiltin='level'\ninputs=['maps/*']\noutput='src/generated/isle'\n")).unwrap();
    fs::write(
        root.join("src/main.tua"),
        "local isle = require('generated.isle.level')\nprint(#isle.placed.tree)\n",
    )
    .unwrap();
    let mut modules = Vec::new();
    for columns in [&[0][..], &[1, 2]] {
        let markers: Vec<String> = columns
            .iter()
            .map(|column| {
                format!(r#"{{"id":"t{column}","prefab":"tree","column":{column},"row":0}}"#)
            })
            .collect();
        fs::write(
            root.join("maps/isle.json"),
            format!(
                r#"{{"version":1,"width":3,"height":1,"unitsPerCell":1,"markers":[{}]}}"#,
                markers.join(",")
            ),
        )
        .unwrap();
        let result = tua().arg("build").current_dir(root).output().unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        modules.push(fs::read_to_string(root.join("build/generated/isle/level.lua")).unwrap());
    }
    let harness = dir.path().join("harness");
    fs::create_dir_all(&harness).unwrap();
    fs::write(harness.join("old.lua"), &modules[0]).unwrap();
    fs::write(harness.join("new.lua"), &modules[1]).unwrap();
    fs::write(
        harness.join("tuahotreload.lua"),
        include_str!("../../../vendor/runtime/tuahotreload.lua"),
    )
    .unwrap();
    fs::write(
        harness.join("reload.lua"),
        r#"
local function slurp(path)
  local file = assert(io.open(path, "rb"))
  local text = file:read("*a")
  file:close()
  return text
end
-- A stub LOVE filesystem whose files change between polls.
local files = { ["generated/isle/level.lua"] = slurp("old.lua"), [".tuahotreload"] = "1\n" }
_G.loadstring = _G.loadstring or load
_G.love = {
  filesystem = {
    getInfo = function(path) return files[path] and { type = "file" } or nil end,
    read = function(path) return files[path] end,
  },
  event = { quit = function() end },
}
local name = "generated.isle.level"
package.loaded[name] = assert(loadstring(files["generated/isle/level.lua"]))(name)
local level = package.loaded[name]
assert(#level.placed.tree == 1 and level.placed.tree[1].x == -1)
function love.update() end
dofile("tuahotreload.lua").install()
love.update(0.25)
files["generated/isle/level.lua"] = slurp("new.lua")
files[".tuahotreload"] = "2\n"
love.update(0.25)
assert(package.loaded[name] == level, "the module keeps its identity")
local trees = level.placed.tree
assert(#trees == 2 and trees[1].id == "t1" and trees[1].x == 0, "placed serves the new placements")
assert(level:placements("tree") == trees, "and so does placements")
print("reloaded placements ok")
"#,
    )
    .unwrap();
    let run = Command::new(lua)
        .arg("reload.lua")
        .current_dir(&harness)
        .output()
        .unwrap();
    assert!(run.status.success(), "{run:?}");
    assert!(String::from_utf8_lossy(&run.stdout).contains("reloaded placements ok"));
}

// Luau lists the actions in its error; Tua names the closest one.
#[test]
fn a_misspelled_input_action_names_the_closest_action() {
    let dir = TempDir::new("input-action-suggestion");
    let root = dir.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join(CONFIG_FILE),
        diagnostic_project_config("source='src'\nout='build'\nmain='main.tua'\n"),
    )
    .unwrap();
    fs::write(
        root.join("src/main.tua"),
        "local controls = input({\n  controls = {\n    jump = { \"key:space\" },\n    left = { \"key:left\" },\n  },\n})\nfunction love.update(_dt: number)\n  controls:update()\n  if controls:pressed(\"jmup\") then\n    print(\"jump\")\n  end\nend\n",
    )
    .unwrap();
    let result = tua().arg("check").current_dir(root).output().unwrap();
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        !result.status.success()
            && stderr.contains(r#"Type '"jmup"' could not be converted into '"jump" | "left"'.  Did you mean "jump"?"#),
        "{stderr}"
    );
}

#[test]
fn authored_paths_sample_world_distance_and_skip_duplicate_points() {
    let temp = TempDir::new("authored-paths");
    let root = temp.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join(CONFIG_FILE),
        diagnostic_project_config(
            r#"
source = "src"
out = "build"
main = "main.tua"

[[asset_pipelines]]
name = "routes"
builtin = "level"
inputs = ["map.json", "map.ldtk"]
output = "src/generated/routes"
"#,
        ),
    )
    .unwrap();
    fs::write(
        root.join("map.json"),
        r#"{
        "version":1,"width":4,"height":3,"origin":{"x":-4,"z":7},"unitsPerCell":2,
        "ldtk":{"source":"map.ldtk","level":"Map","paths":{
          "layer":"Routes","definitions":{"Road":{"name":"road","points":"Bends"}}
        }}
    }"#,
    )
    .unwrap();
    fs::write(
        root.join("map.ldtk"),
        r#"{
        "jsonVersion":"1.5.3","levels":[{"identifier":"Map","iid":"level","pxWid":64,"pxHei":48,
          "layerInstances":[{"__identifier":"Routes","__type":"Entities","__gridSize":16,
            "__cWid":4,"__cHei":3,"__pxTotalOffsetX":0,"__pxTotalOffsetY":0,
            "entityInstances":[{"__identifier":"Road","iid":"route","px":[0,0],"fieldInstances":[
              {"__identifier":"Bends","__type":"Array<Point>","__value":[
                {"cx":0,"cy":0},{"cx":3,"cy":0},{"cx":3,"cy":0},{"cx":3,"cy":2}
              ]}
            ]}]
          }]
        }]
    }"#,
    )
    .unwrap();
    fs::write(
        root.join("src/main.tua"),
        r##"local level = require("generated.routes.level")
local path = level:path("road")
assert(select("#", level:path("road")) == 1)
assert(path.length == 10)
local function check(d, x, z, dx, dz)
  local p, t = path:sampleDistance(d)
  assert(p.x == x and p.z == z and t.x == dx and t.z == dz)
end
check(-1, -3, 8, 1, 0)
check(5, 2, 8, 1, 0)
check(6, 3, 8, 0, 1)
check(9, 3, 11, 0, 1)
check(12, 3, 12, 0, 1)
assert(not pcall(level.path, level, "missing"))
"##,
    )
    .unwrap();
    let result = tua().arg("build").current_dir(root).output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    if let Some(lua) = working_lua_runtime() {
        assert!(Command::new(lua)
            .arg("main.lua")
            .current_dir(root.join("build"))
            .status()
            .unwrap()
            .success());
    }
}

#[test]
fn shader_graph_layout_does_not_change_built_shader_or_love_archive() {
    let shader = include_bytes!("../../../examples/features/src/assets/wave.glsl");
    for (source, output) in [(".", "."), ("src", "build")] {
        let temp = TempDir::new("shader-layout-package");
        let src = temp.path().join(source);
        let out = temp.path().join(output);
        fs::create_dir_all(src.join("assets")).unwrap();
        fs::write(
            temp.path().join("tua.toml"),
            format!("source = {source:?}\nout = {output:?}\nmain = \"main.luau\"\n"),
        )
        .unwrap();
        fs::write(src.join("main.luau"), "return {}\n").unwrap();
        fs::write(src.join("assets/wave.glsl"), shader).unwrap();
        let package = || {
            let result = tua()
                .args(["package", "--name", "Wave"])
                .current_dir(temp.path())
                .output()
                .unwrap();
            assert!(result.status.success(), "{result:?}");
            fs::read(temp.path().join("dist/Wave.love")).unwrap()
        };
        let baseline = package();
        let directory = temp.path().join("shader-graphs/assets");
        fs::create_dir_all(&directory).unwrap();
        fs::write(
            directory.join("wave.glsl.tuashader"),
            r#"{"version":1,"positions":{},"collapsed":[]}"#,
        )
        .unwrap();
        assert_eq!(package(), baseline);
        assert_eq!(fs::read(out.join("assets/wave.glsl")).unwrap(), shader);
        assert!(!stored_zip_names(&baseline)
            .iter()
            .any(|name| name.contains("shader-graphs")));
    }
}
