//! Native LÖVE scenarios use the compiler's isolated test build. Only this
//! temporary build gets an input driver and a replacement entry point.
mod options;
mod runner;

pub use options::ReplayOptions;
pub(crate) use options::HELP;

use crate::source::paths_same_location;
use crate::testing::build_test_output;
use crate::CliError;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tua_core::{path_security::reject_symlink_path, ProjectWorkspace};

const RUNTIME: &str = include_str!("../../../../scripts/love_replay/runtime.lua");
const CONF: &str = include_str!("../../../../scripts/love_replay/conf.lua");

fn io(error: std::io::Error) -> CliError {
    CliError::usage(format!("replay: {error}"))
}

fn evidence_dir(
    workspace: &ProjectWorkspace,
    path: Option<&Path>,
    id: &str,
) -> Result<PathBuf, CliError> {
    let root = workspace.root();
    let mut output = match path {
        Some(path) => tua_core::normalize_path(root.join(path)),
        None => root.join(".tua/replays").join(id),
    };
    if output.starts_with(root) {
        reject_symlink_path(root, &output).map_err(CliError::usage)?;
    } else {
        // An external path can point back into the project via a symlink.
        for ancestor in output.ancestors() {
            if ancestor.try_exists().map_err(io)? {
                let suffix = output.strip_prefix(ancestor).expect("ancestor of output");
                output = ancestor.canonicalize().map_err(io)?.join(suffix);
                break;
            }
        }
    }
    // Use the same portable, case-insensitive path identity as the output
    // planner, including when the build directory does not exist yet.
    let portable = |path: &Path| PathBuf::from(path.to_string_lossy().to_lowercase());
    let destination = portable(&output);
    let build = portable(workspace.primary_output_root());
    let root = portable(root);
    if (build != root && destination.starts_with(&build))
        || workspace.source_roots().iter().any(|source| {
            let source = portable(source);
            let in_place_state = source == root && destination.starts_with(root.join(".tua"));
            !in_place_state && destination.starts_with(source)
        })
    {
        return Err(CliError::usage(
            "choose a replay output outside source and build directories",
        ));
    }
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent).map_err(io)?;
    }
    fs::create_dir(&output).map_err(|e| {
        CliError::usage(format!(
            "replay needs a new output directory at {}: {e}",
            output.display()
        ))
    })?;
    Ok(output)
}

fn install(game: &Path, scenario: &Path) -> Result<(), CliError> {
    if !game.join("main.lua").is_file() {
        return Err(CliError::usage(
            "tua replay needs a game that builds main.lua",
        ));
    }
    for name in ["game", "conf", "scenario", "runtime"] {
        let file = format!("__tua_replay_{name}.lua");
        if game.join(&file).exists() {
            return Err(CliError::usage(format!("reserved replay filename: {file}")));
        }
    }
    fs::copy(scenario, game.join("__tua_replay_scenario.lua")).map_err(io)?;
    fs::rename(game.join("main.lua"), game.join("__tua_replay_game.lua")).map_err(io)?;
    if game.join("conf.lua").exists() {
        fs::rename(game.join("conf.lua"), game.join("__tua_replay_conf.lua")).map_err(io)?;
    }
    fs::write(game.join("conf.lua"), CONF).map_err(io)?;
    fs::write(game.join("__tua_replay_runtime.lua"), RUNTIME).map_err(io)?;
    fs::write(game.join("main.lua"), "require('__tua_replay_runtime')\n").map_err(io)
}

