use std::path::Path;

use crate::args::{CommandName, CommandOptions};
use crate::build::run_build_with_cache;
use crate::check::run_check;
use crate::dev::run_dev;
use crate::error::CliError;
use crate::formatter::run_fmt;
use crate::linter::run_lint;
use crate::package::run_package;
use crate::traceback::run_traceback;
use crate::watch::run_watch;

pub fn run_command(
    command: CommandName,
    options: CommandOptions,
    cwd: impl AsRef<Path>,
) -> Result<String, CliError> {
    match command {
        CommandName::Replay => {
            let replay = options
                .test
                .replay
                .as_ref()
                .ok_or_else(|| CliError::usage("usage: tua replay SCENARIO [options]"))?;
            crate::replay::run(cwd.as_ref(), replay)
        }
        CommandName::Test => {
            let loaded =
                tua_core::load_config_from_dir(&cwd).map_err(CliError::from_config_error)?;
            crate::testing::run_tests(cwd.as_ref(), loaded, &options.test)
        }
        CommandName::DialogueExtract => crate::dialogue_extract::run(cwd.as_ref()),
        CommandName::ShaderTools => Ok(crate::shaders::probe_tools().to_string()),
        CommandName::Init => tua_core::init_project(cwd)
            .map(format_init_result)
            .map_err(CliError::from_config_error),
        CommandName::Actions => crate::github_actions::init_game_workflow(cwd.as_ref()),
        CommandName::Level => {
            crate::level_new::new_level(cwd.as_ref(), &options.level.name, options.level.terrain)
        }
        CommandName::Build => {
            let loaded =
                tua_core::load_config_from_dir(&cwd).map_err(CliError::from_config_error)?;

            run_build_with_cache(
                cwd,
                loaded,
                options.emit_on_error,
                !options.no_cache,
                options.build_report,
            )
        }
        CommandName::Package => {
            let loaded =
                tua_core::load_config_from_dir(&cwd).map_err(CliError::from_config_error)?;

            run_package(cwd, loaded, &options.package)
        }
        CommandName::Traceback => {
            let loaded =
                tua_core::load_config_from_dir(&cwd).map_err(CliError::from_config_error)?;

            run_traceback(cwd, loaded, options)
        }
        CommandName::Check => {
            if let Some(path) = &options.check_path {
                if options.love_executable.is_some() {
                    return Err(CliError::usage("`--love` is a project check option"));
                }
                return crate::check::check_standalone(cwd.as_ref(), path, options.deny_warnings);
            }
            let loaded =
                tua_core::load_config_from_dir(&cwd).map_err(CliError::from_config_error)?;

            run_check(
                cwd,
                loaded,
                options.deny_warnings,
                options.love_executable.as_deref(),
            )
        }
        CommandName::Fmt => {
            let loaded =
                tua_core::load_config_from_dir(&cwd).map_err(CliError::from_config_error)?;

            run_fmt(
                cwd,
                loaded,
                options.fmt_check,
                &options.fmt_paths,
                options.fmt_stdin_filepath.as_deref(),
                options.select_luau,
            )
        }
        CommandName::Lint => {
            let loaded =
                tua_core::load_config_from_dir(&cwd).map_err(CliError::from_config_error)?;

            run_lint(cwd, loaded, options.lint_strict)
        }
        CommandName::Watch => {
            run_watch_command(cwd)?;

            Ok("watch stopped".to_owned())
        }
        CommandName::Dev => {
            let loaded =
                tua_core::load_config_from_dir(&cwd).map_err(CliError::from_config_error)?;
            run_dev(cwd, loaded, options.love_executable, options.dev_no_launch)?;

            Ok("dev stopped".to_owned())
        }
        CommandName::Lsp => {
            run_lsp_command()?;

            Ok("lsp stopped".to_owned())
        }
        CommandName::Api | CommandName::Mcp => Err(CliError::usage(
            "stdio protocol commands must be run through the tua executable",
        )),
    }
}

pub fn run_watch_command(cwd: impl AsRef<Path>) -> Result<(), CliError> {
    let loaded = tua_core::load_config_from_dir(&cwd).map_err(CliError::from_config_error)?;

    run_watch(cwd, loaded)
}

pub fn run_lsp_command() -> Result<(), CliError> {
    tua_lsp::run_stdio_with_shader_validator(Box::new(crate::shaders::ProjectShaderValidator::new(
        None,
    )))
    .map_err(|source| CliError::usage(format!("failed to run tua lsp: {source}")))
}

fn format_init_result(result: tua_core::InitResult) -> String {
    let mut lines = vec!["initialized tua project".to_owned()];

    if result.config_created {
        lines.push("created tua.toml".to_owned());
    } else {
        lines.push("tua.toml already exists; left unchanged".to_owned());
    }

    if result.source_created {
        lines.push("created src/".to_owned());
    } else {
        lines.push("src/ already exists".to_owned());
    }

    let main = result
        .main_path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    if result.main_created {
        lines.push(format!("created src/{main}"));
    } else {
        lines.push(format!("src/{main} already exists; left unchanged"));
    }

    if result.gitignore_created {
        lines.push("created .gitignore with Tua-generated folders".to_owned());
    } else if result.gitignore_updated {
        lines.push("updated .gitignore with Tua-generated folders".to_owned());
    } else {
        lines.push(".gitignore already covers Tua-generated folders; left unchanged".to_owned());
    }

    lines.join("\n")
}

#[cfg(test)]
mod tests;
