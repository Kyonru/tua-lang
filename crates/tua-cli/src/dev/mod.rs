//! `tua dev`: watch, rebuild, and hot reload a running LOVE game.
//!
//! After each error-free build, the output's main.lua ends with
//! `require("tuahotreload").install()`, placed just before a closing `return`
//! when it has one, and `.tuahotreload` is rewritten. The runtime in the game
//! watches that file and swaps changed modules in place.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};

use tua_core::{tuahotreload_runtime_source, LoadedConfig, ProjectWorkspace};

use crate::build::{has_errors, BuildOutcome, OutputGuard};
use crate::error::CliError;
use crate::love::{love_commands, LOVE_NOT_FOUND};
use crate::watch::run_watch_with_hook;

pub(crate) const RUNTIME_FILE: &str = "tuahotreload.lua";
const SIGNAL_FILE: &str = ".tuahotreload";
const HOOK: &str = "require(\"tuahotreload\").install()";
/// The hook ahead of a closing `return`, on that statement's own line.
const RETURN_HOOK: &str = "require(\"tuahotreload\").install(); ";
const PREPARE_HOOK: &str = "require(\"tuahotreload\").prepare(); ";

pub(crate) fn run_dev(
    cwd: impl AsRef<Path>,
    loaded: LoadedConfig,
    love: Option<PathBuf>,
    no_launch: bool,
) -> Result<(), CliError> {
    let cwd = cwd.as_ref();
    let mut generation = 0u64;
    let mut launched = false;
    let mut previous_output: Option<PathBuf> = None;
    let mut game: Option<std::sync::Arc<std::sync::Mutex<Child>>> = None;

    run_watch_with_hook(
        cwd,
        loaded,
        &mut |outcome: &BuildOutcome, current: &LoadedConfig| {
            if has_errors(&outcome.diagnostics) {
                println!(
                    "{}",
                    if launched {
                        "dev: keeping the running game on its last good build"
                    } else {
                        "dev: fix the errors above to start the game"
                    }
                );
                return Ok(());
            }
            let workspace = ProjectWorkspace::from_loaded(cwd, current.clone());
            let out_dir = workspace.primary_output_root().to_path_buf();
            let output_guard = OutputGuard::new(&workspace).map_err(|diagnostic| {
                CliError::from_diagnostics("unsafe dev output path", vec![diagnostic])
            })?;
            if previous_output
                .as_ref()
                .is_some_and(|previous| previous != &out_dir)
            {
                if let Some(game) = &game {
                    let mut child = game.lock().expect("game monitor poisoned");
                    child.kill().map_err(|error| io_error(&out_dir, error))?;
                    let _ = child.wait();
                    prepare_output(&output_guard, &out_dir)
                        .map_err(|error| io_error(&out_dir, error))?;
                    *child = launch(love.as_deref(), &out_dir)?;
                } else {
                    launched = false;
                }
            }
            previous_output = Some(out_dir.clone());
            prepare_output(&output_guard, &out_dir).map_err(|error| io_error(&out_dir, error))?;
            generation += 1;
            write_signal(
                &output_guard,
                &out_dir,
                generation,
                &outcome.shader_dependencies,
            )
            .map_err(|error| io_error(&out_dir, error))?;
            if !launched {
                if no_launch {
                    // Emitted only after all output and the initial reload signal are ready.
                    println!("dev: ready {}", out_dir.display());
                } else {
                    let child = launch(love.as_deref(), &out_dir)?;
                    game = Some(exit_with_game(child));
                }
                launched = true;
            } else {
                println!("dev: sent reload {generation} to the game");
            }
            Ok(())
        },
    )
}

/// Install the reload hook without shifting authored source-map lines.
fn prepare_output(guard: &OutputGuard, out_dir: &Path) -> io::Result<()> {
    let main = out_dir.join("main.lua");
    let runtime = out_dir.join(RUNTIME_FILE);
    check_output_path(guard, &main)?;
    check_output_path(guard, &runtime)?;
    if !main.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("{} must exist for LOVE to start the game", main.display()),
        ));
    }
    let previous = crate::build::ownership::load(out_dir)?;
    if !crate::build::ownership::is_owned_unchanged(out_dir, &main, &previous)? {
        return Err(io::Error::other(
            "dev requires an unchanged owned generated main.lua",
        ));
    }
    if runtime.exists()
        && !crate::build::ownership::is_owned_unchanged(out_dir, &runtime, &previous)?
    {
        return Err(io::Error::other(
            "dev runtime conflicts with an authored file",
        ));
    }
    let source = fs::read_to_string(&main)?;
    // Keep line numbers intact, including a copied Lua entry with a shebang.
    let prefix_offset = if source.starts_with("#!") {
        source.find('\n').map_or(source.len(), |index| index + 1)
    } else if source.starts_with('\u{feff}') {
        '\u{feff}'.len_utf8()
    } else {
        0
    };
    let source = if source[prefix_offset..].starts_with(PREPARE_HOOK) {
        source
    } else {
        format!(
            "{}{PREPARE_HOOK}{}",
            &source[..prefix_offset],
            &source[prefix_offset..]
        )
    };
    let code = if source.lines().any(|line| line.trim() == HOOK) || source.contains(RETURN_HOOK) {
        source
    } else {
        let separator = if source.ends_with('\n') { "" } else { "\n" };
        let appended = format!("{source}{separator}{HOOK}\n");
        if tua_core::parse_lua_source(&main, appended.clone()).is_ok() {
            appended
        } else {
            before_closing_return(&main, source)
        }
    };
    if tua_core::parse_lua_source(&main, code.clone()).is_err() {
        return Err(io::Error::other(
            "dev install hook cannot be appended to this generated Lua entry",
        ));
    }
    crate::atomic_fs::write(&runtime, tuahotreload_runtime_source())?;
    crate::atomic_fs::write(&main, code)?;
    crate::build::ownership::record_written_outputs(out_dir, &[main.as_path(), runtime.as_path()])
}

