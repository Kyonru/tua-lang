use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound::{Included, Unbounded};
use std::path::{Component, Path, PathBuf};

use crate::project_model::{
    classify_workspace_source_path, ProjectFileAssociation, ProjectLanguage, ProjectSourceKind,
};
use crate::vfs::{module_name_for_path, normalize_path, ModulePathSeparator};

#[cfg(feature = "luau-migration-spike")]
mod relocation;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectModuleWorkspace {
    root: PathBuf,
    require_roots: Vec<PathBuf>,
    type_libraries: Vec<crate::ProjectTypeLibrary>,
    file_associations: Vec<ProjectFileAssociation>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ModulePathIndex {
    paths: BTreeSet<PathBuf>,
    workspaces: Vec<ModulePathWorkspace>,
}

#[derive(Clone, Debug)]
struct ModulePathWorkspace {
    root: PathBuf,
    require_roots: Vec<PathBuf>,
    modules: BTreeMap<String, PathBuf>,
    candidates: BTreeMap<String, Vec<PathBuf>>,
    declaration_roots: Vec<PathBuf>,
    file_associations: Vec<ProjectFileAssociation>,
}

impl ModulePathWorkspace {
    fn luau_source_kind(&self, path: &Path, configured_extension: &str) -> ProjectSourceKind {
        classify_workspace_source_path(
            path,
            &self.root,
            ProjectLanguage::Luau,
            configured_extension,
            &self.file_associations,
        )
    }
}

/// A static module identity from one immutable source snapshot. A plain Lua
/// module may have an analysis-only interface; the runtime identity remains
/// its actual authored Lua source and package.loaded key.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResolvedLuauModule {
    pub analysis_path: PathBuf,
    pub runtime_path: Option<PathBuf>,
    pub canonical_runtime_key: String,
    pub authored_runtime_key: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LuauModuleResolutionError {
    OutsideWorkspace,
    InvalidSpecifier,
    Missing,
    Ambiguous { candidates: Vec<PathBuf> },
}

impl ProjectModuleWorkspace {
    pub fn new(root: impl Into<PathBuf>, require_roots: impl IntoIterator<Item = PathBuf>) -> Self {
        let root = normalize_path(root.into());
        let mut normalized_require_roots = Vec::new();

        for require_root in require_roots.into_iter().map(normalize_path) {
            if !normalized_require_roots.contains(&require_root) {
                normalized_require_roots.push(require_root);
            }
        }

        Self {
            root,
            require_roots: normalized_require_roots,
            type_libraries: Vec::new(),
            file_associations: Vec::new(),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn require_roots(&self) -> &[PathBuf] {
        &self.require_roots
    }

    pub fn with_type_libraries(
        mut self,
        libraries: impl IntoIterator<Item = crate::ProjectTypeLibrary>,
    ) -> Self {
        self.type_libraries = libraries.into_iter().collect();
        self
    }

    pub fn type_libraries(&self) -> &[crate::ProjectTypeLibrary] {
        &self.type_libraries
    }

    pub(crate) fn with_file_associations(
        mut self,
        associations: impl IntoIterator<Item = ProjectFileAssociation>,
    ) -> Self {
        self.file_associations = associations.into_iter().collect();
        self
    }
}

impl ModulePathIndex {
    pub(crate) fn build<'a>(
        configured_workspaces: &[ProjectModuleWorkspace],
        indexed_paths: impl IntoIterator<Item = &'a Path>,
        source_roots: &[PathBuf],
        separator: ModulePathSeparator,
    ) -> Self {
        let paths = indexed_paths
            .into_iter()
            .map(normalize_path)
            .collect::<BTreeSet<_>>();
        let fallback_workspaces;
        let configured_workspaces = if configured_workspaces.is_empty() {
            fallback_workspaces = source_roots
                .iter()
                .map(|root| ProjectModuleWorkspace::new(root.clone(), [root.clone()]))
                .collect::<Vec<_>>();
            fallback_workspaces.as_slice()
        } else {
            configured_workspaces
        };
        let mut workspaces = configured_workspaces
            .iter()
            .map(|workspace| {
                let candidates =
                    project_module_candidates(&paths, &workspace.require_roots, separator);
                // Preserve the legacy lookup's historical precedence until
                // that mode is retired. The Luau resolver uses every
                // candidate instead, and never picks an ambiguous path.
                let modules = candidates
                    .iter()
                    .filter_map(|(key, paths)| Some((key.clone(), paths.first()?.clone())))
                    .collect();
                ModulePathWorkspace {
                    root: workspace.root.clone(),
                    require_roots: workspace.require_roots.clone(),
                    modules,
                    candidates,
                    declaration_roots: workspace
                        .type_libraries
                        .iter()
                        .map(|library| library.root().to_path_buf())
                        .collect(),
                    file_associations: workspace.file_associations.clone(),
                }
            })
            .collect::<Vec<_>>();

        workspaces.sort_by(|left, right| left.root.cmp(&right.root));

        Self { paths, workspaces }
    }

    pub(crate) fn paths_under<'a>(&'a self, directory: &'a Path) -> impl Iterator<Item = &'a Path> {
        self.paths
            .range::<Path, _>((Included(directory), Unbounded))
            .map(PathBuf::as_path)
            .take_while(move |path| path.starts_with(directory))
    }

    pub(crate) fn project_modules_for_path(
        &self,
        path: &Path,
    ) -> Option<&BTreeMap<String, PathBuf>> {
        let path = normalize_path(path);

        self.workspaces
            .iter()
            .filter(|workspace| path.starts_with(&workspace.root))
            .max_by_key(|workspace| workspace.root.components().count())
            .or_else(|| self.workspaces.first())
            .map(|workspace| &workspace.modules)
    }

    /// Resolve an actual literal require site, supplied by upstream analysis,
    /// without accessing the filesystem. Relative paths may move upward only
    /// within their containing require root. A known canonical collision is
    /// an error even if an explicit extension names just one conflicting
    /// source; two authored runtime modules cannot share a package key.
    pub(crate) fn resolve_luau_requirement(
        &self,
        importer: &Path,
        literal: &str,
        configured_extension: &str,
        separator: ModulePathSeparator,
    ) -> Result<ResolvedLuauModule, LuauModuleResolutionError> {
        self.resolve_luau_requirement_with_alias(
            importer,
            literal,
            configured_extension,
            separator,
            None,
        )
    }

    /// An alias base is a trusted, already confined path from the shared
    /// upstream .luaurc configuration model, not an ambient disk lookup.
    pub(crate) fn resolve_luau_requirement_with_alias(
        &self,
        importer: &Path,
        literal: &str,
        configured_extension: &str,
        separator: ModulePathSeparator,
        alias_base: Option<&Path>,
    ) -> Result<ResolvedLuauModule, LuauModuleResolutionError> {
        self.resolve_luau_requirement_with_declarations(
            importer,
            literal,
            configured_extension,
            separator,
            alias_base,
            &BTreeMap::new(),
        )
    }

    /// Workspace ownership matches the project model: prefer containing
    /// project roots, otherwise admit only the deepest uniquely owned
    /// explicitly configured external source/declaration root.
    fn workspace_for_luau_importer(&self, path: &Path) -> Option<&ModulePathWorkspace> {
        if let Some(workspace) = self
            .workspaces
            .iter()
            .filter(|workspace| path.starts_with(&workspace.root))
            .max_by_key(|workspace| workspace.root.components().count())
        {
            return Some(workspace);
        }
        let mut selected = None;
        let mut ambiguous = false;
        for workspace in &self.workspaces {
            let Some(depth) = workspace
                .require_roots
                .iter()
                .chain(&workspace.declaration_roots)
                .filter(|root| path.starts_with(root))
                .map(|root| root.components().count())
                .max()
            else {
                continue;
            };
            match selected {
                Some((_, prior)) if prior > depth => {}
                Some((_, prior)) if prior == depth => ambiguous = true,
                _ => {
                    selected = Some((workspace, depth));
                    ambiguous = false;
                }
            }
        }
        (!ambiguous)
            .then(|| selected.map(|(workspace, _)| workspace))
            .flatten()
    }

    #[cfg(feature = "luau-migration-spike")]
    pub(crate) fn luau_workspace_root(&self, path: &Path) -> Option<&Path> {
        self.workspace_for_luau_importer(path)
            .map(|workspace| workspace.root.as_path())
    }

    /// Explicit source-derived declaration library namespace overlays are
    /// analysis-only and cannot replace an authored typed implementation.
    pub(crate) fn resolve_luau_requirement_with_declarations(
        &self,
        importer: &Path,
        literal: &str,
        configured_extension: &str,
        separator: ModulePathSeparator,
        alias_base: Option<&Path>,
        declaration_modules: &BTreeMap<String, Vec<PathBuf>>,
    ) -> Result<ResolvedLuauModule, LuauModuleResolutionError> {
        use LuauModuleResolutionError as Error;
        let importer = normalize_path(importer);
        let workspace = self
            .workspace_for_luau_importer(&importer)
            .ok_or(Error::OutsideWorkspace)?;
        // Reject ambiguous platform separators and drive/absolute paths
        // before normalization, even when running on a Unix development host.
        if literal.is_empty() || literal.contains(['\0', '\\', ':']) || literal.starts_with('/') {
            return Err(Error::InvalidSpecifier);
        }

        let relative = literal.starts_with("./") || literal.starts_with("../");
        let mut explicit_path = None;
        let relative_base = if relative {
            Some(relative_luau_module_base(
                &importer,
                literal,
                &workspace.require_roots,
            )?)
        } else if let Some(alias) = literal.strip_prefix('@') {
            let (name, suffix) = alias.split_once('/').unwrap_or((alias, ""));
            if name.is_empty() {
                return Err(Error::InvalidSpecifier);
            }
            let mut base = alias_base
                .or_else(|| {
                    name.eq_ignore_ascii_case("self")
                        .then(|| importer.parent())
                        .flatten()
                })
                .ok_or(Error::Missing)?
                .to_path_buf();
            for part in Path::new(suffix).components() {
                match part {
                    Component::Normal(name) => base.push(name),
                    Component::CurDir => {}
                    Component::ParentDir => return Err(Error::OutsideWorkspace),
                    _ => return Err(Error::InvalidSpecifier),
                }
            }
            let root = workspace
                .require_roots
                .iter()
                .filter(|root| base.starts_with(root))
                .max_by_key(|root| root.components().count())
                .ok_or(Error::OutsideWorkspace)?;
            Some((base, root))
        } else {
            None
        };
        let key = if let Some((base, root)) = relative_base {
            let role = workspace.luau_source_kind(&base, configured_extension);
            if role != ProjectSourceKind::Other {
                explicit_path = Some(base.clone());
                module_name_for_path(root, &base, separator).ok_or(Error::InvalidSpecifier)?
            } else {
                // module_name_for_path removes a filename suffix; append a
                // fictitious extension for an extensionless relative module
                // key, preserving dots inside actual directory names.
                let mut named = base.as_os_str().to_os_string();
                named.push(".tua");
                module_name_for_path(root, PathBuf::from(named), separator)
                    .ok_or(Error::InvalidSpecifier)?
            }
        } else {
            unqualified_luau_module_key(literal, separator)?
        };
        let paths = workspace
            .candidates
            .get(&key)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let mut runtime = Vec::new();
        let mut declarations = Vec::new();
        for path in paths {
            if workspace
                .declaration_roots
                .iter()
                .any(|root| path.starts_with(root))
            {
                continue;
            }
            let role = workspace.luau_source_kind(path, configured_extension);
            if role.has_runtime_module() {
                runtime.push(path.clone());
            } else if role == ProjectSourceKind::Declaration {
                declarations.push(path.clone());
            }
        }
        if let Some(mapped) = declaration_modules.get(&key) {
            declarations.extend(
                mapped
                    .iter()
                    .filter(|path| {
                        self.paths.contains(*path)
                            && workspace
                                .declaration_roots
                                .iter()
                                .any(|root| path.starts_with(root))
                    })
                    .cloned(),
            );
            declarations.sort();
            declarations.dedup();
        }
        if explicit_path
            .as_ref()
            .is_some_and(|explicit| !runtime.contains(explicit) && !declarations.contains(explicit))
        {
            return Err(Error::Missing);
        }
        // A single declaration can describe ordinary Lua or a declaration-
        // only module. It cannot override a second typed implementation.
        let typed_runtime = runtime.first().is_some_and(|path| {
            workspace.luau_source_kind(path, configured_extension) != ProjectSourceKind::Lua
        });
        if runtime.len() > 1 || declarations.len() > 1 || typed_runtime && !declarations.is_empty()
        {
            let mut candidates = runtime;
            candidates.extend(declarations);
            candidates.sort();
            return Err(Error::Ambiguous { candidates });
        }
        let analysis_path = declarations
            .into_iter()
            .next()
            .or_else(|| runtime.first().cloned())
            .ok_or(Error::Missing)?;
        let runtime_path = runtime.into_iter().next();
        let authored_runtime_key = if workspace.luau_source_kind(&importer, configured_extension)
            == ProjectSourceKind::Lua
        {
            literal.to_owned()
        } else {
            key.clone()
        };
        Ok(ResolvedLuauModule {
            analysis_path,
            runtime_path,
            canonical_runtime_key: key,
            authored_runtime_key,
        })
    }

    #[cfg(feature = "luau-migration-spike")]
    pub(crate) fn occupies_luau_module_key(
        &self,
        importer: &Path,
        key: &str,
        configured_extension: &str,
        declaration_modules: &BTreeMap<String, Vec<PathBuf>>,
    ) -> bool {
        let Some(workspace) = self.workspace_for_luau_importer(importer) else {
            return true;
        };
        declaration_modules
            .get(key)
            .is_some_and(|paths| !paths.is_empty())
            || workspace.candidates.get(key).is_some_and(|paths| {
                paths.iter().any(|path| {
                    let role = workspace.luau_source_kind(path, configured_extension);
                    (role.has_runtime_module() || role == ProjectSourceKind::Declaration)
                        && !workspace
                            .declaration_roots
                            .iter()
                            .any(|root| path.starts_with(root))
                })
            })
    }
}

pub(crate) fn unqualified_luau_module_key(
    literal: &str,
    separator: ModulePathSeparator,
) -> Result<String, LuauModuleResolutionError> {
    if literal.starts_with('.') || literal.split(['.', '/']).any(str::is_empty) {
        return Err(LuauModuleResolutionError::InvalidSpecifier);
    }
    Ok(match separator {
        ModulePathSeparator::Dot => literal.replace('/', "."),
        ModulePathSeparator::Slash => literal.replace('.', "/"),
    })
}

pub(crate) fn relative_luau_module_base<'a>(
    importer: &Path,
    literal: &str,
    require_roots: &'a [PathBuf],
) -> Result<(PathBuf, &'a PathBuf), LuauModuleResolutionError> {
    use LuauModuleResolutionError as Error;
    let importer_root = require_roots
        .iter()
        .filter(|root| importer.starts_with(root))
        .max_by_key(|root| root.components().count())
        .ok_or(Error::OutsideWorkspace)?;
    let mut base = importer
        .parent()
        .ok_or(Error::OutsideWorkspace)?
        .to_path_buf();
    // Upstream's module identity for init files is their directory.
    // Relative requires start from that module's parent. The @self spelling
    // explicitly addresses children of the init directory.
    if importer.file_stem().is_some_and(|stem| stem == "init")
        && (base == *importer_root || !base.pop() || !base.starts_with(importer_root))
    {
        return Err(Error::OutsideWorkspace);
    }
    for part in Path::new(literal).components() {
        match part {
            Component::CurDir => {}
            Component::Normal(name) => base.push(name),
            Component::ParentDir if base != *importer_root => {
                if !base.pop() || !base.starts_with(importer_root) {
                    return Err(Error::OutsideWorkspace);
                }
            }
            Component::ParentDir => return Err(Error::OutsideWorkspace),
            _ => return Err(Error::InvalidSpecifier),
        }
    }
    Ok((base, importer_root))
}

fn project_module_candidates(
    paths: &BTreeSet<PathBuf>,
    require_roots: &[PathBuf],
    separator: ModulePathSeparator,
) -> BTreeMap<String, Vec<PathBuf>> {
    let mut modules: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();

    for root in require_roots {
        for path in paths
            .range::<Path, _>((Included(root.as_path()), Unbounded))
            .take_while(|path| path.starts_with(root))
        {
            let selected_root = require_roots
                .iter()
                .filter(|candidate| path.starts_with(candidate))
                .max_by_key(|candidate| candidate.components().count());
            if selected_root != Some(root) {
                continue;
            }
            let Some(name) = module_name_for_path(root, path, separator) else {
                continue;
            };

            modules.entry(name).or_default().push(path.clone());
        }
    }

    modules
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luau_index(paths: &[&str]) -> ModulePathIndex {
        let workspaces = [ProjectModuleWorkspace::new("game", ["game/src".into()])];
        ModulePathIndex::build(
            &workspaces,
            paths.iter().map(Path::new),
            &[],
            ModulePathSeparator::Dot,
        )
    }

    #[test]
    fn luau_module_lookup_shares_canonical_identity_and_plain_lua_key() {
        let index = luau_index(&[
            "game/src/main.tua",
            "game/src/player/init.luau",
            "game/src/player/render.tua",
            "game/src/legacy.lua",
            "game/src/other.lua",
        ]);
        let resolve = |from, literal| {
            index.resolve_luau_requirement(
                Path::new(from),
                literal,
                "tua",
                ModulePathSeparator::Dot,
            )
        };
        let dotted = resolve("game/src/main.tua", "player").unwrap();
        let relative = resolve("game/src/player/render.tua", "../player").unwrap();
        let explicit = resolve("game/src/main.tua", "./player/init.luau").unwrap();
        assert_eq!(dotted, explicit);
        assert_eq!(dotted, relative);
        assert_eq!(dotted.analysis_path, Path::new("game/src/player/init.luau"));
        assert_eq!(dotted.canonical_runtime_key, "player");
        assert_eq!(
            resolve("game/src/player/init.luau", "./other")
                .unwrap()
                .analysis_path,
            Path::new("game/src/other.lua"),
        );
        assert_eq!(
            resolve("game/src/player/init.luau", "@self/render")
                .unwrap()
                .analysis_path,
            Path::new("game/src/player/render.tua"),
        );
        assert_eq!(
            index
                .resolve_luau_requirement_with_alias(
                    Path::new("game/src/main.tua"),
                    "@Game/player",
                    "tua",
                    ModulePathSeparator::Dot,
                    Some(Path::new("game/src")),
                )
                .unwrap(),
            dotted,
        );
        assert_eq!(
            index.resolve_luau_requirement_with_alias(
                Path::new("game/src/main.tua"),
                "@Game/../other",
                "tua",
                ModulePathSeparator::Dot,
                Some(Path::new("game/src")),
            ),
            Err(LuauModuleResolutionError::OutsideWorkspace),
        );
        let ordinary = resolve("game/src/legacy.lua", "player/render").unwrap();
        assert_eq!(ordinary.canonical_runtime_key, "player.render");
        assert_eq!(ordinary.authored_runtime_key, "player/render");
        assert_eq!(
            resolve("game/src/main.tua", "../src/player"),
            Err(LuauModuleResolutionError::OutsideWorkspace)
        );
        assert_eq!(
            resolve("game/src/main.tua", "./player/init.tua"),
            Err(LuauModuleResolutionError::Missing)
        );
        assert_eq!(
            resolve("game/src/main.tua", "C:/game/src/player"),
            Err(LuauModuleResolutionError::InvalidSpecifier)
        );
        assert_eq!(
            resolve("other/src/main.tua", "player"),
            Err(LuauModuleResolutionError::OutsideWorkspace)
        );
    }

    #[test]
    fn luau_module_lookup_does_not_choose_ambiguous_runtime_or_declarations() {
        let index = luau_index(&[
            "game/src/main.tua",
            "game/src/collision.tua",
            "game/src/collision.luau",
            "game/src/legacy.lua",
            "game/src/legacy.d.luau",
            "game/src/contracts.d.luau",
            "game/src/duplicate.d.tua",
            "game/src/duplicate.d.luau",
            "game/src/typed.tua",
            "game/src/typed.d.luau",
            "game/src/init_collision.lua",
            "game/src/init_collision/init.luau",
        ]);
        let resolve = |literal| {
            index.resolve_luau_requirement(
                Path::new("game/src/main.tua"),
                literal,
                "tua",
                ModulePathSeparator::Dot,
            )
        };
        for literal in [
            "collision",
            "./collision.tua",
            "duplicate",
            "typed",
            "init_collision",
        ] {
            let Err(LuauModuleResolutionError::Ambiguous { candidates }) = resolve(literal) else {
                panic!("expected a collision for {literal}");
            };
            assert_eq!(candidates.len(), 2);
        }
        let legacy = resolve("legacy").unwrap();
        assert_eq!(legacy.analysis_path, Path::new("game/src/legacy.d.luau"));
        assert_eq!(
            legacy.runtime_path.as_deref(),
            Some(Path::new("game/src/legacy.lua"))
        );
        let declaration = resolve("contracts").unwrap();
        assert_eq!(
            declaration.analysis_path,
            Path::new("game/src/contracts.d.luau")
        );
        assert_eq!(declaration.runtime_path, None);
    }

    #[test]
    fn scopes_module_names_to_the_nearest_workspace_and_all_of_its_require_roots() {
        let workspaces = [
            ProjectModuleWorkspace::new("game-a", ["game-a/src".into(), "game-a/vendor".into()]),
            ProjectModuleWorkspace::new("game-b", ["game-b/src".into()]),
        ];
        let paths = [
            PathBuf::from("game-a/src/main.tua"),
            PathBuf::from("game-a/vendor/feel/init.lua"),
            PathBuf::from("game-b/src/player.tua"),
        ];
        let index = ModulePathIndex::build(
            &workspaces,
            paths.iter().map(PathBuf::as_path),
            &[],
            ModulePathSeparator::Dot,
        );
        let game_a = index
            .project_modules_for_path(Path::new("game-a/src/main.tua"))
            .expect("game-a workspace should be indexed");

        assert_eq!(
            game_a.get("feel").map(PathBuf::as_path),
            Some(Path::new("game-a/vendor/feel/init.lua"))
        );
        assert!(!game_a.contains_key("player"));
    }

    #[test]
    fn preserves_require_root_precedence_for_duplicate_module_names() {
        let workspace = ProjectModuleWorkspace::new(
            "game",
            ["game/src".into(), "game/build".into(), "game".into()],
        );
        let paths = [
            PathBuf::from("game/build/player.lua"),
            PathBuf::from("game/src/player.tua"),
            PathBuf::from("game/vendor/feel/init.lua"),
        ];
        let index = ModulePathIndex::build(
            &[workspace],
            paths.iter().map(PathBuf::as_path),
            &[],
            ModulePathSeparator::Dot,
        );
        let modules = index
            .project_modules_for_path(Path::new("game/src/main.tua"))
            .expect("game workspace should be indexed");

        assert_eq!(
            modules.get("player").map(PathBuf::as_path),
            Some(Path::new("game/src/player.tua"))
        );
        assert_eq!(
            modules.get("vendor.feel").map(PathBuf::as_path),
            Some(Path::new("game/vendor/feel/init.lua"))
        );
    }
}
