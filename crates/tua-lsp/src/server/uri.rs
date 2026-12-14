use std::path::{Path, PathBuf};

use serde_json::Value;
#[cfg(feature = "luau-migration-spike")]
use tua_core::analysis::luau_standalone::UNTITLED_SOURCE_ROOT;
use tua_core::{file_uri_from_path, path_from_file_uri};

pub(super) fn workspace_folders_from_initialize(message: &Value) -> Vec<PathBuf> {
    let Some(params) = message.get("params") else {
        return Vec::new();
    };
    let folders = workspace_folders(params);

    if !folders.is_empty() {
        return folders;
    }

    params
        .get("rootUri")
        .and_then(Value::as_str)
        .map(path_from_uri)
        .or_else(|| {
            params
                .get("rootPath")
                .and_then(Value::as_str)
                .map(PathBuf::from)
        })
        .into_iter()
        .collect()
}

pub(super) fn workspace_folders_from_change(message: &Value, key: &str) -> Vec<PathBuf> {
    message
        .get("params")
        .and_then(|params| params.get("event"))
        .and_then(|event| event.get(key))
        .and_then(workspace_folders_from_value)
        .unwrap_or_default()
}

fn workspace_folders(params: &Value) -> Vec<PathBuf> {
    params
        .get("workspaceFolders")
        .and_then(workspace_folders_from_value)
        .unwrap_or_default()
}

fn workspace_folders_from_value(value: &Value) -> Option<Vec<PathBuf>> {
    Some(
        value
            .as_array()?
            .iter()
            .filter_map(|folder| folder.get("uri").and_then(Value::as_str).map(path_from_uri))
            .collect(),
    )
}

pub(super) fn uri_from_path(path: &Path) -> String {
    #[cfg(feature = "luau-migration-spike")]
    if let Some(uri) = untitled_uri_from_path(path) {
        return uri;
    }
    file_uri_from_path(path)
}

pub(super) fn path_from_uri(uri: &str) -> PathBuf {
    #[cfg(feature = "luau-migration-spike")]
    if is_untitled_uri(uri) {
        use std::fmt::Write as _;

        // Encode the complete URI as one virtual filename so URI paths and
        // percent escapes cannot be treated as filesystem components.
        let mut path = format!("{UNTITLED_SOURCE_ROOT}/");
        for byte in uri.as_bytes() {
            write!(path, "{byte:02x}").expect("writing into a String cannot fail");
        }
        path.push_str(".luau");
        return PathBuf::from(path);
    }
    path_from_file_uri(uri)
}

pub(super) fn is_untitled_uri(uri: &str) -> bool {
    cfg!(feature = "luau-migration-spike") && uri.starts_with("untitled:")
}

#[cfg(feature = "luau-migration-spike")]
fn untitled_uri_from_path(path: &Path) -> Option<String> {
    if path.parent()? != Path::new(UNTITLED_SOURCE_ROOT) || path.extension()? != "luau" {
        return None;
    }
    let encoded = path.file_stem()?.to_str()?.as_bytes().chunks_exact(2);
    if !encoded.remainder().is_empty() {
        return None;
    }
    let bytes = encoded
        .map(|pair| {
            let pair = std::str::from_utf8(pair).ok()?;
            u8::from_str_radix(pair, 16).ok()
        })
        .collect::<Option<Vec<_>>>()?;
    String::from_utf8(bytes)
        .ok()
        .filter(|uri| is_untitled_uri(uri))
}
