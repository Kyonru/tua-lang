//! Actual workspace edits from native require sites and the shared relocated
//! module index, including erased paths, authored Lua and mixed workspaces.
use super::*;

const CONFIG: &str =
    "language = \"luau\"\nsource = \"src\"\nout = \"build\"\ntarget = \"luajit\"\n";

fn edit_texts(source: &str, changes: &Value) -> Vec<(String, String)> {
    changes
        .as_array()
        .unwrap_or_else(|| panic!("{changes}"))
        .iter()
        .map(|edit| {
            (
                range_text(source, &edit["range"]).to_owned(),
                edit["newText"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

#[test]
fn adopted_luau_file_rename_preserves_typed_erased_alias_and_plain_lua_requirements() {
    let project = TempProject::new("adopted-qualified-file-rename");
    project.write("tua.toml", CONFIG);
    project.write(".luaurc", r#"{"aliases":{"Game":"./src/game"}}"#);
    let main = "--!strict\r\nlocal Player = require(\"./game/player\")\r\nlocal Actor = require('game.player')\r\nlocal Alias = require([=[@Game/player]=])\r\ntype Shape = typeof(require(\"./game/player\"))\r\ndo\r\n    local require = function(path: string) return path end\r\n    local shadowed = require(\"./game/player\")\r\nend\r\nreturn Player\r\n";
    let raw = "local Player = require(\"game.player\")\nreturn {hp = Player.hp}\n";
    project.write("src/main.tua", main);
    project.write("src/game/player.tua", "return {hp = 7}\n");
    project.write("src/game/old.tua", "return {}\n");
    project.write("src/legacy.lua", raw);
    // A paired declaration hides the raw runtime body from normal checking.
    // The explicit refactoring still scans its actual authored require.
    project.write("src/legacy.d.luau", "return {hp = 7}\n");
    let main_uri = project.uri_for("src/main.tua");
    let raw_uri = project.uri_for("src/legacy.lua");
    let output = run_messages(vec![
        initialize_with_root(1, project.uri()),
        did_open(&main_uri, main),
        will_rename_files_request(
            2,
            [(
                project.uri_for("src/game/player.tua"),
                project.uri_for("src/renamed/actor.luau"),
            )],
        ),
        will_rename_files_request(
            3,
            [(
                project.uri_for("src/game/player.tua"),
                project.uri_for("src/game/old.tua"),
            )],
        ),
        will_rename_files_request(
            4,
            [(
                project.uri_for("src/legacy.lua"),
                project.uri_for("src/legacy2.lua"),
            )],
        ),
    ]);
    let init = response_with_id(&output, 1);
    assert!(
        init["result"]["capabilities"]["workspace"]["fileOperations"]["willRename"].is_object()
    );
    let reply = response_with_id(&output, 2);
    let changes = &reply["result"]["changes"];
    assert_eq!(
        edit_texts(main, &changes[main_uri.as_str()]),
        vec![
            ("./game/player".into(), "./renamed/actor".into()),
            ("game.player".into(), "renamed.actor".into()),
            ("@Game/player".into(), "renamed.actor".into()),
            ("./game/player".into(), "./renamed/actor".into()),
        ],
        "{reply}"
    );
    assert_eq!(
        edit_texts(raw, &changes[raw_uri.as_str()]),
        vec![("game.player".into(), "renamed.actor".into())]
    );
    assert_eq!(response_with_id(&output, 3)["error"]["code"], -32602);
    assert_eq!(response_with_id(&output, 4)["error"]["code"], -32602);
    assert_eq!(
        fs::read_to_string(project.path.join("src/main.tua")).unwrap(),
        main
    );
    assert!(project.path.join("src/game/player.tua").is_file());
    assert!(!project.path.join("src/renamed/actor.luau").exists());
}

#[test]
fn adopted_luau_directory_rename_checks_new_importer_base_and_config_alias_scope() {
    let project = TempProject::new("adopted-qualified-directory-rename");
    project.write("tua.toml", CONFIG);
    project.write("src/common.tua", "return {hp = 7}\n");
    let source = "local Common = require(\"../common\")\nlocal Child = require(\"@Local/child\")\nreturn Common.hp + Child.hp\n";
    let main = "local Runner = require(\"./game/runner\")\nreturn Runner\n";
    project.write("src/main.tua", main);
    project.write("src/game/.luaurc", r#"{"aliases":{"Local":"."}}"#);
    project.write("src/game/runner.tua", source);
    project.write("src/game/child.luau", "return {hp = 7}\n");
    let main_uri = project.uri_for("src/main.tua");
    let runner_uri = project.uri_for("src/game/runner.tua");
    let output = run_messages(vec![
        initialize_with_root(1, project.uri()),
        will_rename_files_request(
            2,
            [(
                project.uri_for("src/game"),
                project.uri_for("src/moved/deep"),
            )],
        ),
    ]);
    let reply = response_with_id(&output, 2);
    let changes = &reply["result"]["changes"];
    assert_eq!(
        edit_texts(main, &changes[main_uri.as_str()]),
        vec![("./game/runner".into(), "./moved/deep/runner".into())],
        "{reply}"
    );
    // The relative require from the moved importer changes base, but
    // the inherited config moves with it and preserves @Local/child.
    assert_eq!(
        edit_texts(source, &changes[runner_uri.as_str()]),
        vec![("../common".into(), "../../common".into())],
        "{reply}"
    );
    assert!(changes[project.uri_for("src/moved/deep/runner.tua")].is_null());
}

#[test]
fn adopted_luau_file_rename_fails_closed_for_opaque_runtime_and_mixed_root_moves() {
    let project = TempProject::new("adopted-qualified-rename-opaque");
    let legacy = TempProject::new("adopted-rename-legacy-root");
    project.write("tua.toml", CONFIG);
    project.write(
        "src/main.tua",
        "local Player = require(\"./player\")\nreturn Player\n",
    );
    project.write("src/player.tua", "return {hp = 7}\n");
    project.write("src/opaque.lua", "goto done\n::done::\nreturn {}\n");
    project.write("src/opaque.d.luau", "return {}\n");
    legacy.write("tua.toml", "source = \"src\"\n");
    let stock_main = "local Player = require(\"player\")\nreturn Player\n";
    legacy.write("src/main.lua", stock_main);
    legacy.write("src/player.lua", "return {}\n");
    legacy.write("src/unmarked.tua", "return {}\n");
    let stock_uri = legacy.uri_for("src/main.lua");
    let output = run_messages(vec![
        initialize_with_workspace_folders(1, [project.uri(), legacy.uri()]),
        will_rename_files_request(
            2,
            [(
                project.uri_for("src/player.tua"),
                project.uri_for("src/actor.tua"),
            )],
        ),
        will_rename_files_request(
            3,
            [(
                legacy.uri_for("src/player.lua"),
                legacy.uri_for("src/actor.lua"),
            )],
        ),
        will_rename_files_request(
            4,
            [(
                legacy.uri_for("src/unmarked.tua"),
                project.uri_for("src/elsewhere.tua"),
            )],
        ),
        will_rename_files_request(
            5,
            [(
                legacy.uri_for("src/unmarked.tua"),
                legacy.uri_for("src/renamed.tua"),
            )],
        ),
    ]);
    let rejected = response_with_id(&output, 2);
    assert_eq!(rejected["error"]["code"], -32602, "{rejected}");
    assert!(
        rejected["error"]["message"]
            .as_str()
            .unwrap()
            .contains("opaque.lua"),
        "{rejected}"
    );
    let reply = response_with_id(&output, 3);
    assert_eq!(
        edit_texts(stock_main, &reply["result"]["changes"][stock_uri.as_str()]),
        vec![("player".into(), "actor".into())],
        "{reply}"
    );
    assert_eq!(response_with_id(&output, 4)["error"]["code"], -32602);
    assert_eq!(response_with_id(&output, 5)["result"], Value::Null);
}
