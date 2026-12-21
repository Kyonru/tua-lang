#[path = "support/dialogue_example.rs"]
mod dialogue_example;

use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn linked_dialogue_example_executes_stock_lua_and_restores_foreign_node() {
    let emitted = dialogue_example::emit_example("project", &[]);
    let mut script = emitted.script();
    script.push_str(
        r#"
local root = require("harbor")
local foreign = require("lighthouse")
local context = require("story")
local options = {
  checkpointVersion = "harbor-v1",
  checkpointEffects = "settled",
  handlers = { remember = function() return true end },
}
local player = context.new(root, { name = "Ada" }, options)
player:start()
player:advance()
assert(player:choose("harbor.leave"))
local checkpoint = player:checkpoint()
foreign.nodes.arrival.duration = 0.75
local modified = context.new(root, { name = "Ada" }, options)
assert(not pcall(modified.restore, modified, checkpoint))
player:dispose()
modified:dispose()
"#,
    );
    assert!(script.contains("schemaVersion = 11"));
    assert!(script.contains("[\"story.lighthouse\"] = \"lighthouse\""));
    let mut ran = false;
    for interpreter in ["lua", "lua5.1", "luajit"] {
        if Command::new(interpreter).arg("-v").output().is_err() {
            continue;
        }
        ran = true;
        let mut child = Command::new(interpreter)
            .arg("-")
            .current_dir(&emitted.root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(script.as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(
            output.status.success(),
            "{interpreter}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    if !ran {
        eprintln!("SKIP linked dialogue runtime: no supported Lua interpreter available");
    }
}
