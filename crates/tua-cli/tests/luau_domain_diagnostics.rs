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
fn ecs_add_checks_inline_fields_and_keeps_the_component_value_code() {
    let project = TempDir::new("luau-ecs-component-value");
    let root = project.path();
    fs::create_dir_all(root.join("src")).unwrap();
    let config = root.join("tua.toml");
    fs::write(&config, PROJECT).unwrap();
    fs::write(
        root.join("src/components.luau"),
        r#"local Motion = ECS.component("Motion", { dx = "number" })
return { Motion = Motion }
"#,
    )
    .unwrap();
    fs::write(
        root.join("src/main.tua"),
        r#"local components = require("./components")
local world = ECS.world()
local entity = world:create()
world:add(entity, components.Motion, { dx = 1, typo = true })
world:add(entity, components.Motion, { dx = "wrong" })
world:add(entity, components.Motion, {})
local extra = { dx = 1, metadata = true }
world:add(entity, components.Motion, extra)
local shadow = { add = function(_self, _id, _component, _value) end }
shadow:add(entity, components.Motion, { dx = 1, typo = true })
local ordinary: number = "unrelated"
return world, ordinary
"#,
    )
    .unwrap();

    let check = || {
        let output = tua().arg("check").current_dir(root).output().unwrap();
        assert!(!output.status.success());
        String::from_utf8(output.stderr).unwrap()
    };
    let diagnostics = check();
    assert_eq!(diagnostics.matches("TL5002").count(), 3, "{diagnostics}");
    assert!(diagnostics.contains("main.tua:4:48"), "{diagnostics}");
    assert!(
        diagnostics.contains("unknown field `typo`"),
        "{diagnostics}"
    );
    assert_eq!(diagnostics.matches("TL1100").count(), 1, "{diagnostics}");

    fs::write(
        &config,
        format!("{PROJECT}\n[diagnostics.severity]\nTL5002 = \"allow\"\n"),
    )
    .unwrap();
    let diagnostics = check();
    assert!(!diagnostics.contains("TL5002"), "{diagnostics}");
    assert_eq!(diagnostics.matches("TL1100").count(), 1, "{diagnostics}");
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

#[test]
fn input_and_audio_configuration_findings_keep_their_domain_codes() {
    let project = TempDir::new("luau-input-audio-diagnostics");
    let root = project.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("tua.toml"),
        PROJECT.replace("lua51", "love11-luajit"),
    )
    .unwrap();
    fs::write(
        root.join("src/main.luau"),
        r#"local controls = input({
  controls = { accept = { "key:no-such-key" } },
  pairs = { move = { "accept", "unknown", "accept", "accept" } },
  deadzone = 1.5,
})
local audio = audioSystem({
  maxVoices = 0,
  buses = {
    master = { volume = 1 },
    music = { parent = "missing" },
    first = { parent = "second" },
    second = { parent = "first" },
  },
})
return controls, audio
"#,
    )
    .unwrap();

    let output = tua().arg("check").current_dir(root).output().unwrap();
    let diagnostics = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{diagnostics}");
    assert_eq!(diagnostics.matches("TL5008").count(), 3, "{diagnostics}");
    assert_eq!(diagnostics.matches("TL5009").count(), 4, "{diagnostics}");
    assert!(
        diagnostics.contains("TL5008: Invalid Baton source"),
        "{diagnostics}"
    );
    assert!(
        diagnostics.contains("TL5009: Audio configuration references unknown parent bus"),
        "{diagnostics}"
    );
    assert!(
        diagnostics.contains("TL5009: Audio bus hierarchy contains a cycle"),
        "{diagnostics}"
    );
}
