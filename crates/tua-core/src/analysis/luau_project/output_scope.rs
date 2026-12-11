//! Publication scope for plain Lua deliberately authored in an otherwise
//! excluded output root. Admission and canonical require facts stay complete:
//! an unrelated runtime oracle or utility is not a compiled source entry.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::LuauModuleEdge;

#[derive(Debug, Default)]
pub(super) struct OutputDiagnosticScope {
    output_modules: BTreeSet<PathBuf>,
    forward: BTreeMap<PathBuf, BTreeSet<PathBuf>>,
}

impl OutputDiagnosticScope {
    pub(super) fn new(
        authored_output_paths: &BTreeSet<PathBuf>,
        edges: &BTreeSet<LuauModuleEdge>,
    ) -> Self {
        if authored_output_paths.is_empty() {
            return Self::default();
        }
        let output_modules = authored_output_paths.clone();
        let mut forward = BTreeMap::<PathBuf, BTreeSet<PathBuf>>::new();
        let mut reverse = BTreeMap::<&Path, BTreeSet<&Path>>::new();
        for edge in edges {
            reverse
                .entry(&edge.target)
                .or_default()
                .insert(&edge.importer);
        }
        // Only modules that can reach an authored output matter here. Build
        // this bounded projection of the already resolved graph once per
        // revision, not a fresh source scan or another type analysis.
        let mut relevant = BTreeSet::<&Path>::new();
        let mut pending = output_modules
            .iter()
            .map(PathBuf::as_path)
            .collect::<Vec<_>>();
        while let Some(module) = pending.pop() {
            if !relevant.insert(module) {
                continue;
            }
            if let Some(importers) = reverse.get(module) {
                pending.extend(importers.iter().copied());
            }
        }
        for edge in edges {
            if relevant.contains(edge.target.as_path()) {
                forward
                    .entry(edge.importer.clone())
                    .or_default()
                    .insert(edge.target.clone());
            }
        }
        Self {
            output_modules,
            forward,
        }
    }

    pub(super) fn disconnected(&self, entry: &Path) -> BTreeSet<PathBuf> {
        let mut disconnected = self.output_modules.clone();
        if disconnected.is_empty() {
            return disconnected;
        }
        let mut visited = BTreeSet::<&Path>::new();
        let mut pending = vec![entry];
        while let Some(module) = pending.pop() {
            if !visited.insert(module) {
                continue;
            }
            disconnected.remove(module);
            if disconnected.is_empty() {
                break;
            }
            if let Some(targets) = self.forward.get(module) {
                pending.extend(targets.iter().map(PathBuf::as_path));
            }
        }
        disconnected
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_direct_or_transitive_output_dependencies_publish_diagnostics() {
        let paths = ["build/utility.lua", "build/oracle.lua", "build/other.lua"]
            .into_iter()
            .map(PathBuf::from)
            .collect::<BTreeSet<_>>();
        let edge = |importer: &str, target: &str| LuauModuleEdge {
            importer: PathBuf::from(importer),
            literal: target.to_owned(),
            target: PathBuf::from(target),
        };
        let edges = [
            edge("src/main.tua", "src/forward.tua"),
            edge("src/forward.tua", "build/utility.lua"),
            edge("build/utility.lua", "build/other.lua"),
            edge("build/other.lua", "build/utility.lua"),
            edge("src/ordinary.tua", "src/ordinary_dep.tua"),
        ]
        .into_iter()
        .collect();
        let scope = OutputDiagnosticScope::new(&paths, &edges);
        let oracle = [PathBuf::from("build/oracle.lua")].into_iter().collect();
        assert_eq!(scope.disconnected(Path::new("src/main.tua")), oracle);
        assert_eq!(scope.disconnected(Path::new("build/utility.lua")), oracle);
        assert_eq!(scope.disconnected(Path::new("src/ordinary.tua")), paths);
        assert_eq!(
            scope.disconnected(Path::new("build/oracle.lua")),
            [
                PathBuf::from("build/utility.lua"),
                PathBuf::from("build/other.lua")
            ]
            .into_iter()
            .collect()
        );
        assert!(OutputDiagnosticScope::new(&BTreeSet::new(), &edges)
            .disconnected(Path::new("src/main.tua"))
            .is_empty());
    }
}
