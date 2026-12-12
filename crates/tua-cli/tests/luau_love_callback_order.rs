#![cfg(feature = "luau-migration-spike")]

mod support;

use std::fs;
use support::{tua, TempDir};

#[test]
fn adopted_love_keeps_callback_order_diagnostics_and_the_setting() {
    let project = TempDir::new("adopted-love-callback-order");
    let root = project.path();
    let config_file = root.join("tua.toml");
    let config =
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\ntarget = \"love11-luajit\"\n";
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(&config_file, config).unwrap();
    let main = root.join("src/main.luau");
    fs::write(
        &main,
        r#"if false then
  love.load = function()
    print("conditional callback")
  end
end
function love.draw()
  love.graphics.print("Placed before update", 10, 10)
end

love.update = function(dt)
  print(dt)
end

function love.load()
  print("ready")
end

function love.update(dt)
  print(dt * 2)
end
"#,
    )
    .unwrap();
    fs::write(
        root.join("src/shadow.tua"),
        "local love = { draw = function() end, load = function() end }\nfunction love.draw() end\nfunction love.load() end\nreturn love\n",
    )
    .unwrap();
    let check = || {
        let output = tua().arg("check").current_dir(root).output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    };
    let generated = check();
    assert_eq!(
        generated.matches("warning TL4076:").count(),
        2,
        "{generated}"
    );
    assert!(generated
        .contains("main.luau:10:1 warning TL4076: `love.update` is defined after `love.draw`"));
    assert!(generated
        .contains("main.luau:14:10 warning TL4076: `love.load` is defined after `love.draw`"));
    assert!(!generated.contains("shadow.tua:"), "{generated}");
    fs::write(
        &config_file,
        format!("{config}\n[diagnostics]\nlove_callback_order = false\n"),
    )
    .unwrap();
    assert!(!check().contains("TL4076"));
}
