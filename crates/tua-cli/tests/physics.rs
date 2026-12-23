mod support;

use std::fs;
use std::process::{Command, Stdio};
use std::time::Duration;

const SOURCE: &str = r#"type Layer = "actor" | "ground"
type Owner = { label: string }
local options: PhysicsOptions<Layer, Owner> = {
  layers = { "actor", "ground" },
  gravityY = 240,
}
local physics = Physics.new(options)
local body = love.physics.newBody(physics.native, 0, 0, "dynamic")
local fixture = love.physics.newFixture(body, love.physics.newCircleShape(10))
local actor = physics:register(fixture, { layer = "actor", owner = { label = "courier" } })
local events: { PhysicsContact<Layer, Owner> } = {}
physics:step(1 / 120, events)
local name: string = actor.owner.label
assert(name == "courier")
physics:destroyBody(body)
physics:close()
"#;

#[test]
fn physics_is_typed_love_only_and_native_contacts_are_qualified() {
    let project = support::TempDir::new("physics");
    fs::create_dir(project.path().join("src")).unwrap();
    let config = project.path().join("tua.toml");
    let love_config =
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\ntarget = \"love11-luajit\"\n";
    fs::write(&config, love_config).unwrap();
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
    assert!(build.join("tuaphysics.lua").exists());
    assert!(!build.join("tuacollision.lua").exists());
    assert!(fs::read_to_string(build.join("main.lua"))
        .unwrap()
        .contains("require(\"tuaphysics\")"));

    if let Some(love) = support::love_executable() {
        let game = project.path().join("native");
        fs::create_dir(&game).unwrap();
        fs::copy(build.join("tuaphysics.lua"), game.join("tuaphysics.lua")).unwrap();
        fs::write(
            game.join("main.lua"),
            include_str!("fixtures/physics_runtime.lua"),
        )
        .unwrap();
        fs::write(
            game.join("conf.lua"),
            "function love.conf(t) t.window = false end\n",
        )
        .unwrap();
        let mut command = Command::new(love);
        command.arg(game);
        #[cfg(target_os = "macos")]
        command.args(["-ApplePersistenceIgnoreState", "YES"]);
        let child = command
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let result = support::wait_for_child_output(child, Duration::from_secs(15));
        assert!(result.status.success(), "{result:?}");
        assert!(String::from_utf8_lossy(&result.stdout).contains("PHYSICS_RUNTIME_OK"));
    }

    for invalid in [
        "local options: PhysicsOptions<number, string> = { layers = { 1 } }\nreturn Physics.new(options)".to_owned(),
        r#"local physics = require("tuaphysics")
return physics.new({ layers = { "actor", 2 } })"#.to_owned(),
        SOURCE.replace("layer = \"actor\"", "layer = \"unknown\""),
        SOURCE.replace("owner = { label = \"courier\" }", "owner = 7"),
        SOURCE.replace("local name: string", "local name: number"),
        SOURCE.replace(
            "physics:step(1 / 120, events)",
            "physics:step(\"fast\", events)",
        ),
        SOURCE.replace(
            "layer = \"actor\", owner",
            "layer = \"actor\", collidesWith = { \"typo\" }, owner",
        ),
    ] {
        fs::write(&main, &invalid).unwrap();
        assert!(!run("check").status.success(), "{invalid}");
    }
    fs::write(
        &main,
        format!("local Physics = require(\"tuaphysics\")\n{SOURCE}"),
    )
    .unwrap();
    assert!(run("check").status.success());
    fs::write(&config, love_config.replace("love11-luajit", "lua51")).unwrap();
    fs::write(&main, "return Physics.new({ layers = { \"actor\" } })\n").unwrap();
    assert!(!run("check").status.success());
    fs::write(&config, love_config).unwrap();
    fs::write(
        &main,
        "local Physics = { new = function() return 5 end }\nreturn Physics.new()\n",
    )
    .unwrap();
    assert!(run("build").status.success());
    assert!(!build.join("tuaphysics.lua").exists());
}
