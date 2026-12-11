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

/// Read-only ownership scope used by adopted source discovery. Output-only
/// directories are already excluded by the project model; only a build
/// overlapping authored source roots needs fingerprint discrimination.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectOutputOwnership {
    root: PathBuf,
    previous: Manifest,
}

impl ProjectOutputOwnership {
    pub fn load(workspace: &super::ProjectWorkspace) -> io::Result<Option<Self>> {
        let out = workspace.primary_output_root();
        if workspace.config().language != super::ProjectLanguage::Luau
            || !workspace
                .source_roots()
                .iter()
                .any(|root| out.starts_with(root) || root.starts_with(out))
        {
            return Ok(None);
        }
        Ok(Some(Self {
            root: out.to_path_buf(),
            previous: load(out)?,
        }))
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
