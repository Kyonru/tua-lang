#![allow(dead_code)]

use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::process::Command;
use std::process::Output;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Replay the same integration assertions against an explicitly selected
/// staged/release CLI. Without an override Cargo's test binary is used.
pub fn tua_binary() -> PathBuf {
    match env::var_os("TUA_TEST_CLI") {
        Some(value) => {
            let path = PathBuf::from(value);
            assert!(
                path.is_absolute() && path.is_file(),
                "TUA_TEST_CLI must be an absolute path to an existing CLI: {}",
                path.display()
            );
            path
        }
        None => PathBuf::from(env!("CARGO_BIN_EXE_tua")),
    }
}

pub fn tua() -> Command {
    Command::new(tua_binary())
}

pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub fn new(name: &str) -> Self {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after Unix epoch")
            .as_nanos();
        // Parallel tests can observe the same clock tick. Claim the directory
        // exclusively so one fixture's Drop cannot remove another's files.
        for attempt in 0..100 {
            let path =
                env::temp_dir().join(format!("tua-{name}-{}-{unique}-{attempt}", process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Self { path },
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("failed to create temp dir {}: {error}", path.display()),
            }
        }
        panic!("could not allocate a unique temp dir for {name}")
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

pub fn example_root(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("examples")
        .join(name)
}

pub fn copy_dir_all(source: &Path, destination: &Path) -> std::io::Result<()> {
    // Example/benchmark fixtures are authored repository inputs, not a
    // developer's ignored output tree. Copy current authored bytes at tracked
    // paths (including authored files under a configured output directory).
    // Exported source archives have no Git metadata and are already clean.
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let source = source.canonicalize()?;
    if repo.join(".git").exists() && source.starts_with(&repo) {
        let listed = Command::new("git")
            .args(["ls-files", "-z", "--", "."])
            .current_dir(&source)
            .output()?;
        if !listed.status.success() {
            return Err(std::io::Error::other(
                "could not list tracked fixture files",
            ));
        }
        fs::create_dir_all(destination)?;
        for entry in listed
            .stdout
            .split(|byte| *byte == 0)
            .filter(|entry| !entry.is_empty())
        {
            let relative = std::str::from_utf8(entry).map_err(std::io::Error::other)?;
            let from = source.join(relative);
            if !fs::symlink_metadata(&from)?.file_type().is_file() {
                return Err(std::io::Error::other("fixture must be a regular file"));
            }
            let to = destination.join(relative);
            fs::create_dir_all(to.parent().expect("fixture parent"))?;
            fs::copy(from, to)?;
        }
        return Ok(());
    }
    copy_regular_tree(&source, destination)
}

fn copy_regular_tree(source: &Path, destination: &Path) -> std::io::Result<()> {
    fs::create_dir_all(destination)?;

    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let source_path = entry.path();
        let destination_path = destination.join(entry.file_name());

        if file_type.is_dir() {
            copy_regular_tree(&source_path, &destination_path)?;
        } else if file_type.is_file() {
            fs::copy(&source_path, &destination_path)?;
        }
    }

    Ok(())
}

pub fn love_executable() -> Option<OsString> {
    if env::var("TUA_TEST_LOVE_RUNTIME").ok().as_deref() != Some("1") {
        return None;
    }

    if let Some(path) = env::var_os("TUA_LOVE_BIN") {
        assert!(
            love_version_works(&path),
            "TUA_LOVE_BIN={} is not a working LÖVE executable",
            path.to_string_lossy()
        );
        return Some(path);
    }

    let love = [
        OsString::from("love"),
        OsString::from("/Applications/love.app/Contents/MacOS/love"),
    ]
    .into_iter()
    .find(love_version_works)
    .expect("TUA_TEST_LOVE_RUNTIME=1 requires LÖVE. Set TUA_LOVE_BIN to its executable.");
    Some(love)
}

pub fn lua_executable() -> Option<OsString> {
    // CI pins the LuaJIT target runtime; a pinned interpreter that does not
    // run must fail the test instead of falling back or skipping.
    if let Some(luajit) = env::var_os("TUA_LUAJIT_BIN").filter(|value| !value.is_empty()) {
        assert!(
            lua_version_works(&luajit),
            "TUA_LUAJIT_BIN={} is not a working Lua interpreter",
            luajit.to_string_lossy()
        );
        return Some(luajit);
    }

    [
        env::var_os("TUA_LUA_BIN"),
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

fn lua_version_works(candidate: &OsString) -> bool {
    Command::new(candidate)
        .arg("-v")
        .output()
        .is_ok_and(|output| output.status.success())
}

fn love_version_works(candidate: &OsString) -> bool {
    Command::new(candidate)
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
}

pub fn wait_for_child_output(mut child: process::Child, timeout: Duration) -> Output {
    let deadline = Instant::now() + timeout;

    loop {
        match child.try_wait() {
            Ok(Some(_)) => return child.wait_with_output().expect("failed to read output"),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
            Ok(None) => {
                let _ = child.kill();
                let output = child
                    .wait_with_output()
                    .expect("failed to read timed out output");
                let stdout = String::from_utf8_lossy(&output.stdout);
                let stderr = String::from_utf8_lossy(&output.stderr);

                panic!("process did not exit before timeout\nstdout:\n{stdout}\nstderr:\n{stderr}");
            }
            Err(error) => panic!("failed to wait for child process: {error}"),
        }
    }
}
