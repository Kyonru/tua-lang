//! `tua package`: build the project and package the output for players.
//!
//! The `.love` archive is always written. Fused desktop builds and the web
//! player use runtimes supplied by the developer, so packaging never downloads
//! anything.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};
use tua_core::{LoadedConfig, PackagePipelineConfig, ProjectWorkspace, CONFIG_FILE};

use crate::build::run_build;
use crate::error::CliError;
use tua_core::path_security::reject_symlink_path;

mod zip;

/// Where packages are written, relative to the project root.
const DIST_DIRECTORY: &str = "dist";

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum PackageTarget {
    #[default]
    Love,
    Windows,
    Macos,
    Web,
    Custom(String),
}

impl PackageTarget {
    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value {
            "love" => Some(Self::Love),
            "windows" => Some(Self::Windows),
            "macos" => Some(Self::Macos),
            "web" => Some(Self::Web),
            other if other.starts_with("custom:") && other.len() > "custom:".len() => {
                Some(Self::Custom(other["custom:".len()..].to_owned()))
            }
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PackageOptions {
    pub target: PackageTarget,
    pub list_targets: bool,
    pub love: Option<PathBuf>,
    pub web_player: Option<PathBuf>,
    pub name: Option<String>,
    pub identifier: Option<String>,
}

pub(crate) fn run_package(
    cwd: impl AsRef<Path>,
    loaded: LoadedConfig,
    options: &PackageOptions,
) -> Result<String, CliError> {
    let cwd = cwd.as_ref();
    let workspace = ProjectWorkspace::from_loaded(cwd, loaded.clone());
    if options.list_targets {
        let targets = workspace.config().package_pipelines.iter().map(|pipeline| {
            serde_json::json!({
                "target": format!("custom:{}", pipeline.name),
                "label": if pipeline.label.is_empty() { &pipeline.name } else { &pipeline.label },
                "description": "Custom pipeline from tua.toml",
            })
        }).collect::<Vec<_>>();
        return serde_json::to_string(&targets)
            .map_err(|error| CliError::usage(format!("cannot list package targets: {error}")));
    }
    if let PackageTarget::Custom(target) = &options.target {
        if !workspace
            .config()
            .package_pipelines
            .iter()
            .any(|pipeline| pipeline.name == *target)
        {
            return Err(CliError::usage(format!(
                "unknown custom package target `{target}`; configure it in [[package_pipelines]]"
            )));
        }
    }
    let target_runtime = match &options.target {
        PackageTarget::Love => None,
        PackageTarget::Windows | PackageTarget::Macos => Some(
            options
                .love
                .clone()
                .ok_or_else(|| missing_runtime(&options.target))?,
        ),
        PackageTarget::Web => Some(
            options
                .web_player
                .clone()
                .ok_or_else(|| missing_runtime(&options.target))?,
        ),
        PackageTarget::Custom(_) => None,
    };

    let (message, exclusions) = if crate::build::has_model_pipelines(workspace.config())
        && crate::source::paths_same_location(
            workspace.primary_source_root(),
            workspace.primary_output_root(),
        ) {
        let outcome = crate::build::build_project_excluding(cwd, loaded, false, &[], false, None)?;
        if crate::build::has_errors(&outcome.diagnostics) {
            return Err(CliError::from_diagnostics(
                "project build failed",
                outcome.diagnostics,
            ));
        }
        (
            crate::build::format_success("built", outcome.emitted, outcome.diagnostics),
            outcome.package_exclusions,
        )
    } else {
        (run_build(cwd, loaded, false)?, BTreeSet::new())
    };
    let mut lines = vec![message];
    let name = package_name(options.name.as_deref(), workspace.root());
    let dist = workspace.root().join(DIST_DIRECTORY);
    let out_dir = workspace.primary_output_root().to_path_buf();
    let extension = workspace.config().extension.clone();

    let archive = love_archive(
        &out_dir,
        &extension,
        workspace.config().language,
        &dist,
        &exclusions,
    )?;
    check_package_path(workspace.root(), &dist)?;
    fs::create_dir_all(&dist).map_err(|error| io_error(&dist, error))?;
    let love_path = dist.join(format!("{name}.love"));
    check_package_path(workspace.root(), &love_path)?;
    crate::atomic_fs::write(&love_path, &archive).map_err(|error| io_error(&love_path, error))?;
    lines.push(format!(
        "packaged {} ({})",
        display(cwd, &love_path),
        human_size(archive.len())
    ));

    match (&options.target, target_runtime) {
        (PackageTarget::Windows, Some(runtime)) => {
            let directory = fuse_windows(&runtime, &archive, workspace.root(), &dist, &name)?;
            lines.push(format!("packaged {}", display(cwd, &directory)));
        }
        (PackageTarget::Macos, Some(runtime)) => {
            let identifier = options
                .identifier
                .clone()
                .unwrap_or_else(|| format!("io.tua.{}", slug(&name)));
            let app = fuse_macos(
                &runtime,
                &archive,
                workspace.root(),
                &dist,
                &name,
                &identifier,
            )?;
            lines.push(format!("packaged {}", display(cwd, &app)));
            lines.push(macos_signing_note(&app));
            if options.identifier.is_none() {
                lines.push(format!(
                    "note: the bundle identifier defaults to {identifier}; pass --identifier to use your own"
                ));
            }
        }
        (PackageTarget::Web, Some(player)) => {
            let directory = package_web(&player, &archive, workspace.root(), &dist, &name)?;
            lines.push(format!("packaged {}", display(cwd, &directory)));
        }
        (PackageTarget::Custom(target), _) => {
            let pipeline = workspace.config().package_pipelines.iter()
                .find(|pipeline| pipeline.name == *target)
                .ok_or_else(|| CliError::usage(format!("unknown custom package target `{target}`; configure it in [[package_pipelines]]")))?;
            let directory = package_custom(
                pipeline,
                &love_path,
                workspace.root(),
                &out_dir,
                &dist,
                &name,
            )?;
            lines.push(format!("packaged {}", display(cwd, &directory)));
        }
        _ => {}
    }

    Ok(lines.join("\n"))
}

fn missing_runtime(target: &PackageTarget) -> CliError {
    let hint = match target {
        PackageTarget::Windows => {
            "download the 64-bit zipped LOVE 11.5 for Windows from https://love2d.org, extract it, and pass its directory, which contains love.exe"
        }
        PackageTarget::Macos => {
            "download LOVE 11.5 for macOS from https://love2d.org and pass its love.app"
        }
        PackageTarget::Web => {
            return CliError::usage("`--target web` needs `--web-player PATH`: download the LÖVE 11.5 standalone player from https://github.com/2dengine/love.js and pass its root directory");
        }
        PackageTarget::Love | PackageTarget::Custom(_) => unreachable!("this target needs no supplied runtime"),
    };
    CliError::usage(format!("`--target` needs `--love PATH`: {hint}"))
}

const WEB_PLAYER_FILES: [&str; 8] = [
    "player.js",
    "style.css",
    "license.txt",
    "11.5/love.js",
    "11.5/love.wasm",
    "11.5/license.txt",
    "lua/normalize1.lua",
    "lua/normalize2.lua",
];

/// Pair the archive with the LÖVE 11.5 standalone player. Only the known
/// runtime files are copied; a supplied player directory may also contain
/// games, repository metadata, or other files that must stay out of the build.
fn package_web(
    player: &Path,
    archive: &[u8],
    project_root: &Path,
    dist: &Path,
    name: &str,
) -> Result<PathBuf, CliError> {
    for relative in WEB_PLAYER_FILES {
        let source = player.join(relative);
        reject_symlink_path(player, &source).map_err(CliError::usage)?;
        if !source.is_file() {
            return Err(CliError::usage(format!(
                "{} is missing; pass the root of the 2dengine LÖVE 11.5 standalone player",
                source.display()
            )));
        }
    }
    let destination = dist.join("web").join(name);
    check_package_path(project_root, &destination)?;
    let stage = crate::atomic_fs::DirectoryStage::new(&destination)
        .map_err(|error| io_error(&destination, error))?;
    for relative in WEB_PLAYER_FILES {
        let source = player.join(relative);
        let target = stage.path().join(relative);
        fs::create_dir_all(target.parent().expect("runtime file has a parent"))
            .map_err(|error| io_error(&target, error))?;
        fs::copy(&source, &target).map_err(|error| io_error(&source, error))?;
    }
    for optional in [".htaccess", "readme.md"] {
        let source = player.join(optional);
        if source.is_file() {
            reject_symlink_path(player, &source).map_err(CliError::usage)?;
            fs::copy(&source, stage.path().join(optional))
                .map_err(|error| io_error(&source, error))?;
        }
    }
    if !stage.path().join(".htaccess").exists() {
        fs::write(stage.path().join(".htaccess"), WEB_APACHE_HEADERS)
            .map_err(|error| io_error(stage.path(), error))?;
    }
    fs::write(stage.path().join("_headers"), WEB_STATIC_HOST_HEADERS)
        .map_err(|error| io_error(stage.path(), error))?;
    let game_file = format!("game-{:x}.love", Sha256::digest(archive));
    fs::write(stage.path().join(&game_file), archive)
        .map_err(|error| io_error(stage.path(), error))?;
    fs::write(
        stage.path().join("index.html"),
        web_index_html(name, &game_file),
    )
    .map_err(|error| io_error(stage.path(), error))?;
    fs::write(stage.path().join("README.txt"), WEB_HOSTING_README)
        .map_err(|error| io_error(stage.path(), error))?;
    check_package_path(project_root, &destination)?;
    stage
        .publish(&destination)
        .map_err(|error| io_error(&destination, error))?;
    Ok(destination)
}

fn web_index_html(name: &str, game_file: &str) -> String {
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n<title>{}</title>\n<link rel=\"stylesheet\" href=\"style.css\">\n</head>\n<body>\n<canvas id=\"canvas\" tabindex=\"0\"></canvas>\n<div id=\"spinner\" class=\"pending\" role=\"status\" aria-label=\"Loading game\"></div>\n<script src=\"player.js?g={game_file}&amp;v=11.5\"></script>\n</body>\n</html>\n",
        xml_escape(name),
    )
}

const WEB_APACHE_HEADERS: &str = include_str!("web_apache.htaccess");
const WEB_STATIC_HOST_HEADERS: &str = include_str!("web_static_headers.txt");
const WEB_HOSTING_README: &str = include_str!("web_hosting_readme.txt");

fn package_custom(
    pipeline: &PackagePipelineConfig,
    archive: &Path,
    project_root: &Path,
    build_dir: &Path,
    dist: &Path,
    name: &str,
) -> Result<PathBuf, CliError> {
    let destination = dist.join("custom").join(&pipeline.name).join(name);
    check_package_path(project_root, &destination)?;
    let stage = crate::atomic_fs::DirectoryStage::new(&destination)
        .map_err(|error| io_error(&destination, error))?;
    let configured_program = &pipeline.command[0];
    let program = if Path::new(configured_program).is_absolute() {
        PathBuf::from(configured_program)
    } else if configured_program.contains('/') || configured_program.contains('\\') {
        project_root.join(configured_program)
    } else {
        PathBuf::from(configured_program)
    };
    let arguments = pipeline.command[1..]
        .iter()
        .map(|argument| {
            package_argument(
                argument,
                archive,
                stage.path(),
                build_dir,
                project_root,
                name,
                &pipeline.name,
            )
        })
        .collect::<Vec<_>>();
    let mut child = Command::new(&program)
        .args(arguments)
        .current_dir(project_root)
        .env("TUA_PACKAGE_ARCHIVE", archive)
        .env("TUA_PACKAGE_OUTPUT_DIR", stage.path())
        .env("TUA_PACKAGE_BUILD_DIR", build_dir)
        .env("TUA_PACKAGE_PROJECT_ROOT", project_root)
        .env("TUA_PACKAGE_NAME", name)
        .env("TUA_PACKAGE_TARGET", &pipeline.name)
        .spawn()
        .map_err(|error| {
            CliError::usage(format!(
                "package pipeline `{}` could not start `{}`: {error}",
                pipeline.name,
                program.display()
            ))
        })?;
    let deadline = Instant::now() + Duration::from_millis(pipeline.timeout_ms);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(CliError::usage(format!(
                    "package pipeline `{}` timed out after {} ms",
                    pipeline.name, pipeline.timeout_ms
                )));
            }
            Ok(None) => thread::sleep(Duration::from_millis(20)),
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(CliError::usage(format!(
                    "package pipeline `{}` failed while waiting: {error}",
                    pipeline.name
                )));
            }
        }
    };
    if !status.success() {
        return Err(CliError::usage(format!(
            "package pipeline `{}` exited with {status}",
            pipeline.name
        )));
    }
    let output_metadata =
        fs::symlink_metadata(stage.path()).map_err(|error| io_error(stage.path(), error))?;
    if !output_metadata.file_type().is_dir() {
        return Err(CliError::usage(format!(
            "package pipeline `{}` replaced its output directory",
            pipeline.name
        )));
    }
    if fs::read_dir(stage.path())
        .map_err(|error| io_error(stage.path(), error))?
        .next()
        .is_none()
    {
        return Err(CliError::usage(format!(
            "package pipeline `{}` left TUA_PACKAGE_OUTPUT_DIR empty",
            pipeline.name
        )));
    }
    check_package_path(project_root, &destination)?;
    stage
        .publish(&destination)
        .map_err(|error| io_error(&destination, error))?;
    Ok(destination)
}

