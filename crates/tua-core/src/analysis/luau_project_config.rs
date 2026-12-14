//! Immutable, shared .luaurc configuration for the retained frontend.
//!
//! Upstream Config::parseConfig is the syntax/setting authority. Tua applies
//! only project-specific inheritance, alias confinement and conflict policy.
//! Neither this module nor the native metadata parser reads project files or
//! executes configuration Lua.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use crate::vfs::normalize_path;
use crate::ProjectWorkspace;

use super::luau_spike::{
    parse_config, LuauBytePosition, LuauConfig, LuauConfigStatus, LuauDiagnosticPolicy, LuauError,
    LuauSettings, LuauSpan, LuauStrictness,
};

const MAX_CONFIG_FILES: usize = 4096;
const MAX_CONFIGURED_SOURCES: usize = 4096;
const MAX_CONFIG_BYTES: usize = 1024 * 1024;
const MAX_CONFIG_TOTAL_BYTES: usize = 8 * 1024 * 1024;
const MAX_ALIASES_PER_CONFIG: usize = 1024;
const MAX_EFFECTIVE_ALIAS_ENTRIES: usize = 65_536;
const MAX_ALIAS_CHAIN_DEPTH: usize = 64;
const MAX_ALIAS_PATH_BYTES: usize = 4096;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum LuauProjectConfigDiagnosticKind {
    InvalidConfig,
    InvalidPath,
    OutsideWorkspace,
    UnsupportedSetting,
    ConflictingSetting,
    ConflictingAlias,
    InvalidAlias,
    AliasOutsideWorkspace,
    AliasCycle,
    UnknownAlias,
    LimitExceeded,
}

/// Native config errors are file-level unless a trustworthy authored span is
/// available. Every issue is an explicit configuration error; callers must
/// not treat a useful inherited editor context as a successful build.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuauProjectConfigDiagnostic {
    pub path: PathBuf,
    pub kind: LuauProjectConfigDiagnosticKind,
    pub span: Option<LuauSpan>,
    pub message: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuauAliasTarget {
    /// A confined lexical base, not a selected module or a runtime key.
    pub path: PathBuf,
    /// Configuration that declared this alias, even if it references another.
    pub config_path: PathBuf,
    pub original_case: String,
}

type Aliases = BTreeMap<String, LuauAliasTarget>;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EffectiveLuauConfig {
    pub settings: LuauSettings,
    pub diagnostics: Vec<LuauProjectConfigDiagnostic>,
    source_aliases: BTreeMap<PathBuf, Arc<Aliases>>,
}

impl EffectiveLuauConfig {
    /// Alias names are case insensitive (ASCII), matching pinned Luau. The
    /// module resolver owns suffix traversal, @self and actual module identity.
    pub fn alias_target(&self, source: &Path, alias: &str) -> Option<&LuauAliasTarget> {
        self.aliases_for_source(source)?
            .get(&alias.to_ascii_lowercase())
    }

    pub fn aliases_for_source(&self, source: &Path) -> Option<&BTreeMap<String, LuauAliasTarget>> {
        self.source_aliases.get(source).map(Arc::as_ref)
    }
}

#[derive(Clone, Debug, Default)]
struct Layer {
    mode: Option<LuauStrictness>,
    aliases: Arc<Aliases>,
    policy: LuauDiagnosticPolicy,
}

#[derive(Clone, Debug)]
struct AliasDeclaration {
    value: String,
    original_case: String,
}

#[derive(Clone, Debug)]
struct AliasError {
    kind: LuauProjectConfigDiagnosticKind,
    message: String,
}

type AliasResult = Result<PathBuf, AliasError>;

fn alias_error(kind: LuauProjectConfigDiagnosticKind, message: impl Into<String>) -> AliasError {
    AliasError {
        kind,
        message: message.into(),
    }
}

fn diagnostic(
    path: &Path,
    kind: LuauProjectConfigDiagnosticKind,
    message: impl Into<String>,
) -> LuauProjectConfigDiagnostic {
    LuauProjectConfigDiagnostic {
        path: path.to_path_buf(),
        kind,
        span: None,
        message: message.into(),
    }
}

fn inside(path: &Path, root: &Path) -> bool {
    if root == Path::new(".") {
        !path.is_absolute()
            && !path
                .components()
                .any(|component| matches!(component, Component::Prefix(_) | Component::ParentDir))
    } else {
        path.starts_with(root)
    }
}

fn parent_directory(path: &Path) -> Option<PathBuf> {
    let parent = normalize_path(path.parent()?);
    (parent != path).then_some(parent)
}

struct Boundaries {
    workspace: PathBuf,
    explicit: Vec<PathBuf>,
}

impl Boundaries {
    fn new(workspace: &ProjectWorkspace) -> Self {
        let explicit = workspace
            .require_roots()
            .iter()
            .cloned()
            .chain(
                workspace
                    .type_libraries()
                    .iter()
                    .map(|library| library.root().to_path_buf()),
            )
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        Self {
            workspace: workspace.root().to_path_buf(),
            explicit,
        }
    }

