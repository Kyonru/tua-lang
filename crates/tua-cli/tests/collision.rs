mod support;

use std::fs;
use std::process::Command;

const SOURCE: &str = r#"type Layer = "player" | "wall" | "sensor"
type Owner = { name: string }
local layers: { Layer } = { "player", "wall", "sensor" }
local options: CollisionOptions<Layer, Owner> = {
  layers = layers,
}
local world = Collision.new(options)
local player = world:add({
  x = 0, y = 0, width = 10, height = 10,
  layer = "player", owner = { name = "courier" }, group = "team", collidesWith = { "wall" }, rider = true,
})
local wall = world:add({
  x = 50, y = 0, width = 10, height = 100,
  layer = "wall", owner = { name = "wall" },
})
local buffer: { CollisionHit<Layer, Owner> } = {}
local x, y, hits = world:move(player, 100, 20, { layers = { "wall", "sensor" } }, buffer)
assert(x == 40 and y == 20 and hits == buffer and hits[1].collider == wall)
local owner: string = hits[1].collider.owner.name
assert(owner == "wall")
local lift = world:add({
  layer = "wall", owner = { name = "lift" }, oneWay = true,
  x = 30, y = 30, width = 20, height = 3,
})
local character = world:character(player, { speed = 50, gravity = 100, jumpSpeed = 40 })
local crossings: { CollisionPlatformCrossing<Layer, Owner> } = {}
local _, _, count = world:movePlatform(lift, 30, 28, { player }, crossings)
assert(count == 1 and #crossings == 0)
local _, _, automatic = world:movePlatform(lift, 30, 27)
local stats: CollisionSpatialStats = world:inspectSpatial(true)
assert(player.rider and automatic == 1 and stats.candidates > 0 and stats.maxCellOccupancy > 0)
assert(world:inspectSpatial().queries == 0)
character:step(0.01, 0)
local ground = character.ground
assert(ground and ground.owner.name == "lift")
world:close()
"#;

#[test]
fn collision_is_typed_optional_and_runs_on_stock_lua() {
    let project = support::TempDir::new("collision");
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
    assert!(build.join("tuacollision.lua").exists());
    assert!(!build.join("tuaphysics.lua").exists());
    assert!(fs::read_to_string(build.join("main.lua"))
        .unwrap()
        .contains("require(\"tuacollision\")"));

    if let Some(lua) = support::lua_executable() {
        for source in [
            "main.lua",
            "collision_runtime.lua",
            "collision_platforms.lua",
        ] {
            if source != "main.lua" {
                let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("tests/fixtures")
                    .join(source);
                fs::copy(fixture, build.join(source)).unwrap();
            }
            let result = Command::new(&lua)
                .arg(source)
                .current_dir(&build)
                .output()
                .unwrap();
            assert!(result.status.success(), "{result:?}");
        }
    }

    for invalid in [
        SOURCE.replace("oneWay = true", "oneWay = 1"),
        SOURCE.replace("rider = true", "rider = 1"),
        SOURCE.replace("inspectSpatial(true)", "inspectSpatial(1)"),
        SOURCE.replace("assert(player.rider and", "player.rider = false\nassert(player.rider and"),
        SOURCE.replace("collidesWith = { \"wall\" }", "collidesWith = { \"typo\" }"),
        SOURCE.replace("group = \"team\"", "group = 2"),
        SOURCE.replace("character:step(0.01, 0)", "character:step(0.01, \"right\")"),
        SOURCE.replace("jumpSpeed = 40", "jumpSpeed = false"),
        SOURCE.replace("30, 28, { player }", "30, 28, { 1 }"),
        SOURCE.replace("{ player }, crossings", "{ player }, false"),
        "local options: CollisionOptions<number, string> = { layers = { 1 } }\nreturn Collision.new(options)".to_owned(),
        r#"local collision = require("tuacollision")
return collision.new({ layers = { "wall", 2 } })"#.to_owned(),
        SOURCE.replace("layer = \"player\"", "layer = \"typo\""),
        SOURCE.replace("owner = { name = \"courier\" }", "owner = 42"),
        SOURCE.replace("layers = { \"wall\", \"sensor\" }", "layers = { \"typo\" }"),
        SOURCE.replace("local owner: string", "local owner: number"),
        SOURCE.replace(
            "local x, y, hits = world:move(player, 100, 20,",
            "local x, y, hits = world:move(player, \"fast\", 20,",
        ),
        SOURCE.replace("assert(owner == \"wall\")", "wall.x = 42"),
    ] {
        fs::write(&main, &invalid).unwrap();
        let result = run("check");
        assert!(!result.status.success(), "{invalid}");
    }

    fs::write(
        &main,
        format!("local Collision = require(\"tuacollision\")\n{SOURCE}"),
    )
    .unwrap();
    assert!(run("check").status.success());
    fs::write(
        &main,
        "local Collision = { new = function() return 5 end }\nreturn Collision.new()\n",
    )
    .unwrap();
    assert!(run("build").status.success());
    assert!(!build.join("tuacollision.lua").exists());
}