fn package_argument(
    argument: &str,
    archive: &Path,
    output: &Path,
    build: &Path,
    root: &Path,
    name: &str,
    target: &str,
) -> OsString {
    match argument {
        "{archive}" => archive.as_os_str().to_owned(),
        "{output}" => output.as_os_str().to_owned(),
        "{build}" => build.as_os_str().to_owned(),
        "{root}" => root.as_os_str().to_owned(),
        "{name}" => OsString::from(name),
        "{target}" => OsString::from(target),
        _ => OsString::from(argument),
    }
}

/// The `.love` archive for the build output: every output file except source
/// maps, Tua sources, configuration, packages, and hidden files.
fn love_archive(
    out_dir: &Path,
    extension: &str,
    language: tua_core::ProjectLanguage,
    dist: &Path,
    exclusions: &BTreeSet<PathBuf>,
) -> Result<Vec<u8>, CliError> {
    if !out_dir.join("main.lua").is_file() {
        return Err(CliError::usage(format!(
            "{} has no main.lua; LOVE starts a game from main.lua at the root of the output",
            out_dir.display()
        )));
    }
    let mut entries = Vec::new();
    collect_entries(out_dir, out_dir, extension, language, dist, &mut entries)
        .map_err(|error| io_error(out_dir, error))?;
    entries.retain(|(_, path)| path.as_ref().is_none_or(|path| !exclusions.contains(path)));
    entries.sort();

    // A successful separate-output build publishes its exact current inventory.
    // Do not ship leftovers from older builds, including pre-manifest builds.
    if out_dir.join(crate::build::ownership::MANIFEST).exists() {
        let owned =
            crate::build::ownership::load(out_dir).map_err(|error| io_error(out_dir, error))?;
        entries.retain(|(name, path)| path.is_none() || owned.contains_key(name));
    }

    let mut archive = zip::ZipWriter::new(Vec::new());
    for (name, path) in entries {
        match path {
            None => archive.add_directory(&name),
            Some(path) => {
                let contents = fs::read(&path).map_err(|error| io_error(&path, error))?;
                archive.add_file(&name, &contents)
            }
        }
        .map_err(|error| io_error(out_dir, error))?;
    }
    archive.finish().map_err(|error| io_error(out_dir, error))
}