/// Lua accepts no statement after a chunk's closing `return`, which games
/// use to hand their state to tests. Install the hook on that statement's
/// line, just before it, so no authored line moves. A source that does not
/// parse comes back unchanged for the caller to reject.
fn before_closing_return(main: &Path, source: String) -> String {
    let Ok(parsed) = tua_core::parse_lua_source(main, source.clone()) else {
        return source;
    };
    let Some(offset) = parsed.last_statement_offset() else {
        return source;
    };
    // The parser reads the source without a byte order mark.
    let offset = offset + (source.len() - parsed.source.len());
    format!("{}{RETURN_HOOK}{}", &source[..offset], &source[offset..])
}

/// Written last, so the game reloads only finished output. Unix can replace
/// the signal atomically; Windows requires removing the previous tiny signal
/// file before renaming its replacement.
fn write_signal(
    guard: &OutputGuard,
    out_dir: &Path,
    generation: u64,
    shaders: &[crate::build::ShaderDependency],
) -> io::Result<()> {
    let temporary = out_dir.join(format!("{SIGNAL_FILE}.tmp"));
    let signal = out_dir.join(SIGNAL_FILE);
    check_output_path(guard, &temporary)?;
    check_output_path(guard, &signal)?;
    let mut contents = format!("{generation}\n");
    // Include the complete map so games that miss a generation still detect
    // changed shader content. Hex keeps arbitrary filenames inert and unambiguous.
    for dependency in shaders {
        let hex = |value: &str| {
            value
                .as_bytes()
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        };
        contents.push_str(&format!(
            "shader\t{}\t{}\n",
            hex(&dependency.shader),
            hex(&dependency.module)
        ));
    }
    fs::write(&temporary, contents)?;
    replace_signal(&temporary, &signal)
}

fn check_output_path(guard: &OutputGuard, path: &Path) -> io::Result<()> {
    guard
        .check(path)
        .map_err(|diagnostic| io::Error::new(io::ErrorKind::InvalidInput, diagnostic.message))
}

#[cfg(not(windows))]
fn replace_signal(temporary: &Path, signal: &Path) -> io::Result<()> {
    fs::rename(temporary, signal)
}

#[cfg(windows)]
fn replace_signal(temporary: &Path, signal: &Path) -> io::Result<()> {
    match fs::remove_file(signal) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    fs::rename(temporary, signal)
}

