use std::path::Path;
use tua_core::ProjectWorkspace;

pub(super) fn list(workspace: &ProjectWorkspace, paths: &[&Path]) -> serde_json::Value {
    let root = workspace
        .test_source_root()
        .unwrap_or_else(|| workspace.primary_source_root().to_owned());
    let files = paths.iter().map(|path| {
        let found = crate::source::read_source_file(path).map_err(|error| vec![error]).and_then(|source| {
            if workspace.config().language == tua_core::ProjectLanguage::Luau && workspace.source_classification(path).is_typed() {
                #[cfg(feature = "luau-migration-spike")]
                return tua_core::analysis::luau_test_discovery::discover_luau_tests(path, &source);
                #[cfg(not(feature = "luau-migration-spike"))]
                return Err(vec![tua_core::Diagnostic::error(*path, 1, 1, "This executable was built without the pinned Luau engine")]);
            }
            let parsed = if path.extension().is_some_and(|ext| ext == "lua") {
                tua_core::parse_lua_source(path, source)
            } else { tua_core::parse_tua_source(path, source) }?;
            Ok(tua_core::testing::discover_tests(&parsed))
        });
        let (discovery, error) = match found {
            Ok(found) => (found, None),
            Err(diagnostics) => (tua_core::testing::TestDiscovery::default(), Some(tua_core::format_diagnostics_for_cli(&diagnostics))),
        };
        serde_json::json!({"path": path, "selector": path.strip_prefix(&root).unwrap_or(path), "cases": discovery.cases, "suites": discovery.suites, "error": error})
    }).collect::<Vec<_>>();
    serde_json::json!({"version": 1, "root": workspace.root(), "test_root": root, "source_roots": workspace.source_roots(), "output_root": workspace.primary_output_root(), "files": files})
}