type Entry = (String, Option<PathBuf>);

fn collect_entries(
    root: &Path,
    directory: &Path,
    extension: &str,
    language: tua_core::ProjectLanguage,
    dist: &Path,
    entries: &mut Vec<Entry>,
) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let file_name = entry.file_name().to_string_lossy().into_owned();
        let file_type = entry.file_type()?;
        if file_name.starts_with('.')
            || file_name == "__tua_saves"
            || (directory == root && file_type.is_dir() && file_name == "shader-graphs")
            || crate::source::is_shader_layout(&path)
            || file_type.is_symlink()
            || path == dist
        {
            continue;
        }
        let relative = path
            .strip_prefix(root)
            .expect("walk stays under root")
            .components()
            .map(|component| component.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        if file_type.is_dir() {
            entries.push((format!("{relative}/"), None));
            collect_entries(root, &path, extension, language, dist, entries)?;
        } else if !is_excluded_file(&file_name, extension, language) {
            entries.push((relative, Some(path)));
        }
    }
    Ok(())
}

fn is_excluded_file(file_name: &str, extension: &str, language: tua_core::ProjectLanguage) -> bool {
    if language == tua_core::ProjectLanguage::Luau
        && matches!(
            tua_core::classify_source_path(Path::new(file_name), language, extension),
            tua_core::ProjectSourceKind::Typed
                | tua_core::ProjectSourceKind::Declaration
                | tua_core::ProjectSourceKind::Dialogue
                | tua_core::ProjectSourceKind::Configuration
        )
    {
        return true;
    }
    file_name == crate::dev::RUNTIME_FILE
        || file_name.ends_with(".lua.map")
        || file_name.ends_with(".lua.map.json")
        || file_name.ends_with(&format!(".{extension}"))
        || file_name == CONFIG_FILE
}

