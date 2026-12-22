mod support;

use std::fs;
use std::process::{Command, Output};

const SOURCE: &str = r#"local group = Timer.new()
local fired = 0
local job: TimerHandle = group:every(0.5, function(handle)
  fired += 1
  if fired == 2 then
    handle:cancel()
  end
end)
group:update(1.5)
assert(fired == 2 and not job:isActive())
local progress = 0
group:during(1, function(_dt, _elapsed, amount)
  progress = amount
end)
group:update(1)
assert(progress == 1 and group:count() == 0)
"#;

fn run(project: &support::TempDir, command: &str) -> Output {
    support::tua()
        .arg(command)
        .current_dir(project.path())
        .output()
        .unwrap()
}

#[test]
fn timers_are_typed_optional_and_replaceable() {
    let project = support::TempDir::new("timer");
    fs::create_dir(project.path().join("src")).unwrap();
    fs::write(
        project.path().join("tua.toml"),
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\ntarget = \"lua51\"\n",
    )
    .unwrap();
    let main = project.path().join("src/main.tua");
    fs::write(&main, SOURCE).unwrap();
    let result = run(&project, "build");
    assert!(result.status.success(), "{result:?}");
    let build = project.path().join("build");
    let runtime = build.join("tuatimer.lua");
    assert!(runtime.is_file());
    assert!(!build.join("tuascope.lua").exists());
    assert!(!build.join("tuascreens.lua").exists());
    assert!(fs::read_to_string(build.join("main.lua"))
        .unwrap()
        .contains("require(\"tuatimer\")"));

    if let Some(lua) = support::lua_executable() {
        let result = Command::new(&lua)
            .arg("main.lua")
            .current_dir(&build)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        let fixture = build.join("timer_runtime.lua");
        fs::write(&fixture, include_str!("fixtures/timer_runtime.lua")).unwrap();
        let result = Command::new(&lua)
            .arg(&fixture)
            .current_dir(&build)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        fs::remove_file(fixture).unwrap();
    }

    for invalid in [
        SOURCE.replace("group:every(0.5", "group:every(\"wrong\""),
        SOURCE.replace("group:update(1.5)", "group:update(false)"),
        SOURCE.replace("local job: TimerHandle", "local job: number"),
        SOURCE.replace("handle:cancel()", "handle:cancel(1)"),
        SOURCE.replace("progress = amount", "local wrong: string = amount"),
    ] {
        fs::write(&main, invalid).unwrap();
        let result = run(&project, "check");
        assert!(!result.status.success(), "{result:?}");
    }

    fs::write(&main, "local Timer = { value = 2 }\nreturn Timer.value\n").unwrap();
    let result = run(&project, "build");
    assert!(result.status.success(), "{result:?}");
    assert!(!runtime.exists());

    fs::write(
        &main,
        SOURCE.replace(
            "local group = Timer",
            "local Timer = require(\"tuatimer\")\nlocal group = Timer",
        ),
    )
    .unwrap();
    let result = run(&project, "build");
    assert!(result.status.success(), "{result:?}");
    assert!(runtime.is_file());

    let replacement =
        "return { new = function() return { count = function() return 7 end } end }\n";
    fs::write(project.path().join("src/tuatimer.lua"), replacement).unwrap();
    fs::write(&main, "return Timer.new():count()\n").unwrap();
    let result = run(&project, "build");
    assert!(result.status.success(), "{result:?}");
    assert_eq!(fs::read_to_string(runtime).unwrap(), replacement);
}

#[test]
fn timer_visit_cleanup_cancels_pending_work_during_a_screen_transition() {
    let project = support::TempDir::new("timer-screen-cleanup");
    fs::create_dir(project.path().join("src")).unwrap();
    fs::write(
        project.path().join("tua.toml"),
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\ntarget = \"lua51\"\n",
    )
    .unwrap();
    fs::write(
        project.path().join("src/main.tua"),
        r#"local stack = Screens.new()
local group = Timer.new()
local menu: Screen<> = {}
local level: Screen<> = {
  enter = function(visit: ScreenVisit)
    visit:defer(function()
      group:clear()
    end)
    group:after(0, function()
      stack:switch(menu)
    end)
    group:after(0, function()
      error("old scene timer ran after transition")
    end)
  end,
  update = function(dt: number)
    group:update(dt)
  end,
}
stack:switch(level)
stack:update(0)
stack:update(0)
assert(stack:current() == menu and group:count() == 0)

local broken: Screen<> = {
  enter = function(visit: ScreenVisit): ()
    visit:defer(function()
      group:clear()
    end)
    group:after(0, function()
      error("failed scene timer ran")
    end)
    error("failed scene")
  end,
}
assert(not pcall(function()
  stack:switch(broken)
end))
assert(stack:current() == menu and group:count() == 0)
group:update(1)
stack:close()
"#,
    )
    .unwrap();
    let result = run(&project, "build");
    assert!(result.status.success(), "{result:?}");
    if let Some(lua) = support::lua_executable() {
        let result = Command::new(lua)
            .arg("main.lua")
            .current_dir(project.path().join("build"))
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
    }
}

#[test]
fn timer_script_changes_screens_and_stops_with_its_visit() {
    let project = support::TempDir::new("timer-script-screens");
    fs::create_dir(project.path().join("src")).unwrap();
    fs::write(
        project.path().join("tua.toml"),
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\ntarget = \"lua51\"\n",
    )
    .unwrap();
    let source = r#"local stack = Screens.new()
local group = Timer.new()
local log: { string } = {}
local level: Screen<> = {
  enter = function(_visit: ScreenVisit)
    table.insert(log, "level")
  end,
}
local intro: Screen<> = {
  enter = function(visit: ScreenVisit)
    local cutscene = group:script(function(wait)
      table.insert(log, "line one")
      wait(1)
      table.insert(log, "line two")
      stack:switch(level)
      wait(1)
      table.insert(log, "after the change")
    end)
    visit:defer(function()
      cutscene:cancel()
    end)
  end,
  update = function(dt: number)
    group:update(dt)
  end,
}
stack:switch(intro)
stack:update(0)
stack:update(0)
stack:update(1)
group:update(5)
assert(table.concat(log, ",") == "line one,line two,level", table.concat(log, ","))
assert(stack:current() == level and group:count() == 0)
stack:close()
print("script changed screens")
"#;
    let main = project.path().join("src/main.tua");
    fs::write(&main, source).unwrap();
    let result = run(&project, "check");
    assert!(result.status.success(), "{result:?}");
    let result = run(&project, "build");
    assert!(result.status.success(), "{result:?}");
    if let Some(lua) = support::lua_executable() {
        let result = Command::new(lua)
            .arg("main.lua")
            .current_dir(project.path().join("build"))
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        assert_eq!(
            String::from_utf8_lossy(&result.stdout),
            "script changed screens\n"
        );
    }

    fs::write(
        &main,
        source.replace(
            "wait(1)\n      table.insert(log, \"line two\")",
            "wait(\"soon\")\n      table.insert(log, \"line two\")",
        ),
    )
    .unwrap();
    let result = run(&project, "check");
    assert!(!result.status.success(), "{result:?}");
}
