//! Read-only build-output ownership facts shared by source discovery and CLI output writers.
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

pub const MANIFEST: &str = ".tua-build-manifest.json";
// A null fingerprint includes a user-provided runtime in packages without
// claiming ownership or making it eligible for stale-file deletion.
pub type Manifest = BTreeMap<String, Option<u64>>;

pub fn load(root: &Path) -> io::Result<Manifest> {
    let path = root.join(MANIFEST);
    crate::path_security::reject_symlink_path(root, &path).map_err(io::Error::other)?;
    let file = match fs::File::open(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Manifest::new()),
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    file.take(4 * 1024 * 1024 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > 4 * 1024 * 1024 {
        return Err(io::Error::other("build manifest too large"));
    }
    let manifest: Manifest = serde_json::from_slice(&bytes).map_err(io::Error::other)?;
    for name in manifest.keys() {
        owned_path(root, name)?;
    }
    Ok(manifest)
}

pub fn owned_path(root: &Path, name: &str) -> io::Result<PathBuf> {
    if name.is_empty()
        || name.contains('\\')
        || name == MANIFEST
        || Path::new(name)
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err(io::Error::other("unsafe build manifest path"));
    }
    let path = root.join(name);
    crate::path_security::reject_symlink_path(root, &path).map_err(io::Error::other)?;
    Ok(path)
}

pub fn fingerprint(path: &Path) -> io::Result<u64> {
    let mut file = fs::File::open(path)?;
    let mut hash = FNV_OFFSET;
    let mut buffer = [0u8; 8192];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            return Ok(hash);
        }
        hash = extend_fingerprint(hash, &buffer[..read]);
    }
}

/// An output can be refreshed only while it still matches a previous build's
/// fingerprint. A project override or a manually edited output is left alone.
pub fn is_owned_unchanged(root: &Path, path: &Path, previous: &Manifest) -> io::Result<bool> {
    let name = path
        .strip_prefix(root)
        .map_err(io::Error::other)?
        .to_string_lossy()
        .replace('\\', "/");
    let Some(Some(expected)) = previous.get(&name) else {
        return Ok(false);
    };
    let path = owned_path(root, &name)?;
    Ok(fingerprint(&path)? == *expected)
}

const FNV_OFFSET: u64 = 0xcbf29ce484222325;

fn extend_fingerprint(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash = (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3);
    }
    hash
}

/// Match the exact captured bytes of a disk/overlay source, without opening
/// the file again. The digest contract is identical to build reconciliation.
pub fn matches_captured_bytes(root: &Path, path: &Path, previous: &Manifest, bytes: &[u8]) -> bool {
    let Ok(relative) = path.strip_prefix(root) else {
        return false;
    };
    let name = relative.to_string_lossy().replace('\\', "/");
    previous
        .get(&name)
        .and_then(|hash| *hash)
        .is_some_and(|expected| extend_fingerprint(FNV_OFFSET, bytes) == expected)
}

/// Read-only ownership scope used by adopted source discovery. A separate
/// output directory can also contain user-authored Lua runtime modules;
/// exact manifest fingerprints distinguish these from generated inputs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectOutputOwnership {
    root: PathBuf,
    previous: Manifest,
}

impl ProjectOutputOwnership {
    pub fn load(workspace: &super::ProjectWorkspace) -> io::Result<Option<Self>> {
        let out = workspace.primary_output_root();
        if workspace.config().language != super::ProjectLanguage::Luau {
            return Ok(None);
        }
        crate::path_security::reject_symlink_path(workspace.root(), out)
            .map_err(io::Error::other)?;
        Ok(Some(Self {
            root: out.to_path_buf(),
            previous: load(out)?,
        }))
    }

    /// Admit only exact authored plain Lua outside normal source discovery.
    /// The output root remains excluded in the VFS by default; callers add
    /// these individual paths. Generated outputs, temporary files, symlink
    /// targets, metadata and unrelated binary assets never become Lua inputs.
    pub fn authored_lua_paths(
        &self,
        workspace: &super::ProjectWorkspace,
    ) -> io::Result<Vec<PathBuf>> {
        if !workspace.analysis_output_roots().contains(&self.root) || !self.root.exists() {
            return Ok(Vec::new());
        }
        crate::path_security::reject_symlink_path(workspace.root(), &self.root)
            .map_err(io::Error::other)?;
        let mut directories = vec![(self.root.clone(), 0usize)];
        let mut paths = Vec::new();
        let mut visited = 0usize;
        while let Some((directory, depth)) = directories.pop() {
            if depth > 128 {
                return Err(io::Error::other(
                    "authored output Lua tree exceeds nesting bound",
                ));
            }
            for item in fs::read_dir(&directory)? {
                let item = item?;
                let path = item.path();
                let kind = match item.file_type() {
                    Ok(kind) => kind,
                    Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                    Err(error) => return Err(error),
                };
                visited += 1;
                if visited > 131072 {
                    return Err(io::Error::other(
                        "authored output tree exceeds discovery bound",
                    ));
                }
                let name = item.file_name();
                let name = name.to_string_lossy();
                if workspace.is_ignored(&path)
                    || name.starts_with(".tua-stage-")
                    || matches!(
                        name.as_ref(),
                        ".git" | ".hg" | ".svn" | ".tua" | "__tua_tests__"
                    )
                {
                    continue;
                }
                if kind.is_dir() {
                    crate::path_security::reject_symlink_path(&self.root, &path)
                        .map_err(io::Error::other)?;
                    directories.push((path, depth + 1));
                } else if kind.is_file()
                    && workspace.source_classification(&path) == super::ProjectSourceKind::Lua
                {
                    crate::path_security::reject_symlink_path(&self.root, &path)
                        .map_err(io::Error::other)?;
                    if !self.is_owned_unchanged(&path)? {
                        paths.push(path);
                        if paths.len() > 4096 {
                            return Err(io::Error::other(
                                "authored output Lua exceeds module limit",
                            ));
                        }
                    }
                }
            }
        }
        paths.sort();
        Ok(paths)
    }

