mod support;

use std::fs;
use std::process::Command;

const SOURCE: &str = r#"local scope = Scope.new()
local closed: { string } = {}
scope:defer(function()
  table.insert(closed, "first")
end)
local child: Scope = scope:child()
child:defer(function()
  table.insert(closed, "child")
end)
scope:defer(function()
  table.insert(closed, "last")
end)
scope:close()
assert(scope:isClosed() and table.concat(closed, ",") == "last,child,first")
"#;

fn write_project(project: &support::TempDir) {
    fs::create_dir(project.path().join("src")).unwrap();
    fs::write(
        project.path().join("tua.toml"),
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\ntarget = \"lua51\"\n",
    )
    .unwrap();
}

fn run(project: &support::TempDir, command: &str) -> std::process::Output {
    support::tua()
        .arg(command)
        .current_dir(project.path())
        .output()
        .unwrap()
}

#[test]
fn scopes_are_typed_optional_and_replaceable() {
    let project = support::TempDir::new("scope");
    write_project(&project);
    let main = project.path().join("src/main.tua");
    fs::write(&main, SOURCE).unwrap();
    let result = run(&project, "build");
    assert!(result.status.success(), "{result:?}");
    let build = project.path().join("build");
    let runtime = build.join("tuascope.lua");
    assert!(runtime.is_file());
    assert!(fs::read_to_string(build.join("main.lua"))
        .unwrap()
        .contains("require(\"tuascope\")"));

    if let Some(lua) = support::lua_executable() {
        let result = Command::new(&lua)
            .arg("main.lua")
            .current_dir(&build)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        let fixture = build.join("scope_runtime.lua");
        fs::write(&fixture, include_str!("fixtures/scope_runtime.lua")).unwrap();
        let result = Command::new(&lua)
            .arg(&fixture)
            .current_dir(&build)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        fs::remove_file(fixture).unwrap();
    }

    let result = run(&project, "check");
    assert!(result.status.success(), "{result:?}");
    for invalid in [
        SOURCE.replace("scope:close()", "scope:defer(42)\nscope:close()"),
        SOURCE.replace(
            "local child: Scope = scope:child()",
            "local child: number = scope:child()",
        ),
        SOURCE.replace("scope:close()", "scope:close(true)"),
    ] {
        fs::write(&main, invalid).unwrap();
        let result = run(&project, "check");
        assert!(!result.status.success(), "{result:?}");
    }

    // A project's own Scope wins, and nothing is bundled for it.
    fs::write(&main, "local Scope = { value = 2 }\nreturn Scope.value\n").unwrap();
    let result = run(&project, "build");
    assert!(result.status.success(), "{result:?}");
    assert!(!runtime.exists());

    fs::write(
        &main,
        SOURCE.replace(
            "local scope = Scope",
            "local Scope = require(\"tuascope\")\nlocal scope = Scope",
        ),
    )
    .unwrap();
    let result = run(&project, "build");
    assert!(result.status.success(), "{result:?}");
    assert!(runtime.is_file());

    let replacement =
        "return { new = function() return { isClosed = function() return true end } end }\n";
    fs::write(project.path().join("src/tuascope.lua"), replacement).unwrap();
    fs::write(&main, "return Scope.new():isClosed()\n").unwrap();
    let result = run(&project, "build");
    assert!(result.status.success(), "{result:?}");
    assert_eq!(fs::read_to_string(runtime).unwrap(), replacement);
}

#[test]
fn screen_visits_hand_out_scopes() {
    let project = support::TempDir::new("scope-screens");
    write_project(&project);
    let main = project.path().join("src/main.tua");
    let source = r#"local function load(scope: Scope): number
  scope:defer(function()
    print("released")
  end)
  return 1
end
local stack = Screens.new()
stack:switch({
  enter = function(visit: ScreenVisit)
    load(visit:child())
  end,
})
stack:close()
"#;
    fs::write(&main, source).unwrap();
    let result = run(&project, "check");
    assert!(result.status.success(), "{result:?}");
    let result = run(&project, "build");
    assert!(result.status.success(), "{result:?}");
    let build = project.path().join("build");
    assert!(build.join("tuascreens.lua").is_file());
    assert!(build.join("tuascope.lua").is_file());
    if let Some(lua) = support::lua_executable() {
        let result = Command::new(&lua)
            .arg("main.lua")
            .current_dir(&build)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), "released\n");
    }

    // The stack owns the visit, so a screen cannot close it.
    for invalid in [
        source.replace("load(visit:child())", "visit:close()"),
        source.replace("load(visit:child())", "load(visit)"),
    ] {
        fs::write(&main, invalid).unwrap();
        let result = run(&project, "check");
        assert!(!result.status.success(), "{result:?}");
    }
}

#[test]
fn borrowed_options_check_explicitly_closed_fields_without_closing_open_records() {
    let project = support::TempDir::new("borrowed-settings");
    write_project(&project);
    let main = project.path().join("src/main.tua");
    let source = r#"type Options = { id: string, count: number?, [string]: nil }
local function take(value: Readonly<Options>)
  return value.count or 0
end
local function open(value: Readonly<{ id: string }>)
  return value.id
end
local function make()
  return { id = "b", count = 2 }
end
local defaults = { id = "a" }
local saved = { id = "c", count = 3 }
assert(take(defaults) + take(make()) + take(saved) == 5)
assert(open({ id = "d", extra = 3 }) == "d")
assert(take({ id = "e", count = 1 }) == 1)
"#;
    fs::write(&main, source).unwrap();
    let result = run(&project, "check");
    assert!(result.status.success(), "{result:?}");
    for literal in ["count = 1", "count = 3"] {
        fs::write(&main, source.replace(literal, "counnt = 1")).unwrap();
        let result = run(&project, "check");
        assert!(!result.status.success(), "{result:?}");
        assert!(
            String::from_utf8_lossy(&result.stderr).contains("Unknown read-only field 'counnt'"),
            "{result:?}"
        );
    }
}

