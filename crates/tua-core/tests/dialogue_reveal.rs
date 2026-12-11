#[cfg(feature = "luau-migration-spike")]
#[path = "support/dialogue_example.rs"]
mod dialogue_example;
#[cfg(feature = "luau-migration-spike")]
use std::io::Write;
#[cfg(feature = "luau-migration-spike")]
use std::process::{Command, Stdio};

#[cfg(feature = "luau-migration-spike")]
#[test]
fn dialogue_reveal_execute_emitted_sources() {
    let emitted = dialogue_example::emit_example("reveal", &[]);
    let root = &emitted.root;
    let mut script = emitted.script();
    script.push_str(include_str!("fixtures/dialogue_reveal.lua"));
    script.push_str("\nlocal verify = (function()\n");
    script.push_str(include_str!("fixtures/dialogue_graphemes.lua"));
    script.push_str("\nend)()\nverify([====[\n");
    script.push_str(include_str!(
        "fixtures/unicode/GraphemeBreakTest-15.1.0.txt"
    ));
    script.push_str("\n]====])\n");
    let mut ran = false;
    for interpreter in ["lua", "lua5.1", "luajit"] {
        if Command::new(interpreter).arg("-v").output().is_err() {
            continue;
        }
        ran = true;
        let mut child = Command::new(interpreter)
            .arg("-")
            .current_dir(root)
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
        let result = child.wait_with_output().unwrap();
        assert!(
            result.status.success(),
            "{interpreter}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    if !ran {
        eprintln!("SKIP reveal runtime: no standalone Lua interpreter");
    }
}
