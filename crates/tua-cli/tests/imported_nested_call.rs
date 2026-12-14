mod support;

use std::fs;
use std::process::Command;

use support::{lua_executable, tua, TempDir};

const BOX_SOURCE: &str = r#"export type BoxInstance<T> = {
  get: (BoxInstance<T>) -> T,
  pair: (BoxInstance<T>) -> (T, T),
}

local function new<T>(value: T): BoxInstance<T>
  return {
    get = function(_self)
      return value
    end,
    pair = function(_self)
      return value, value
    end,
  }
end

return { Box = { new = new } }
"#;

const MAIN_SOURCE: &str = r#"local BoxModule = require("./box")
local box: BoxModule.BoxInstance<number> = BoxModule.Box.new(3.5)
local function identity(value: number): number
  return value
end
local function add(first: number, second: number): number
  return first + second
end
local whole: number = math.floor(box:get())
local same: number = identity(box:get())
local doubled: number = add(box:pair())
assert(whole == 3 and same == 3.5 and doubled == 7)
"#;

#[test]
fn imported_generic_method_preserves_final_argument_returns() {
    let temp = TempDir::new("imported-nested-call");
    fs::write(
        temp.path().join("tua.toml"),
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\n",
    )
    .unwrap();
    fs::create_dir_all(temp.path().join("src")).unwrap();
    fs::write(temp.path().join("src/box.tua"), BOX_SOURCE).unwrap();
    fs::write(temp.path().join("src/main.tua"), MAIN_SOURCE).unwrap();

    for operation in ["check", "build"] {
        let output = tua()
            .arg(operation)
            .current_dir(temp.path())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{operation}:\n{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    if let Some(lua) = lua_executable() {
        let output = Command::new(lua)
            .arg("main.lua")
            .current_dir(temp.path().join("build"))
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fs::write(
        temp.path().join("src/main.tua"),
        MAIN_SOURCE.replace(
            "local whole: number = math.floor(box:get())",
            "local whole: number = math.floor(BoxModule.Box.new('wrong'):get())",
        ),
    )
    .unwrap();
    let output = tua()
        .arg("check")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(!output.status.success());
    let diagnostics = String::from_utf8_lossy(&output.stderr);
    assert!(
        diagnostics.contains("error TL1100")
            && diagnostics.contains("Type 'string' could not be converted into 'number'"),
        "{diagnostics}"
    );
    assert!(
        !diagnostics
            .to_ascii_lowercase()
            .contains("argument count mismatch"),
        "{diagnostics}"
    );
}
