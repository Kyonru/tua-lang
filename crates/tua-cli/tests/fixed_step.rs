mod support;

use std::fs;
use std::process::Command;

const SOURCE: &str = r#"local simulation: FixedSimulation = FixedStep.new(120, {
  maxFrameDt = 0.25,
  maxTicksPerUpdate = 30,
})
local steps = 0
simulation:queuePress("jump")
local count: number = simulation:update(1 / 60, function(dt, tick, action)
  local elapsed: number = dt
  local index: number = tick
  if simulation:pressed(action) then
    steps += 1
  end
end, "jump")
assert(count == 2 and steps == 1)
assert(simulation:tickCount() == 2)
"#;

#[test]
fn fixed_step_is_typed_optional_and_replayable() {
    let project = support::TempDir::new("fixed-step");
    fs::create_dir(project.path().join("src")).unwrap();
    fs::write(
        project.path().join("tua.toml"),
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\ntarget = \"lua51\"\n",
    )
    .unwrap();
    let main = project.path().join("src/main.tua");
    fs::write(&main, SOURCE).unwrap();
    let run = |command: &str| {
        support::tua()
            .arg(command)
            .current_dir(project.path())
            .output()
            .unwrap()
    };
    let result = run("build");
    assert!(result.status.success(), "{result:?}");
    let build = project.path().join("build");
    assert!(build.join("tuafixedstep.lua").exists());
    assert!(!build.join("tuatimer.lua").exists());
    assert!(fs::read_to_string(build.join("main.lua"))
        .unwrap()
        .contains("require(\"tuafixedstep\")"));

    if let Some(lua) = support::lua_executable() {
        let result = Command::new(&lua)
            .arg("main.lua")
            .current_dir(&build)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        let fixture = build.join("fixed_step_runtime.lua");
        fs::write(&fixture, include_str!("fixtures/fixed_step_runtime.lua")).unwrap();
        let result = Command::new(&lua)
            .arg(fixture)
            .current_dir(&build)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
    }
    for invalid in [
        SOURCE.replace("FixedStep.new(120", "FixedStep.new(\"fast\""),
        SOURCE.replace("maxTicksPerUpdate = 30", "maxTicksPerUpdate = false"),
        SOURCE.replace(
            "simulation:queuePress(\"jump\")",
            "simulation:queuePress(2)",
        ),
        SOURCE.replace("local index: number = tick", "local index: string = tick"),
        SOURCE.replace("local count: number", "local count: string"),
        SOURCE.replace("end, \"jump\")", "end, 42)"),
    ] {
        fs::write(&main, &invalid).unwrap();
        assert!(!run("check").status.success(), "{invalid}");
    }
    fs::write(
        &main,
        format!("local FixedStep = require(\"tuafixedstep\")\n{SOURCE}"),
    )
    .unwrap();
    assert!(run("check").status.success());
    fs::write(
        &main,
        "local FixedStep = { new = function() return 5 end }\nreturn FixedStep.new()\n",
    )
    .unwrap();
    let result = run("build");
    assert!(result.status.success(), "{result:?}");
    assert!(!build.join("tuafixedstep.lua").exists());
}
