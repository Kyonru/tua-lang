use std::fs;
use std::process::Command;

mod support;

#[test]
fn referenced_log_is_bundled_and_emitted_lua_reports_its_call_site() {
    let project = support::TempDir::new("logging-runtime");
    fs::create_dir(project.path().join("src")).unwrap();
    fs::write(
        project.path().join("tua.toml"),
        "language = \"luau\"\nsource = \"src\"\nemit_maps = true\n",
    )
    .unwrap();
    fs::write(
        project.path().join("src/main.tua"),
        r#"local combat = Log.scope("combat")
combat.warn("low health", 7)
Log.setScopeLevel("combat", "debug")
if combat.isEnabled("debug") then
  combat.event("debug", "enemy.spawned", { health = 7, name = "雪", active = true })
end
Log.setScopeLevel("combat")
combat.event("debug", "filtered")
print("ordinary output")
"#,
    )
    .unwrap();
    let build = support::tua()
        .arg("build")
        .current_dir(project.path())
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    assert!(project.path().join("build/tualog.lua").is_file());
    let emitted = fs::read_to_string(project.path().join("build/main.lua")).unwrap();
    assert!(
        emitted.starts_with("local Log = require(\"tualog\")\n"),
        "{emitted}"
    );
    assert!(project.path().join("build/main.lua.map.json").is_file());

    if let Some(lua) = support::lua_executable() {
        let run = Command::new(&lua)
            .arg("main.lua")
            .env_remove("TUA_LOG_LEVEL")
            .current_dir(project.path().join("build"))
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        let output = String::from_utf8_lossy(&run.stdout);
        assert!(
            output.contains("[warn] [combat] low health\t7 (main.lua:"),
            "{output}"
        );
        let record = output
            .lines()
            .find_map(|line| line.strip_prefix("[tua-log:v1] "))
            .expect("structured event is emitted");
        let record: serde_json::Value = serde_json::from_str(record).unwrap();
        assert_eq!(record["v"], 1);
        assert_eq!(record["sequence"], 1);
        assert!(record["time"].as_u64().unwrap() > 0);
        assert_eq!(record["level"], "debug");
        assert_eq!(record["scope"], "combat");
        assert_eq!(record["event"], "enemy.spawned");
        assert_eq!(record["fields"]["health"], 7);
        assert_eq!(record["fields"]["name"], "雪");
        assert_eq!(record["fields"]["active"], true);
        assert_eq!(record["source"], "main.lua");
        assert!(record["line"].as_u64().unwrap() > 0);
        assert!(!output.contains("filtered"), "{output}");
        assert!(output.contains("ordinary output"), "{output}");

        let run = Command::new(&lua)
            .arg("main.lua")
            .env("TUA_LOG_LEVEL", "debug")
            .current_dir(project.path().join("build"))
            .output()
            .unwrap();
        assert!(run.status.success(), "{run:?}");
        let output = String::from_utf8_lossy(&run.stdout);
        assert!(output.contains("\"event\":\"filtered\""), "{output}");
    }
}

#[test]
fn unused_log_is_absent_from_a_build() {
    let project = support::TempDir::new("logging-unused");
    fs::create_dir(project.path().join("src")).unwrap();
    fs::write(
        project.path().join("tua.toml"),
        "language = \"luau\"\nsource = \"src\"\n",
    )
    .unwrap();
    fs::write(project.path().join("src/main.tua"), "print(\"hello\")\n").unwrap();
    let build = support::tua()
        .arg("build")
        .current_dir(project.path())
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    assert!(!project.path().join("build/tualog.lua").exists());
}
