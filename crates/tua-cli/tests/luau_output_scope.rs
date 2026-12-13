#![cfg(feature = "luau-migration-spike")]

mod support;

use std::{fs, process::Command};
use support::{lua_executable, tua, TempDir};

#[test]
fn unmarked_in_place_build_keeps_stock_lua_and_reconciles_dialogue_outputs() {
    let project = TempDir::new("stock-output-ownership");
    let root = project.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("tua.toml"),
        "source = 'src'\nout = 'src'\nmain = 'main.lua'\ntarget = 'lua51'\n",
    )
    .unwrap();
    let main = "local scene = require('intro')\nassert(scene.entry == 'start')\n";
    fs::write(root.join("src/main.lua"), main).unwrap();
    fs::write(
        root.join("src/intro.tdialogue"),
        "@dialogue 1\n[start]\n// @id intro.hello\n: Hello (end)\n",
    )
    .unwrap();
    let build = || {
        tua()
            .args(["build", "--no-cache"])
            .current_dir(root)
            .output()
            .unwrap()
    };
    for output in [build(), build()] {
        assert!(output.status.success(), "{output:?}");
        assert_eq!(fs::read_to_string(root.join("src/main.lua")).unwrap(), main);
        assert!(root.join("src/intro.lua").is_file());
        assert!(root.join("src/intro.lua.map").is_file());
    }
    if let Some(lua) = lua_executable() {
        let stdout = Command::new(lua)
            .arg("main.lua")
            .current_dir(root.join("src"))
            .output()
            .unwrap();
        assert!(stdout.status.success(), "{stdout:?}");
    }
    fs::remove_file(root.join("src/intro.tdialogue")).unwrap();
    fs::write(root.join("src/main.lua"), "return true\n").unwrap();
    let output = build();
    assert!(output.status.success(), "{output:?}");
    assert!(!root.join("src/intro.lua").exists());
    assert!(!root.join("src/intro.lua.map").exists());
    assert_eq!(
        fs::read_to_string(root.join("src/main.lua")).unwrap(),
        "return true\n"
    );
}

#[test]
fn native_workflows_require_typed_adoption_before_output_or_launch() {
    let project = TempDir::new("native-workflow-adoption");
    let root = project.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("tua.toml"),
        "source = 'src'\nout = 'build'\n[test]\nexclude_specs = false\n",
    )
    .unwrap();
    for filename in ["game_spec.luau", "game_spec.tua"] {
        let source = root.join("src").join(filename);
        fs::write(&source, "return true\n").unwrap();
        for arguments in [
            &["build"][..],
            &["build", "--emit-on-error"],
            &["watch"],
            &["dev", "--no-launch"],
            &["test", "--list"],
            &["package"],
        ] {
            let child = tua()
                .args(arguments)
                .current_dir(root)
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            let output = support::wait_for_child_output(child, std::time::Duration::from_secs(8));
            let errors = String::from_utf8_lossy(&output.stderr);
            assert!(!output.status.success(), "{arguments:?}: {output:?}");
            assert!(
                errors.contains(&format!("{filename}:1:1 error TL3001")),
                "{errors}"
            );
            assert!(
                errors.contains("requires explicit Luau adoption"),
                "{errors}"
            );
            assert!(!root.join("build").exists());
            assert!(!root.join("dist").exists());
        }
        fs::remove_file(source).unwrap();
    }
}

