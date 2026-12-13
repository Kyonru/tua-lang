use std::fs;
use std::process::Command;

mod support;

use support::{copy_dir_all, example_root, lua_executable, tua, TempDir};

#[test]
fn behavior_tree_ecs_pool_example_runs_after_build() {
    let temp = TempDir::new("behavior-tree-ecs-pool-runtime");
    let example = example_root("features");
    fs::copy(example.join("tua.toml"), temp.path().join("tua.toml"))
        .expect("copy feature project config");
    copy_dir_all(&example.join("src"), &temp.path().join("src"))
        .expect("copy feature sources without stale build output");
    copy_dir_all(&example.join("maps"), &temp.path().join("maps"))
        .expect("copy feature level inputs");

    let build = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("build feature project");
    assert!(
        build.status.success(),
        "feature build failed: {}",
        String::from_utf8_lossy(&build.stderr)
    );

    let Some(lua) = lua_executable() else {
        eprintln!("skipping feature runtime execution; no Lua interpreter available");
        return;
    };
    let runtime = Command::new(lua)
        .arg("-e")
        .arg(
            "local game = require('behavior_tree_ecs'); assert(game.shots >= 2); assert(game.flashes:activeCount() == 0)",
        )
        .env(
            "LUA_PATH",
            format!("{}/?.lua;;", temp.path().join("build").display()),
        )
        .current_dir(temp.path())
        .output()
        .expect("run generated feature Lua");
    assert!(
        runtime.status.success(),
        "generated behavior-tree/ECS/pool example failed: {}",
        String::from_utf8_lossy(&runtime.stderr)
    );
}

#[test]
fn generic_store_and_ecs_signal_payloads_agree_in_check_and_lua() {
    let temp = TempDir::new("generic-store-ecs-signal");
    fs::write(
        temp.path().join("tua.toml"),
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\n",
    )
    .expect("write config");
    fs::create_dir_all(temp.path().join("src")).expect("create source directory");
    let source = r#"type Box<T> = { value: T }
local initial: Box<number> = { value = 2 }
local score = store({ current = initial })
local Position = ecs.component("Position", { x = "number" })
local world = ecs.world()
local entity = world:create()
world:add(entity, Position, { x = 3 })
local events = signal()
events:on("move", function(id: number, amount: number)
  local position = world:get(id, Position)
  if position ~= nil then position.x += amount end
  score:update(function(state) state.current.value += amount end)
end)
events:emit("move", entity, 5)
assert(score:get().current.value == 7)
local final = world:get(entity, Position)
assert(final ~= nil)
if final ~= nil then assert(final.x == 8) end
return score:get().current.value
"#;
    let main = temp.path().join("src/main.tua");
    fs::write(&main, source).expect("write interaction source");
    let build = tua()
        .arg("build")
        .current_dir(temp.path())
        .output()
        .expect("build interaction source");
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );

    if let Some(lua) = lua_executable() {
        let runtime = Command::new(lua)
            .arg("-e")
            .arg("assert(dofile('build/main.lua') == 7)")
            .env(
                "LUA_PATH",
                format!("{}/?.lua;;", temp.path().join("build").display()),
            )
            .current_dir(temp.path())
            .output()
            .expect("run generated interaction Lua");
        assert!(
            runtime.status.success(),
            "generated interaction failed: {}",
            String::from_utf8_lossy(&runtime.stderr)
        );
    } else {
        eprintln!("skipping interaction runtime execution; no Lua interpreter available");
    }

    for bad_source in [
        source.replace(
            "events:emit(\"move\", entity, 5)",
            "events:emit(\"move\", entity, \"wrong\")",
        ),
        source.replace(
            "state.current.value += amount",
            "state.current.value = \"wrong\"",
        ),
    ] {
        fs::write(&main, bad_source).expect("write invalid interaction source");
        let check = tua()
            .arg("check")
            .current_dir(temp.path())
            .output()
            .expect("check invalid interaction source");
        assert!(!check.status.success(), "invalid interaction should fail");
        assert!(
            String::from_utf8_lossy(&check.stderr)
                .contains("Type 'string' could not be converted into 'number'"),
            "wrong diagnostic: {}",
            String::from_utf8_lossy(&check.stderr)
        );
    }
}

