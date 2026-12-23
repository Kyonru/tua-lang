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
    for invalid in [
        "Spring.vec3(0, 0, 0):impulse(1, 2)",
        "Spring.new(1).target = false",
        "IK.chain({ lengths = { 1, 2 } }):joint()",
        "IK.twoBone({ upper = 3, lower = 2 }):solve(0, 0, 1, false)",
        "Verlet.new():pin(false, 0, 0)",
    ] {
        assert!(!run("check", invalid).status.success(), "{invalid}");
    }
    for (module, source) in [
        ("tuaspring", "return Spring.new(1):update(0)"),
        ("tuaik", "return IK.chain({ lengths = { 10 } })"),
        ("tuaverlet", "return Verlet.new()"),
        ("", "local Spring = { value = 5 }\nreturn Spring.value"),
    ] {
        let result = run("build", source);
        assert!(result.status.success(), "{result:?}");
        for name in [
            "tuaspring",
            "tuaik",
            "tuaverlet",
            "tuaphysics",
            "tuafixedstep",
        ] {
            assert_eq!(
                build.join(format!("{name}.lua")).exists(),
                module == name,
                "{source} {name}"
            );
        }
    }
    let result = run("check", &format!("local Spring = require(\"tuaspring\")\nlocal IK = require(\"tuaik\")\nlocal Verlet = require(\"tuaverlet\")\n{tour}"));
    assert!(result.status.success(), "{result:?}");
}
