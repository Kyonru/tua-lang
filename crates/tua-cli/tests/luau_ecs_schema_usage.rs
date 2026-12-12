#![cfg(feature = "luau-migration-spike")]

mod support;

use std::fs;
use support::{tua, TempDir};

#[test]
fn checked_ecs_schema_labels_keep_only_the_resolved_types_live() {
    let project = TempDir::new("luau-ecs-schema-usage");
    let root = project.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("tua.toml"),
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\ntarget = \"lua51\"\n",
    )
    .unwrap();
    fs::write(
        root.join("src/types.tua"),
        "export type Vector = { dx: number }\nreturn {}\n",
    )
    .unwrap();
    fs::write(
        root.join("src/components.luau"),
        r#"local Used = require("./types")
local UnusedImport = require("./types")
type Detail = { health: number }
type Actor = { current: Detail }
type UnusedDependency = { label: string }
type UnusedAlias = { item: UnusedDependency }
local makeComponent = ECS.component
local Body = makeComponent("Body", { actor = "Actor", motion = "Used.Vector" })
local fake = function(_name: string, label: string)
  return label
end
local unrelated = fake("Other", "UnusedAlias")
return { Body = Body, unrelated = unrelated }
"#,
    )
    .unwrap();

    let output = tua()
        .args(["lint", "--strict"])
        .current_dir(root)
        .output()
        .unwrap();
    let diagnostics = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{diagnostics}");
    let unused_imports: Vec<_> = diagnostics
        .lines()
        .filter(|line| line.contains("TL4054"))
        .collect();
    assert_eq!(unused_imports.len(), 1, "{diagnostics}");
    assert!(
        unused_imports[0].contains("'UnusedImport'"),
        "{diagnostics}"
    );
    let unused_types: Vec<_> = diagnostics
        .lines()
        .filter(|line| line.contains("TL4075"))
        .collect();
    assert_eq!(unused_types.len(), 2, "{diagnostics}");
    assert!(
        unused_types[0].contains("`UnusedDependency`"),
        "{diagnostics}"
    );
    assert!(unused_types[1].contains("`UnusedAlias`"), "{diagnostics}");
}