pub(crate) fn run(cwd: &Path, options: &ReplayOptions) -> Result<String, CliError> {
    let cwd = cwd.canonicalize().map_err(io)?;
    let loaded = tua_core::load_config_from_dir(&cwd).map_err(CliError::from_config_error)?;
    let workspace = ProjectWorkspace::from_loaded(&cwd, loaded.clone());
    let scenario = cwd
        .join(&options.scenario)
        .canonicalize()
        .map_err(|error| {
            CliError::usage(format!(
                "cannot open replay scenario {}: {error}",
                options.scenario.display()
            ))
        })?;
    if !scenario.is_file() {
        return Err(CliError::usage("replay scenario must be a file"));
    }
    let build = workspace.primary_output_root();
    let relative = match scenario.extension().and_then(|s| s.to_str()) {
        Some("lua") => None,
        Some("tua" | "luau") => {
            let path = workspace
                .lua_output_paths_for_tua_source(&scenario)
                .and_then(|paths| paths.into_iter().next())
                .ok_or_else(|| {
                    CliError::usage(
                        "put typed replay scenarios under source or set [test].source in tua.toml",
                    )
                })?;
            Some(
                path.strip_prefix(build)
                    .map_err(|_| CliError::usage("invalid replay module path"))?
                    .to_owned(),
            )
        }
        _ => {
            return Err(CliError::usage(
                "expected a .lua, .tua or .luau replay scenario",
            ))
        }
    };
    let id = format!(
        "{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    );
    let output = evidence_dir(&workspace, options.output.as_deref(), &id)?;
    let identity = format!("tua-replay-{id}");
    let mut metadata = json!({
        "status": "failed", "compiler_provenance": crate::build_info(),
        "scenario": options.scenario, "frames": options.frames, "fps": options.fps,
        "dt": 1.0 / options.fps as f64, "seed": options.seed, "identity": identity,
        "audio_captured": false, "runtime_wrapper_sha256": format!("{:x}", Sha256::digest(RUNTIME)),
    });
    let result = (|| {
        let state = cwd.join(".tua");
        let mut excluded = vec![state.as_path()];
        if !paths_same_location(workspace.primary_source_root(), build) {
            excluded.push(build);
        }
        let include_tests = !workspace.is_production_path(&scenario);
        let compiled = build_test_output(&cwd, loaded, &workspace, &excluded, include_tests);
        let log = match &compiled {
            Ok((_, warnings)) => warnings.clone(),
            Err(error) => error.format_stderr(),
        };
        fs::write(output.join("build.log"), &log).map_err(io)?;
        let (game, warnings) = compiled?;
        let script = relative.as_ref().map_or(scenario, |path| game.0.join(path));
        if !script.is_file() {
            return Err(CliError::usage(
                "the selected scenario was not emitted by the project build",
            ));
        }
        install(&game.0, &script)?;
        let installed = fs::File::open(game.0.join("__tua_replay_scenario.lua")).map_err(io)?;
        metadata["scenario_sha256"] = json!(crate::build_info::hash_reader(installed).map_err(io)?);
        runner::run(options, &game.0, &output, &identity, &mut metadata).map_err(|mut error| {
            let name = relative.as_ref().unwrap_or(&options.scenario);
            let message = error
                .message
                .replace("__tua_replay_game.lua:", "main.lua:")
                .replace("__tua_replay_conf.lua:", "conf.lua:")
                .replace(
                    "__tua_replay_scenario.lua:",
                    &format!("{}:", name.display()),
                );
            let maps = crate::source_map::load_traceback_maps(&game.0).unwrap_or_default();
            error.message = crate::traceback::remap_traceback_text(&message, &maps);
            error
        })?;
        Ok(format!(
            "{warnings}replay passed ({} frames at {} fps, seed {})\n{}",
            options.frames,
            options.fps,
            options.seed,
            output.display()
        ))
    })();
    match &result {
        Ok(_) => metadata["status"] = json!("passed"),
        Err(error) => metadata["error"] = json!(error.format_stderr()),
    }
    fs::write(output.join("provenance.json"), metadata.to_string()).map_err(io)?;
    result.map_err(|e| {
        CliError::usage(format!(
            "{}\nReplay logs: {}",
            e.format_stderr().trim_start_matches("error: "),
            output.display()
        ))
    })
}