    /// Within the workspace, allow parent traversal to its root. An explicitly
    /// configured external root is its own boundary, never ambient ancestry.
    fn boundary(&self, path: &Path) -> Option<&Path> {
        if inside(path, &self.workspace) {
            return Some(&self.workspace);
        }
        self.explicit
            .iter()
            .filter(|root| inside(path, root))
            .max_by_key(|root| root.components().count())
            .map(PathBuf::as_path)
    }
}

fn nearest_layer<'a>(
    layers: &'a BTreeMap<PathBuf, Layer>,
    start: &Path,
    boundary: &Path,
) -> Option<&'a Layer> {
    let mut directory = start.to_path_buf();
    while inside(&directory, boundary) {
        if let Some(layer) = layers.get(&directory) {
            return Some(layer);
        }
        if directory == boundary {
            break;
        }
        directory = parent_directory(&directory)?;
    }
    None
}

/// Compute once from a captured project revision. The caller collects relevant
/// .luaurc text (including overlays) and invalidates this result when any
/// config text, source inventory, workspace or base settings change.
pub fn effective_luau_config(
    workspace: &ProjectWorkspace,
    config_sources: &BTreeMap<PathBuf, String>,
    source_paths: &[PathBuf],
    base: &LuauSettings,
) -> Result<EffectiveLuauConfig, LuauError> {
    use LuauProjectConfigDiagnosticKind as Kind;

    // Source admission enforces the project marker for typed modules. A
    // .luaurc only supplies analysis options for already-admitted inputs.
    let total_bytes = config_sources
        .values()
        .fold(0usize, |total, source| total.saturating_add(source.len()));
    if config_sources.len() > MAX_CONFIG_FILES
        || source_paths.len() > MAX_CONFIGURED_SOURCES
        || total_bytes > MAX_CONFIG_TOTAL_BYTES
    {
        return Err(LuauError::InvalidInput(
            ".luaurc snapshot exceeds configuration resource limits".into(),
        ));
    }

    let boundaries = Boundaries::new(workspace);
    let mut diagnostics = Vec::new();
    let mut layers = BTreeMap::<PathBuf, Layer>::new();
    let mut files = config_sources.iter().collect::<Vec<_>>();
    // Parents precede children independent of source discovery/insertion order.
    files.sort_by_key(|(path, _)| (path.components().count(), *path));
    let mut alias_entries = 0usize;

    for (path, text) in files {
        if path.to_str().is_none()
            || normalize_path(path) != *path
            || path.file_name().and_then(|name| name.to_str()) != Some(".luaurc")
        {
            diagnostics.push(diagnostic(
                path,
                Kind::InvalidPath,
                "only canonical .luaurc configuration paths are admitted; configuration Lua is not executed",
            ));
            continue;
        }
        let Some(directory) = parent_directory(path) else {
            diagnostics.push(diagnostic(
                path,
                Kind::InvalidPath,
                "missing config directory",
            ));
            continue;
        };
        let Some(boundary) = boundaries.boundary(&directory) else {
            diagnostics.push(diagnostic(
                path,
                Kind::OutsideWorkspace,
                ".luaurc is outside configured workspace and require/type-library roots",
            ));
            continue;
        };
        if workspace.is_ignored(path) {
            continue;
        }
        let inherited = if directory == boundary {
            Layer {
                policy: base.diagnostic_policy.clone(),
                ..Layer::default()
            }
        } else {
            parent_directory(&directory)
                .and_then(|parent| nearest_layer(&layers, &parent, boundary))
                .cloned()
                .unwrap_or_else(|| Layer {
                    policy: base.diagnostic_policy.clone(),
                    ..Layer::default()
                })
        };
        let mut layer = inherited.clone();
        if text.len() > MAX_CONFIG_BYTES {
            diagnostics.push(diagnostic(
                path,
                Kind::LimitExceeded,
                ".luaurc exceeds the 1 MiB per-file limit",
            ));
        } else {
            let config = parse_config(text)?;
            if config.status == LuauConfigStatus::ConfigRejected {
                for error in config.errors {
                    let kind = if conflicts_with_tua_setting(&error) {
                        Kind::ConflictingSetting
                    } else {
                        Kind::InvalidConfig
                    };
                    let message = if kind == Kind::ConflictingSetting {
                        format!("{error}; Tua's language marker, target and project roots belong in tua.toml")
                    } else {
                        error
                    };
                    diagnostics.push(diagnostic(path, kind, message));
                }
            } else {
                let conflicts = duplicate_keys(path, text);
                if !conflicts.is_empty() {
                    // Upstream's normalized map loses duplicate keys. Do not
                    // silently choose whichever conflicting entry survived.
                    diagnostics.extend(conflicts);
                } else {
                    for setting in &config.unsupported_settings {
                        diagnostics.push(diagnostic(
                            path,
                            Kind::UnsupportedSetting,
                            format!("unsupported .luaurc setting: {setting}"),
                        ));
                    }
                    layer.mode = config.mode.or(inherited.mode);
                    layer.policy.apply(&config.policy);
                    if config.aliases.len() > MAX_ALIASES_PER_CONFIG {
                        diagnostics.push(diagnostic(
                            path,
                            Kind::LimitExceeded,
                            "too many aliases in .luaurc",
                        ));
                    } else if !config.aliases.is_empty() {
                        let aliases = resolve_layer_aliases(
                            workspace,
                            &boundaries,
                            path,
                            &directory,
                            config,
                            &inherited.aliases,
                            &mut diagnostics,
                        )?;
                        alias_entries = alias_entries.saturating_add(aliases.len());
                        if alias_entries > MAX_EFFECTIVE_ALIAS_ENTRIES {
                            return Err(LuauError::InvalidInput(
                                ".luaurc effective alias index exceeds its resource limit".into(),
                            ));
                        }
                        layer.aliases = Arc::new(aliases);
                    }
                }
            }
        }
        // Invalid config remains represented by its diagnostics; inherited
        // valid facts can still support editor queries without hiding the error.
        layers.insert(directory, layer);
    }

    let mut settings = base.clone();
    let known_sources = source_paths.iter().collect::<BTreeSet<_>>();
    settings
        .module_strictness
        .retain(|path, _| known_sources.contains(path));
    settings
        .module_diagnostic_policies
        .retain(|path, _| known_sources.contains(path));
    let mut source_aliases = BTreeMap::new();
    for source in source_paths {
        if normalize_path(source) != *source {
            return Err(LuauError::InvalidInput(
                "noncanonical source path in .luaurc snapshot".into(),
            ));
        }
        let boundary = boundaries.boundary(source).ok_or_else(|| {
            LuauError::InvalidInput(format!(
                "source outside configured roots: {}",
                source.display()
            ))
        })?;
        let Some(mut directory) = parent_directory(source) else {
            continue;
        };
        // Pinned luau-lsp treats init modules as the containing directory's
        // module identity, with its parent as the config/relative-require base.
        // Explicit roots remain hard boundaries.
        if is_init_module(source) && directory != boundary {
            if let Some(parent) = parent_directory(&directory).filter(|p| inside(p, boundary)) {
                directory = parent;
            }
        }
        if let Some(layer) = nearest_layer(&layers, &directory, boundary) {
            if let Some(mode) = layer.mode {
                settings.module_strictness.insert(source.clone(), mode);
            }
            if layer.policy != settings.diagnostic_policy {
                settings
                    .module_diagnostic_policies
                    .insert(source.clone(), layer.policy.clone());
            }
            if !layer.aliases.is_empty() {
                source_aliases.insert(source.clone(), Arc::clone(&layer.aliases));
            }
        }
    }
    Ok(EffectiveLuauConfig {
        settings,
        diagnostics,
        source_aliases,
    })
}

