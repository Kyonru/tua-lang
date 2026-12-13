mod support;

use std::{fs, process::Command};
use support::{tua, TempDir};
use tua_core::{CONFIG_FILE, DEFAULT_CONFIG_TEXT};

#[test]
fn nested_helper_defaults_build_and_run_with_lexical_shadows() {
    let temp = TempDir::new("nested-helper-defaults");
    fs::write(
        temp.path().join(CONFIG_FILE),
        format!("language = \"luau\"\n{DEFAULT_CONFIG_TEXT}"),
    )
    .unwrap();
    fs::create_dir_all(temp.path().join("src")).unwrap();
    fs::write(
        temp.path().join("src/main.tua"),
        r#"type ImageCallback = (number) -> number
type Add = (number, number) -> number

local function make(value: Store<{ position: Vec2 }>?)
  if value == nil then
    return store({ position = vec2(1, 2) })
  end
  return value
end

local result = make()
assert(result:get().position.x == 1)
assert(result:get().position.y == 2)

local function callbacks(handler: ((ImageCallback) -> number)?): (ImageCallback) -> number
  if handler ~= nil then
    return handler
  end
  return function(image)
    return image(2)
  end
end
assert(callbacks()(function(n)
  return n + 1
end) == 3)

local function builtinCallback(handler: (() -> Vec2)?): () -> Vec2
  if handler ~= nil then
    return handler
  end
  return function()
    return vec2(5, 6)
  end
end
assert(builtinCallback()().x == 5)

local function laterParameter(value: number?, vec2: Add?): number
  if value == nil then
    assert(vec2)
    return vec2(1, 2)
  end
  return value
end
assert(laterParameter(nil, function(x, y)
  return x + y
end) == 3)

local function laterCallback(handler: (() -> number)?, image: ImageCallback?): () -> number
  if handler ~= nil then
    return handler
  end
  return function()
    assert(image)
    return image(2)
  end
end
local increment: ImageCallback = function(n)
  return n + 1
end
assert(laterCallback(nil, increment)() == 3)

local Later = {}
function Later:run(value: number?, vec2: Add?): number
  if value == nil then
    assert(vec2)
    return vec2(3, 4)
  end
  return value
end
assert(Later:run(nil, function(x, y)
  return x + y
end) == 7)

local function vec2(x: number, y: number): number
  return x + y
end
local function shadowed(value: Store<{ position: number }>?)
  if value == nil then
    return store({ position = vec2(3, 4) })
  end
  return value
end
assert(shadowed():get().position == 7)
print("nested helper defaults passed")
"#,
    )
    .unwrap();
    for command in ["check", "build"] {
        let result = tua()
            .arg(command)
            .current_dir(temp.path())
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{command}: {} {}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
    }
    assert!(temp.path().join("build/brinevector.lua").is_file());
    let Some(lua) = support::lua_executable() else {
        eprintln!("skipping runtime check: Lua is not installed");
        return;
    };
    let result = Command::new(lua)
        .arg("main.lua")
        .current_dir(temp.path().join("build"))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&result.stdout).trim(),
        "nested helper defaults passed"
    );
}
