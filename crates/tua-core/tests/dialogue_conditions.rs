#[cfg(feature = "luau-migration-spike")]
#[path = "support/dialogue_example.rs"]
mod dialogue_example;
#[cfg(feature = "luau-migration-spike")]
use std::io::Write;
#[cfg(feature = "luau-migration-spike")]
use std::process::{Command, Stdio};

#[cfg(feature = "luau-migration-spike")]
#[test]
fn dialogue_conditions_emitted_runtime() {
    run_conditions(false);
}

#[cfg(feature = "luau-migration-spike")]
#[test]
fn dialogue_conditions_with_identified_events_emitted_runtime() {
    run_conditions(true);
}

#[cfg(feature = "luau-migration-spike")]
fn run_conditions(identified: bool) {
    let source = concat!(
        include_str!("fixtures/dialogue-conditions/lifecycle.lua"),
        "\n",
        include_str!("fixtures/dialogue_history_context.lua"),
        "\n",
        include_str!("fixtures/dialogue_checkpoint_context.lua")
    );
    let mut scene_source =
        include_str!("../../../examples/dialogue/conditions/src/scene.tdialogue").to_owned();
    if identified {
        scene_source = scene_source.replace("greet ", "greet [id:shop.greet] ");
    }
    let emitted =
        dialogue_example::emit_example("conditions", &[("scene.tdialogue", &scene_source)]);
    let root = &emitted.root;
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
        let script = format!("{}\n{source}", emitted.script());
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
        eprintln!("SKIP conditional dialogue runtime: no supported Lua interpreter available");
    }
}

#[test]
fn dialogue_conditions_reject_invalid_syntax_and_targets() {
    let prefix = "@dialogue 1\n@context \"context\"\n[gate]\n";
    for condition in [
        "context.fn()",
        "context.x + 1",
        "true true",
        "true and",
        "not",
        "context..x",
        "1e999",
    ] {
        let source = format!("{prefix}@branch {condition} [target:gate] [else:gate]\n");
        assert!(
            tua_core::emit::emit_dialogue_source("bad.tdialogue", &source).is_err(),
            "{condition}"
        );
    }
    for count in [33, 300] {
        let source = format!(
            "{prefix}@branch {}true [target:gate] [else:gate]\n",
            "not ".repeat(count)
        );
        assert!(tua_core::emit::emit_dialogue_source("bad.tdialogue", &source).is_err());
    }
    let missing = format!("{prefix}@branch true [target:absent] [else:gate]\n");
    let errors = tua_core::emit::emit_dialogue_source("bad.tdialogue", &missing).unwrap_err();
    assert!(errors.iter().any(|d| d.message.contains("unknown target")));
    let source = include_str!("../../../examples/dialogue/conditions/src/scene.tdialogue");
    assert!(tua_core::emit::emit_dialogue_source(
        "bad.tdialogue",
        &source.replace("@fallback locked", "")
    )
    .is_err());
    let emitted = tua_core::emit::emit_dialogue_source("good.tdialogue", source).unwrap();
    assert!(emitted.code.contains("schemaVersion = 3"));
    assert!(emitted.code.contains("reasonId = \"shop.buy.reason\""));
}
