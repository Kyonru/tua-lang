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
fn stock_file_move_previews_qualify_luajit_asset_and_module_literals() {
    let project = TempProject::new("stock-file-move-preview");
    let source = r#"local flags = 1ULL
local actor = require('actor')
local portrait = --[[🕹]] love.graphics.newImage([=[assets/portrait.png]=])
do
    local function require(name)
        return name
    end
    require('actor')
end
local function inspect(love)
    return love.graphics.newImage('assets/portrait.png')
end
return {}
"#;
    project.write("tua.toml", "source = 'src'\ntarget = 'love11-luajit'\n");
    project.write("src/main.lua", source);
    project.write("src/actor.lua", "return { hp = 10 }\n");
    project.write("src/assets/portrait.png", "");
    let uri = project.uri_for("src/main.lua");
    let module_move = (
        project.uri_for("src/actor.lua"),
        project.uri_for("src/renamed.lua"),
    );
    let asset_move = (
        project.uri_for("src/assets/portrait.png"),
        project.uri_for("src/assets/player.png"),
    );
    let output = run_messages(vec![
        initialize_with_root(1, project.uri()),
        will_rename_files_request(2, [module_move.clone()]),
        will_rename_files_request(3, [asset_move.clone()]),
        will_rename_files_request(4, [module_move, asset_move]),
    ]);
    let module = response_with_id(&output, 2);
    let asset = response_with_id(&output, 3);
    let reply = response_with_id(&output, 4);
    let changes = &reply["result"]["changes"][uri.as_str()];
    let edits = changes
        .as_array()
        .unwrap_or_else(|| panic!("module {module}\nasset {asset}\ncombined {reply}"));
    assert_eq!(edits.len(), 2, "{reply}");
    assert_eq!(
        edit_texts(source, &json!([edits[0]])),
        vec![("actor".into(), "renamed".into())],
    );
    assert_eq!(
        edits[1],
        json!({
            "range": {
                "start": lsp_position_after(source, "love.graphics.newImage("),
                "end": lsp_position_after(source, "[=[assets/portrait.png]=]")
            },
            "newText": "[=[assets/player.png]=]"
        }),
    );
    assert_eq!(asset["result"]["changes"][uri.as_str()], json!([edits[1]]),);
    assert_eq!(
        fs::read_to_string(project.path.join("src/main.lua")).unwrap(),
        source
    );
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
fn luau_file_rename_checks_default_roots_and_fails_closed_on_opaque_or_cross_root_moves() {
    let project = TempProject::new("adopted-qualified-rename-opaque");
    let default_project = TempProject::new("rename-default-luau");
    project.write("tua.toml", CONFIG);
    project.write(
        "src/main.tua",
        "local Player = require(\"./player\")\nreturn Player\n",
    );
    project.write("src/player.tua", "return {hp = 7}\n");
    project.write("src/opaque.lua", "local broken =\n");
    project.write("src/opaque.d.luau", "return {}\n");
    default_project.write("tua.toml", "source = \"src\"\n");
    let stock_main = "local Player = require(\"player\")\nreturn Player\n";
    default_project.write("src/main.lua", stock_main);
    default_project.write("src/player.lua", "return {}\n");
    default_project.write("src/actor.tua", "return {}\n");
    let typed_main = "local Actor = require(\"./actor\")\nreturn Actor\n";
    default_project.write("src/dependent.luau", typed_main);
    let stock_uri = default_project.uri_for("src/main.lua");
    let typed_uri = default_project.uri_for("src/dependent.luau");
    let output = run_messages(vec![
        initialize_with_workspace_folders(1, [project.uri(), default_project.uri()]),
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
                default_project.uri_for("src/player.lua"),
                default_project.uri_for("src/renamed_player.lua"),
            )],
        ),
        will_rename_files_request(
            4,
            [(
                default_project.uri_for("src/actor.tua"),
                project.uri_for("src/elsewhere.tua"),
            )],
        ),
        will_rename_files_request(
            5,
            [(
                default_project.uri_for("src/actor.tua"),
                default_project.uri_for("src/renamed.tua"),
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
        vec![("player".into(), "renamed_player".into())],
        "{reply}"
    );
    assert_eq!(response_with_id(&output, 4)["error"]["code"], -32602);
    let reply = response_with_id(&output, 5);
    assert_eq!(
        edit_texts(typed_main, &reply["result"]["changes"][typed_uri.as_str()]),
        vec![("./actor".into(), "./renamed".into())],
        "{reply}"
    );
}
