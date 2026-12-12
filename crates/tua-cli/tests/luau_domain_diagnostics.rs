#![cfg(feature = "luau-migration-spike")]

mod support;

use std::fs;
use support::{tua, TempDir};

const PROJECT: &str =
    "language = \"luau\"\nsource = \"src\"\nout = \"build\"\ntarget = \"lua51\"\n";

#[test]
fn empty_ecs_query_and_system_report_the_domain_error() {
    let project = TempDir::new("luau-empty-ecs-query");
    let root = project.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("tua.toml"), PROJECT).unwrap();
    fs::write(
        root.join("src/main.tua"),
        r#"local world = ECS.world()
local query = world:query({})
local system = ECS.system(world, ({}), function() end)
local other = { query = function(_self, _options) return {} end }
return { query, system, other:query({}) }
"#,
    )
    .unwrap();

    let output = tua().arg("check").current_dir(root).output().unwrap();
    let diagnostics = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{diagnostics}");
    assert_eq!(
        diagnostics
            .matches("TL5003: ECS system/query requires at least one component")
            .count(),
        2,
        "{diagnostics}",
    );
    assert!(diagnostics.contains("main.tua:2:27"), "{diagnostics}");
    assert!(diagnostics.contains("main.tua:3:35"), "{diagnostics}");
}

#[test]
fn save_domain_diagnostics_keep_their_code_and_severity_control() {
    let project = TempDir::new("luau-save-domain-diagnostic");
    let root = project.path();
    fs::create_dir_all(root.join("src")).unwrap();
    let config = root.join("tua.toml");
    fs::write(&config, PROJECT).unwrap();
    fs::write(
        root.join("src/main.luau"),
        r#"local Profile = Save.contract({
  slot = "bad/path",
  version = 2,
  max_bytes = 12,
  schema = Save.record({ score = Save.number(0) }),
})
local count: number = "wrong"
return Profile, count
"#,
    )
    .unwrap();

    let check = || {
        let output = tua().arg("check").current_dir(root).output().unwrap();
        assert!(!output.status.success());
        String::from_utf8(output.stderr).unwrap()
    };
    let diagnostics = check();
    assert_eq!(diagnostics.matches("TL5011").count(), 2, "{diagnostics}");
    assert!(diagnostics.contains("save slot must be"), "{diagnostics}");
    assert!(diagnostics.contains("max_bytes"), "{diagnostics}");
    assert!(diagnostics.contains("TL1100"), "{diagnostics}");

    fs::write(
        &config,
        format!("{PROJECT}\n[diagnostics.severity]\nTL5011 = \"allow\"\n"),
    )
    .unwrap();
    let diagnostics = check();
    assert!(!diagnostics.contains("TL5011"), "{diagnostics}");
    assert!(diagnostics.contains("TL1100"), "{diagnostics}");
}