    pub fn manifest_path(&self) -> PathBuf {
        self.root.join(MANIFEST)
    }

    pub fn is_owned_unchanged(&self, path: &Path) -> io::Result<bool> {
        if !path.starts_with(&self.root) {
            return Ok(false);
        }
        is_owned_unchanged(&self.root, path, &self.previous)
    }

    pub fn matches_captured_bytes(&self, path: &Path, bytes: &[u8]) -> bool {
        matches_captured_bytes(&self.root, path, &self.previous, bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authored_output_lua_admission_is_exact_and_reserves_runtime_collision() {
        let root = std::env::temp_dir().join(format!(
            "tua-authored-output-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let output = root.join("build");
        fs::create_dir_all(&output).unwrap();
        fs::create_dir_all(root.join("src")).unwrap();
        let generated = output.join("main.lua");
        let authored = output.join("host.lua");
        let edited = output.join("edited.lua");
        fs::write(&generated, "return 1").unwrap();
        fs::write(&authored, "return 2").unwrap();
        fs::write(&edited, "return 3").unwrap();
        fs::write(output.join("sidecar.lua.map"), "metadata").unwrap();
        fs::write(output.join(".tua-stage-temp.lua"), "staging").unwrap();
        let previous = Manifest::from([
            ("main.lua".into(), Some(fingerprint(&generated).unwrap())),
            ("host.lua".into(), None),
            ("edited.lua".into(), Some(0)),
        ]);
        fs::write(
            output.join(MANIFEST),
            serde_json::to_vec(&previous).unwrap(),
        )
        .unwrap();
        let workspace = crate::ProjectWorkspace::from_loaded(
            &root,
            crate::LoadedConfig {
                path: root.join("tua.toml"),
                found: true,
                config: crate::ProjectConfig {
                    language: crate::ProjectLanguage::Luau,
                    ..Default::default()
                },
            },
        );
        let ownership = ProjectOutputOwnership::load(&workspace).unwrap().unwrap();
        assert_eq!(
            ownership.authored_lua_paths(&workspace).unwrap(),
            vec![edited.clone(), authored.clone()]
        );
        let plan = workspace
            .plan_luau_outputs([root.join("src/host.tua"), authored.clone()], [])
            .unwrap();
        assert_eq!(plan.conflicts.len(), 1);
        assert!(plan.conflicts[0].sources.contains(&authored));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn captured_bytes_share_build_fingerprint_and_preserve_null_or_edited_files() {
        let root = std::env::temp_dir().join(format!(
            "tua-ownership-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let generated = root.join("main.lua");
        let override_path = root.join("override.lua");
        let source = b"-- emitted \xF0\x9F\xA7\xAA\r\nreturn 1\r\n";
        fs::write(&generated, source).unwrap();
        fs::write(&override_path, source).unwrap();
        let previous = Manifest::from([
            ("main.lua".into(), Some(fingerprint(&generated).unwrap())),
            ("override.lua".into(), None),
        ]);
        fs::write(root.join(MANIFEST), serde_json::to_vec(&previous).unwrap()).unwrap();
        let captured = load(&root).unwrap();
        assert!(is_owned_unchanged(&root, &generated, &captured).unwrap());
        assert!(matches_captured_bytes(&root, &generated, &captured, source));
        assert!(!matches_captured_bytes(
            &root,
            &override_path,
            &captured,
            source
        ));
        assert!(!matches_captured_bytes(
            &root,
            &generated,
            &captured,
            b"return 2\n"
        ));
        fs::write(&generated, "return 2\n").unwrap();
        assert!(!is_owned_unchanged(&root, &generated, &captured).unwrap());
        fs::write(root.join(MANIFEST), r#"{"../escape.lua":1}"#).unwrap();
        assert!(load(&root).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
