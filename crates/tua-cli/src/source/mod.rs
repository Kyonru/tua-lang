use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use tua_core::{AnalysisHost, AnalysisSourceKind, Diagnostic, DiagnosticCode, ProjectWorkspace};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SourceKind {
    Tua,
    Dialogue,
    Asset,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SourceFile {
    pub(crate) path: PathBuf,
    pub(crate) kind: SourceKind,
}

pub(crate) fn discover_build_files(
    source_dir: &Path,
    extension: &str,
    excluded_dir: Option<&Path>,
) -> Result<Vec<SourceFile>, Diagnostic> {
    discover_build_files_with_exclusions(
        source_dir,
        extension,
        &excluded_dir.into_iter().collect::<Vec<_>>(),
    )
}

pub(crate) fn discover_build_files_with_exclusions(
    source_dir: &Path,
    extension: &str,
    excluded_dirs: &[&Path],
) -> Result<Vec<SourceFile>, Diagnostic> {
    discover_classified_files(source_dir, excluded_dirs, |path| {
        SourceKind::for_path(path, extension)
    })
}

fn discover_classified_files(
    source_dir: &Path,
    excluded_dirs: &[&Path],
    classify: impl Fn(&Path) -> SourceKind,
) -> Result<Vec<SourceFile>, Diagnostic> {
    let mut files = Vec::new();

    discover_files_into(
        source_dir,
        excluded_dirs,
        &|path| {
            Some(SourceFile {
                path: path.to_path_buf(),
                kind: classify(path),
            })
        },
        &mut files,
    )?;
    files.sort_by(|left, right| left.path.cmp(&right.path));

    Ok(files)
}

/// Discover project inputs with the same test-root policy for check/build/watch.
pub(crate) fn discover_project_files(
    workspace: &ProjectWorkspace,
    include_tests: bool,
    excluded: &[&Path],
) -> Result<Vec<SourceFile>, Diagnostic> {
    discover_project_inputs(workspace, include_tests, excluded, false)
}

#[cfg(feature = "luau-migration-spike")]
pub(crate) fn discover_project_files_before_generation(
    workspace: &ProjectWorkspace,
    include_tests: bool,
    excluded: &[&Path],
) -> Result<Vec<SourceFile>, Diagnostic> {
    discover_project_inputs(workspace, include_tests, excluded, true)
}

fn discover_project_inputs(
    workspace: &ProjectWorkspace,
    include_tests: bool,
    excluded: &[&Path],
    allow_missing_primary: bool,
) -> Result<Vec<SourceFile>, Diagnostic> {
    let test_root = workspace.test_source_root();
    let mut excluded = excluded.to_vec();
    let metadata = workspace.root().join(".tua");
    let distribution = workspace.root().join("dist");
    if workspace.config().language == tua_core::ProjectLanguage::Luau {
        excluded.extend([metadata.as_path(), distribution.as_path()]);
    }
    if !include_tests {
        if let Some(root) = &test_root {
            excluded.push(root);
        }
    }
    let classify = |path: &Path| {
        // Preserve explicit M1 probe extension discovery until that
        // research interface is retired.
        if workspace.config().language == tua_core::ProjectLanguage::Legacy {
            SourceKind::for_path(path, &workspace.config().extension)
        } else {
            SourceKind::from_project_kind(workspace.source_classification(path))
        }
    };
    let primary = workspace.primary_source_root();
    let mut files = if allow_missing_primary
        && fs::symlink_metadata(primary).is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
    {
        Vec::new()
    } else {
        discover_classified_files(primary, &excluded, classify)?
    };
    if include_tests {
        if let Some(root) = &test_root {
            if !root.starts_with(workspace.primary_source_root()) {
                files.extend(discover_classified_files(root, &excluded, classify)?);
            }
        }
    }
    files.retain(|file| {
        !workspace.is_type_library_path(&file.path)
            && (include_tests || workspace.is_production_path(&file.path))
    });
    if workspace.config().language == tua_core::ProjectLanguage::Luau {
        files.retain(|file| {
            file.path != workspace.primary_output_root().join(".tuahotreload")
                && file.path != workspace.primary_output_root().join(".tuahotreload.tmp")
        });
        // In-place generated files are not authored inputs. Admit edited
        // artifacts as files so collision planning cannot overwrite them.
        use tua_core::project_model::output_ownership::{ProjectOutputOwnership, MANIFEST};
        if let Some(ownership) = ProjectOutputOwnership::load(workspace).map_err(|error| {
            io_diagnostic(&workspace.primary_output_root().join(MANIFEST), error)
        })? {
            let manifest = ownership.manifest_path();
            let mut admitted = Vec::with_capacity(files.len());
            for file in files {
                if file.path == manifest
                    || ownership
                        .is_owned_unchanged(&file.path)
                        .map_err(|error| io_diagnostic(&file.path, error))?
                {
                    continue;
                }
                admitted.push(file);
            }
            files = admitted;
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    files.dedup_by(|a, b| a.path == b.path);
    Ok(files)
}

/// Output-only authored Lua is analysis input, not an emission/copy unit.
/// The exact build manifest is the authority; never admit generated files.
pub(crate) fn authored_output_lua_paths(
    workspace: &ProjectWorkspace,
) -> Result<Vec<PathBuf>, Diagnostic> {
    use tua_core::project_model::output_ownership::{ProjectOutputOwnership, MANIFEST};
    let manifest = workspace.primary_output_root().join(MANIFEST);
    match ProjectOutputOwnership::load(workspace)
        .map_err(|error| io_diagnostic(&manifest, error))?
    {
        Some(ownership) => ownership
            .authored_lua_paths(workspace)
            .map_err(|error| io_diagnostic(&manifest, error)),
        None => Ok(Vec::new()),
    }
}

pub(crate) fn read_source_file(path: &Path) -> Result<String, Diagnostic> {
    tua_core::input_limits::read_source(path).map_err(|source| io_diagnostic(path, source))
}

pub(crate) fn load_type_libraries(
    host: &mut AnalysisHost,
    workspace: &ProjectWorkspace,
) -> Vec<Diagnostic> {
    load_type_libraries_with_paths(host, workspace).0
}

pub(crate) fn load_type_libraries_with_paths(
    host: &mut AnalysisHost,
    workspace: &ProjectWorkspace,
) -> (Vec<Diagnostic>, std::collections::BTreeSet<PathBuf>) {
    host.set_type_libraries(workspace.type_libraries().iter().cloned());

    let mut diagnostics = Vec::new();
    let mut admitted = std::collections::BTreeSet::new();

    for library in workspace.type_libraries() {
        let paths = match discover_lua_files(library.root()) {
            Ok(paths) => paths,
            Err(diagnostic) => {
                diagnostics.push(diagnostic);
                continue;
            }
        };

        for path in paths {
            match read_source_file(&path) {
                Ok(source) => {
                    admitted.insert(path.clone());
                    host.set_file_with_kind(path, source, AnalysisSourceKind::Lua);
                }
                Err(diagnostic) => diagnostics.push(diagnostic),
            }
        }
    }

    (diagnostics, admitted)
}

pub(crate) fn discover_lua_files(root: &Path) -> Result<Vec<PathBuf>, Diagnostic> {
    let mut paths = Vec::new();

    discover_files_into(
        root,
        &[],
        &|path| has_extension(path, "lua").then(|| path.to_path_buf()),
        &mut paths,
    )?;
    paths.sort();

    Ok(paths)
}

fn discover_files_into<T>(
    dir: &Path,
    excluded_dirs: &[&Path],
    classify_file: &impl Fn(&Path) -> Option<T>,
    files: &mut Vec<T>,
) -> Result<(), Diagnostic> {
    let entries = fs::read_dir(dir).map_err(|source| io_diagnostic(dir, source))?;

    for entry in entries {
        let entry = entry.map_err(|source| io_diagnostic(dir, source))?;
        let path = entry.path();
        // Atomic compiler publication can be observed by an in-place
        // watcher between create and rename. These reserved temporary
        // names are never inputs, irrespective of the source suffix.
        if path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with(".tua-stage-"))
        {
            continue;
        }
        let file_type = match entry.file_type() {
            Ok(kind) => kind,
            Err(source) if source.kind() == io::ErrorKind::NotFound => continue,
            Err(source) => return Err(io_diagnostic(&path, source)),
        };

        if file_type.is_dir() {
            if is_vcs_metadata_dir(&path) {
                continue;
            }

            if excluded_dirs
                .iter()
                .any(|excluded| paths_same_location(&path, excluded))
            {
                continue;
            }

            discover_files_into(&path, excluded_dirs, classify_file, files)?;
        } else if file_type.is_file() {
            if let Some(file) = classify_file(&path) {
                files.push(file);
            }
        }
    }

    Ok(())
}

fn is_vcs_metadata_dir(path: &Path) -> bool {
    path.file_name()
        .and_then(|value| value.to_str())
        .is_some_and(|value| matches!(value, ".git" | ".hg" | ".svn"))
}

impl SourceKind {
    pub(crate) fn is_compiled(self) -> bool {
        matches!(self, Self::Tua | Self::Dialogue)
    }
    pub(crate) fn for_path(path: &Path, extension: &str) -> Self {
        Self::from_project_kind(tua_core::classify_source_path(
            path,
            tua_core::ProjectLanguage::Legacy,
            extension,
        ))
    }

    fn from_project_kind(kind: tua_core::ProjectSourceKind) -> Self {
        match kind {
            tua_core::ProjectSourceKind::Typed | tua_core::ProjectSourceKind::Declaration => {
                Self::Tua
            }
            tua_core::ProjectSourceKind::Dialogue => Self::Dialogue,
            tua_core::ProjectSourceKind::Lua
            | tua_core::ProjectSourceKind::Configuration
            | tua_core::ProjectSourceKind::Other => Self::Asset,
        }
    }
}

pub(crate) fn paths_same_location(left: &Path, right: &Path) -> bool {
    match (fs::canonicalize(left), fs::canonicalize(right)) {
        (Ok(left), Ok(right)) => left == right,
        _ => normalize_path(left) == normalize_path(right),
    }
}

fn normalize_path(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();

    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other.as_os_str()),
        }
    }

    normalized
}

fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension()
        .and_then(|value| value.to_str())
        .is_some_and(|value| value == extension)
}

pub(crate) fn io_diagnostic(path: &Path, source: io::Error) -> Diagnostic {
    Diagnostic::error(path, 1, 1, source.to_string()).with_code(DiagnosticCode::EMIT_IO)
}