#[test]
fn disconnected_output_lua_is_preserved_without_poisoning_typed_entries() {
    let project = TempDir::new("luau-output-scope");
    let root = project.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::create_dir_all(root.join("build")).unwrap();
    fs::write(
        root.join("tua.toml"),
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\nmain = \"main.luau\"\ntarget = \"lua51\"\n",
    )
    .unwrap();
    fs::write(root.join("src/main.luau"), "return 1\n").unwrap();
    let oracle = root.join("build/oracle.lua");
    let oracle_text = "return require(\"private_runtime_only_dependency\")\n";
    fs::write(&oracle, oracle_text).unwrap();
    let bridge = root.join("build/bridge.lua");
    fs::write(&bridge, "return require(\"oracle\")\n").unwrap();

    let check = || tua().arg("check").current_dir(root).output().unwrap();
    let build = || tua().arg("build").current_dir(root).output().unwrap();

    for output in [check(), build(), check(), build()] {
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(fs::read_to_string(&oracle).unwrap(), oracle_text);
        assert_eq!(
            fs::read_to_string(&bridge).unwrap(),
            "return require(\"oracle\")\n"
        );
    }
    let emitted = fs::read(root.join("build/main.lua")).unwrap();
    let scratch = root.join("build/scratch.lua");
    let scratch_source = "return { unfinished =\n";
    fs::write(&scratch, scratch_source).unwrap();
    for output in [check(), build()] {
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    fs::write(root.join("src/main.luau"), "return require(\"scratch\")\n").unwrap();
    for output in [check(), build()] {
        let diagnostics = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success() && diagnostics.contains("scratch.lua:2:1"),
            "{diagnostics}"
        );
        assert_eq!(fs::read(root.join("build/main.lua")).unwrap(), emitted);
        assert_eq!(fs::read_to_string(&scratch).unwrap(), scratch_source);
    }
    fs::write(&scratch, "return { value = 4 }\n").unwrap();
    let output = check();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    for importer in ["oracle", "bridge"] {
        fs::write(
            root.join("src/main.luau"),
            format!("return require(\"{importer}\")\n"),
        )
        .unwrap();
        for output in [check(), build()] {
            let diagnostics = String::from_utf8_lossy(&output.stderr);
            assert!(
                !output.status.success(),
                "referenced broken authored output accepted"
            );
            assert!(
                diagnostics.contains("oracle.lua:1")
                    && diagnostics.contains("private_runtime_only_dependency"),
                "{diagnostics}"
            );
            assert_eq!(fs::read(root.join("build/main.lua")).unwrap(), emitted);
        }
    }

    fs::write(root.join("src/main.luau"), "return 1\n").unwrap();
    let output = build();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read_to_string(&oracle).unwrap(), oracle_text);
}

#[test]
fn portable_unpack_selection_keeps_a_preserved_lua_override() {
    let project = TempDir::new("luau-output-portable-unpack");
    let root = project.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::create_dir_all(root.join("build")).unwrap();
    fs::write(
        root.join("tua.toml"),
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\ntarget = \"lua51\"\n",
    )
    .unwrap();
    fs::write(
        root.join("src/main.tua"),
        "local portable = require(\"portable\")\nprint(portable.first({ 19 }), portable.second({ 23 }))\n",
    )
    .unwrap();
    let runtime = root.join("build/portable.lua");
    let authored = r#"local first = (table.unpack) or unpack
local second = unpack or table["unpack"]
return { first = first, second = second }
"#;
    fs::write(&runtime, authored).unwrap();
    fs::write(
        root.join("build/.tua-build-manifest.json"),
        r#"{"portable.lua":null}"#,
    )
    .unwrap();
    for command in ["check", "build"] {
        let output = tua().arg(command).current_dir(root).output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(fs::read_to_string(&runtime).unwrap(), authored);
    }
    if let Some(lua) = lua_executable() {
        let output = Command::new(lua)
            .arg("main.lua")
            .current_dir(root.join("build"))
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert_eq!(String::from_utf8(output.stdout).unwrap().trim(), "19\t23");
    }

    let unguarded = authored.replace("(table.unpack) or unpack", "table.unpack({ 19 })");
    fs::write(&runtime, &unguarded).unwrap();
    let output = tua().arg("check").current_dir(root).output().unwrap();
    let diagnostics = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{diagnostics}");
    assert!(
        diagnostics.contains("portable.lua:1:")
            && diagnostics.contains("Unavailable runtime member: table.unpack"),
        "{diagnostics}"
    );
    assert_eq!(fs::read_to_string(runtime).unwrap(), unguarded);
}
