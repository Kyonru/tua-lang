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
