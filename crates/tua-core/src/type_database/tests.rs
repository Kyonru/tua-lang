use std::{
    collections::BTreeSet,
    fmt::Write as _,
    path::{Path, PathBuf},
};

use crate::{AnalysisHost, AnalysisSourceKind, Fixture, ProjectTypeOrigin, TableField, Type};

fn host_from_fixture(fixture: &Fixture) -> AnalysisHost {
    let mut host = AnalysisHost::new();

    host.set_source_roots([PathBuf::from("src")]);
    for file in fixture.files() {
        let kind = if file
            .path
            .extension()
            .and_then(|extension| extension.to_str())
            == Some("lua")
        {
            AnalysisSourceKind::Lua
        } else {
            AnalysisSourceKind::Tua
        };

        host.set_file_with_kind(&file.path, file.source.clone(), kind);
    }

    host
}

const REEXPORT_DEPTHS: [usize; 5] = [1, 16, 64, 65, 256];

fn reexport_depth_fixture() -> Fixture {
    let mut source = String::from("-- file: src/main.tua\n");

    for depth in REEXPORT_DEPTHS {
        writeln!(
            source,
            "import type {{ Player{depth} }} from \"./chain_{depth:03}/layer_000\""
        )
        .unwrap();
        writeln!(
            source,
            "local _player_{depth}: Player{depth} = {{ health = {depth}, name = \"player\" }}"
        )
        .unwrap();
    }

    for depth in REEXPORT_DEPTHS {
        for layer in 0..depth {
            let target = if layer + 1 == depth {
                "./leaf".to_owned()
            } else {
                format!("./layer_{:03}", layer + 1)
            };
            writeln!(
                source,
                "-- file: src/chain_{depth:03}/layer_{layer:03}.d.tua"
            )
            .unwrap();
            writeln!(source, "export type {{ Player{depth} }} from \"{target}\"").unwrap();
        }
        writeln!(source, "-- file: src/chain_{depth:03}/leaf.d.tua").unwrap();
        writeln!(
            source,
            "export type Player{depth} = {{ health: number, name: string }}"
        )
        .unwrap();
    }

    Fixture::parse(&source)
}