fn is_init_module(source: &Path) -> bool {
    source.file_stem().is_some_and(|name| name == "init")
}

fn conflicts_with_tua_setting(error: &str) -> bool {
    let key = error.strip_prefix("Unknown key ").unwrap_or_default();
    matches!(
        key.split('/').next(),
        Some(
            "language"
                | "target"
                | "source"
                | "out"
                | "extension"
                | "main"
                | "requireRoots"
                | "typeLibraries"
                | "workspace"
        )
    )
}

fn resolve_layer_aliases(
    workspace: &ProjectWorkspace,
    boundaries: &Boundaries,
    config_path: &Path,
    directory: &Path,
    config: LuauConfig,
    inherited: &Aliases,
    diagnostics: &mut Vec<LuauProjectConfigDiagnostic>,
) -> Result<Aliases, LuauError> {
    use LuauProjectConfigDiagnosticKind as Kind;
    let mut aliases = inherited.clone();
    let mut local = BTreeMap::new();
    for (name, value) in config.aliases {
        // Upstream's parser permits an @ in alias declarations but the
        // require resolver removes the prefix before lookup. Reject that
        // inaccessible spelling explicitly instead of inventing an alias.
        if name.starts_with('@') {
            diagnostics.push(diagnostic(
                config_path,
                Kind::InvalidAlias,
                format!("declare alias '{name}' without the @ prefix"),
            ));
            continue;
        }
        aliases.remove(&name); // Invalid local override never falls back silently.
        let original_case = config.alias_original_case.get(&name).ok_or_else(|| {
            LuauError::Transport("native config omitted original alias spelling".into())
        })?;
        local.insert(
            name,
            AliasDeclaration {
                value,
                original_case: original_case.clone(),
            },
        );
    }
    let context = AliasContext {
        workspace,
        boundaries,
        directory,
        local: &local,
        inherited,
    };
    for (name, declaration) in &local {
        match resolve_alias(&context, name, &mut BTreeSet::new()) {
            Ok(path) => {
                aliases.insert(
                    name.clone(),
                    LuauAliasTarget {
                        path,
                        config_path: config_path.to_path_buf(),
                        original_case: declaration.original_case.clone(),
                    },
                );
            }
            Err(error) => diagnostics.push(diagnostic(
                config_path,
                error.kind,
                format!("alias '{}': {}", declaration.original_case, error.message),
            )),
        }
    }
    Ok(aliases)
}

struct AliasContext<'a> {
    workspace: &'a ProjectWorkspace,
    boundaries: &'a Boundaries,
    directory: &'a Path,
    local: &'a BTreeMap<String, AliasDeclaration>,
    inherited: &'a Aliases,
}

