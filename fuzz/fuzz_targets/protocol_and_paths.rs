#![no_main]
use libfuzzer_sys::fuzz_target;
use std::path::{Component, Path};

fuzz_target!(|data: &[u8]| {
    tua_lsp::fuzz_transport(data);
    #[cfg(feature = "luau-migration-spike")]
    verify_native_cursor(data);
    let root = Path::new("/tua-fuzz-root");
    let name = String::from_utf8_lossy(data);
    let target = root.join(name.as_ref());
    if tua_core::path_security::reject_symlink_path(root, &target).is_ok() {
        let relative = target.strip_prefix(root).unwrap();
        assert!(relative
            .components()
            .all(|part| matches!(part, Component::Normal(_) | Component::CurDir)));
    }
});

#[cfg(feature = "luau-migration-spike")]
fn verify_native_cursor(data: &[u8]) {
    use std::path::PathBuf;
    use tua_core::{
        analysis::luau_spike::{LuauProjectInput, LuauQuery, LuauSession, LuauSettings},
        vfs::{VfsSourceKind, VirtualFileSystem},
        SourcePosition,
    };
    let source = String::from_utf8_lossy(&data[..data.len().min(4096)]).into_owned();
    let path = PathBuf::from("fuzz/main.luau");
    let mut vfs = VirtualFileSystem::new();
    vfs.set_disk_file(&path, source, VfsSourceKind::Tua)
        .unwrap();
    let snapshot = vfs.snapshot();
    let mut session = LuauSession::new();
    let result = session.analyze(
        LuauProjectInput {
            revision: 1,
            snapshot: &snapshot,
            source_paths: std::slice::from_ref(&path),
            source_overrides: &[],
            host_modules: &[],
            allow_incomplete: true,
            edges: &[],
            unresolved_requires: &[],
            definitions: "",
            settings: &LuauSettings::default(),
            entry: &path,
            queries: &[LuauQuery {
                id: "fuzz-cursor".into(),
                position: SourcePosition { line: 1, column: 1 },
                complete: true,
                operation: None,
                options: None,
            }],
        },
        None,
    );
    if let Ok(result) = result {
        assert!(result.stamp.matches(1, &snapshot));
    }
}