fn launch(love: Option<&Path>, out_dir: &Path) -> Result<Child, CliError> {
    for command in &love_commands(love) {
        match Command::new(command).arg(out_dir).spawn() {
            Ok(child) => {
                println!("dev: started {} {}", command.display(), out_dir.display());
                return Ok(child);
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => {
                return Err(CliError::usage(format!(
                    "cannot start {}: {error}",
                    command.display()
                )))
            }
        }
    }
    Err(CliError::usage(LOVE_NOT_FOUND))
}

/// End `tua dev` with the game's exit status when the window closes. The
/// watch loop holds stdout and stderr for its whole run, so this thread exits
/// without printing.
fn exit_with_game(child: Child) -> std::sync::Arc<std::sync::Mutex<Child>> {
    let child = std::sync::Arc::new(std::sync::Mutex::new(child));
    let monitored = child.clone();
    std::thread::spawn(move || loop {
        let mut child = monitored.lock().expect("game monitor poisoned");
        let status = child.try_wait();
        match status {
            Ok(Some(status)) => std::process::exit(status.code().unwrap_or(1)),
            Err(_) => std::process::exit(1),
            Ok(None) => {
                drop(child);
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
    });
    child
}

fn io_error(path: &Path, error: io::Error) -> CliError {
    CliError::usage(format!("{}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "tua-dev-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn output_gets_the_runtime_and_one_of_each_hook_without_shifting_lines() {
        let out = temp_dir("prepare");
        let guard = OutputGuard::for_root(&out);
        let main = out.join("main.lua");
        fs::write(&main, "print('hi')").unwrap();
        crate::build::ownership::record_written_outputs(&out, &[&main]).unwrap();

        prepare_output(&guard, &out).unwrap();
        prepare_output(&guard, &out).unwrap();

        let main = fs::read_to_string(out.join("main.lua")).unwrap();
        assert_eq!(main, format!("{PREPARE_HOOK}print('hi')\n{HOOK}\n"));
        assert_eq!(
            fs::read_to_string(out.join(RUNTIME_FILE)).unwrap(),
            tuahotreload_runtime_source()
        );
        fs::remove_dir_all(out).unwrap();
    }

    #[test]
    fn signals_replace_the_previous_generation() {
        let out = temp_dir("signal");
        let guard = OutputGuard::for_root(&out);
        write_signal(&guard, &out, 1, &[]).unwrap();
        write_signal(&guard, &out, 2, &[]).unwrap();

        assert_eq!(fs::read_to_string(out.join(SIGNAL_FILE)).unwrap(), "2\n");
        assert!(!out.join(format!("{SIGNAL_FILE}.tmp")).exists());
        fs::remove_dir_all(out).unwrap();
    }

    #[test]
    fn shader_only_rebuild_signals_unchanged_loading_modules() {
        let root = temp_dir("shader-dependencies");
        fs::create_dir_all(root.join("src/game")).unwrap();
        fs::write(
            root.join("tua.toml"),
            "language = \"luau\"\nsource = \"src\"\n[shaders]\nvalidate = \"off\"\n",
        )
        .unwrap();
        fs::write(
            root.join("src/main.tua"),
            "local water = require(\"game.water\")\nreturn water\n",
        )
        .unwrap();
        fs::write(
            root.join("src/game/water.tua"),
            "local water = shader(\"water.glsl\")\nreturn { shader = water }\n",
        )
        .unwrap();
        fs::write(
            root.join("src/game/stock_water.lua"),
            "return love.graphics.newShader(\"water.glsl\")\n",
        )
        .unwrap();
        let shader = root.join("src/water.glsl");
        fs::write(
            &shader,
            "vec4 effect(vec4 c, Image t, vec2 u, vec2 p) { return c; }",
        )
        .unwrap();
        let loaded = tua_core::load_config_from_dir(&root).unwrap();
        let (mut session, first) = crate::build::WatchBuildSession::start(&root, loaded).unwrap();
        assert!(!has_errors(&first.diagnostics), "{:?}", first.diagnostics);
        assert_eq!(
            first.shader_dependencies,
            vec![
                crate::build::ShaderDependency {
                    shader: "water.glsl".into(),
                    module: "game/stock_water.lua".into(),
                },
                crate::build::ShaderDependency {
                    shader: "water.glsl".into(),
                    module: "game/water.lua".into(),
                },
            ]
        );
        let lua = fs::read(root.join("build/game/water.lua")).unwrap();
        fs::write(
            &shader,
            "vec4 effect(vec4 c, Image t, vec2 u, vec2 p) { return c * 0.5; }",
        )
        .unwrap();
        let next = session.rebuild(vec![shader], vec![]);
        assert!(!has_errors(&next.diagnostics), "{:?}", next.diagnostics);
        assert_eq!(next.shader_dependencies, first.shader_dependencies);
        assert_eq!(fs::read(root.join("build/game/water.lua")).unwrap(), lua);
        let guard = OutputGuard::for_root(&root);
        write_signal(&guard, &root.join("build"), 2, &next.shader_dependencies).unwrap();
        let signal = fs::read_to_string(root.join("build/.tuahotreload")).unwrap();
        assert_eq!(
            signal,
            concat!(
                "2\n",
                "shader\t77617465722e676c736c\t67616d652f73746f636b5f77617465722e6c7561\n",
                "shader\t77617465722e676c736c\t67616d652f77617465722e6c7561\n",
            )
        );
        // A subsequent non-shader rebuild retains the map for games that missed this signal.
        let third = session.rebuild(vec![], vec![]);
        assert_eq!(third.shader_dependencies, next.shader_dependencies);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_missing_main_lua_is_explained() {
        let out = temp_dir("missing-main");
        let guard = OutputGuard::for_root(&out);
        let error = prepare_output(&guard, &out).unwrap_err();
        assert!(error.to_string().contains("main.lua must exist"), "{error}");
        fs::remove_dir_all(out).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn dev_files_are_not_written_through_symlinks() {
        use std::os::unix::fs::symlink;

        let root = temp_dir("symlink");
        let out = root.join("build");
        fs::create_dir(&out).unwrap();
        fs::write(out.join("main.lua"), "print('hi')\n").unwrap();
        let victim = root.join("victim.txt");
        fs::write(&victim, "keep me\n").unwrap();
        symlink(&victim, out.join(RUNTIME_FILE)).unwrap();
        let guard = OutputGuard::for_root(&root);

        let error = prepare_output(&guard, &out).unwrap_err();

        assert!(error.to_string().contains("symbolic link"), "{error}");
        assert_eq!(fs::read_to_string(&victim).unwrap(), "keep me\n");
        fs::remove_dir_all(root).unwrap();
    }
}