fn resolve_alias(
    context: &AliasContext<'_>,
    name: &str,
    visiting: &mut BTreeSet<String>,
) -> AliasResult {
    use LuauProjectConfigDiagnosticKind as Kind;
    let Some(declaration) = context.local.get(name) else {
        return context
            .inherited
            .get(name)
            .map(|alias| alias.path.clone())
            .ok_or_else(|| alias_error(Kind::UnknownAlias, format!("unknown alias @{name}")));
    };
    if visiting.len() >= MAX_ALIAS_CHAIN_DEPTH {
        return Err(alias_error(
            Kind::LimitExceeded,
            "alias chain exceeds depth limit",
        ));
    }
    if !visiting.insert(name.to_owned()) {
        return Err(alias_error(
            Kind::AliasCycle,
            format!("cyclic alias @{name}"),
        ));
    }
    let result = (|| {
        if let Some(reference) = declaration.value.strip_prefix('@') {
            let (name, suffix) = reference.split_once('/').unwrap_or((reference, ""));
            if !valid_alias_reference(name)
                || suffix.starts_with('/')
                || suffix.contains(['\\', ':'])
            {
                return Err(alias_error(Kind::InvalidAlias, "invalid alias reference"));
            }
            let base = resolve_alias(context, &name.to_ascii_lowercase(), visiting)?;
            if suffix.is_empty() {
                Ok(base)
            } else {
                confined_path(context, &base, suffix)
            }
        } else {
            confined_path(context, context.directory, &declaration.value)
        }
    })();
    visiting.remove(name);
    result
}

fn valid_alias_reference(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
}

fn confined_path(context: &AliasContext<'_>, base: &Path, value: &str) -> AliasResult {
    use LuauProjectConfigDiagnosticKind as Kind;
    if value.is_empty() || value.contains('\0') || value.len() > MAX_ALIAS_PATH_BYTES {
        return Err(alias_error(Kind::InvalidAlias, "invalid alias path"));
    }
    let path = Path::new(value);
    let target = if path.is_absolute() {
        // Exact host absolute paths are supported only when already confined.
        // They are project-local/nonportable, never ambient package paths.
        if path.components().any(|part| part == Component::ParentDir) {
            return Err(alias_error(
                Kind::InvalidAlias,
                "absolute alias paths must not contain parent traversal",
            ));
        }
        normalize_path(path)
    } else {
        if value.contains(['\\', ':']) {
            return Err(alias_error(
                Kind::InvalidAlias,
                "relative alias paths must use portable slash separators",
            ));
        }
        let boundary = context.boundaries.boundary(base).ok_or_else(|| {
            alias_error(
                Kind::AliasOutsideWorkspace,
                "alias base is outside configured roots",
            )
        })?;
        let mut target = base.to_path_buf();
        for part in path.components() {
            match part {
                Component::CurDir => {}
                Component::Normal(name) => target.push(name),
                Component::ParentDir => {
                    if target == boundary || !target.pop() {
                        return Err(alias_error(
                            Kind::AliasOutsideWorkspace,
                            "alias traversal leaves its configured root",
                        ));
                    }
                    target = normalize_path(&target);
                    if !inside(&target, boundary) {
                        return Err(alias_error(
                            Kind::AliasOutsideWorkspace,
                            "alias traversal leaves its configured root",
                        ));
                    }
                }
                _ => {
                    return Err(alias_error(
                        Kind::InvalidAlias,
                        "invalid relative alias path",
                    ))
                }
            }
        }
        normalize_path(target)
    };
    if context.boundaries.boundary(&target).is_none() || context.workspace.is_ignored(&target) {
        return Err(alias_error(
            Kind::AliasOutsideWorkspace,
            "alias target is outside configured or admitted roots",
        ));
    }
    if target.as_os_str().len() > MAX_ALIAS_PATH_BYTES {
        return Err(alias_error(
            Kind::LimitExceeded,
            "resolved alias path exceeds limit",
        ));
    }
    Ok(target)
}

// Config::parseConfig uses last-write assignment for singleton keys and
// case-folded aliases. The native metadata cannot recover overwritten keys.
// This narrow lexical guard only identifies duplicate object keys AFTER
// upstream successfully parsed the config; it never interprets values,
// validates grammar, supplies config facts, or replaces the upstream parser.
#[derive(Default)]
struct ObjectKeys {
    aliases: bool,
    seen: BTreeSet<String>,
    pending: Option<String>,
}

fn skip_trivia(bytes: &[u8], mut offset: usize) -> usize {
    while offset < bytes.len() {
        if bytes[offset].is_ascii_whitespace() {
            offset += 1;
        } else if matches!(bytes.get(offset..offset + 2), Some(b"//" | b"--")) {
            let start = offset + 2;
            // Lua-style long comments can be tokenized by upstream's lexer.
            if bytes.get(offset..offset + 2) == Some(b"--") && bytes.get(start) == Some(&b'[') {
                let mut bracket = start + 1;
                while bytes.get(bracket) == Some(&b'=') {
                    bracket += 1;
                }
                if bytes.get(bracket) == Some(&b'[') {
                    let equals = bracket - start - 1;
                    let mut cursor = bracket + 1;
                    while cursor < bytes.len() {
                        if bytes[cursor] == b']'
                            && bytes
                                .get(cursor + 1..cursor + 1 + equals)
                                .is_some_and(|inner| inner.iter().all(|byte| *byte == b'='))
                            && bytes.get(cursor + 1 + equals) == Some(&b']')
                        {
                            break;
                        }
                        cursor += 1;
                    }
                    offset = (cursor + equals + 2).min(bytes.len());
                    continue;
                }
            }
            offset = start;
            while offset < bytes.len() && bytes[offset] != b'\n' {
                offset += 1;
            }
        } else {
            break;
        }
    }
    offset
}