/// A Windows game: `love.exe` with the archive appended, beside the DLLs and
/// license LOVE ships with.
fn fuse_windows(
    runtime: &Path,
    archive: &[u8],
    project_root: &Path,
    dist: &Path,
    name: &str,
) -> Result<PathBuf, CliError> {
    let love_exe = runtime.join("love.exe");
    if !love_exe.is_file() {
        return Err(CliError::usage(format!(
            "{} has no love.exe; pass the extracted LOVE for Windows directory",
            runtime.display()
        )));
    }
    let directory = dist.join("windows").join(name);
    check_package_path(project_root, &directory)?;
    let destination = directory;
    let stage = crate::atomic_fs::DirectoryStage::new(&destination)
        .map_err(|error| io_error(&destination, error))?;
    let directory = stage.path().to_path_buf();

    let mut executable = fs::read(&love_exe).map_err(|error| io_error(&love_exe, error))?;
    executable.extend_from_slice(archive);
    let target = directory.join(format!("{name}.exe"));
    check_package_path(project_root, &target)?;
    fs::write(&target, executable).map_err(|error| io_error(&target, error))?;

    for entry in fs::read_dir(runtime).map_err(|error| io_error(runtime, error))? {
        let entry = entry.map_err(|error| io_error(runtime, error))?;
        let file_name = entry.file_name().to_string_lossy().into_owned();
        let lower = file_name.to_ascii_lowercase();
        if lower.ends_with(".dll") || lower == "license.txt" {
            let target = directory.join(&file_name);
            check_package_path(project_root, &target)?;
            fs::copy(entry.path(), &target).map_err(|error| io_error(&target, error))?;
        }
    }
    check_package_path(project_root, &destination)?;
    stage
        .publish(&destination)
        .map_err(|error| io_error(&destination, error))?;
    Ok(destination)
}

