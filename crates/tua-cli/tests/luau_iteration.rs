#![cfg(feature = "luau-migration-spike")]

mod support;

use std::{fs, process::Command};
use support::{lua_executable, tua, TempDir};

#[test]
fn generic_for_keeps_the_first_result_and_checks_the_iterator_arguments() {
    let project = TempDir::new("luau-iterator-arity");
    let root = project.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("tua.toml"),
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\nmain = \"main.luau\"\ntarget = \"luajit\"\n",
    )
    .unwrap();
    let source = root.join("src/main.luau");
    let valid = r#"local numbers = { 10, 20 }
local sum = 0
for index in ipairs(numbers) do
  sum += index
end
for key in pairs({ hits = 1 }) do
  if key == "hits" then
    sum += 10
  end
end
print(sum)
"#;
    fs::write(&source, valid).unwrap();
    for command in ["check", "build"] {
        let output = tua().arg(command).current_dir(root).output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    if let Some(lua) = lua_executable() {
        let output = Command::new(lua)
            .arg("build/main.lua")
            .current_dir(root)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(String::from_utf8(output.stdout).unwrap().trim(), "13");
    }

    fs::write(
        &source,
        valid.replace("sum += index", "local _invalid: string = index"),
    )
    .unwrap();
    let wrong_result = tua().arg("check").current_dir(root).output().unwrap();
    let diagnostics = String::from_utf8(wrong_result.stderr).unwrap();
    assert!(!wrong_result.status.success());
    assert!(
        diagnostics.contains("TL1100")
            && diagnostics.contains("number")
            && diagnostics.contains("string"),
        "{diagnostics}"
    );
    assert!(
        !diagnostics.contains("Argument count mismatch"),
        "{diagnostics}"
    );

    fs::write(
        &source,
        r#"local values = { 10, 20 }
local function step(items: { number }, previous: number): (number?, number?)
  local index = previous + 1
  if index <= #items then
    return index, items[index]
  end
  return nil, nil
end
for index in step, values do
  print(index)
end
"#,
    )
    .unwrap();
    let missing_state = tua().arg("check").current_dir(root).output().unwrap();
    let diagnostics = String::from_utf8(missing_state.stderr).unwrap();
    assert!(!missing_state.status.success());
    assert!(
        diagnostics.contains("TL1100")
            && diagnostics.contains("expects 2 arguments, but only 1 is specified"),
        "{diagnostics}"
    );
}
