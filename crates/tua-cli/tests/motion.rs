mod support;

use std::fs;
use std::process::Command;

#[test]
fn motion_helpers_are_typed_independent_and_replaceable() {
    let project = support::TempDir::new("motion");
    fs::create_dir(project.path().join("src")).unwrap();
    fs::write(
        project.path().join("tua.toml"),
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\ntarget = \"lua51\"\n",
    )
    .unwrap();
    let main = project.path().join("src/main.tua");
    let build = project.path().join("build");
    let run = |command: &str, source: &str| {
        fs::write(&main, source).unwrap();
        support::tua()
            .arg(command)
            .current_dir(project.path())
            .output()
            .unwrap()
    };
    let tour = include_str!("../../../examples/features/src/motion.tua");
    let result = run("build", tour);
    assert!(result.status.success(), "{result:?}");
    if let Some(lua) = support::lua_executable() {
        let fixture = build.join("motion_test.lua");
        fs::write(
            &fixture,
            include_str!("../../../vendor/tests/motion_test.lua"),
        )
        .unwrap();
        for entry in ["main.lua", "motion_test.lua"] {
            let result = Command::new(&lua)
                .arg(entry)
                .current_dir(&build)
                .output()
                .unwrap();
            assert!(result.status.success(), "{result:?}");
        }
    }
    let annotated = r#"
local wave: WaveOptions = { amplitude = 4 }
local float: MotionEffect = Motion.bob(wave)
local level = Motion.group()
local impact: ShakeOptions<MotionGroup> = { group = level, strength = 8 }
local shake: ManagedMotionEffect2 = Motion.shake(impact)
float:update(0.25)
level:update(0.25)
shake:stop()
"#;
    let result = run("check", annotated);
    assert!(result.status.success(), "{result:?}");
    for invalid in [
        "Motion.spring3(0, 0, 0):impulse(1, 2)",
        "Motion.spring(1).target = false",
        "IK.chain({ lengths = { 1, 2 } }):joint()",
        "IK.twoBone({ upper = 3, lower = 2 }):solve(0, 0, 1, false)",
        "Motion.constraints():pin(false, 0, 0)",
        "Motion.rope({ segments = false })",
        "Motion.hair():pin(0)",
        "Motion.cloth():position(1)",
        "Motion.bob({ amplitude = false })",
        "Motion.shake({ x = 0, y = 0 }, { duration = false })",
        "Motion.squash({ scaleX = 0, scaleY = false })",
        "Motion.squash({ scaleY = 1 })",
        "Motion.shake({ y = 12 })",
        "Motion.orbit({ y = 12 })",
        "Motion.shake({ x = 12 })",
        "Motion.bob({ y = 12 }):update(0.1)",
        "Motion.orbit({ x = 0, y = 0 }):update(0.1)",
        "Motion.shake({ group = Motion.group() }):update(0.1)",
        "Motion.bob({ group = Motion.group() }):update(0.1)",
        "Motion.damp(0).target = false",
        "Motion.group():update(false)",
        "Spring.new(0)",
        "Verlet.new()",
    ] {
        assert!(!run("check", invalid).status.success(), "{invalid}");
    }
    for (source, expected) in [
        (
            "return Motion.spring(1):update(0)",
            &["tuamotion", "tuaspring"][..],
        ),
        ("return IK.chain({ lengths = { 10 } })", &["tuaik"][..]),
        (
            "return Motion.constraints()",
            &["tuamotion", "tuaverlet"][..],
        ),
        (
            "return Motion.bob({ amplitude = 4 })",
            &["tuamotion", "tuamotion_effects"][..],
        ),
        (
            "local fx = Motion\nreturn fx.shake({ x = 0, y = 0 })",
            &["tuamotion", "tuamotion_effects"][..],
        ),
        (
            "local fx = Motion\nlocal require = fx\nreturn require.bob():update(0.25)",
            &["tuamotion", "tuamotion_effects"][..],
        ),
        (
            "local fx = Motion\nlocal obj = { fx = 3 }\nreturn fx.orbit({ amplitude = obj.fx }):update(0.25)",
            &["tuamotion", "tuamotion_effects"][..],
        ),
        (
            "return Motion.tail()",
            &["tuamotion", "tuamotion_shapes", "tuaverlet", "tuafixedstep"][..],
        ),
        ("local Motion = { value = 5 }\nreturn Motion.value", &[][..]),
    ] {
        let result = run("build", source);
        assert!(result.status.success(), "{result:?}");
        for name in [
            "tuamotion",
            "tuamotion_shapes",
            "tuamotion_effects",
            "tuaspring",
            "tuaik",
            "tuaverlet",
            "tuaphysics",
            "tuafixedstep",
            "tuatween",
        ] {
            assert_eq!(
                build.join(format!("{name}.lua")).exists(),
                expected.contains(&name),
                "{source} {name}"
            );
        }
        if let Some(lua) = support::lua_executable() {
            let result = Command::new(lua)
                .arg("main.lua")
                .current_dir(&build)
                .output()
                .unwrap();
            assert!(result.status.success(), "{result:?}");
        }
    }
    let result = run(
        "check",
        &format!("local Motion = require(\"tuamotion\")\nlocal IK = require(\"tuaik\")\n{tour}"),
    );
    assert!(result.status.success(), "{result:?}");
}
