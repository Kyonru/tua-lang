mod support;

use std::fs;
use std::process::Command;

const SOURCE: &str = r#"local stack = Screens.new()
local game: Screen<string, number> = {
  enter = function(visit, level, count)
    assert(level == "harbor" and count == 2)
    visit:defer(function()
      print("finished")
    end)
  end,
}
local menu = { draw = function() print("menu") end }
stack:switch(game, "harbor", 2)
stack:push(menu)
stack:pop()
stack:close()
"#;

#[test]
fn screens_are_typed_optional_and_replaceable() {
    let project = support::TempDir::new("screens");
    fs::create_dir(project.path().join("src")).unwrap();
    fs::write(
        project.path().join("tua.toml"),
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\ntarget = \"lua51\"\n",
    )
    .unwrap();
    let main = project.path().join("src/main.tua");
    fs::write(&main, SOURCE).unwrap();
    let result = support::tua()
        .arg("build")
        .current_dir(project.path())
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    let build = project.path().join("build");
    let runtime = build.join("tuascreens.lua");
    assert!(runtime.is_file());
    assert!(fs::read_to_string(build.join("main.lua"))
        .unwrap()
        .contains("require(\"tuascreens\")"));

    if let Some(lua) = support::lua_executable() {
        let result = Command::new(&lua)
            .arg("main.lua")
            .current_dir(&build)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        let fixture = build.join("screens_runtime.lua");
        fs::write(&fixture, include_str!("fixtures/screens_runtime.lua")).unwrap();
        let result = Command::new(&lua)
            .arg(&fixture)
            .current_dir(&build)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        fs::remove_file(fixture).unwrap();
    }

    let inferred = SOURCE
        .replace("local game: Screen<string, number>", "local game")
        .replace(
            "function(visit, level, count)",
            "function(visit: ScreenVisit, level: string, count: number)",
        );
    for valid_source in [SOURCE.to_owned(), inferred] {
        fs::write(&main, &valid_source).unwrap();
        let result = support::tua()
            .arg("check")
            .current_dir(project.path())
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");

        fs::write(
            &main,
            valid_source.replace("\"harbor\", 2)", "42, \"bad\")"),
        )
        .unwrap();
        let result = support::tua()
            .arg("check")
            .current_dir(project.path())
            .output()
            .unwrap();
        assert!(!result.status.success(), "{result:?}");
    }

    fs::write(
        &main,
        "local Screens = { value = 2 }\nreturn Screens.value\n",
    )
    .unwrap();
    let result = support::tua()
        .arg("build")
        .current_dir(project.path())
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert!(!runtime.exists());

    fs::write(
        &main,
        SOURCE.replace(
            "local stack = Screens",
            "local Screens = require(\"tuascreens\")\nlocal stack = Screens",
        ),
    )
    .unwrap();
    let result = support::tua()
        .arg("build")
        .current_dir(project.path())
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert!(runtime.is_file());

    let replacement =
        "return { new = function() return { depth = function() return 7 end } end }\n";
    fs::write(project.path().join("src/tuascreens.lua"), replacement).unwrap();
    fs::write(&main, "return Screens.new():depth()\n").unwrap();
    let result = support::tua()
        .arg("build")
        .current_dir(project.path())
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert_eq!(fs::read_to_string(runtime).unwrap(), replacement);
}

#[test]
fn leave_first_is_a_typed_screen_option() {
    let project = support::TempDir::new("screens-leave-first");
    fs::create_dir(project.path().join("src")).unwrap();
    fs::write(
        project.path().join("tua.toml"),
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\ntarget = \"lua51\"\n",
    )
    .unwrap();
    let main = project.path().join("src/main.tua");
    let check = || {
        support::tua()
            .arg("check")
            .current_dir(project.path())
            .output()
            .unwrap()
    };

    fs::write(
        &main,
        "local level: Screen<> = { leaveFirst = true }\nreturn level\n",
    )
    .unwrap();
    let result = check();
    assert!(result.status.success(), "{result:?}");

    fs::write(
        &main,
        "local level: Screen<> = { leaveFirst = 1 }\nreturn level\n",
    )
    .unwrap();
    let result = check();
    assert!(!result.status.success(), "{result:?}");
    assert!(
        String::from_utf8_lossy(&result.stdout).contains("boolean?")
            || String::from_utf8_lossy(&result.stderr).contains("boolean?"),
        "{result:?}"
    );
}
