#![cfg(feature = "luau-migration-spike")]

mod support;

use std::fs;
use support::{tua, TempDir};

#[test]
fn adopted_jit_guidance_uses_checked_types_and_preserves_emitted_lua() {
    let project = TempDir::new("adopted-jit-guidance");
    let root = project.path();
    let config = root.join("tua.toml");
    let source = root.join("src/main.tua");
    let emitted = root.join("build/main.lua");
    fs::create_dir_all(root.join("src")).unwrap();
    let configure = |guidance: &str| {
        fs::write(
            &config,
            format!(
                "language = \"luau\"\nsource = \"src\"\nout = \"build\"\nmain = \"main.tua\"\ntarget = \"luajit\"\n[diagnostics]\nrules = false\n{guidance}"
            ),
        )
        .unwrap();
    };
    let run = |command: &str| {
        let output = tua().arg(command).current_dir(root).output().unwrap();
        let stdout = String::from_utf8(output.stdout).unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        (output.status.success(), stdout + &stderr)
    };
    let valid = r#"local player = { hp = 10, nested = { score = 0 } }
local alias = player
alias.name = "late"
player.name = "still the same shape"
alias.nested.ready = true
local numbers = { 0 }
local key = 1
numbers[key] = 0
for index = 1, 3 do
  numbers[index] = index
  numbers[-1] = index
end
for index, value in ipairs(numbers) do
  numbers[index] += value
end
while key < 2 do
  numbers[key] = key
  key += 1
end
repeat
  numbers[key] = key
  key += 1
until key > 3
return player
"#;
    fs::write(&source, valid).unwrap();
    configure("");
    let (success, default) = run("build");
    assert!(success, "{default}");
    assert!(!default.contains("TL403"), "{default}");
    let without_guidance = fs::read(&emitted).unwrap();

    configure("[jit]\nenabled = true\n");
    let (success, enabled) = run("build");
    assert!(success, "{enabled}");
    assert_eq!(fs::read(&emitted).unwrap(), without_guidance);
    assert_eq!(enabled.matches("warning TL4033:").count(), 2, "{enabled}");
    assert!(
        enabled.contains("main.tua:3:1 warning TL4033:"),
        "{enabled}"
    );
    assert!(enabled.contains("late field insertion `alias.name`"));
    assert!(enabled.contains("late field insertion `alias.nested.ready`"));
    assert_eq!(enabled.matches("hint TL4034:").count(), 4, "{enabled}");
    assert!(enabled.contains("main.tua:10:3 hint TL4034:"), "{enabled}");

    configure("[jit]\nenabled = true\ntable_shape_drift = false\n");
    let (success, hot_only) = run("check");
    assert!(success && !hot_only.contains("TL4033"), "{hot_only}");
    assert_eq!(hot_only.matches("hint TL4034:").count(), 4, "{hot_only}");

    fs::write(
        &source,
        valid.replace(
            "numbers[index] = index",
            "numbers[index] = index -- tua-ignore-line TL4034",
        ),
    )
    .unwrap();
    configure("[diagnostics.severity]\nTL4033 = \"info\"\n[jit]\nenabled = true\n");
    let (success, overrides) = run("check");
    assert!(success, "{overrides}");
    assert_eq!(overrides.matches("info TL4033:").count(), 2, "{overrides}");
    assert_eq!(overrides.matches("hint TL4034:").count(), 3, "{overrides}");

    fs::write(
        &source,
        valid.replace("return player\n", "player.hp = \"wrong\"\nreturn player\n"),
    )
    .unwrap();
    configure("[jit]\nenabled = true\nhot_loop_hints = false\n");
    let (success, shape_only) = run("check");
    assert!(!success && !shape_only.contains("TL4034"), "{shape_only}");
    assert_eq!(shape_only.matches("warning TL4033:").count(), 3);
    assert!(shape_only.contains("type drift for `player.hp`: expected number, assigned string"));
    assert!(shape_only.contains("error TL1100:"), "{shape_only}");
    assert!(!shape_only.contains("TL4032"), "{shape_only}");
}