/// A macOS game: a copy of `love.app` that carries the archive in its
/// resources and names the game in its Info.plist.
fn fuse_macos(
    runtime: &Path,
    archive: &[u8],
    project_root: &Path,
    dist: &Path,
    name: &str,
    identifier: &str,
) -> Result<PathBuf, CliError> {
    let plist = runtime.join("Contents/Info.plist");
    if !plist.is_file() {
        return Err(CliError::usage(format!(
            "{} is not a LOVE app bundle; pass the path to love.app",
            runtime.display()
        )));
    }
    let app = dist.join("macos").join(format!("{name}.app"));
    check_package_path(project_root, &app)?;
    let destination = app;
    let stage = crate::atomic_fs::DirectoryStage::new(&destination)
        .map_err(|error| io_error(&destination, error))?;
    let app = stage.path().to_path_buf();
    copy_tree(runtime, &app).map_err(|error| io_error(&app, error))?;

    let resources = app.join("Contents/Resources");
    check_package_path(project_root, &resources)?;
    fs::create_dir_all(&resources).map_err(|error| io_error(&resources, error))?;
    let love_file = resources.join(format!("{name}.love"));
    check_package_path(project_root, &love_file)?;
    fs::write(&love_file, archive).map_err(|error| io_error(&love_file, error))?;

    let plist = app.join("Contents/Info.plist");
    check_package_path(project_root, &plist)?;
    let contents = fs::read_to_string(&plist).map_err(|error| io_error(&plist, error))?;
    fs::write(&plist, game_info_plist(&contents, name, identifier))
        .map_err(|error| io_error(&plist, error))?;
    check_package_path(project_root, &destination)?;
    stage
        .publish(&destination)
        .map_err(|error| io_error(&destination, error))?;
    Ok(destination)
}

