//! Build the resource directory types from the captured project asset index.
//! The ordinary upstream solver checks overloads and member reads.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use crate::asset::{AssetIndex, AssetLoaderKind};
use crate::ProjectWorkspace;

use super::type_imports::lua_string;

pub(crate) const DEFAULT_DECLARATION: &str =
    "declare Assets: { new: (directory: string, options: AssetOptions?) -> AssetView<{}>, open: (directory: string, options: AssetOptions?) -> AssetView<{}> }";

const RESERVED: &[&str] = &[
    "scope", "close", "isClosed", "get", "load", "preload", "reload", "inspect", "revision",
];

#[derive(Default)]
struct Directory {
    folders: BTreeSet<String>,
    files: BTreeMap<String, AssetLoaderKind>,
}

#[derive(Default, Debug)]
pub(super) struct ResourceCatalog {
    pub definitions: String,
    pub members: BTreeMap<(String, String), (String, AssetLoaderKind)>,
}

fn alias(path: &str) -> String {
    let mut result = String::from("TuaAssetDirectory_");
    for byte in path.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' => result.push(char::from(byte)),
            b'_' => result.push_str("__"),
            b'/' => result.push_str("_s"),
            _ => write!(result, "_x{byte:02x}").expect("string formatting"),
        }
    }
    result
}

fn join(path: &str, child: &str) -> String {
    if path.is_empty() {
        child.to_owned()
    } else {
        format!("{path}/{child}")
    }
}

fn directories(
    files: impl IntoIterator<Item = (String, AssetLoaderKind)>,
) -> BTreeMap<String, Directory> {
    let mut directories = BTreeMap::<String, Directory>::new();
    directories.entry(String::new()).or_default();
    for (path, kind) in files {
        let parts = path.split('/').collect::<Vec<_>>();
        let Some((filename, folders)) = parts.split_last() else {
            continue;
        };
        let mut parent = String::new();
        for folder in folders {
            directories
                .entry(parent.clone())
                .or_default()
                .folders
                .insert((*folder).to_owned());
            parent = join(&parent, folder);
        }
        directories
            .entry(parent)
            .or_default()
            .files
            .insert((*filename).to_owned(), kind);
    }
    directories
}

/// Each supported file's member key in its directory. A unique stem is the
/// key unless it is also a manager method, a folder or another file's full
/// name; otherwise the full filename is.
fn keyed(directory: &Directory) -> Vec<(&str, &str, AssetLoaderKind)> {
    let mut counts = BTreeMap::<&str, usize>::new();
    for filename in directory.files.keys() {
        if let Some((stem, _)) = filename.rsplit_once('.') {
            *counts.entry(stem).or_default() += 1;
        }
    }
    directory
        .files
        .iter()
        .filter_map(|(filename, kind)| {
            let (stem, _) = filename.rsplit_once('.')?;
            let key = if !stem.is_empty()
                && counts.get(stem) == Some(&1)
                && !RESERVED.contains(&stem)
                && !directory.folders.contains(stem)
                && !directory.files.contains_key(stem)
            {
                stem
            } else {
                filename.as_str()
            };
            Some((filename.as_str(), key, *kind))
        })
        .collect()
}

/// Source-relative file path to its directory type alias and member key.
pub(crate) fn member_keys(
    files: impl IntoIterator<Item = (String, AssetLoaderKind)>,
) -> BTreeMap<String, (String, String)> {
    let mut keys = BTreeMap::new();
    for (path, directory) in directories(files) {
        for (filename, key, _) in keyed(&directory) {
            keys.insert(join(&path, filename), (alias(&path), key.to_owned()));
        }
    }
    keys
}

pub(super) fn catalog(index: Option<&AssetIndex>, workspace: &ProjectWorkspace) -> ResourceCatalog {
    let directories = directories(
        index
            .into_iter()
            .flat_map(|index| index.resource_files(workspace)),
    );
    let mut source = String::new();
    let mut members = BTreeMap::new();
    // Luau supports forward type references, so every directory shape is
    // emitted just once, even when it is also usable as a manager root.
    for (path, directory) in &directories {
        writeln!(source, "type {} = {{", alias(path)).unwrap();
        for folder in &directory.folders {
            let key = if RESERVED.contains(&folder.as_str()) {
                format!("{folder}/")
            } else {
                folder.clone()
            };
            writeln!(
                source,
                "  read [{}]: {},",
                lua_string(&key),
                alias(&join(path, folder))
            )
            .unwrap();
        }
        for (filename, key, kind) in keyed(directory) {
            let ty = if kind == AssetLoaderKind::Font {
                "(number) -> Font"
            } else {
                kind.return_type_name()
            };
            writeln!(source, "  read [{}]: {ty},", lua_string(key)).unwrap();
            members.insert((alias(path), key.to_owned()), (join(path, filename), kind));
        }
        source.push_str("}\n");
    }
    // One generic constructor indexes a table of directory types. An
    // overload per directory would fail upstream's overload resolution as
    // "too complex" once a project has more than eight asset directories.
    // Exported so the native analyzer can name the accepted directories in
    // its `Assets.new` diagnostic.
    source.push_str("export type TuaAssetTrees = {\n");
    for path in directories.keys() {
        let literal = if path.is_empty() { "." } else { path };
        writeln!(source, "  read [{}]: {},", lua_string(literal), alias(path)).unwrap();
    }
    source.push_str("}\n");
    source.push_str(
        "declare Assets: { new: <Directory>(directory: Directory & keyof<TuaAssetTrees>, options: AssetOptions?) -> AssetView<index<TuaAssetTrees, Directory>>, open: (directory: string, options: AssetOptions?) -> AssetView<{}> }\n",
    );
    ResourceCatalog {
        definitions: source,
        members,
    }
}