fn duplicate_keys(path: &Path, source: &str) -> Vec<LuauProjectConfigDiagnostic> {
    use LuauProjectConfigDiagnosticKind as Kind;
    let bytes = source.as_bytes();
    let mut containers: Vec<Option<ObjectKeys>> = Vec::new();
    let mut diagnostics = Vec::new();
    let line_starts = std::iter::once(0)
        .chain(source.match_indices('\n').map(|(index, _)| index + 1))
        .collect::<Vec<_>>();
    let position = |offset: usize| {
        let line = line_starts.partition_point(|start| *start <= offset) - 1;
        LuauBytePosition(line as u32, (offset - line_starts[line]) as u32)
    };
    let mut offset = 0;
    while {
        offset = skip_trivia(bytes, offset);
        offset < bytes.len()
    } {
        let byte = bytes[offset];
        match byte {
            b'{' => {
                let root_aliases = containers.len() == 1
                    && containers
                        .last_mut()
                        .and_then(Option::as_mut)
                        .and_then(|object| object.pending.take())
                        .as_deref()
                        == Some("aliases");
                containers.push(Some(ObjectKeys {
                    aliases: root_aliases,
                    ..ObjectKeys::default()
                }));
                offset += 1;
            }
            b'[' => {
                if let Some(Some(object)) = containers.last_mut() {
                    object.pending = None;
                }
                containers.push(None);
                offset += 1;
            }
            b'}' | b']' => {
                containers.pop();
                offset += 1;
            }
            b'\'' | b'"' => {
                let start = offset;
                offset += 1;
                while offset < bytes.len() && bytes[offset] != byte {
                    if bytes[offset] == b'\\' {
                        offset += 1;
                    }
                    offset += 1;
                }
                let end = offset.min(bytes.len());
                offset = (offset + 1).min(bytes.len());
                let next = skip_trivia(bytes, offset);
                if bytes.get(next) == Some(&b':') {
                    if let Some(Some(object)) = containers.last_mut() {
                        // Upstream accepts only known ASCII singleton keys
                        // and valid ASCII alias names; raw key identity is
                        // sufficient for an already accepted config.
                        let key = &source[start + 1..end];
                        let canonical = if object.aliases {
                            key.to_ascii_lowercase()
                        } else {
                            key.to_owned()
                        };
                        if !object.seen.insert(canonical) {
                            diagnostics.push(LuauProjectConfigDiagnostic {
                                path: path.to_path_buf(),
                                kind: if object.aliases {
                                    Kind::ConflictingAlias
                                } else {
                                    Kind::ConflictingSetting
                                },
                                span: Some(LuauSpan {
                                    start: position(start),
                                    end: position(offset),
                                }),
                                message: format!("duplicate .luaurc key '{key}'"),
                            });
                        }
                        object.pending = Some(key.to_owned());
                    }
                    offset = next + 1;
                } else if let Some(Some(object)) = containers.last_mut() {
                    object.pending = None;
                }
            }
            // Primitive values have no nested keys. The upstream parser has
            // already validated them; skip bytes until the next token.
            _ => {
                if let Some(Some(object)) = containers.last_mut() {
                    object.pending = None;
                }
                offset += 1;
            }
        }
    }
    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::luau_spike::{
        LuauDiagnosticOrigin, LuauProjectInput, LuauSession, LuauStatus,
    };
    use crate::vfs::{VfsSourceKind, VirtualFileSystem};
    use crate::LoadedConfig;

    #[cfg(not(windows))]
    const ROOT: &str = "/fixture/game";
    #[cfg(windows)]
    const ROOT: &str = "T:/fixture/game";

    fn workspace() -> ProjectWorkspace {
        ProjectWorkspace::from_loaded(
            ROOT,
            LoadedConfig {
                path: Path::new(ROOT).join("tua.toml"),
                found: true,
                config: crate::parse_config(
                    "language = \"luau\"\nsource = \"src\"\nout = \"build\"\n",
                )
                .unwrap(),
            },
        )
    }

    fn sources(paths: &[&str]) -> Vec<PathBuf> {
        paths
            .iter()
            .map(|path| Path::new(ROOT).join(path))
            .collect()
    }

    fn configs(entries: &[(&str, &str)]) -> BTreeMap<PathBuf, String> {
        entries
            .iter()
            .map(|(path, text)| (Path::new(ROOT).join(path), (*text).to_owned()))
            .collect()
    }

    #[test]
    fn luau_project_config_nearest_mode_aliases_and_init_scope() {
        let workspace = workspace();
        let paths = sources(&[
            "src/main.tua",
            "src/ui/widgets.luau",
            "src/ui/detail/widget.tua",
            "src/ui/init.lua",
            "src/ui/init.tua",
            "src/ui/init.luau",
        ]);
        let config_sources = configs(&[
            (
                ".luaurc",
                r#"{
                "languageMode":"strict",
                "aliases":{"Lib":"./src/lib","Shared":"./src/common","Chain":"@Lib/nested"}
            }"#,
            ),
            (
                "src/ui/.luaurc",
                r#"{
                "languageMode":"nonstrict",
                "aliases":{"LIB":"../ui_lib","FromChild":"@shared/ui"}
            }"#,
            ),
            (
                "src/ui/detail/.luaurc",
                r#"{
                "aliases":{"here":"./"}
            }"#,
            ),
        ]);
        let base = LuauSettings {
            strictness: LuauStrictness::Nocheck,
            ..Default::default()
        };
        let effective = effective_luau_config(&workspace, &config_sources, &paths, &base).unwrap();
        assert!(
            effective.diagnostics.is_empty(),
            "{:?}",
            effective.diagnostics
        );
        assert_eq!(effective.settings.strictness, LuauStrictness::Nocheck);
        for (index, mode) in [
            LuauStrictness::Strict,
            LuauStrictness::Nonstrict,
            LuauStrictness::Nonstrict,
            LuauStrictness::Strict,
            LuauStrictness::Strict,
            LuauStrictness::Strict,
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(effective.settings.module_strictness[&paths[index]], mode);
        }
        let root_lib = effective.alias_target(&paths[0], "LIB").unwrap();
        assert_eq!(root_lib.path, Path::new(ROOT).join("src/lib"));
        assert_eq!(root_lib.config_path, Path::new(ROOT).join(".luaurc"));
        assert_eq!(root_lib.original_case, "Lib");
        let child_lib = effective.alias_target(&paths[1], "lib").unwrap();
        assert_eq!(child_lib.path, Path::new(ROOT).join("src/ui_lib"));
        assert_eq!(
            child_lib.config_path,
            Path::new(ROOT).join("src/ui/.luaurc")
        );
        assert_eq!(child_lib.original_case, "LIB");
        // Inherited aliases retain their declaring config's anchored target;
        // descendant alias overrides do not retarget a parent's alias chain.
        assert_eq!(
            effective.alias_target(&paths[1], "chain").unwrap().path,
            Path::new(ROOT).join("src/lib/nested")
        );
        assert_eq!(
            effective.alias_target(&paths[2], "fromchild").unwrap().path,
            Path::new(ROOT).join("src/common/ui")
        );
        assert_eq!(
            effective.alias_target(&paths[2], "here").unwrap().path,
            Path::new(ROOT).join("src/ui/detail")
        );
        // init module is its directory identity and uses parent config scope.
        assert_eq!(effective.alias_target(&paths[3], "lib"), Some(root_lib));
        assert_eq!(effective.alias_target(&paths[4], "lib"), Some(root_lib));
        assert_eq!(effective.alias_target(&paths[5], "lib"), Some(root_lib));

        // Updating immutable config input changes only its affected scope;
        // previous result is still an owned revision.
        let mut edited = config_sources;
        edited.insert(
            Path::new(ROOT).join("src/ui/.luaurc"),
            r#"{"languageMode":"nocheck","aliases":{"lib":"../changed"}}"#.into(),
        );
        let next = effective_luau_config(&workspace, &edited, &paths, &base).unwrap();
        assert_eq!(
            next.settings.module_strictness[&paths[1]],
            LuauStrictness::Nocheck
        );
        assert_eq!(
            next.alias_target(&paths[1], "lib").unwrap().path,
            Path::new(ROOT).join("src/changed")
        );
        assert_eq!(effective.alias_target(&paths[1], "lib"), Some(child_lib));
        assert_eq!(next.alias_target(&paths[0], "lib"), Some(root_lib));
    }

    #[test]
    fn luau_project_config_confines_aliases_and_reports_cycles() {
        let workspace = workspace();
        let paths = sources(&["src/main.tua", "src/ui/main.tua"]);
        let absolute = Path::new(ROOT).join("src/shared");
        let private = Path::new(ROOT).parent().unwrap().join("private");
        let root_config = serde_json::json!({
            "aliases": {
                "Lib": "./src/lib",
                "Root": ".",
                "Absolute": absolute,
                "Escape": "../escape",
                "AbsoluteEscape": private,
                "Drive": "C:/fixture/private",
                "CrossThenReturn": "../game/src/lib",
                "CycleOne": "@CycleTwo",
                "CycleTwo": "@CycleOne",
                "Unknown": "@missing/sub",
                "ChainEscape": "@Root/../escape",
                "InvalidSuffix": "@Root//fixture/game/src",
                "@invalid": "./src"
            }
        })
        .to_string();
        let config_sources = configs(&[
            (".luaurc", &root_config),
            ("src/ui/.luaurc", r#"{"aliases":{"Lib":"../../../escape"}}"#),
        ]);
        let effective = effective_luau_config(
            &workspace,
            &config_sources,
            &paths,
            &LuauSettings::default(),
        )
        .unwrap();
        let root = &paths[0];
        assert_eq!(
            effective.alias_target(root, "absolute").unwrap().path,
            absolute
        );
        assert_eq!(
            effective.alias_target(root, "root").unwrap().path,
            PathBuf::from(ROOT)
        );
        for name in [
            "escape",
            "absoluteescape",
            "drive",
            "crossthenreturn",
            "cycleone",
            "cycletwo",
            "unknown",
            "chainescape",
            "invalidsuffix",
            "@invalid",
        ] {
            assert!(
                effective.alias_target(root, name).is_none(),
                "unexpected admitted alias {name}"
            );
        }
        assert!(
            effective.alias_target(&paths[1], "lib").is_none(),
            "invalid child override must not silently inherit root alias"
        );
        assert!(effective.alias_target(root, "lib").is_some());
        let kinds = effective
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.kind)
            .collect::<BTreeSet<_>>();
        assert!(kinds.contains(&LuauProjectConfigDiagnosticKind::AliasOutsideWorkspace));
        assert!(kinds.contains(&LuauProjectConfigDiagnosticKind::AliasCycle));
        assert!(kinds.contains(&LuauProjectConfigDiagnosticKind::UnknownAlias));
        assert!(kinds.contains(&LuauProjectConfigDiagnosticKind::InvalidAlias));
    }

    #[test]
    fn luau_project_config_alias_depth_limit_does_not_poison_valid_shorter_chains() {
        let workspace = workspace();
        let paths = sources(&["src/main.tua"]);
        let aliases = (0..65)
            .map(|index| {
                (
                    format!("a{index:02}"),
                    if index == 64 {
                        "./src".to_owned()
                    } else {
                        format!("@a{:02}", index + 1)
                    },
                )
            })
            .collect::<BTreeMap<_, _>>();
        let input = BTreeMap::from([(
            Path::new(ROOT).join(".luaurc"),
            serde_json::json!({"aliases":aliases}).to_string(),
        )]);
        let effective =
            effective_luau_config(&workspace, &input, &paths, &LuauSettings::default()).unwrap();
        assert!(effective.alias_target(&paths[0], "a00").is_none());
        assert_eq!(
            effective.alias_target(&paths[0], "a01").unwrap().path,
            Path::new(ROOT).join("src")
        );
        assert_eq!(effective.diagnostics.len(), 1);
        assert_eq!(
            effective.diagnostics[0].kind,
            LuauProjectConfigDiagnosticKind::LimitExceeded
        );
    }

    #[test]
    fn luau_project_config_inherits_exact_native_lint_and_global_policy() {
        let workspace = workspace();
        let paths = sources(&["src/main.tua", "src/ui/menu.luau", "src/ui/detail/view.tua"]);
        let input = configs(&[
            (
                ".luaurc",
                r#"{"lint":{"LocalUnused":true,"DuplicateLocal":true},"lintErrors":true,"typeErrors":false,"globals":["custom"]}"#,
            ),
            (
                "src/ui/.luaurc",
                r#"{"lint":{"LocalUnused":false},"lintErrors":false,"globals":["other"]}"#,
            ),
            (
                "src/ui/detail/.luaurc",
                r#"{"typeErrors":true,"lint":{"LocalUnused":true}}"#,
            ),
        ]);
        let result =
            effective_luau_config(&workspace, &input, &paths, &LuauSettings::default()).unwrap();
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        let policies = &result.settings.module_diagnostic_policies;
        let main = &policies[&paths[0]];
        assert_eq!(main.enabled, (1 << 7) | (1 << 17));
        assert!(main.lint_errors && !main.type_errors);
        assert_eq!(main.globals, BTreeSet::from(["custom".into()]));
        let menu = &policies[&paths[1]];
        assert_eq!(menu.enabled, 1 << 17);
        assert!(!menu.lint_errors && !menu.type_errors);
        assert_eq!(
            menu.globals,
            BTreeSet::from(["custom".into(), "other".into()])
        );
        let view = &policies[&paths[2]];
        assert_eq!(view.enabled, main.enabled);
        assert!(!view.lint_errors && view.type_errors);
    }

    #[test]
    fn luau_project_config_rejects_conflicting_and_invalid_paths() {
        let workspace = workspace();
        let paths = sources(&["src/main.tua"]);
        let mut config_sources = configs(&[
            (
                ".luaurc",
                r#"{
                "languageMode":"nonstrict",
                // aliases with different case would be overwritten upstream.
                "aliases":{"Lib":"./src/lib","lIB":"./src/other"},
            }"#,
            ),
            ("src/.luaurc", r#"{"target":"lua54"}"#),
            (
                "src/other/.luaurc",
                r#"{"globals":["custom"],"lintErrors":true}"#,
            ),
        ]);
        config_sources.insert(
            PathBuf::from("/fixture/.luaurc"),
            r#"{"languageMode":"nocheck"}"#.into(),
        );
        config_sources.insert(Path::new(ROOT).join("src/.config.luau"), "return {}".into());
        let effective = effective_luau_config(
            &workspace,
            &config_sources,
            &paths,
            &LuauSettings::default(),
        )
        .unwrap();
        assert_eq!(effective.settings.strictness, LuauStrictness::Strict);
        assert!(effective.settings.module_strictness.is_empty());
        assert!(effective.alias_target(&paths[0], "lib").is_none());
        for kind in [
            LuauProjectConfigDiagnosticKind::ConflictingAlias,
            LuauProjectConfigDiagnosticKind::ConflictingSetting,
            LuauProjectConfigDiagnosticKind::OutsideWorkspace,
            LuauProjectConfigDiagnosticKind::InvalidPath,
        ] {
            assert!(
                effective
                    .diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.kind == kind),
                "{kind:?}: {:?}",
                effective.diagnostics
            );
        }
        let duplicate = effective
            .diagnostics
            .iter()
            .find(|d| d.kind == LuauProjectConfigDiagnosticKind::ConflictingAlias)
            .unwrap();
        assert!(duplicate.span.is_some());
        let text = &config_sources[&duplicate.path];
        assert!(duplicate.span.unwrap().to_source_span(text).is_some());

        let repeated_mode = configs(&[(
            ".luaurc",
            r#"{"languageMode":"strict","languageMode":"nocheck"}"#,
        )]);
        let repeated =
            effective_luau_config(&workspace, &repeated_mode, &paths, &LuauSettings::default())
                .unwrap();
        assert_eq!(
            repeated.diagnostics[0].kind,
            LuauProjectConfigDiagnosticKind::ConflictingSetting
        );
        assert!(repeated.settings.module_strictness.is_empty());
    }

    #[test]
    fn luau_project_config_preserves_native_source_directives_and_target_rejection() {
        let workspace = workspace();
        let paths = sources(&["src/main.tua"]);
        let config_sources = configs(&[(".luaurc", r#"{"languageMode":"nocheck"}"#)]);
        let effective = effective_luau_config(
            &workspace,
            &config_sources,
            &paths,
            &LuauSettings::default(),
        )
        .unwrap();
        let mut vfs = VirtualFileSystem::default();
        let mut session = LuauSession::new();
        assert_eq!(
            effective.settings.module_strictness[&paths[0]],
            LuauStrictness::Nocheck
        );
        let mut analyze = |revision, text: &str| {
            vfs.set_disk_file(&paths[0], text, VfsSourceKind::Tua);
            let snapshot = vfs.snapshot();
            session
                .analyze(
                    LuauProjectInput {
                        revision,
                        snapshot: &snapshot,
                        source_paths: &paths,
                        source_overrides: &[],
                        host_modules: &[],
                        allow_incomplete: false,
                        edges: &[],
                        unresolved_requires: &[],
                        definitions: "",
                        settings: &effective.settings,
                        entry: &paths[0],
                        queries: &[],
                    },
                    None,
                )
                .unwrap()
        };
        let relaxed = analyze(1, "return missing_global\n");
        assert_eq!(relaxed.status, LuauStatus::Checked);
        assert!(relaxed.diagnostics.is_empty());
        let source_strict = analyze(2, "--!strict\nreturn missing_global\n");
        assert!(source_strict
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.origin == LuauDiagnosticOrigin::Type));
        let unsupported = analyze(3, "--!nocheck\nreturn table.freeze({})\n");
        assert_eq!(unsupported.status, LuauStatus::PreflightRejected);
        assert!(unsupported
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.origin == LuauDiagnosticOrigin::Target));
    }

    #[test]
    fn luaurc_configures_stock_lua_without_admitting_unmarked_typed_sources() {
        let workspace = ProjectWorkspace::from_loaded(
            ROOT,
            LoadedConfig {
                path: Path::new(ROOT).join("tua.toml"),
                config: crate::ProjectConfig::default(),
                found: true,
            },
        );
        let config_sources = configs(&[(".luaurc", r#"{"languageMode":"strict"}"#)]);
        let paths = sources(&["src/main.lua", "src/typed.tua", "src/typed.luau"]);
        let mut effective = effective_luau_config(
            &workspace,
            &config_sources,
            &paths,
            &LuauSettings::default(),
        )
        .unwrap();
        assert!(effective.diagnostics.is_empty());
        assert_eq!(
            effective.settings.module_strictness[&paths[0]],
            LuauStrictness::Strict
        );
        let mode = effective
            .settings
            .module_strictness
            .remove(&paths[0])
            .unwrap();
        let settings_path = Path::new(ROOT).join("src/./main.lua");
        assert_eq!(settings_path, paths[0]);
        assert_ne!(settings_path.as_os_str(), paths[0].as_os_str());
        effective
            .settings
            .module_strictness
            .insert(settings_path, mode);

        let mut host = crate::AnalysisHost::new();
        host.set_module_path_workspaces([workspace.module_path_workspace()]);
        host.set_file_with_kind(&paths[0], "return 7\n", crate::AnalysisSourceKind::Lua);
        let analyze = |host: &crate::AnalysisHost| {
            host.luau_project_analysis(&workspace, &paths[0], &[], "", &effective, None)
        };
        assert_eq!(analyze(&host).unwrap().analysis.status, LuauStatus::Checked);

        for path in &paths[1..] {
            host.set_file_with_kind(path, "return 7\n", crate::AnalysisSourceKind::Tua);
            let error = analyze(&host).unwrap_err();
            let LuauError::DomainRejected(diagnostics) = error else {
                panic!("expected a typed-source adoption diagnostic, got {error:?}");
            };
            assert_eq!(
                diagnostics,
                [crate::project_model::luau_adoption_required(path)]
            );
            host.remove_file(path);
        }
    }
}
