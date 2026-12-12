use std::env;
use std::process::ExitCode;

use tua_cli::{
    command_help, parse_args, run_api_command, run_command, run_lsp_command, run_mcp_command,
    run_watch_command, version_text, CliAction, CommandName, HELP,
};

const CLI_STACK_SIZE: usize = 8 * 1024 * 1024;

fn main() -> ExitCode {
    let command = std::thread::Builder::new()
        .name("tua-main".to_owned())
        .stack_size(CLI_STACK_SIZE)
        .spawn(run_main);

    match command {
        Ok(command) => command.join().unwrap_or(ExitCode::FAILURE),
        Err(error) => {
            eprintln!("error: failed to start tua command thread: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run_main() -> ExitCode {
    match parse_args(env::args().skip(1)) {
        #[cfg(feature = "luau-migration-spike")]
        Ok(CliAction::Command { name, .. })
            if tua_core::analysis::luau_spike::enabled()
                && !matches!(name, CommandName::Check | CommandName::Lsp) =>
        {
            eprintln!("Luau migration spike supports only check and the explicit LSP probe; no build or runtime operations are available in this experimental mode");
            ExitCode::FAILURE
        }
        Ok(CliAction::Help) => {
            print!("{HELP}");
            ExitCode::SUCCESS
        }
        Ok(CliAction::CommandHelp(command)) => {
            print!("{}", command_help(command));
            ExitCode::SUCCESS
        }
        Ok(CliAction::VersionJson) => {
            println!(
                "{}",
                serde_json::to_string(&tua_cli::build_info()).expect("serializable build info")
            );
            ExitCode::SUCCESS
        }
        Ok(CliAction::Version) => {
            println!("{}", version_text());
            ExitCode::SUCCESS
        }
        Ok(CliAction::Command {
            name: CommandName::Watch,
            ..
        }) => match env::current_dir() {
            Ok(cwd) => match run_watch_command(cwd) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("{}", error.format_stderr());
                    ExitCode::FAILURE
                }
            },
            Err(error) => {
                eprintln!("error: failed to read current directory: {error}");
                ExitCode::FAILURE
            }
        },
        Ok(CliAction::Command {
            name: CommandName::Lsp,
            ..
        }) => match run_lsp_command() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{}", error.format_stderr());
                ExitCode::FAILURE
            }
        },
        Ok(CliAction::Command { name, options })
            if matches!(name, CommandName::Api | CommandName::Mcp) =>
        {
            let workspace = match options.workspace {
                Some(workspace) => workspace,
                None => match env::current_dir() {
                    Ok(workspace) => workspace,
                    Err(error) => {
                        eprintln!("error: failed to read current directory: {error}");
                        return ExitCode::FAILURE;
                    }
                },
            };
            match if name == CommandName::Api {
                run_api_command(workspace)
            } else {
                run_mcp_command(workspace)
            } {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("{}", error.format_stderr());
                    ExitCode::FAILURE
                }
            }
        }
        Ok(CliAction::Command { name, options }) => match env::current_dir() {
            Ok(cwd) => {
                let raw_output = name == CommandName::Traceback
                    || (name == CommandName::Fmt && options.fmt_stdin_filepath.is_some());
                match run_command(name, options, cwd) {
                    Ok(message) => {
                        if raw_output {
                            print!("{message}");
                        } else {
                            println!("{message}");
                        }

                        ExitCode::SUCCESS
                    }
                    Err(error) => {
                        eprintln!("{}", error.format_stderr());
                        ExitCode::FAILURE
                    }
                }
            }
            Err(error) => {
                eprintln!("error: failed to read current directory: {error}");
                ExitCode::FAILURE
            }
        },
        Err(error) => {
            eprintln!("{}", error.format_stderr());
            eprintln!();
            eprintln!("Run `tua --help` for usage.");
            ExitCode::FAILURE
        }
    }
}
