#[cfg(feature = "luau-migration-spike")]
mod api;
mod args;
mod asset_pipeline;
mod atomic_fs;
mod build;
mod build_info;
mod check;
mod command;
mod dev;
mod diagnostics;
mod dialogue_extract;
mod error;
mod formatter;
mod github_actions;
mod linter;
mod love;
mod package;
mod shaders;
mod source;
mod source_map;
mod testing;
mod traceback;
mod watch;

#[cfg(feature = "luau-migration-spike")]
pub use api::{run_api_command, run_mcp_command};
pub use args::{
    command_help, parse_args, version_text, CliAction, CommandName, CommandOptions, HELP,
};
pub use build_info::{build_info, BuildInfo};
pub use command::{run_command, run_lsp_command, run_watch_command};
pub use error::CliError;
#[cfg(not(feature = "luau-migration-spike"))]
pub use run_api_command as run_mcp_command;
pub use testing::TestOptions;

#[cfg(not(feature = "luau-migration-spike"))]
pub fn run_api_command(_workspace: impl AsRef<std::path::Path>) -> Result<(), CliError> {
    Err(CliError::usage(
        "API and MCP require the pinned Luau analyzer",
    ))
}