#[test]
fn prefab_level_wires_stable_references_and_rejects_bad_edits() {
    let project = support::TempDir::new("prefab-level");
    let root = project.path();
    support::copy_dir_all(&support::example_root("framework/prefabs"), root).unwrap();
    let result = run(&project, "build");
    assert!(result.status.success(), "{result:?}");
    let build = root.join("build");
    for name in [
        "tuascope",
        "tuaecs",
        "tuacollision",
        "tuaassets",
        "tuaobjectpool",
        "tuasignal",
    ] {
        assert!(build.join(format!("{name}.lua")).is_file(), "{name}");
    }
    for name in ["tuascene3d", "tuaphysics", "tuamotion"] {
        assert!(!build.join(format!("{name}.lua")).exists(), "{name}");
    }
    if let Some(lua) = support::lua_executable() {
        let output = Command::new(lua)
            .arg(root.join("tests/lifecycle.lua"))
            .current_dir(&build)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    }

    let path = root.join("maps/depot.ldtk");
    let mut map: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let placement = "/levels/0/layerInstances/0/entityInstances/0";
    let first = map.pointer(placement).unwrap();
    let id = first["iid"].as_str().unwrap().to_owned();
    let target = first["fieldInstances"][0]["__value"]["entityIid"]
        .as_str()
        .unwrap()
        .to_owned();
    let write =
        |value: &serde_json::Value| fs::write(&path, serde_json::to_vec(value).unwrap()).unwrap();
    map.pointer_mut(placement).unwrap()["px"][0] = 195.into();
    write(&map);
    let result = run(&project, "build");
    assert!(result.status.success(), "{result:?}");
    let generated = root.join("src/generated/depot/level.tua");
    let good = fs::read_to_string(&generated).unwrap();
    let record = good.split_once(&id).unwrap().1.split_once("},").unwrap().0;
    assert!(
        record.contains("x = 195") && record.contains(&target),
        "{record}"
    );
    for field in [
        "worldIid",
        "levelIid",
        "layerIid",
        "entityIid",
        "null",
        "type",
    ] {
        let mut broken = map.clone();
        let reference = &mut broken.pointer_mut(placement).unwrap()["fieldInstances"][0];
        match field {
            "null" => reference["__value"] = serde_json::Value::Null,
            "type" => reference["__type"] = "String".into(),
            _ => reference["__value"][field] = "missing".into(),
        }
        write(&broken);
        let result = run(&project, "build");
        assert!(!result.status.success());
        assert!(
            String::from_utf8_lossy(&result.stderr).contains(&format!("{id}.Door")),
            "{result:?}"
        );
        assert_eq!(fs::read_to_string(&generated).unwrap(), good);
    }
    write(&map);
    let probe = root.join("src/probe.tua");
    fs::write(
        &probe,
        r#"local Enemy = require("enemy")
local level = Scope.new()
local world = ECS.world()
local guard = { id = "guard", x = 1, y = 2 }
local scout = { id = "scout", x = 1, y = 2, health = 4, speed = 8 }
local slow = { id = "slow", x = 1, y = 2, speed = 1 }
Enemy.spawn(level, world, guard)
Enemy.spawn(level, world, scout)
Enemy.spawn(level, world, slow)
local function patrolSettings()
  return { id = "patrol", x = 10, y = 20, health = 25 }
end
Enemy.spawn(level, world, patrolSettings())
local map = require("generated.depot.level")
local link: string = assert(map:placements("plate")[1].refs).Door
local speed: number = assert(map:placements("enemy")[1].numbers).Speed
return link, speed
"#,
    )
    .unwrap();
    let result = run(&project, "check");
    assert!(result.status.success(), "{result:?}");
    for invalid in [
        r#"local link: string = assert(map:placements("plate")[1].refs).Dor"#,
        r#"local speed: number = assert(map:placements("enemy")[1].numbers).Speeed"#,
    ] {
        fs::write(
            &probe,
            format!("local map = require(\"generated.depot.level\")\n{invalid}\n"),
        )
        .unwrap();
        let result = run(&project, "check");
        assert!(
            !result.status.success()
                && String::from_utf8_lossy(&result.stderr).contains("probe.tua:2:"),
            "{result:?}"
        );
    }
    for setting in ["healt = 2", "health = false"] {
        fs::write(
            &probe,
            format!(
                r#"local Enemy = require("enemy")
return Enemy.spawn(Scope.new(), ECS.world(), {{ id = "a", x = 2, y = 3, {setting} }})
"#
            ),
        )
        .unwrap();
        let result = run(&project, "check");
        assert!(
            !result.status.success()
                && String::from_utf8_lossy(&result.stderr).contains("probe.tua:2:"),
            "{result:?}"
        );
    }
    fs::write(
        &probe,
        r#"local Enemy = require("enemy")
local settings = { id = "guard", x = 0, y = 1, healt = 5 }
Enemy.spawn(Scope.new(), ECS.world(), settings)
"#,
    )
    .unwrap();
    let result = run(&project, "check");
    assert!(!result.status.success(), "{result:?}");
    assert!(
        String::from_utf8_lossy(&result.stderr).contains("healt"),
        "{result:?}"
    );
}
