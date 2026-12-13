use std::collections::BTreeSet;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use crate::diagnostics::sorted_diagnostics;
use crate::error::CliError;
use crate::source::{
    discover_project_files, io_diagnostic, read_source_file, SourceFile, SourceKind,
};
use tua_core::{
    format_source, path_security::reject_symlink_path, Diagnostic, FormatOptions, LoadedConfig,
    ParsedLanguage, ProjectLanguage, ProjectSourceKind, ProjectWorkspace,
};

pub(crate) fn run_fmt(
    cwd: impl AsRef<Path>,
    loaded: LoadedConfig,
    check: bool,
    paths: &[PathBuf],
    stdin_filepath: Option<&Path>,
    select_luau: bool,
) -> Result<String, CliError> {
    let cwd = cwd.as_ref();
    let workspace = ProjectWorkspace::from_loaded(cwd, loaded);
    let options = workspace.config().format.options();
    if let Some(path) = stdin_filepath {
        if !paths.is_empty() {
            return Err(CliError::usage(
                "stdin formatting cannot be combined with file paths",
            ));
        }
        let path = explicit_path(cwd, &workspace, path)?;
        let mut source = String::new();
        let limit = tua_core::input_limits::MAX_SOURCE_BYTES;
        io::stdin()
            .take(limit as u64 + 1)
            .read_to_string(&mut source)
            .map_err(|error| CliError::usage(format!("cannot read formatter stdin: {error}")))?;
        if source.len() > limit {
            return Err(CliError::usage("formatter stdin exceeds source byte limit"));
        }
        let formatted = format_workspace_source(&workspace, &path, &source, &options, select_luau)
            .map_err(|errors| {
                CliError::from_diagnostics("format failed", sorted_diagnostics(errors))
            })?;
        if check {
            if formatted != source {
                return Err(CliError::usage(format_check_message(cwd, &[path])));
            }
            return Ok(String::new());
        }
        return Ok(formatted);
    }
    let source_files = if paths.is_empty() {
        discover_project_files(&workspace, true, &[]).map_err(|error| {
            CliError::from_diagnostics("failed to discover source files", vec![error])
        })?
    } else {
        let mut selected = BTreeSet::new();
        for path in paths {
            let path = explicit_path(cwd, &workspace, path)?;
            if !path.is_file() {
                return Err(CliError::usage(format!(
                    "formatter path is not a file: {}",
                    path.display()
                )));
            }
            selected.insert(path);
        }
        selected
            .into_iter()
            .map(|path| SourceFile {
                path,
                kind: SourceKind::Tua,
            })
            .collect()
    };
    if paths.is_empty() {
        if let Some(diagnostic) = source_files
            .iter()
            .find_map(|file| workspace.luau_adoption_diagnostic(&file.path))
        {
            return Err(CliError::from_diagnostics(
                "format requires Luau migration",
                vec![diagnostic],
            ));
        }
    }
    let mut diagnostics = Vec::new();
    let mut changed = Vec::new();
    let mut formatted_count = 0usize;

    for source_file in source_files {
        if !matches!(source_file.kind, SourceKind::Tua | SourceKind::Dialogue) {
            continue;
        }

        formatted_count += 1;
        let source = match read_source_file(&source_file.path) {
            Ok(source) => source,
            Err(diagnostic) => {
                diagnostics.push(diagnostic);
                continue;
            }
        };
        let formatted = match format_workspace_source(
            &workspace,
            &source_file.path,
            &source,
            &options,
            select_luau,
        ) {
            Ok(formatted) => formatted,
            Err(mut source_diagnostics) => {
                diagnostics.append(&mut source_diagnostics);
                continue;
            }
        };

        if formatted == source {
            continue;
        }

        changed.push(source_file.path.clone());
        if !check {
            if let Err(message) = reject_symlink_path(workspace.root(), &source_file.path) {
                diagnostics.push(io_diagnostic(
                    &source_file.path,
                    io::Error::new(io::ErrorKind::InvalidInput, message),
                ));
                continue;
            }
            if let Err(source) = crate::atomic_fs::write(&source_file.path, formatted) {
                diagnostics.push(io_diagnostic(&source_file.path, source));
            }
        }
    }

    if !diagnostics.is_empty() {
        return Err(CliError::from_diagnostics(
            "format failed",
            sorted_diagnostics(diagnostics),
        ));
    }

    if check && !changed.is_empty() {
        return Err(CliError::usage(format_check_message(cwd, &changed)));
    }

    if check {
        Ok(format!("checked formatting for {formatted_count} file(s)"))
    } else {
        Ok(format!("formatted {formatted_count} file(s)"))
    }
}

fn format_workspace_source(
    workspace: &ProjectWorkspace,
    path: &Path,
    source: &str,
    options: &FormatOptions,
    select_luau: bool,
) -> Result<String, Vec<Diagnostic>> {
    let adopted = workspace.config().language == ProjectLanguage::Luau
        && workspace.source_classification(path).is_typed();
    let standalone =
        !workspace.config_found() && tua_core::config::is_explicit_loose_luau(path, select_luau);
    if adopted || standalone {
        #[cfg(feature = "luau-migration-spike")]
        return tua_core::formatter::format_luau_source(path, source, options);
        #[cfg(not(feature = "luau-migration-spike"))]
        return Err(vec![Diagnostic::error(
            path,
            1,
            1,
            "This build does not include the native Luau formatter",
        )]);
    }
    if let Some(diagnostic) = workspace.luau_adoption_diagnostic(path) {
        return Err(vec![diagnostic]);
    }
    if select_luau {
        return Err(vec![Diagnostic::error(
            path,
            1,
            1,
            "Luau formatting requires an adopted typed source or a standalone .tua or .luau file",
        )]);
    }
    let language = match workspace.source_classification(path) {
        ProjectSourceKind::Lua => ParsedLanguage::Lua,
        ProjectSourceKind::Dialogue => ParsedLanguage::Tua,
        _ => {
            return Err(vec![Diagnostic::error(
                path,
                1,
                1,
                "Not a formattable source file",
            )])
        }
    };
    format_source(path, source, options, language)
}

fn format_check_message(cwd: &Path, changed: &[PathBuf]) -> String {
    let mut lines = vec!["format check failed; run `tua fmt`".to_owned()];

    for path in changed {
        let display = path
            .strip_prefix(cwd)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        lines.push(format!("would reformat {display}"));
    }

    lines.join("\n")
}

// Explicit Lua harnesses use the same parser/layout and project settings as Tua.
// Validate the lexical path before reading: canonicalizing first would hide a symlink.
fn explicit_path(
    cwd: &Path,
    workspace: &ProjectWorkspace,
    path: &Path,
) -> Result<PathBuf, CliError> {
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        cwd.join(path)
    };
    reject_symlink_path(workspace.root(), &path).map_err(CliError::usage)?;
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("");
    let declared_typed = matches!(extension, "tua" | "luau")
        || (extension == workspace.config().extension
            && !matches!(extension, "lua" | "tdialogue" | ""));
    if declared_typed {
        if let Some(root) =
            tua_core::config::nearest_config_root(&path).filter(|root| *root != workspace.root())
        {
            return Err(CliError::usage(format!(
                "run `tua fmt` from the configured project root: {}",
                root.display()
            )));
        }
    } else if !matches!(extension, "lua" | "tdialogue") {
        return Err(CliError::usage(
            "formatter paths must name a .tua, .luau, .lua, .tdialogue, or configured source file",
        ));
    }
    Ok(path)
}
