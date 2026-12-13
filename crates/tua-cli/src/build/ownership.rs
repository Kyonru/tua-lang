//! Persist compiler-owned outputs and reconcile stale files after success.
use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::{io_diagnostic, OutputGuard};
use tua_core::Diagnostic;

use tua_core::project_model::output_ownership::{fingerprint, owned_path};
pub(crate) use tua_core::project_model::output_ownership::{
    is_owned_unchanged, load, Manifest, MANIFEST,
};

/// Remove only unchanged output whose ownership was recorded by a build.
pub(super) fn remove_owned(root: &Path, path: &Path) -> io::Result<()> {
    let Some(name) = path
        .strip_prefix(root)
        .ok()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
    else {
        return Ok(());
    };
    let manifest = load(root)?;
    let Some(Some(expected)) = manifest.get(&name) else {
        return Ok(());
    };
    let path = owned_path(root, &name)?;
    match fingerprint(&path) {
        Ok(actual) if actual == *expected => fs::remove_file(path),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

pub(super) fn reconcile(
    root: &Path,
    outputs: &BTreeSet<PathBuf>,
    existing_runtimes: &BTreeSet<PathBuf>,
) -> Result<usize, Diagnostic> {
    let run = || -> io::Result<usize> {
        let previous = load(root)?;
        fs::create_dir_all(root)?;
        let mut current = Manifest::new();
        for path in outputs {
            let name = path
                .strip_prefix(root)
                .map_err(io::Error::other)?
                .to_string_lossy()
                .replace('\\', "/");
            let path = owned_path(root, &name)?;
            let actual = fingerprint(&path)?;
            let owned =
                !existing_runtimes.contains(&path) || previous.get(&name) == Some(&Some(actual));
            current.insert(name, owned.then_some(actual));
        }
        // Validate the entire previous manifest before deleting any files.
        let mut removed = 0;
        for (name, expected) in previous {
            let Some(expected) = expected else { continue };
            if current.contains_key(&name) {
                continue;
            }
            let path = owned_path(root, &name)?;
            match fingerprint(&path) {
                Ok(actual) if actual == expected => {
                    fs::remove_file(path)?;
                    removed += 1;
                }
                Ok(_) => {} // Preserve outputs modified by the user.
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
        let path = root.join(MANIFEST);
        OutputGuard::for_root(root)
            .check(&path)
            .map_err(|error| io::Error::other(error.message))?;
        crate::atomic_fs::write(
            path,
            serde_json::to_vec(&current).map_err(io::Error::other)?,
        )?;
        Ok(removed)
    };
    run().map_err(|error| io_diagnostic(&root.join(MANIFEST), error))
}
/// Update fingerprints after the caller publishes compiler-owned files.
/// Preserve the rest of the manifest, including outputs from earlier builds.
pub(crate) fn record_written_outputs(root: &Path, paths: &[&Path]) -> io::Result<()> {
    let mut manifest = load(root)?;
    for path in paths {
        let name = path
            .strip_prefix(root)
            .map_err(io::Error::other)?
            .to_string_lossy()
            .replace('\\', "/");
        let actual_path = owned_path(root, &name)?;
        manifest.insert(name, Some(fingerprint(&actual_path)?));
    }
    crate::atomic_fs::write(
        root.join(MANIFEST),
        serde_json::to_vec(&manifest).map_err(io::Error::other)?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn special_cleanup_requires_unchanged_recorded_ownership() {
        let root = std::env::temp_dir().join(format!(
            "tua-owned-removal-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let owned = root.join("main.lua.map");
        let edited = root.join("edited.lua.map");
        let user = root.join("types.d.lua");
        fs::write(&owned, "generated").unwrap();
        fs::write(&edited, "generated").unwrap();
        fs::write(&user, "user").unwrap();
        reconcile(
            &root,
            &BTreeSet::from([owned.clone(), edited.clone()]),
            &BTreeSet::new(),
        )
        .unwrap();
        fs::write(&edited, "user edit").unwrap();
        for path in [&owned, &edited, &user] {
            remove_owned(&root, path).unwrap();
        }
        assert!(!owned.exists());
        assert_eq!(fs::read_to_string(&edited).unwrap(), "user edit");
        assert_eq!(fs::read_to_string(&user).unwrap(), "user");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn custom_runtime_is_packaged_but_never_deleted_as_owned_output() {
        let directory = std::env::temp_dir().join(format!(
            "tua-ownership-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&directory).unwrap();
        let root = directory.as_path();
        let runtime = root.join("custom.lua");
        fs::write(&runtime, "return {}").unwrap();
        let paths = BTreeSet::from([runtime.clone()]);
        reconcile(root, &paths, &paths).unwrap();
        assert_eq!(load(root).unwrap().get("custom.lua"), Some(&None));
        reconcile(root, &BTreeSet::new(), &BTreeSet::new()).unwrap();
        assert!(runtime.is_file());
        fs::remove_dir_all(directory).unwrap();
    }
}