/// Rename the bundle and drop LOVE's claim on `.love` files, as the LOVE
/// distribution guide describes.
fn game_info_plist(plist: &str, name: &str, identifier: &str) -> String {
    let plist = replace_plist_string(plist, "CFBundleName", &xml_escape(name));
    let plist = replace_plist_string(&plist, "CFBundleIdentifier", &xml_escape(identifier));
    let plist = remove_plist_key(&plist, "UTExportedTypeDeclarations");
    remove_plist_key(&plist, "CFBundleDocumentTypes")
}

fn replace_plist_string(plist: &str, key: &str, value: &str) -> String {
    let marker = format!("<key>{key}</key>");
    let Some(key_at) = plist.find(&marker) else {
        return plist.to_owned();
    };
    let after_key = key_at + marker.len();
    let Some(open) = plist[after_key..].find("<string>").map(|at| after_key + at) else {
        return plist.to_owned();
    };
    let value_start = open + "<string>".len();
    let Some(close) = plist[value_start..]
        .find("</string>")
        .map(|at| value_start + at)
    else {
        return plist.to_owned();
    };
    format!("{}{value}{}", &plist[..value_start], &plist[close..])
}

fn remove_plist_key(plist: &str, key: &str) -> String {
    let marker = format!("<key>{key}</key>");
    let Some(key_at) = plist.find(&marker) else {
        return plist.to_owned();
    };
    let after_key = key_at + marker.len();
    let Some(open) = plist[after_key..].find("<array>").map(|at| after_key + at) else {
        return plist.to_owned();
    };
    // The value is the next array; nested arrays are balanced.
    let mut depth = 0usize;
    let mut cursor = open;
    while cursor < plist.len() {
        if plist[cursor..].starts_with("<array>") {
            depth += 1;
            cursor += "<array>".len();
        } else if plist[cursor..].starts_with("</array>") {
            depth -= 1;
            cursor += "</array>".len();
            if depth == 0 {
                let start = plist[..key_at].trim_end_matches([' ', '\t']).len();
                let end = plist[cursor..]
                    .find('\n')
                    .map_or(cursor, |newline| cursor + newline);
                return format!("{}{}", &plist[..start], &plist[end..]);
            }
        } else {
            cursor += plist[cursor..].chars().next().map_or(1, char::len_utf8);
        }
    }
    plist.to_owned()
}

