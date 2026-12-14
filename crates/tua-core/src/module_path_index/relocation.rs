//! Hypothetical authored module moves for a read-only workspace edit preview.
use super::{project_module_candidates, ModulePathIndex};
use crate::analysis::luau_spike::LuauError;
use crate::vfs::ModulePathSeparator;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

impl ModulePathIndex {
    pub(crate) fn relocate_workspace(
        &self,
        root: &Path,
        moves: &BTreeMap<PathBuf, PathBuf>,
        separator: ModulePathSeparator,
    ) -> Result<Self, LuauError> {
        let mut result = self.clone();
        if !result
            .workspaces
            .iter()
            .any(|workspace| workspace.root == root)
        {
            return Err(LuauError::InvalidInput(
                "Missing module move workspace".into(),
            ));
        }
        let mut destinations = BTreeSet::new();
        for (old, new) in moves {
            if !self.paths.contains(old)
                || !destinations.insert(new)
                || (self.paths.contains(new) && !moves.contains_key(new))
                || self
                    .workspaces
                    .iter()
                    .filter(|workspace| workspace.root != root)
                    .any(|workspace| {
                        workspace
                            .require_roots
                            .iter()
                            .chain(workspace.declaration_roots.iter())
                            .any(|base| old.starts_with(base) || new.starts_with(base))
                    })
            {
                return Err(LuauError::InvalidInput(format!(
                    "Module move is outside its index or conflicts with another source: {}",
                    new.display()
                )));
            }
        }
        for old in moves.keys() {
            result.paths.remove(old);
        }
        result.paths.extend(moves.values().cloned());
        let workspace = result
            .workspaces
            .iter_mut()
            .find(|workspace| workspace.root == root)
            .expect("checked workspace");
        workspace.candidates =
            project_module_candidates(&result.paths, &workspace.require_roots, separator);
        workspace.modules = workspace
            .candidates
            .iter()
            .filter_map(|(key, paths)| Some((key.clone(), paths.first()?.clone())))
            .collect();
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::module_path_index::ProjectModuleWorkspace;
    #[test]
    fn luau_module_move_index_rejects_conflict_and_keeps_original_snapshot() {
        let root = PathBuf::from("/project");
        let source = root.join("src");
        let old = source.join("a.tua");
        let other = source.join("b.luau");
        let importer = source.join("main.tua");
        let original = ModulePathIndex::build(
            &[ProjectModuleWorkspace::new(root.clone(), [source.clone()])],
            [old.as_path(), other.as_path(), importer.as_path()],
            std::slice::from_ref(&source),
            ModulePathSeparator::Dot,
        );
        assert!(original
            .relocate_workspace(
                &root,
                &BTreeMap::from([(old.clone(), other.clone())]),
                ModulePathSeparator::Dot
            )
            .is_err());
        let new = source.join("c.luau");
        let relocated = original
            .relocate_workspace(
                &root,
                &BTreeMap::from([(old.clone(), new.clone())]),
                ModulePathSeparator::Dot,
            )
            .unwrap();
        assert_eq!(
            original
                .resolve_luau_requirement(&importer, "./a", "tua", ModulePathSeparator::Dot)
                .unwrap()
                .analysis_path,
            old
        );
        assert!(relocated
            .resolve_luau_requirement(&importer, "./a", "tua", ModulePathSeparator::Dot)
            .is_err());
        assert_eq!(
            relocated
                .resolve_luau_requirement(&importer, "./c", "tua", ModulePathSeparator::Dot)
                .unwrap()
                .analysis_path,
            new
        );
    }
}

#[cfg(test)]
mod external_tests {
    use super::*;
    use crate::module_path_index::{LuauModuleResolutionError, ProjectModuleWorkspace};

    #[test]
    fn luau_external_importer_uses_only_deepest_unique_explicit_owner() {
        let external = PathBuf::from("/vendor/authored");
        let importer = external.join("main.luau");
        let dep = external.join("nested/dep.tua");
        let root = PathBuf::from("/project");
        let secondary = PathBuf::from("/other");
        let workspaces = [ProjectModuleWorkspace::new(
            root.clone(),
            [external.clone()],
        )];
        let paths = [importer.as_path(), dep.as_path()];
        let original = ModulePathIndex::build(
            &workspaces,
            paths,
            std::slice::from_ref(&external),
            ModulePathSeparator::Dot,
        );
        assert_eq!(
            original
                .resolve_luau_requirement(
                    &importer,
                    "./nested/dep",
                    "tua",
                    ModulePathSeparator::Dot,
                )
                .unwrap()
                .analysis_path,
            dep,
        );
        assert_eq!(
            original.resolve_luau_requirement(
                &importer,
                "../escape",
                "tua",
                ModulePathSeparator::Dot,
            ),
            Err(LuauModuleResolutionError::OutsideWorkspace),
        );
        let ambiguous = ModulePathIndex::build(
            &[
                workspaces[0].clone(),
                ProjectModuleWorkspace::new(secondary, [external.clone()]),
            ],
            paths,
            std::slice::from_ref(&external),
            ModulePathSeparator::Dot,
        );
        assert_eq!(
            ambiguous.resolve_luau_requirement(
                &importer,
                "./nested/dep",
                "tua",
                ModulePathSeparator::Dot,
            ),
            Err(LuauModuleResolutionError::OutsideWorkspace)
        );
        let moved = external.join("nested/new.luau");
        let relocated = original
            .relocate_workspace(
                &root,
                &BTreeMap::from([(dep, moved.clone())]),
                ModulePathSeparator::Dot,
            )
            .unwrap();
        assert_eq!(
            relocated
                .resolve_luau_requirement(
                    &importer,
                    "./nested/new",
                    "tua",
                    ModulePathSeparator::Dot,
                )
                .unwrap()
                .analysis_path,
            moved,
        );
    }
}
