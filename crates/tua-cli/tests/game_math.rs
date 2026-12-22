mod support;

use std::fs;
use std::process::Command;

const SOURCE: &str = r#"local function near(actual: number, expected: number)
  assert(math.abs(actual - expected) < 1e-9, `{actual} ~= {expected}`)
end

-- One 0.5 s step equals two 0.25 s steps, so damping ignores frame rate.
local once: number = math.damp(0, 10, 4, 0.5)
near(once, math.damp(math.damp(0, 10, 4, 0.25), 10, 4, 0.25))
near(math.damp(3, 10, 8, 0), 3)
near(math.damp(0, 1, math.log(2), 1), 0.5)

local red, green, blue = math.hsvToRgb(1.25, 1, 1)
near(red, 0.5)
near(green, 1)
near(blue, 0)
local hue: number, saturation: number, value: number = math.rgbToHsv(red, green, blue)
near(hue, 0.25)
near(saturation, 1)
near(value, 1)
local gray = { math.hsvToRgb(0.7, 0, 0.4) }
near(gray[1], 0.4)
near(gray[3], 0.4)
print("game math helpers passed")
"#;

#[test]
fn damping_and_color_conversion_are_typed_and_emitted_only_when_used() {
    let project = support::TempDir::new("game-math");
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
    let emitted = fs::read_to_string(build.join("main.lua")).unwrap();
    for helper in ["damp", "hsvToRgb", "rgbToHsv"] {
        let definition = format!("math.{helper} = math.{helper} or ");
        assert_eq!(emitted.matches(&definition).count(), 1, "{emitted}");
    }
    for unused in ["math.clamp =", "math.rgb =", "math.smoothstep ="] {
        assert!(!emitted.contains(unused), "{emitted}");
    }

    if let Some(lua) = support::lua_executable() {
        let result = Command::new(&lua)
            .arg("main.lua")
            .current_dir(&build)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        assert!(String::from_utf8_lossy(&result.stdout).contains("game math helpers passed"));
    }

    for invalid in [
        SOURCE.replace("math.damp(3, 10, 8, 0)", "math.damp(3, 10, 8)"),
        SOURCE.replace("local once: number", "local once: string"),
        SOURCE.replace("math.hsvToRgb(1.25, 1, 1)", "math.hsvToRgb(\"red\", 1, 1)"),
        SOURCE.replace(
            "local hue: number, saturation: number, value: number",
            "local hue: string, saturation: number, value: number",
        ),
    ] {
        fs::write(&main, &invalid).unwrap();
        assert!(!run("check").status.success(), "{invalid}");
    }
}