fn macos_signing_note(app: &Path) -> String {
    if cfg!(target_os = "macos") {
        let signed = Command::new("codesign")
            .args(["--force", "--deep", "--sign", "-"])
            .arg(app)
            .output()
            .is_ok_and(|output| output.status.success());
        if signed {
            return "signed the app ad hoc so it runs on this Mac; sign and notarize it with your Developer ID before distributing it".to_owned();
        }
    }
    "note: changing love.app invalidates its signature; sign it (codesign) and notarize it before distributing".to_owned()
}

fn copy_tree(source: &Path, target: &Path) -> io::Result<()> {
    fs::create_dir_all(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let from = entry.path();
        let to = target.join(entry.file_name());
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            copy_symlink(&from, &to)?;
        } else if file_type.is_dir() {
            copy_tree(&from, &to)?;
        } else {
            fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn copy_symlink(from: &Path, to: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(fs::read_link(from)?, to)
}

#[cfg(not(unix))]
fn copy_symlink(from: &Path, to: &Path) -> io::Result<()> {
    fs::copy(from, to).map(|_| ())
}

fn package_name(requested: Option<&str>, root: &Path) -> String {
    let raw = requested.map(str::to_owned).unwrap_or_else(|| {
        root.file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "game".to_owned())
    });
    let cleaned = raw
        .chars()
        .map(|character| {
            if character.is_alphanumeric() || matches!(character, '-' | '_' | ' ' | '.') {
                character
            } else {
                '-'
            }
        })
        .collect::<String>();
    let cleaned = cleaned.trim_matches(['.', ' ']).to_owned();
    if cleaned.is_empty() {
        "game".to_owned()
    } else {
        cleaned
    }
}

fn slug(name: &str) -> String {
    let slug = name
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_lowercase();
    if slug.is_empty() {
        "game".to_owned()
    } else {
        slug
    }
}

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn human_size(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KiB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0))
    }
}

fn display(cwd: &Path, path: &Path) -> String {
    path.strip_prefix(cwd).unwrap_or(path).display().to_string()
}

fn io_error(path: &Path, error: io::Error) -> CliError {
    CliError::usage(format!("{}: {error}", path.display()))
}