#[test]
fn imported_ecs_component_get_keeps_its_field_type() {
    let temp = TempDir::new("imported-ecs-component-field");
    fs::write(
        temp.path().join("tua.toml"),
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\n",
    )
    .expect("write config");
    fs::create_dir_all(temp.path().join("src")).expect("create source directory");
    fs::write(
        temp.path().join("src/components.tua"),
        r#"local Position = ecs.component("Position", { x = "number" })
local world = ecs.world()
return { Position = Position, world = world }
"#,
    )
    .expect("write component module");
    fs::write(
        temp.path().join("src/main.tua"),
        r#"local Shared = require("components")
local entity = Shared.world:create()
Shared.world:add(entity, Shared.Position, { x = 1 })
local position = assert(Shared.world:get(entity, Shared.Position))
position.x = "wrong"
"#,
    )
    .expect("write consumer");

    let check = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .expect("check project");
    assert!(
        !check.status.success(),
        "imported component payload should reject a string field assignment"
    );
    assert!(
        String::from_utf8_lossy(&check.stderr)
            .contains("Type 'string' could not be converted into 'number'"),
        "expected payload mismatch, got: {}",
        String::from_utf8_lossy(&check.stderr)
    );
}

#[test]
fn ecs_absent_component_results_require_a_nil_guard() {
    let temp = TempDir::new("ecs-absent-component-guard");
    fs::write(
        temp.path().join("tua.toml"),
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\n",
    )
    .expect("write config");
    fs::create_dir_all(temp.path().join("src")).expect("create source directory");
    let main = temp.path().join("src/main.tua");
    let prefix = r#"local Position = ecs.component("Position", { x = "number" })
local world = ecs.world()
local entity = world:create()
"#;

    for method in ["get", "remove"] {
        let guarded = format!(
            "{prefix}local position = world:{method}(entity, Position)\nif position ~= nil then\n  local x: number = position.x\nend\n"
        );
        fs::write(&main, guarded).expect("write guarded access");
        let check = tua()
            .arg("check")
            .current_dir(temp.path())
            .output()
            .expect("check guarded access");
        assert!(
            check.status.success(),
            "guarded {method} should check: {}",
            String::from_utf8_lossy(&check.stderr)
        );

        let unguarded =
            format!("{prefix}local position = world:{method}(entity, Position)\nlocal x: number = position.x\n");
        fs::write(&main, unguarded).expect("write unguarded access");
        let check = tua()
            .arg("check")
            .current_dir(temp.path())
            .output()
            .expect("check unguarded access");
        assert!(
            !check.status.success(),
            "unguarded {method} can index nil at runtime"
        );
        assert!(
            String::from_utf8_lossy(&check.stderr).contains("could be nil"),
            "expected nilable-result diagnostic: {}",
            String::from_utf8_lossy(&check.stderr)
        );
    }
}

#[cfg(feature = "luau-migration-spike")]
#[test]
fn partly_dynamic_ecs_schema_preserves_known_fields_through_imports_and_queries() {
    let temp = TempDir::new("partly-dynamic-ecs-schema");
    let src = temp.path().join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(
        temp.path().join("tua.toml"),
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\n",
    )
    .unwrap();
    fs::write(
        src.join("components.luau"),
        r#"local function fieldType()
  if tonumber("3") then
    return "number"
  end
  return "string"
end

local Motion = ECS.component("Motion", { coordinate = "number", value = fieldType() })
return { definitions = { motion = Motion } }
"#,
    )
    .unwrap();
    let main = src.join("main.tua");
    let source = r#"local Motion = require("./components").definitions.motion
local world = ECS.world()
local visible = world:create()
local hidden = world:create()
world:add(visible, Motion, { coordinate = 3, value = 7 })
world:add(hidden, Motion, { coordinate = 5 })
local read = world:reader(Motion)
local query = world:query({ Motion })
query:each(function(_, motion)
  motion.coordinate += 1
  if type(motion.value) == "number" then
    assert(motion.value + motion.coordinate == 11)
  end
end)
assert(assert(read(hidden)).coordinate == 6)
return assert(read(visible)).coordinate
"#;
    fs::write(&main, source).unwrap();
    let run_cli = |command| {
        tua()
            .arg(command)
            .current_dir(temp.path())
            .output()
            .unwrap()
    };
    let build = run_cli("build");
    assert!(build.status.success(), "{build:?}");
    if let Some(lua) = lua_executable() {
        let runtime = Command::new(lua)
            .args(["-e", "assert(dofile('main.lua') == 4)"])
            .current_dir(temp.path().join("build"))
            .output()
            .unwrap();
        assert!(runtime.status.success(), "{runtime:?}");
    }

    fs::write(
        &main,
        source.replace("coordinate = 3", "coordinate = \"wrong\""),
    )
    .unwrap();
    let wrong_field = run_cli("check");
    assert!(
        !wrong_field.status.success()
            && String::from_utf8_lossy(&wrong_field.stderr).contains("coordinate"),
        "{wrong_field:?}"
    );
    fs::write(
        main,
        source.replace(
            "return assert(read(visible)).coordinate",
            "return assert(read(visible)).value + 1",
        ),
    )
    .unwrap();
    let unrefined = run_cli("check");
    assert!(
        !unrefined.status.success()
            && String::from_utf8_lossy(&unrefined.stderr).contains("unknown"),
        "{unrefined:?}"
    );
}
