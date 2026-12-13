#![cfg(feature = "luau-migration-spike")]

mod support;

use std::{fs, io::Write, process::Stdio};
use support::{tua, TempDir};

#[test]
fn fresh_project_checks_and_builds_mixed_luau_sources() {
    let temp = TempDir::new("initialized-luau");
    let root = temp.path();
    let run = |arguments: &[&str]| {
        let output = tua().args(arguments).current_dir(root).output().unwrap();
        assert!(output.status.success(), "{arguments:?}: {output:?}");
    };

    run(&["init"]);
    let config = fs::read(root.join("tua.toml")).unwrap();
    assert!(config.starts_with(b"language = \"luau\"\n"));
    fs::write(root.join("src/points.luau"), "return 2\n").unwrap();
    fs::write(
        root.join("src/main.tua"),
        "local points = require(\"./points\")\nreturn if points > 0 then points else 0\n",
    )
    .unwrap();

    run(&["fmt"]);
    run(&["fmt", "--check"]);
    run(&["check"]);
    run(&["build"]);
    run(&["init"]);
    assert_eq!(fs::read(root.join("tua.toml")).unwrap(), config);
    assert!(root.join("build/main.lua").is_file());
    assert!(root.join("build/points.lua").is_file());
}

#[test]
fn rejects_the_retired_legacy_selector_until_explicit_adoption() {
    let temp = TempDir::new("retired-language-selector");
    let root = temp.path();
    fs::create_dir(root.join("src")).unwrap();
    let path = root.join("src/main.tua");
    let source = "return 2\n";
    fs::write(&path, source).unwrap();
    let config = root.join("tua.toml");
    let legacy = "language = \"legacy\"\n";
    fs::write(&config, legacy).unwrap();
    let run = |arguments: &[&str]| tua().args(arguments).current_dir(root).output().unwrap();

    let refused = run(&["build"]);
    assert!(!refused.status.success());
    let message = String::from_utf8_lossy(&refused.stderr);
    assert!(
        message.contains("legacy language selector was retired"),
        "{message}"
    );
    assert!(message.contains("Tua 0.12.0"), "{message}");
    assert!(!root.join("build").exists());
    assert!(run(&["init"]).status.success());
    assert_eq!(fs::read_to_string(&config).unwrap(), legacy);
    assert_eq!(fs::read_to_string(&path).unwrap(), source);

    fs::write(config, "language = \"luau\"\n").unwrap();
    let adopted = run(&["build"]);
    assert!(adopted.status.success(), "{adopted:?}");
    assert!(root.join("build/main.lua").is_file());
}

#[test]
fn project_format_refuses_unmarked_typed_sources_without_editing_them() {
    let temp = TempDir::new("unmarked-project-format");
    let root = temp.path();
    let source = "local value=if true then 2 else 0\n";
    fs::create_dir(root.join("src")).unwrap();
    let module = root.join("src/main.luau");
    fs::write(&module, source).unwrap();

    let refused = tua().arg("fmt").current_dir(root).output().unwrap();
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("explicit Luau adoption"));
    assert_eq!(fs::read_to_string(&module).unwrap(), source);

    fs::write(root.join("tua.toml"), "language = \"luau\"\n").unwrap();
    let adopted = tua().arg("fmt").current_dir(root).output().unwrap();
    assert!(adopted.status.success(), "{adopted:?}");
    assert_eq!(
        fs::read_to_string(module).unwrap(),
        "local value = if true then 2 else 0\n"
    );
}

#[test]
fn explicit_loose_luau_formatting_preserves_project_ownership() {
    let project = TempDir::new("explicit-loose-luau");
    let root = project.path();
    let source = "return if true then   1 else   2\n";
    let original = root.join("snippet.tua");
    fs::write(&original, source).unwrap();
    let from_stdin = |arguments: &[&str]| {
        let mut child = tua()
            .args(arguments)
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
            .write_all(source.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    };
    let native = from_stdin(&[
        "fmt",
        "--language",
        "luau",
        "--stdin-filepath",
        "snippet.tua",
    ]);
    assert!(
        native.status.success(),
        "{}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert_eq!(
        String::from_utf8(native.stdout).unwrap(),
        "return if true then 1 else 2\n"
    );
    let by_suffix = from_stdin(&["fmt", "--stdin-filepath", "snippet.luau"]);
    assert!(by_suffix.status.success());
    assert_eq!(
        String::from_utf8(by_suffix.stdout).unwrap(),
        "return if true then 1 else 2\n"
    );
    assert_eq!(fs::read_to_string(&original).unwrap(), source);
    assert!(!from_stdin(&["fmt", "--stdin-filepath", "snippet.tua"])
        .status
        .success());

    fs::write(root.join("tua.toml"), "source = \".\"\n").unwrap();
    let legacy = from_stdin(&[
        "fmt",
        "--language",
        "luau",
        "--stdin-filepath",
        "snippet.tua",
    ]);
    assert!(!legacy.status.success());
    assert!(String::from_utf8_lossy(&legacy.stderr).contains("explicit Luau adoption"));
    assert_eq!(fs::read_to_string(&original).unwrap(), source);
}

#[test]
fn explicit_loose_luau_check_uses_upstream_and_stock_target_diagnostics() {
    let project = TempDir::new("explicit-loose-luau-check");
    let root = project.path();
    fs::write(root.join("snippet.luau"), "return if true then 1 else 2\n").unwrap();
    fs::write(
        root.join("snippet.tua"),
        "local value: number = \"wrong\"\nreturn value\n",
    )
    .unwrap();
    fs::write(
        root.join("unsupported.luau"),
        "--!nocheck\nreturn buffer.create(1)\n",
    )
    .unwrap();
    let run = |arguments: &[&str]| tua().args(arguments).current_dir(root).output().unwrap();

    let supported = run(&["check", "./snippet.luau"]);
    assert!(
        supported.status.success(),
        "{}",
        String::from_utf8_lossy(&supported.stderr)
    );
    assert!(!root.join("build").exists());
    let invalid = run(&["check", "--language", "luau", "snippet.tua"]);
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("TL1100"));
    let target = run(&["check", "unsupported.luau"]);
    assert!(!target.status.success());
    assert!(String::from_utf8_lossy(&target.stderr).contains("TL2010"));
    let ambiguous = run(&["check", "snippet.tua"]);
    assert!(String::from_utf8_lossy(&ambiguous.stderr).contains("use `--language luau`"));

    fs::write(root.join("tua.toml"), "source = \".\"\n").unwrap();
    let configured = run(&["check", "--language", "luau", "snippet.tua"]);
    assert!(!configured.status.success());
    assert!(String::from_utf8_lossy(&configured.stderr).contains("configured project root"));
}