fn check_package_path(project_root: &Path, path: &Path) -> Result<(), CliError> {
    reject_symlink_path(project_root, path).map_err(CliError::usage)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_command_placeholders_are_exact_arguments() {
        let archive = Path::new("archive.love");
        let output = Path::new("output");
        let build = Path::new("build");
        let root = Path::new("project");
        let expand = |argument| {
            package_argument(argument, archive, output, build, root, "My Game", "switch")
        };
        for (argument, expected) in [
            ("{archive}", "archive.love"),
            ("{output}", "output"),
            ("{build}", "build"),
            ("{root}", "project"),
            ("{name}", "My Game"),
            ("{target}", "switch"),
            ("--input={archive}", "--input={archive}"),
        ] {
            assert_eq!(expand(argument), OsString::from(expected));
        }
    }

    #[test]
    fn failed_bundle_preparation_preserves_previous_release() {
        let project = temp_dir("failed-replacement");
        let runtime = project.join("runtime");
        fs::create_dir_all(runtime.join("invalid.dll")).unwrap();
        fs::write(runtime.join("love.exe"), "runtime").unwrap();
        let dist = project.join("dist");
        let previous = dist.join("windows/game");
        fs::create_dir_all(&previous).unwrap();
        fs::write(previous.join("keep"), "previous release").unwrap();
        assert!(fuse_windows(&runtime, b"archive", &project, &dist, "game").is_err());
        assert_eq!(
            fs::read_to_string(previous.join("keep")).unwrap(),
            "previous release"
        );
        assert_eq!(fs::read_dir(dist.join("windows")).unwrap().count(), 1);
        fs::remove_dir_all(project).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn package_paths_reject_symlinked_files_and_directories() {
        use std::os::unix::fs::symlink;

        let project = temp_dir("symlink-package");
        let outside = temp_dir("symlink-package-outside");
        fs::create_dir_all(project.join("dist")).unwrap();
        fs::write(outside.join("victim"), "keep me").unwrap();

        symlink(outside.join("victim"), project.join("dist/game.love")).unwrap();
        assert!(check_package_path(&project, &project.join("dist/game.love")).is_err());

        fs::remove_dir_all(project.join("dist")).unwrap();
        symlink(&outside, project.join("dist")).unwrap();
        assert!(check_package_path(&project, &project.join("dist/game.love")).is_err());
        assert_eq!(
            fs::read_to_string(outside.join("victim")).unwrap(),
            "keep me"
        );

        fs::remove_file(project.join("dist")).unwrap();
        fs::remove_dir_all(project).unwrap();
        fs::remove_dir_all(outside).unwrap();
    }

    fn temp_dir(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "tua-package-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    const LOVE_PLIST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
	<key>CFBundleIdentifier</key>
	<string>org.love2d.love</string>
	<key>CFBundleName</key>
	<string>LÖVE</string>
	<key>CFBundleDocumentTypes</key>
	<array><dict><key>LSHandlerRank</key><string>Owner</string></dict></array>
	<key>UTExportedTypeDeclarations</key>
	<array>
		<dict>
			<key>UTTypeTagSpecification</key>
			<array>
				<string>love</string>
			</array>
		</dict>
	</array>
	<key>NSHighResolutionCapable</key>
	<true/>
</dict>
</plist>
"#;

    #[test]
    fn plists_name_the_game_and_drop_the_love_file_claim() {
        let plist = game_info_plist(LOVE_PLIST, "Star & Dust", "io.example.stardust");
        assert!(
            plist.contains("<string>Star &amp; Dust</string>"),
            "{plist}"
        );
        assert!(
            plist.contains("<string>io.example.stardust</string>"),
            "{plist}"
        );
        assert!(!plist.contains("UTExportedTypeDeclarations"), "{plist}");
        assert!(!plist.contains("UTTypeTagSpecification"), "{plist}");
        assert!(!plist.contains("CFBundleDocumentTypes"), "{plist}");
        assert!(!plist.contains("LSHandlerRank"), "{plist}");
        assert!(
            plist.contains("<key>NSHighResolutionCapable</key>"),
            "{plist}"
        );
    }

    #[test]
    fn package_names_are_safe_file_names() {
        assert_eq!(
            package_name(Some("My Game: Deluxe"), Path::new("/x")),
            "My Game- Deluxe"
        );
        assert_eq!(
            package_name(None, Path::new("/projects/star-dust")),
            "star-dust"
        );
        assert_eq!(package_name(Some("..."), Path::new("/x")), "game");
        assert_eq!(slug("My Game: Deluxe"), "mygamedeluxe");
    }

    #[test]
    fn source_maps_sources_and_configuration_stay_out() {
        for excluded in [
            "main.lua.map",
            "main.lua.map.json",
            "player.tua",
            "tua.toml",
        ] {
            assert!(
                is_excluded_file(excluded, "tua", tua_core::ProjectLanguage::Unmarked),
                "{excluded}"
            );
        }
        for kept in ["main.lua", "conf.lua", "player.png", "map.json"] {
            assert!(
                !is_excluded_file(kept, "tua", tua_core::ProjectLanguage::Unmarked),
                "{kept}"
            );
        }
    }

    #[test]
    fn player_save_slots_never_enter_game_archives() {
        let root = temp_dir("save-archive");
        fs::create_dir_all(root.join("__tua_saves")).unwrap();
        fs::write(root.join("__tua_saves/profile.a"), b"private player data").unwrap();
        fs::write(root.join("main.lua"), b"return true").unwrap();
        let mut entries = Vec::new();
        collect_entries(
            &root,
            &root,
            "tua",
            tua_core::ProjectLanguage::Unmarked,
            &root.join("dist"),
            &mut entries,
        )
        .unwrap();
        assert!(entries.iter().any(|(name, _)| name == "main.lua"));
        assert!(!entries
            .iter()
            .any(|(name, _)| name.starts_with("__tua_saves")));
        fs::remove_dir_all(root).unwrap();
    }
}
