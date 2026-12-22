mod support;

use std::fs;
use std::process::Command;

const SOURCE: &str = r#"local assets = Assets.new("assets")
local owner = Scope.new()
local view = assets:scope(owner)
local texture: Image = view.sprites.player
local font: Font = view.fonts.title(24)
local source: Source = view.sounds.jump
local other: Image = view["same.png"]
local custom: string = view:load("data.txt", function(path: string, suffix: string): string
  return path .. suffix
end, "!")
owner:close()
assets:close()
"#;

#[test]
fn typed_resources_and_runtime_ownership() {
    let project = support::TempDir::new("resources");
    let src = project.path().join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(
        project.path().join("tua.toml"),
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\ntarget = \"love11-luajit\"\n",
    )
    .unwrap();
    for path in [
        "sprites/player.png",
        "fonts/title.ttf",
        "sounds/jump.wav",
        "same.png",
        "same.jpg",
    ] {
        let file = src.join("assets").join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "").unwrap();
    }
    let main = src.join("main.tua");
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
    assert!(build.join("tuaassets.lua").is_file());
    assert!(build.join("tuascope.lua").is_file());
    if let Some(lua) = support::lua_executable() {
        let fixture = build.join("assets_runtime.lua");
        fs::write(&fixture, include_str!("fixtures/assets_runtime.lua")).unwrap();
        let result = Command::new(lua)
            .arg(fixture)
            .current_dir(&build)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
    }
    for invalid in [
        SOURCE.replace("view.sprites.player", "view.sprites.missing"),
        SOURCE.replace("view.fonts.title(24)", "view.fonts.title(\"large\")"),
        SOURCE.replace("texture: Image", "texture: Font"),
        SOURCE.replace("view[\"same.png\"]", "view.same"),
        SOURCE.replace("Assets.new(\"assets\")", "Assets.new(\"missing\")"),
    ] {
        fs::write(&main, invalid).unwrap();
        let result = run("check");
        assert!(!result.status.success(), "{result:?}");
    }
    fs::write(
        &main,
        format!("local Assets = require(\"tuaassets\")\n{SOURCE}"),
    )
    .unwrap();
    let result = run("check");
    assert!(result.status.success(), "{result:?}");
    fs::write(&main, "return 1\n").unwrap();
    let result = run("build");
    assert!(result.status.success(), "{result:?}");
    assert!(!build.join("tuaassets.lua").exists());
}

#[test]
fn typed_resources_scale_past_eight_directories_and_explain_mistakes() {
    let project = support::TempDir::new("resources-scale");
    let src = project.path().join("src");
    // More directories than upstream overload resolution accepts as one
    // overload each: the constructor must stay a single generic function.
    for index in 0..12 {
        let file = src.join(format!("assets/area{index}/tile.png"));
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "").unwrap();
    }
    for name in ["same.png", "same.jpg"] {
        fs::write(src.join("assets").join(name), "").unwrap();
    }
    fs::write(
        project.path().join("tua.toml"),
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\ntarget = \"love11-luajit\"\n",
    )
    .unwrap();
    let main = src.join("main.tua");
    let check = |source: &str| {
        fs::write(&main, source).unwrap();
        let result = support::tua()
            .arg("check")
            .current_dir(project.path())
            .output()
            .unwrap();
        let output = format!(
            "{}{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        (result.status.success(), output)
    };

    let (success, output) = check(
        "local assets = Assets.new(\"assets\")\nlocal tile: Image = assets.area11.tile\nlocal nested = Assets.new(\"assets/area3\")\nlocal other: Image = nested.tile\nreturn tile, other\n",
    );
    assert!(success, "{output}");

    for (source, expected) in [
        (
            "local assets = Assets.new(\"assets\")\nreturn assets.same\n",
            "Use the full filename for `same` in `assets`: `[\"same.jpg\"]` or `[\"same.png\"]`",
        ),
        (
            "local assets = Assets.new(\"assets\")\nreturn assets.area1.missing\n",
            "No asset or folder `missing` in `assets/area1`. It has `.tile`.",
        ),
        (
            "return Assets.new(\"assets/\")\n",
            "Write the directory as `\"assets\"`",
        ),
        (
            "local directory: string = \"assets\"\nreturn Assets.new(directory)\n",
            "Use `Assets.open(directory)` for a directory chosen at runtime",
        ),
    ] {
        let (success, output) = check(source);
        assert!(!success, "{output}");
        assert!(
            output.contains("TL5013") && output.contains(expected),
            "{output}"
        );
    }
}
