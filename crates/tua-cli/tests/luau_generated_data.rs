#![cfg(feature = "luau-migration-spike")]

mod support;

use std::{fs, process::Command};
use support::{lua_executable, tua, TempDir};

#[test]
fn generated_luacats_arrays_keep_checked_rows_and_runtime_bytes() {
    let project = TempDir::new("luau-generated-data");
    let root = project.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("tua.toml"),
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\nmain = \"main.luau\"\ntarget = \"lua51\"\n",
    )
    .unwrap();
    let rows = root.join("src/rooms.tua");
    let fixture = r#"--!tua generated
---@class Room
---@field id number
---@field name string

---@type Room[]
local rooms = {
  { id = 1, name = "start" },
  { id = 2, name = "finish" },
}

return rooms
"#;
    fs::write(&rows, fixture).unwrap();
    let returned = root.join("src/limits.luau");
    fs::write(
        &returned,
        r#"--!tua generated
---@type { [string]: number }
return {
  maximum = 3,
}
"#,
    )
    .unwrap();
    fs::write(
        root.join("src/main.luau"),
        r#"local rooms = require("./rooms")
local limits = require("./limits")
local last = rooms[2]
print(last.name, last.id + limits.maximum)
"#,
    )
    .unwrap();
    let run = |args: &[&str]| tua().args(args).current_dir(root).output().unwrap();
    for args in [&["fmt"][..], &["fmt", "--check"], &["check"], &["build"]] {
        let output = run(args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let emitted = fs::read_to_string(root.join("build/rooms.lua")).unwrap();
    assert!(emitted.contains("local rooms"));
    assert!(!emitted.contains("export type Room") && !emitted.contains("rooms:"));
    let limits = fs::read_to_string(root.join("build/limits.lua")).unwrap();
    assert!(limits.contains("maximum = 3"));
    assert!(!limits.contains("function"));
    if let Some(lua) = lua_executable() {
        let output = Command::new(lua)
            .arg("main.lua")
            .current_dir(root.join("build"))
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert_eq!(
            String::from_utf8(output.stdout).unwrap().trim(),
            "finish\t5"
        );
    }

    for (source, valid, invalid) in [
        (&rows, "id = 2", "id = \"wrong\""),
        (&returned, "maximum = 3", "maximum = \"wrong\""),
    ] {
        let formatted = fs::read_to_string(source).unwrap();
        let wrong = formatted.replace(valid, invalid);
        let (line, column) = wrong
            .lines()
            .enumerate()
            .find_map(|(line, text)| text.find("\"wrong\"").map(|column| (line + 1, column + 1)))
            .unwrap();
        fs::write(source, wrong).unwrap();
        for args in [&["check"][..], &["build"]] {
            let output = run(args);
            let diagnostics = String::from_utf8_lossy(&output.stderr);
            let filename = source.file_name().unwrap().to_str().unwrap();
            assert!(!output.status.success(), "{diagnostics}");
            assert!(
                diagnostics.contains(&format!("{filename}:{line}:{column}"))
                    && diagnostics.contains("TL1100")
                    && diagnostics.contains("string")
                    && diagnostics.contains("number"),
                "{diagnostics}"
            );
            assert_eq!(
                fs::read_to_string(root.join("build/rooms.lua")).unwrap(),
                emitted
            );
            assert_eq!(
                fs::read_to_string(root.join("build/limits.lua")).unwrap(),
                limits
            );
        }
        fs::write(source, formatted).unwrap();
    }
}
