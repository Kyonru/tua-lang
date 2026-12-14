use super::*;

#[test]
#[cfg(feature = "luau-migration-spike")]
fn stock_runtime_modules_in_output_root_use_authored_snapshots() {
    use tua_core::project_model::output_ownership::{fingerprint, MANIFEST};

    let temp = TempProject::new("stock-runtime-output-module");
    let source = "local runtime = require('runtime')\nreturn runtime.health\n";
    let provider = "return { health = 10 }\n";
    temp.write("tua.toml", "source = 'src'\nout = 'build'\n");
    temp.write("src/main.lua", source);
    temp.write("build/runtime.lua", provider);
    temp.write("build/generated.lua", "return { generated = true }\n");
    let generated = fingerprint(&temp.path.join("build/generated.lua")).unwrap();
    temp.write(
        &format!("build/{MANIFEST}"),
        &json!({"generated.lua": generated}).to_string(),
    );
    let uri = temp.uri_for("src/main.lua");
    let provider_uri = temp.uri_for("build/runtime.lua");
    let generated_uri = temp.uri_for("build/generated.lua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    server.send(completion_request(2, &uri, source, "runtime."));
    assert_eq!(
        completion_with_label(server.output(), 2, "health")["detail"],
        "number"
    );
    server.send(definition_request(3, &uri, source, "runtime.health", 8));
    assert_definition_text(server.output(), 3, &provider_uri, provider, "health");

    let edited = "return { health = 'full' }\n";
    server.send(did_open(&provider_uri, edited));
    server.send(completion_request(4, &uri, source, "runtime."));
    assert_eq!(
        completion_with_label(server.output(), 4, "health")["detail"],
        "string"
    );
    server.send(did_close(&provider_uri));
    server.send(completion_request(5, &uri, source, "runtime."));
    assert_eq!(
        completion_with_label(server.output(), 5, "health")["detail"],
        "number"
    );

    let missing = "return require('gen')\n";
    server.send(did_change(&uri, missing, 2));
    server.send(completion_request(6, &uri, missing, "gen"));
    assert_completion_labels(server.output(), 6, []);

    temp.write("build/generated.lua", "return { authored = true }\n");
    server.send(watched_files_changed([(&generated_uri, 2)]));
    server.send(completion_request(7, &uri, missing, "gen"));
    assert_completion_labels(server.output(), 7, ["generated"]);
}

#[test]
fn initialized_registers_watched_files_when_client_supports_dynamic_registration() {
    let output = run_messages(vec![
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "capabilities": {
                    "workspace": {
                        "didChangeWatchedFiles": {
                            "dynamicRegistration": true
                        }
                    }
                }
            }
        }),
        json!({
            "jsonrpc": "2.0",
            "method": "initialized",
            "params": {}
        }),
    ]);
    let registration = output
        .iter()
        .find(|message| message["method"] == "client/registerCapability")
        .expect("server should dynamically register watched files");

    assert_eq!(
        registration["params"]["registrations"][0]["method"],
        "workspace/didChangeWatchedFiles"
    );
    assert_eq!(
        registration["params"]["registrations"][0]["registerOptions"]["watchers"][0]["globPattern"],
        "**/*.tua"
    );
    let watchers = registration["params"]["registrations"][0]["registerOptions"]["watchers"]
        .as_array()
        .expect("watchers should be an array");
    assert!(watchers
        .iter()
        .any(|watcher| watcher["globPattern"] == "**/*.tdialogue"));
    assert!(
        watchers
            .iter()
            .any(|watcher| watcher["globPattern"] == "**/*.png"),
        "asset files should be watched: {watchers:?}"
    );
}
#[test]
fn workspace_symbol_returns_project_modules_aliases_and_functions() {
    let temp = TempProject::new("workspace-symbols");

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write(
        "src/player.tua",
        r#"export type Player = { hp: number }

local function makePlayer(): Player
  return { hp = 10 }
end

return { new = makePlayer }
"#,
    );
    temp.write(
        "src/systems/combat.tua",
        r#"local players = require("player")
type CombatEvent = { amount: number }

local function damage(player: players.Player, amount: number): players.Player
  return player
end
"#,
    );

    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        workspace_symbol_request(2, "plr"),
        workspace_symbol_request(3, "syscmb"),
    ]);
    let player_symbols = response_with_id(&output, 2)["result"]
        .as_array()
        .expect("workspace symbols should be an array");
    let combat_symbols = response_with_id(&output, 3)["result"]
        .as_array()
        .expect("workspace symbols should be an array");

    for (symbols, module, path, alias, function) in [
        (
            player_symbols,
            "player",
            "src/player.tua",
            "Player",
            "makePlayer",
        ),
        (
            combat_symbols,
            "systems.combat",
            "src/systems/combat.tua",
            "CombatEvent",
            "damage",
        ),
    ] {
        assert_eq!(symbols[0]["name"], module);
        assert_eq!(symbols[0]["kind"], 2);
        for (name, kind) in [(alias, 23), (function, 12)] {
            let symbol = symbols
                .iter()
                .find(|symbol| symbol["name"] == name)
                .unwrap_or_else(|| panic!("missing {name} in {symbols:?}"));
            assert_eq!(symbol["kind"], kind);
            assert_eq!(symbol["containerName"], module);
            assert_eq!(symbol["location"]["uri"], temp.uri_for(path));
        }
    }
}

#[cfg(feature = "luau-migration-spike")]
fn workspace_completion_fields(output: &[Value], id: u64) -> Vec<&Value> {
    let result = &response_with_id(output, id)["result"];
    let mut fields = result
        .as_array()
        .or_else(|| result["items"].as_array())
        .expect("completion result should contain items")
        .iter()
        .filter(|item| item["kind"] == 5)
        .collect::<Vec<_>>();
    fields.sort_unstable_by_key(|field| field["label"].as_str().unwrap());
    fields
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn configured_type_library_drives_expected_table_completion() {
    let temp = TempProject::new("type-library-completion");
    let main = r#"local feel = require("lib.feel")

feel.define("button.press", {
  { dummy },
})
"#;

    temp.write(
        "tua.toml",
        r#"language = "luau"
source = "src"

[[type_libraries]]
path = "lib/feel/types"
declaration_prefix = "feel"
runtime_prefix = "lib.feel"
"#,
    );
    temp.write("src/main.tua", main);
    temp.write(
        "lib/feel/types/feel.lua",
        r#"---@meta feel
---@class AnimateStep
---@field kind "animate"
---@field duration number
---@class EmitStep
---@field kind "emit"
---@field event string
---@alias Step AnimateStep|EmitStep
---@param name string
---@param steps Step[]
local function define(name, steps) end
return { define = define }
"#,
    );
    temp.write(
        "src/lib/feel.lua",
        "local function define(name, steps)\n  return steps\nend\nreturn { define = define }\n",
    );

    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, temp.uri(), false));
    server.send(did_open(&uri, main));
    server.send(completion_request(2, &uri, main, "  { "));
    let fields = workspace_completion_fields(server.output(), 2);
    let choices = fields
        .iter()
        .map(|field| {
            (
                field["label"].as_str().unwrap(),
                field["detail"].as_str().unwrap(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        choices,
        [
            ("duration", "number"),
            ("event", "string"),
            ("kind", "\"animate\" | \"emit\"")
        ]
    );

    let selected = main.replace("{ dummy }", "{ kind = \"animate\", dur }");
    server.send(did_change(&uri, &selected, 2));
    server.send(completion_request(
        3,
        &uri,
        &selected,
        "kind = \"animate\", dur",
    ));
    let fields = workspace_completion_fields(server.output(), 3);
    assert_eq!(fields.len(), 1, "{fields:?}");
    assert_eq!(fields[0]["label"], "duration");
    assert_eq!(
        range_text(&selected, &fields[0]["textEdit"]["range"]),
        "dur"
    );
    assert_eq!(fields[0]["textEdit"]["newText"], "duration");

    let completed = selected.replace("dur }", "duration = 0.1 }");
    server.send(did_change(&uri, &completed, 3));
    server.send(text_document_diagnostic_request(4, &uri));
    assert!(document_diagnostic_items(server.output(), 4).is_empty());
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn recursive_type_library_aliases_are_safe_across_editor_queries() {
    let temp = TempProject::new("recursive-type-library");
    let main = r#"local feel = require("lib.feel")

local sequence = feel.define("button.press", {
  { dummy },
})
"#;

    temp.write(
        "tua.toml",
        r#"language = "luau"
source = "src"

[[type_libraries]]
path = "lib/feel/types"
declaration_prefix = "feel"
runtime_prefix = "lib.feel"
"#,
    );
    temp.write(
        "src/lib/feel.lua",
        "local function define(name, steps)\n  return steps\nend\nreturn { define = define }\n",
    );
    temp.write("src/main.tua", main);
    temp.write(
        "lib/feel/types/feel.lua",
        r#"---@meta feel
---@class FeelAnimateStep
---@field kind "animate"
---@field duration number
---@class FeelParallelStep
---@field kind "parallel"
---@field steps FeelSequenceInput[]
---@alias FeelStep FeelAnimateStep|FeelParallelStep
---@alias FeelSequenceInput FeelStep|FeelStep[]
---@param name string
---@param steps FeelSequenceInput
---@return FeelStep[]
local function define(name, steps) end
return { define = define }
"#,
    );

    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, temp.uri(), false));
    server.send(did_open(&uri, main));
    server.send(completion_request(2, &uri, main, "  { "));
    server.send(inlay_hint_request(3, &uri, 0, 0, 20, 0));
    server.send(hover_request(4, &uri, main, "sequence ="));

    let fields = workspace_completion_fields(server.output(), 2);
    let labels = fields
        .iter()
        .map(|field| field["label"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(labels, ["duration", "kind", "steps"]);
    assert_eq!(fields[0]["detail"], "number");
    assert!(fields[2]["detail"]
        .as_str()
        .is_some_and(|text| text.contains("FeelAnimateStep")));
    assert!(response_with_id(server.output(), 3)["result"].is_array());
    assert!(response_with_id(server.output(), 4)["result"].is_object());

    let completed = main.replace(
        "dummy",
        "kind = \"parallel\", steps = { { kind = \"animate\", duration = 0.25 } }",
    );
    server.send(did_change(&uri, &completed, 2));
    server.send(text_document_diagnostic_request(5, &uri));
    assert!(document_diagnostic_items(server.output(), 5).is_empty());

    let invalid = completed.replace("0.25", "\"slow\"");
    server.send(did_change(&uri, &invalid, 3));
    server.send(text_document_diagnostic_request(6, &uri));
    let diagnostics = document_diagnostic_items(server.output(), 6);
    assert_eq!(diagnostic_codes(&diagnostics), ["TL1100"]);
    assert!(diagnostics[0]["message"]
        .as_str()
        .is_some_and(|message| message.contains("'string'") && message.contains("'number'")));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn recursive_generic_alias_keeps_editor_types_finite_and_usable() {
    let temp = TempProject::new("recursive-generic-alias");
    let main = r#"local Contracts = require("./aliases")

local function child(node: Contracts.Node<number>)
  return node.next
end

local function value(node: Contracts.Node<number>)
  return node.next.value
end

return { child = child, value = value }
"#;
    let aliases = "export type Node<T> = { value: T, next: Node<T> }\nreturn {}\n";
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", main);
    temp.write("src/aliases.luau", aliases);

    let main_uri = temp.uri_for("src/main.tua");
    let aliases_uri = temp.uri_for("src/aliases.luau");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, temp.uri(), false));
    server.send(did_open(&main_uri, main));
    server.send(did_open(&aliases_uri, aliases));
    server.send(completion_request(2, &main_uri, main, "node.next."));
    server.send(hover_request(3, &main_uri, main, "next"));
    server.send(hover_request(4, &main_uri, main, "value\n"));
    server.send(text_document_diagnostic_request(5, &main_uri));

    let mut labels = completion_labels(server.output(), 2);
    labels.sort_unstable();
    assert_eq!(labels, ["next", "value"]);
    assert_hover_contains(server.output(), 3, "Node<number>");
    assert_hover_contains(server.output(), 4, "value: number");
    assert!(document_diagnostic_items(server.output(), 5).is_empty());
    assert!(
        hover_contents(server.output(), 3).len() < 200,
        "hover should keep a recursive alias symbolic"
    );

    let growing = aliases.replace("next: Node<T>", "next: Node<{ T }>");
    server.send(did_change(&aliases_uri, &growing, 2));
    server.send(text_document_diagnostic_request(6, &aliases_uri));
    let diagnostics = document_diagnostic_items(server.output(), 6);
    assert_eq!(diagnostic_codes(&diagnostics), ["TL1100"]);
    assert!(diagnostics[0]["message"]
        .as_str()
        .is_some_and(|message| message.contains("different parameters")));

    server.send(did_change(&aliases_uri, aliases, 3));
    server.send(text_document_diagnostic_request(7, &aliases_uri));
    server.send(hover_request(8, &main_uri, main, "value\n"));
    assert!(document_diagnostic_items(server.output(), 7).is_empty());
    assert_hover_contains(server.output(), 8, "value: number");
}

#[test]
fn workspace_symbol_searches_all_workspace_folders() {
    let game = TempProject::new("workspace-folder-game");
    let tools = TempProject::new("workspace-folder-tools");

    game.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    game.write(
        "src/player.tua",
        r#"type Player = { hp: number }

local function makePlayer(): Player
  return { hp = 10 }
end
"#,
    );
    tools.write("tua.toml", "source = \"src\"\n");
    tools.write(
        "src/enemy.lua",
        r#"local flags = 1ULL

---@class Enemy
---@field hp number
local Enemy = { hp = 5 }

return Enemy
"#,
    );

    let output = run_messages(vec![
        initialize_with_workspace_folders(1, [game.uri(), tools.uri()]),
        workspace_symbol_request(2, "Player"),
        workspace_symbol_request(3, "Enemy"),
    ]);
    let player_symbols = response_with_id(&output, 2)["result"]
        .as_array()
        .expect("player symbols should be an array");
    let enemy_symbols = response_with_id(&output, 3)["result"]
        .as_array()
        .expect("enemy symbols should be an array");

    assert!(workspace_symbol_names(player_symbols).contains(&"Player"));
    assert!(workspace_symbol_names(enemy_symbols).contains(&"Enemy"));
    assert_eq!(
        enemy_symbols[0]["location"]["uri"],
        tools.uri_for("src/enemy.lua")
    );
}
#[test]
fn workspace_folder_changes_update_workspace_symbol_roots() {
    let game = TempProject::new("workspace-folder-change-game");
    let tools = TempProject::new("workspace-folder-change-tools");

    game.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    game.write("src/player.tua", "type Player = { hp: number }\n");
    tools.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    tools.write("src/enemy.tua", "type Enemy = { hp: number }\n");

    let mut server = TestServer::new();
    for message in [
        initialize_with_workspace_folders(1, [game.uri()]),
        workspace_symbol_request(2, "Enemy"),
        workspace_folders_changed([tools.uri()], []),
        workspace_symbol_request(3, "Enemy"),
        workspace_folders_changed([], [tools.uri()]),
        workspace_symbol_request(4, "Enemy"),
    ] {
        server.send(message);
    }
    let output = server.output();

    assert_eq!(response_with_id(output, 2)["result"], json!([]));
    assert!(workspace_symbol_names(
        response_with_id(output, 3)["result"]
            .as_array()
            .expect("added folder symbols should be an array")
    )
    .contains(&"Enemy"));
    assert_eq!(response_with_id(output, 4)["result"], json!([]));
}

#[cfg(feature = "luau-migration-spike")]
const UPDATABLE_ACTOR: &str = r#"local Contracts = require("./contracts")
local implementation: Contracts.Updatable = {
    update = function(dt: string)
        return #dt
    end,
}
return implementation
"#;

#[cfg(feature = "luau-migration-spike")]
fn write_updatable_project(project: &TempProject, parameter: &str) {
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    write_updatable_contract(project, parameter);
    project.write("src/actor.tua", UPDATABLE_ACTOR);
}

#[cfg(feature = "luau-migration-spike")]
fn write_updatable_contract(project: &TempProject, parameter: &str) {
    project.write(
        "src/contracts.luau",
        &format!("export type Updatable = {{ update: ({parameter}) -> number }}\nreturn {{}}\n"),
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn removing_a_workspace_root_republishes_diagnostics_for_open_documents() {
    let removed = TempProject::new("workspace-folder-diagnostics-removed");
    let remaining = TempProject::new("workspace-folder-diagnostics-remaining");
    write_updatable_project(&removed, "number");
    write_updatable_project(&remaining, "string");

    let uri = removed.uri_for("src/actor.tua");
    let remaining_uri = remaining.uri_for("src/actor.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_workspace_folders(
        1,
        [removed.uri(), remaining.uri()],
    ));
    server.send(did_open(&uri, UPDATABLE_ACTOR));
    server.send(did_open(&remaining_uri, UPDATABLE_ACTOR));
    assert_eq!(
        diagnostic_codes(&last_published_diagnostics(server.output(), &uri)),
        ["TL1100"]
    );
    assert!(last_published_diagnostics(server.output(), &remaining_uri).is_empty());

    write_updatable_contract(&removed, "string");
    server.send(workspace_folders_changed([], [removed.uri()]));
    assert!(last_published_diagnostics(server.output(), &uri).is_empty());
    assert!(last_published_diagnostics(server.output(), &remaining_uri).is_empty());

    write_updatable_contract(&removed, "number");
    server.send(workspace_folders_changed([removed.uri()], []));
    assert_eq!(
        diagnostic_codes(&last_published_diagnostics(server.output(), &uri)),
        ["TL1100"]
    );
    assert!(last_published_diagnostics(server.output(), &remaining_uri).is_empty());
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn pull_diagnostics_refresh_after_workspace_folder_change() {
    let temp = TempProject::new("pull-workspace-folder-refresh");
    write_updatable_project(&temp, "number");
    let uri = temp.uri_for("src/actor.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_pull_diagnostics(1, temp.uri(), true));
    server.send(did_open(&uri, UPDATABLE_ACTOR));
    server.send(text_document_diagnostic_request(2, &uri));
    assert_eq!(
        diagnostic_codes(&document_diagnostic_items(server.output(), 2)),
        ["TL1100"]
    );

    let refreshes = diagnostic_refresh_requests(server.output()).len();
    write_updatable_contract(&temp, "string");
    server.send(workspace_folders_changed([], [temp.uri()]));
    assert_eq!(
        diagnostic_refresh_requests(server.output()).len(),
        refreshes + 1
    );
    assert!(server
        .output()
        .iter()
        .all(|message| message["method"] != "textDocument/publishDiagnostics"));
    server.send(text_document_diagnostic_request(3, &uri));
    assert!(document_diagnostic_items(server.output(), 3).is_empty());

    write_updatable_contract(&temp, "number");
    server.send(workspace_folders_changed([temp.uri()], []));
    server.send(text_document_diagnostic_request(4, &uri));
    assert_eq!(
        diagnostic_codes(&document_diagnostic_items(server.output(), 4)),
        ["TL1100"]
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn same_named_contract_types_and_implementations_stay_project_local() {
    let first = TempProject::new("contract-project-local-first");
    let second = TempProject::new("contract-project-local-second");
    write_updatable_project(&first, "number");
    write_updatable_project(&second, "string");

    let first_uri = first.uri_for("src/actor.tua");
    let second_uri = second.uri_for("src/actor.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_workspace_folders(
        1,
        [first.uri(), second.uri()],
    ));
    server.send(did_open(&first_uri, UPDATABLE_ACTOR));
    server.send(did_open(&second_uri, UPDATABLE_ACTOR));
    let diagnostics = last_published_diagnostics(server.output(), &first_uri);
    assert_eq!(diagnostic_codes(&diagnostics), ["TL1100"]);
    let mismatch = diagnostics[0]["message"].as_str().unwrap();
    assert!(
        mismatch.contains("(string) -> number") && mismatch.contains("(number) -> number"),
        "{mismatch}"
    );
    assert!(last_published_diagnostics(server.output(), &second_uri).is_empty());

    for (id, uri, root) in [(2, &first_uri, first), (3, &second_uri, second)] {
        server.send(definition_request(
            id,
            uri,
            UPDATABLE_ACTOR,
            "Contracts.Updatable",
            "Contracts.".len() + 1,
        ));
        let definition = &response_with_id(server.output(), id)["result"];
        assert_eq!(definition["uri"], root.uri_for("src/contracts.luau"));
        assert_eq!(
            definition["range"]["start"],
            json!({"line":0,"character":12})
        );
        assert_eq!(definition["range"]["end"], json!({"line":0,"character":21}));
    }
}

#[test]
fn workspace_symbol_empty_or_unavailable_workspace_returns_empty_array() {
    let temp = TempProject::new("empty-workspace-symbols");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        workspace_symbol_request(2, "missing"),
    ]);
    let response = response_with_id(&output, 2);

    assert_eq!(response["result"], json!([]));
}
#[cfg(feature = "luau-migration-spike")]
const WORKSPACE_ASSET_SOURCE: &str = "local player = image \"assets/player.png\"\nreturn player\n";

#[cfg(feature = "luau-migration-spike")]
fn write_workspace_player(project: &TempProject, relative: &str) {
    let path = project.path.join(relative);
    fs::create_dir_all(path.parent().unwrap()).expect("asset directory should be created");
    fs::write(
        path,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/features/src/assets/player.png"
        )),
    )
    .expect("valid PNG should be written");
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_open_accepts_love_assets_from_configured_output_root() {
    let temp = TempProject::new("configured-output-asset");
    let source = WORKSPACE_ASSET_SOURCE;
    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\nout = 'game'\n",
    );
    temp.write("src/assets.tua", source);
    write_workspace_player(&temp, "game/assets/player.png");

    let uri = temp.uri_for("src/assets.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    let diagnostics = last_published_diagnostics(server.output(), &uri);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn watched_asset_changes_refresh_asset_index_and_republish_open_diagnostics() {
    let temp = TempProject::new("watched-asset-index");
    let source = WORKSPACE_ASSET_SOURCE;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", source);

    let uri = temp.uri_for("src/main.tua");
    let asset_uri = temp.uri_for("assets/player.png");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    assert_eq!(
        last_published_diagnostics(server.output(), &uri)[0]["code"],
        "TL2004"
    );

    write_workspace_player(&temp, "assets/player.png");
    server.send(watched_files_changed([(&asset_uri, 1)]));
    server.send(completion_request(2, &uri, source, "assets/p"));
    let diagnostics = last_published_diagnostics(server.output(), &uri);

    assert!(
        diagnostics.is_empty(),
        "asset refresh should clear missing-asset diagnostics: {diagnostics:#?}"
    );
    assert_completion_labels(server.output(), 2, ["assets/player.png"]);
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_change_uses_warmed_asset_index_until_watched_asset_refresh() {
    let temp = TempProject::new("asset-index-no-request-scan");
    let source = WORKSPACE_ASSET_SOURCE;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.luau", source);
    write_workspace_player(&temp, "assets/player.png");

    let uri = temp.uri_for("src/main.luau");
    let asset_uri = temp.uri_for("assets/player.png");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    assert!(
        last_published_diagnostics(server.output(), &uri).is_empty(),
        "indexed asset should be valid on open"
    );

    temp.remove("assets/player.png");
    let edited = format!("{source}-- touched\n");

    server.send(did_change(&uri, &edited, 2));
    assert!(
        last_published_diagnostics(server.output(), &uri).is_empty(),
        "ordinary edits should reuse the warmed asset index instead of rescanning disk"
    );

    server.send(completion_request(2, &uri, &edited, "assets/p"));
    assert_completion_labels(server.output(), 2, ["assets/player.png"]);

    server.send(watched_files_changed([(&asset_uri, 3)]));
    let diagnostics = last_published_diagnostics(server.output(), &uri);
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic["code"] == "TL2004"),
        "watched asset deletion should refresh the asset index: {diagnostics:#?}"
    );

    server.send(completion_request(3, &uri, &edited, "assets/p"));
    assert_completion_labels(server.output(), 3, []);
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_open_resolves_imports_from_nested_project_config() {
    let temp = TempProject::new("nested-import-config");
    let source = "local functions = require(\"./functions\")\nreturn functions.hp\n";
    temp.write(
        "examples/features/tua.toml",
        "language = 'luau'\nsource = 'src'\n",
    );
    temp.write("examples/features/src/imports.tua", source);
    temp.write(
        "examples/features/src/functions.luau",
        "return { hp = 10 }\n",
    );

    let uri = temp.uri_for("examples/features/src/imports.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    server.send(hover_request(2, &uri, source, "hp"));
    assert!(last_published_diagnostics(server.output(), &uri).is_empty());
    assert_hover_contains(server.output(), 2, "hp: number");
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_open_resolves_imports_from_nearest_config_without_workspace_root() {
    let temp = TempProject::new("open-file-import-config");
    let source = "local functions = require(\"./functions\")\nreturn functions.enabled\n";
    temp.write(
        "examples/features/tua.toml",
        "language = 'luau'\nsource = 'src'\n",
    );
    temp.write("examples/features/src/imports.tua", source);
    temp.write(
        "examples/features/src/functions.lua",
        "return { enabled = true }\n",
    );

    let uri = temp.uri_for("examples/features/src/imports.tua");
    let mut server = TestServer::new();

    server.send(did_open(&uri, source));
    server.send(hover_request(2, &uri, source, "enabled"));
    assert!(last_published_diagnostics(server.output(), &uri).is_empty());
    assert_hover_contains(server.output(), 2, "enabled: boolean");
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn watched_child_import_create_clears_missing_import_diagnostic() {
    let temp = TempProject::new("watched-child-import-create");
    let main = "local functions = require(\"./functions\")\nreturn functions.label\n";

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/menu/imports.tua", main);

    let imports_uri = temp.uri_for("src/menu/imports.tua");
    let functions_uri = temp.uri_for("src/menu/functions.luau");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&imports_uri, main));

    let initial = last_published_diagnostics(server.output(), &imports_uri);
    assert_eq!(diagnostic_codes(&initial), ["TL4002"]);

    temp.write("src/menu/functions.luau", "return { label = 'Play' }\n");
    server.send(watched_files_changed([(&functions_uri, 1)]));
    server.send(hover_request(2, &imports_uri, main, "label"));
    assert!(last_published_diagnostics(server.output(), &imports_uri).is_empty());
    assert_hover_contains(server.output(), 2, "label: string");
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn pull_diagnostics_refresh_after_configuration_change() {
    let temp = TempProject::new("pull-configuration-refresh");
    let source = "local unused = 1\n";

    temp.write(
        "tua.toml",
        r#"language = "luau"
source = "src"

[diagnostics]
rules = false
unused_locals = false
"#,
    );

    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_pull_diagnostics(1, temp.uri(), true));
    server.send(did_open(&uri, source));
    server.send(text_document_diagnostic_request(2, &uri));

    assert!(document_diagnostic_items(server.output(), 2).is_empty());

    server.send(did_change_configuration(json!({
        "diagnostics": {
            "unusedLocals": true
        }
    })));

    assert_eq!(diagnostic_refresh_requests(server.output()).len(), 1);

    server.send(text_document_diagnostic_request(3, &uri));

    assert_eq!(
        diagnostic_codes(&document_diagnostic_items(server.output(), 3)),
        vec!["TL4005"]
    );
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn pull_diagnostics_refresh_after_watched_dependency_change() {
    let temp = TempProject::new("pull-watched-dependency-refresh");
    let main = r#"local Player = require("player")

local made = Player.makePlayer("Ada")
return made
"#;
    let player = r#"local function makePlayer(name: string)
  return { name = name }
end

return {
  makePlayer = makePlayer,
}
"#;

    temp.write(
        "tua.toml",
        r#"language = "luau"
source = "src"

[diagnostics]
missing_requires = true
"#,
    );
    temp.write("src/main.tua", main);

    let main_uri = temp.uri_for("src/main.tua");
    let player_uri = temp.uri_for("src/player.luau");
    let mut server = TestServer::new();

    server.send(initialize_with_pull_diagnostics(1, temp.uri(), true));
    server.send(did_open(&main_uri, main));
    server.send(text_document_diagnostic_request(2, &main_uri));

    assert_eq!(
        diagnostic_codes(&document_diagnostic_items(server.output(), 2)),
        vec!["TL4002"]
    );

    temp.write("src/player.luau", player);
    server.send(watched_files_changed([(&player_uri, 1)]));

    assert_eq!(diagnostic_refresh_requests(server.output()).len(), 1);

    server.send(text_document_diagnostic_request(3, &main_uri));

    assert!(document_diagnostic_items(server.output(), 3).is_empty());

    temp.write(
        "src/player.luau",
        &player.replace("name: string", "name: number"),
    );
    server.send(watched_files_changed([(&player_uri, 2)]));
    server.send(text_document_diagnostic_request(4, &main_uri));
    assert_eq!(
        diagnostic_codes(&document_diagnostic_items(server.output(), 4)),
        ["TL1100"]
    );
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn watched_file_changes_republish_open_document_diagnostics() {
    let temp = TempProject::new("watched-provider-open-consumer");
    let source = "local stats = require('./stats')\nlocal hp: number = stats.hp\nreturn hp\n";
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", "return 'disk version'\n");
    temp.write("src/stats.luau", "return { hp = 100 }\n");
    let uri = temp.uri_for("src/main.tua");
    let provider_uri = temp.uri_for("src/stats.luau");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    assert!(last_published_diagnostics(server.output(), &uri).is_empty());

    temp.write("src/stats.luau", "return { hp = 'full' }\n");
    server.send(watched_files_changed([(&provider_uri, 2)]));
    server.send(hover_request(2, &uri, source, "hp\n"));
    assert_eq!(
        diagnostic_codes(&last_published_diagnostics(server.output(), &uri)),
        ["TL1100"]
    );
    assert_hover_contains(server.output(), 2, "hp: string");

    temp.write("src/stats.luau", "return { hp = 50 }\n");
    server.send(watched_files_changed([(&provider_uri, 2)]));
    server.send(hover_request(3, &uri, source, "hp\n"));
    assert!(last_published_diagnostics(server.output(), &uri).is_empty());
    assert_hover_contains(server.output(), 3, "hp: number");
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn watched_file_changes_publish_closed_tua_file_diagnostics() {
    let temp = TempProject::new("watched-closed-file");
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    std::fs::create_dir(temp.path.join("src")).unwrap();
    let uri = temp.uri_for("src/new_module.tua");
    let mut server = LspServer::default();
    let (event_tx, event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    server.handle_message(initialize_with_root(1, temp.uri()));
    temp.write(
        "src/new_module.tua",
        "local hp: number = \"full\"\nreturn hp\n",
    );
    server.handle_message(watched_files_changed([(&uri, 1)]));
    assert!(scheduler
        .dispatch_due_slow_diagnostic(&mut server, Instant::now() + Duration::from_secs(1),));
    let ServerEvent::RequestFinished(result) = event_rx
        .recv_timeout(Duration::from_secs(10))
        .expect("closed document diagnostics should reach the coordinator")
    else {
        panic!("expected the native diagnostic job result");
    };
    let output = scheduler.finish(&mut server, *result);
    let publications = diagnostics_publications(&output, &uri);

    assert_eq!(publications.len(), 1);
    assert_eq!(
        publications[0]["params"]["diagnostics"][0]["code"],
        "TL1100"
    );

    temp.remove("src/new_module.tua");
    let output = server
        .handle_message(watched_files_changed([(&uri, 3)]))
        .unwrap_or_default();
    assert!(last_published_diagnostics(&output, &uri).is_empty());
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn watched_closed_file_rejects_results_for_an_older_disk_revision() {
    let temp = TempProject::new("watched-closed-file-replacement");
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    std::fs::create_dir(temp.path.join("src")).unwrap();
    let path = "src/stats.luau";
    let uri = temp.uri_for(path);
    let mut server = LspServer::default();
    server.handle_message(initialize_with_root(1, temp.uri()));
    temp.write(path, "local hp: number = \"full\"\nreturn hp\n");
    server.handle_message(watched_files_changed([(&uri, 1)]));
    let (queued, first) = server
        .take_next_due_slow_diagnostic(Instant::now() + Duration::from_secs(1))
        .expect("closed source should queue native diagnostics");
    assert_eq!(queued, uri);
    assert_eq!(first.generation, None);

    temp.write(path, "local hp: number = 10\nreturn hp\n");
    server.handle_message(watched_files_changed([(&uri, 2)]));
    assert!(server
        .finish_slow_diagnostics(
            &uri,
            first,
            vec![json!({"code":"TL1100","message":"obsolete disk diagnostic"})],
        )
        .is_none());
    let output = server.drain_all_pending_slow_diagnostics();
    assert_eq!(diagnostics_publications(&output, &uri).len(), 1);
    assert!(last_published_diagnostics(&output, &uri).is_empty());
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn watched_file_delete_preserves_open_document_and_diagnostics() {
    let temp = TempProject::new("watched-open-file-delete");
    let path = "src/stats.tua";
    let uri = temp.uri_for(path);
    let overlay = "local hp: number = \"full\"\nreturn hp\n";
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write(path, "return 100\n");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, overlay));
    let before = last_published_diagnostics(server.output(), &uri);
    assert_eq!(diagnostic_codes(&before), ["TL1100"]);

    temp.remove(path);
    server.send(watched_files_changed([(&uri, 3)]));
    server.send(text_document_diagnostic_request(2, &uri));
    server.send(hover_request(3, &uri, overlay, "hp"));

    let after = &response_with_id(server.output(), 2)["result"]["items"];
    assert_eq!(after.as_array().unwrap(), &before);
    assert_hover_contains(server.output(), 3, "hp: number");
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn watched_required_module_create_updates_intelligence_and_diagnostics() {
    let temp = TempProject::new("watched-module-create");
    let main = r#"local Player = require("player")

local made = Player.makePlayer("Ada")
local hp = Player.defaultHp
return { made = made, hp = hp }
"#;
    let player = r#"export type Player = { name: string, hp: number }

local function makePlayer(name: string): Player
  return { name = name, hp = 10 }
end

return {
  makePlayer = makePlayer,
  defaultHp = 10,
}
"#;

    temp.write(
        "tua.toml",
        r#"language = "luau"
source = "src"

[diagnostics]
missing_requires = true
"#,
    );
    temp.write("src/main.tua", main);

    let main_uri = temp.uri_for("src/main.tua");
    let player_uri = temp.uri_for("src/player.luau");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&main_uri, main));
    assert_eq!(
        diagnostic_codes(&last_published_diagnostics(server.output(), &main_uri)),
        ["TL4002"]
    );

    temp.write("src/player.luau", player);
    server.send(watched_files_changed([(&player_uri, 1)]));
    assert_eq!(
        last_published_diagnostics(server.output(), &main_uri).len(),
        0
    );

    server.send(completion_request(2, &main_uri, main, "Player."));
    server.send(hover_request(3, &main_uri, main, "makePlayer("));
    server.send(definition_request(
        4,
        &main_uri,
        main,
        "Player.makePlayer",
        "Player.".len(),
    ));

    let mut labels = completion_labels(server.output(), 2);
    labels.sort_unstable();
    assert_eq!(labels, ["defaultHp", "makePlayer"]);
    assert_hover_contains(server.output(), 3, "makePlayer: (string) -> Player");
    assert_definition_text(server.output(), 4, &player_uri, player, "makePlayer");
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn snapshot_backed_requests_work_after_edit_and_watched_file_change() {
    let temp = TempProject::new("snapshot-backed-requests");
    let main = r#"local Player = require("player")

local player = Player.makePlayer("Ada")

local function spawn(name: string)
  return Player.makePlayer(name)
end

local again = spawn("Bea")
local pending = Player.makePlayer

return {
  spawn = spawn,
}
"#;
    let edited = r#"local Player = require("player")

local player = Player.makePlayer("Ada")

local function spawn(name: string)
  return Player.makePlayer(name)
end

local again = spawn("Bea")
local edited = Player.makePlayer("Cal")
local pending = Player.makePlayer

return {
  spawn = spawn,
}
"#;
    let player = r#"type Player = { name: string, hp: number }

local function makePlayer(name: string): Player
  return { name = name, hp = 10 }
end

return {
  makePlayer = makePlayer,
}
"#;
    let changed_player = r#"type Player = { name: string, hp: number }

local function makePlayer(name: string): Player
  return { name = name, hp = 10 }
end

local function makeEnemy(name: string): Player
  return { name = name, hp = 3 }
end

return {
  makeEnemy = makeEnemy,
  makePlayer = makePlayer,
}
"#;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", main);
    temp.write("src/player.luau", player);

    let main_uri = temp.uri_for("src/main.tua");
    let player_uri = temp.uri_for("src/player.luau");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&main_uri, main));
    server.send(did_change(&main_uri, edited, 2));
    temp.write("src/player.luau", changed_player);
    server.send(watched_files_changed([(&player_uri, 2)]));

    server.send(hover_request(3, &main_uri, edited, "makePlayer(\"Cal\")"));
    server.send(completion_request(
        4,
        &main_uri,
        edited,
        "pending = Player.make",
    ));
    let completion = completion_with_label(server.output(), 4, "makeEnemy");
    server.send(completion_resolve_request(5, completion));
    server.send(signature_help_request(
        6,
        &main_uri,
        edited,
        "makePlayer(\"Cal",
    ));
    server.send(definition_request(
        7,
        &main_uri,
        edited,
        "Player.makePlayer",
        "Player.".len(),
    ));
    server.send(document_link_request(8, &main_uri));
    server.send(document_highlight_request(
        9,
        &main_uri,
        edited,
        "spawn(name",
        0,
    ));
    server.send(document_symbol_request(10, &main_uri));
    server.send(references_request(
        11,
        &main_uri,
        edited,
        "spawn(name",
        0,
        true,
    ));
    server.send(prepare_rename_request(
        12,
        &main_uri,
        edited,
        "spawn(name",
        0,
    ));
    server.send(rename_request(
        13,
        &main_uri,
        edited,
        "spawn(name",
        0,
        "spawnPlayer",
    ));
    server.send(inlay_hint_request(14, &main_uri, 0, 0, 20, 0));
    server.send(semantic_tokens_request(15, &main_uri));
    server.send(workspace_symbol_request(16, "makeEnemy"));

    for expected in ["makePlayer", "string", "Player"] {
        assert_hover_contains(server.output(), 3, expected);
    }
    let mut labels = completion_labels(server.output(), 4);
    labels.sort_unstable();
    assert_eq!(labels, ["makeEnemy", "makePlayer"]);
    assert_eq!(
        response_with_id(server.output(), 5)["result"]["label"],
        "makeEnemy"
    );
    assert!(response_with_id(server.output(), 6)["result"]["signatures"].is_array());
    assert_definition_text(
        server.output(),
        7,
        &player_uri,
        changed_player,
        "makePlayer",
    );
    assert!(!response_with_id(server.output(), 8)["result"]
        .as_array()
        .expect("document links should be an array")
        .is_empty());
    assert!(!response_with_id(server.output(), 9)["result"]
        .as_array()
        .expect("document highlights should be an array")
        .is_empty());
    assert!(workspace_symbol_names(
        response_with_id(server.output(), 10)["result"]
            .as_array()
            .expect("document symbols should be an array")
    )
    .contains(&"spawn"));
    assert!(!response_with_id(server.output(), 11)["result"]
        .as_array()
        .expect("references should be an array")
        .is_empty());
    assert_eq!(
        response_with_id(server.output(), 12)["result"]["placeholder"],
        "spawn"
    );
    assert!(!response_with_id(server.output(), 13)["result"]["changes"]
        .as_object()
        .expect("rename should return workspace changes")
        .is_empty());
    assert!(!response_with_id(server.output(), 14)["result"]
        .as_array()
        .expect("inlay hints should be an array")
        .is_empty());
    assert!(!response_with_id(server.output(), 15)["result"]["data"]
        .as_array()
        .expect("semantic tokens should have data")
        .is_empty());
    assert!(workspace_symbol_names(
        response_with_id(server.output(), 16)["result"]
            .as_array()
            .expect("workspace symbols should be an array")
    )
    .contains(&"makeEnemy"));
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn watched_required_module_delete_clears_exports_and_reports_missing_require() {
    let temp = TempProject::new("watched-module-delete");
    let main = r#"local Player = require("player")

local made = Player.makePlayer("Ada")
local function authoredDynamic(value: any)
  return value.authoredMember
end

return { made = made, authoredDynamic = authoredDynamic }
"#;
    let player = r#"local function makePlayer(name)
  return { name = name }
end

return {
  makePlayer = makePlayer,
}
"#;

    temp.write(
        "tua.toml",
        r#"language = "luau"
source = "src"

[diagnostics]
missing_requires = true
"#,
    );
    temp.write("src/main.tua", main);
    temp.write("src/player.luau", player);

    let main_uri = temp.uri_for("src/main.tua");
    let player_uri = temp.uri_for("src/player.luau");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&main_uri, main));
    assert_eq!(
        last_published_diagnostics(server.output(), &main_uri).len(),
        0
    );

    temp.remove("src/player.luau");
    server.send(watched_files_changed([(&player_uri, 3)]));
    let diagnostics = last_published_diagnostics(server.output(), &main_uri);
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0]["code"], "TL4002");

    server.send(completion_request(2, &main_uri, main, "Player."));
    server.send(hover_request(3, &main_uri, main, "makePlayer("));
    server.send(definition_request(
        4,
        &main_uri,
        main,
        "Player.makePlayer",
        "Player.".len(),
    ));
    server.send(hover_request(5, &main_uri, main, "authoredMember"));

    assert_completion_labels(server.output(), 2, []);
    assert!(response_with_id(server.output(), 3)["result"].is_null());
    assert!(response_with_id(server.output(), 4)["result"].is_null());
    assert_hover_contains(server.output(), 5, "authoredMember: any");
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn watched_config_change_republishes_open_diagnostics_with_new_settings() {
    let temp = TempProject::new("watched-config-change");
    let main = r#"local addon = require("runtime_plugin")
return addon
"#;
    let optional = "language = 'luau'\nsource = 'src'\n\n[diagnostics]\nmissing_requires = false\n";

    temp.write("tua.toml", optional);
    temp.write("src/main.tua", main);

    let config_uri = temp.uri_for("tua.toml");
    let main_uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&main_uri, main));
    let initial_diagnostics = last_published_diagnostics(server.output(), &main_uri);
    assert!(initial_diagnostics.is_empty(), "{initial_diagnostics:#?}");
    server.send(hover_request(2, &main_uri, main, "addon ="));
    assert_hover_contains(server.output(), 2, "addon: unknown");

    temp.write(
        "tua.toml",
        &optional.replace("missing_requires = false", "missing_requires = true"),
    );
    server.send(watched_files_changed([(&config_uri, 2)]));

    let diagnostics = last_published_diagnostics(server.output(), &main_uri);
    assert_eq!(diagnostic_codes(&diagnostics), ["TL4002"]);

    temp.write("tua.toml", optional);
    server.send(watched_files_changed([(&config_uri, 2)]));
    assert!(last_published_diagnostics(server.output(), &main_uri).is_empty());

    server.send(did_change_configuration(json!({
        "diagnostics": { "missingRequires": true }
    })));
    assert_eq!(
        diagnostic_codes(&last_published_diagnostics(server.output(), &main_uri)),
        ["TL4002"]
    );
    server.send(did_change_configuration(json!({
        "diagnostics": { "missingRequires": false }
    })));
    assert!(last_published_diagnostics(server.output(), &main_uri).is_empty());

    let outside = main.replace("runtime_plugin", "../../outside");
    server.send(did_change(&main_uri, &outside, 2));
    let diagnostics = last_published_diagnostics(server.output(), &main_uri);
    assert_eq!(diagnostic_codes(&diagnostics), ["TL4002"]);
    assert!(diagnostics[0]["message"]
        .as_str()
        .is_some_and(|message| message.contains("escapes the configured require roots")));

    server.send(did_change(&main_uri, main, 3));
    let provider_uri = temp.uri_for("src/runtime_plugin.luau");
    temp.write("src/runtime_plugin.luau", "return { score = 100 }\n");
    server.send(watched_files_changed([(&provider_uri, 1)]));
    server.send(hover_request(3, &main_uri, main, "addon ="));
    assert!(last_published_diagnostics(server.output(), &main_uri).is_empty());
    assert_hover_contains(server.output(), 3, "addon: { score: number }");
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_change_configuration_republishes_diagnostic_overrides() {
    let temp = TempProject::new("configuration-diagnostic-toggle");
    let source = "local unused = 1\n";

    temp.write(
        "tua.toml",
        r#"language = "luau"
source = "src"

[diagnostics]
rules = false
unused_locals = false
"#,
    );

    temp.write("src/main.tua", source);
    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    let diagnostics = last_published_diagnostics(server.output(), &uri);

    assert!(
        diagnostics.is_empty(),
        "unexpected diagnostics: {diagnostics:#?}"
    );

    server.send(did_change_configuration(json!({
        "diagnostics": {
            "unusedLocals": true
        }
    })));

    let diagnostics = last_published_diagnostics(server.output(), &uri);

    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0]["code"], "TL4005");
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_change_configuration_can_disable_default_rules() {
    let temp = TempProject::new("configuration-lint-rules");
    let source = "local first, first = 1, 2\nreturn first\n";

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");

    temp.write("src/main.tua", source);
    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    assert!(last_published_diagnostics(server.output(), &uri)
        .iter()
        .any(|diagnostic| diagnostic["code"] == "TL4043"));

    server.send(did_change_configuration(json!({
        "diagnostics": {
            "rules": false
        }
    })));

    let diagnostics = last_published_diagnostics(server.output(), &uri);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_change_configuration_enables_lints_alongside_luau_type_errors() {
    let temp = TempProject::new("configuration-lints-and-luau-types");
    let source = r#"--!strict
local a, b = 1
a = 1, 2

local assigned = 1
assigned = 2

local bad = 1 + "hp"

local function callback()
end

local function complex(first: boolean, second: boolean)
  if first and second then
    return 1
  end
  return 0
end

local divided = 1 / 0
local left, right = 1, 2
left = right
right = left
local mixed = { "player", hp = 10 }
local game: { score: number } = { score = 0 }
game.socre = 10

print(callback)
print(complex(true, false), divided, left, right, mixed)
"#;

    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\n\n[diagnostics]\nrules = false\n",
    );

    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_pull_diagnostics(1, temp.uri(), true));
    server.send(did_open(&uri, source));
    server.send(text_document_diagnostic_request(2, &uri));
    let initial = document_diagnostic_items(server.output(), 2);
    assert_eq!(
        diagnostic_codes(&initial),
        ["TL1100", "TL1100"],
        "{initial:?}"
    );
    let messages = initial
        .iter()
        .map(|item| item["message"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert!(messages
        .iter()
        .any(|message| message.contains("operand") && message.contains("number and string")));
    assert!(messages
        .iter()
        .any(|message| message.contains("socre") && message.contains("score: number")));

    server.send(did_change_configuration(json!({
        "diagnostics": {
            "assignmentArity": true,
            "localDeclarationArity": true,
            "unusedAssignments": true,
            "binaryOperatorTypeMismatches": true,
            "uncalledLocalFunctions": true,
            "maxCyclomaticComplexity": 2,
            "divideByZero": true,
            "almostSwapped": true,
            "mixedTables": true,
            "unknownRecordFields": true
        }
    })));

    server.send(text_document_diagnostic_request(3, &uri));
    let diagnostics = document_diagnostic_items(server.output(), 3);
    let errors = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic["severity"] == 1)
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!(errors, initial);

    let codes = diagnostic_codes(&diagnostics);
    for expected in [
        "TL4027", "TL4028", "TL4029", "TL4031", "TL4070", "TL4071", "TL4072", "TL4073",
    ] {
        assert!(
            codes.iter().any(|code| code == expected),
            "{expected}: {codes:?}"
        );
    }
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn unused_assignments_are_local_and_conservative_in_adopted_projects() {
    let temp = TempProject::new("configuration-unused-assignment-flow");
    let source = r#"local unused = 1
unused = 2

local used = 1
used = 2
print(used)

local overwritten = 1
overwritten = 2
overwritten = 3
print(overwritten)

local function replaceParameter(value)
    value = 4
    print(value)
end
replaceParameter(1)

local function controls(condition)
    local first = 1
    if condition then
        first = 2
    end
    print(first)

    local second = 1
    if condition then
        print(second)
    end
    second = 2
    print(second)

    local captured = 1
    local function updateLater()
        captured = 2
    end
    print(captured, type(updateLater))

    local incremented = 1
    incremented += 1
    print(incremented)

    local checkpoint = 0
    repeat
        checkpoint += 1
        local nextStep = 2
        if checkpoint == 1 then
            continue
        end
        nextStep = 3
    until nextStep == 3

    local left, right = 1, 2
    left, right = right, left
    local pointers = {}
    pointers[left], left = right, right
    print(left, right, pointers[2])
end
controls(false)
"#;
    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\n\n[diagnostics]\nrules = false\n",
    );
    temp.write("src/main.luau", source);
    let uri = temp.uri_for("src/main.luau");
    let mut server = TestServer::new();

    server.send(initialize_with_pull_diagnostics(1, temp.uri(), true));
    server.send(did_open(&uri, source));
    server.send(text_document_diagnostic_request(2, &uri));
    assert!(document_diagnostic_items(server.output(), 2).is_empty());

    server.send(did_change_configuration(json!({
        "diagnostics": { "unusedAssignments": true }
    })));
    server.send(text_document_diagnostic_request(3, &uri));
    let diagnostics = document_diagnostic_items(server.output(), 3);
    assert_eq!(
        diagnostic_codes(&diagnostics),
        ["TL4029"; 6],
        "{diagnostics:?}"
    );
    assert!(diagnostics
        .iter()
        .all(|diagnostic| diagnostic["severity"] == 2));

    let mut locations = diagnostics
        .iter()
        .map(|diagnostic| {
            let range = &diagnostic["range"];
            (
                range["start"]["line"].as_u64().unwrap(),
                range_text(source, range),
            )
        })
        .collect::<Vec<_>>();
    locations.sort_unstable();
    assert_eq!(
        locations,
        [
            (0, "unused"),
            (1, "unused"),
            (3, "used"),
            (7, "overwritten"),
            (8, "overwritten"),
            (12, "value"),
        ]
    );

    let ignored = format!("-- tua-ignore-next-line TL4029\n{source}");
    server.send(did_change(&uri, &ignored, 2));
    server.send(text_document_diagnostic_request(4, &uri));
    let diagnostics = document_diagnostic_items(server.output(), 4);
    assert_eq!(
        diagnostic_codes(&diagnostics),
        ["TL4029"; 5],
        "{diagnostics:?}"
    );

    server.send(did_change_configuration(json!({
        "diagnostics": { "unusedAssignments": false }
    })));
    server.send(did_change(&uri, source, 3));
    server.send(text_document_diagnostic_request(5, &uri));
    assert!(document_diagnostic_items(server.output(), 5).is_empty());
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn uncalled_local_function_lints_respect_checked_module_exports() {
    let temp = TempProject::new("configuration-uncalled-function-exports");
    let source = r#"local function direct()
    return 1
end

local function nested()
    return 2
end

local function assigned()
    return 3
end

local function called()
    return 4
end

local function privateCallback()
    return 5
end

local function unreferenced()
    return 6
end

local internal = { callback = privateCallback }
print(internal, called())

local exports = {
    direct = direct,
    nested = { nested },
}
exports.assigned = assigned
if os.time() == 0 then
    return {
        direct = direct,
        nested = { nested },
        assigned = assigned,
    }
end
return exports
"#;
    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\n\n[diagnostics]\nrules = false\n",
    );
    temp.write("src/main.luau", source);

    let uri = temp.uri_for("src/main.luau");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, temp.uri(), true));
    server.send(did_open(&uri, source));
    server.send(text_document_diagnostic_request(2, &uri));
    assert!(document_diagnostic_items(server.output(), 2).is_empty());

    server.send(did_change_configuration(json!({
        "diagnostics": { "uncalledLocalFunctions": true }
    })));
    server.send(text_document_diagnostic_request(3, &uri));
    let diagnostics = document_diagnostic_items(server.output(), 3);
    assert_eq!(
        diagnostic_codes(&diagnostics),
        ["TL4031"],
        "{diagnostics:?}"
    );
    assert_eq!(
        range_text(source, &diagnostics[0]["range"]),
        "privateCallback"
    );

    let alternative = source.replace("        assigned = assigned,\n", "");
    server.send(did_change(&uri, &alternative, 2));
    server.send(text_document_diagnostic_request(4, &uri));
    let diagnostics = document_diagnostic_items(server.output(), 4);
    assert_eq!(
        diagnostic_codes(&diagnostics),
        ["TL4031"],
        "{diagnostics:?}"
    );
    assert_eq!(
        range_text(&alternative, &diagnostics[0]["range"]),
        "privateCallback"
    );

    let rejected = source.replace(
        "return exports\n",
        "return if true + 1 then exports else exports\n",
    );
    server.send(did_change(&uri, &rejected, 3));
    server.send(text_document_diagnostic_request(5, &uri));
    assert_eq!(
        diagnostic_codes(&document_diagnostic_items(server.output(), 5)),
        ["TL1100"]
    );

    server.send(did_change(&uri, source, 4));
    server.send(did_change_configuration(json!({
        "diagnostics": { "uncalledLocalFunctions": false }
    })));
    server.send(text_document_diagnostic_request(6, &uri));
    assert!(document_diagnostic_items(server.output(), 6).is_empty());
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_change_configuration_can_select_assignment_lints_independently() {
    let temp = TempProject::new("configuration-assignment-lint-selection");
    let source = r#"local function pair()
    return 1, 2
end

local first, second = 1
first = 1, 2
local left, right = pair()
return first, second, left, right
"#;
    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\n\n[diagnostics]\nrules = false\n",
    );
    temp.write("src/main.luau", source);

    let uri = temp.uri_for("src/main.luau");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, temp.uri(), true));
    server.send(did_open(&uri, source));
    server.send(text_document_diagnostic_request(2, &uri));
    assert!(document_diagnostic_items(server.output(), 2).is_empty());

    for (id, settings, expected, statement) in [
        (
            3,
            json!({ "localDeclarationArity": true }),
            "TL4028",
            "local first, second = 1",
        ),
        (
            4,
            json!({ "assignmentArity": true }),
            "TL4027",
            "first = 1, 2",
        ),
    ] {
        server.send(did_change_configuration(json!({ "diagnostics": settings })));
        server.send(text_document_diagnostic_request(id, &uri));
        let diagnostics = document_diagnostic_items(server.output(), id);
        assert_eq!(diagnostic_codes(&diagnostics), [expected]);
        assert_eq!(range_text(source, &diagnostics[0]["range"]), statement);
    }

    server.send(did_change_configuration(json!({
        "diagnostics": { "assignmentArity": true, "localDeclarationArity": true }
    })));
    server.send(text_document_diagnostic_request(5, &uri));
    assert_eq!(
        diagnostic_codes(&document_diagnostic_items(server.output(), 5)),
        ["TL4028", "TL4027"]
    );

    let ignored = format!("--!nolint UnbalancedAssignment\n{source}");
    server.send(did_change(&uri, &ignored, 2));
    server.send(text_document_diagnostic_request(6, &uri));
    assert!(document_diagnostic_items(server.output(), 6).is_empty());
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_change_configuration_can_enable_optional_source_lints() {
    let temp = TempProject::new("configuration-optional-source-lints");
    let source = r#"local function choose(first: boolean, second: boolean)
    local function nested(flag: boolean)
        return flag and true
    end

    if first and second then
        return nested(second)
    end
    return false
end

local divided = 1 / -0
local intentional = 0 / 0
local denominator = 1
local dynamic = 1 / denominator
local left, right = 1, 2
left = right
right = left
local mixed = { "player", hp = 10 }
local keyed = { hp = 10 }
print(choose(true, true), divided, intentional, dynamic, left, right, mixed.hp, keyed.hp)
"#;
    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\n\n[diagnostics]\nrules = false\n",
    );
    temp.write("src/main.tua", source);

    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, temp.uri(), true));
    server.send(did_open(&uri, source));
    server.send(text_document_diagnostic_request(2, &uri));
    assert!(document_diagnostic_items(server.output(), 2).is_empty());

    server.send(did_change_configuration(json!({
        "diagnostics": {
            "maxCyclomaticComplexity": 2,
            "divideByZero": true,
            "almostSwapped": true,
            "mixedTables": true
        }
    })));
    server.send(text_document_diagnostic_request(3, &uri));
    let diagnostics = document_diagnostic_items(server.output(), 3);
    let codes = diagnostic_codes(&diagnostics)
        .into_iter()
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(
        codes,
        ["TL4070", "TL4071", "TL4072", "TL4073"]
            .map(str::to_owned)
            .into_iter()
            .collect()
    );
    assert_eq!(diagnostics.len(), 4);
    let complexity = diagnostics
        .iter()
        .find(|diagnostic| diagnostic["code"] == "TL4070")
        .unwrap();
    assert!(complexity["message"]
        .as_str()
        .is_some_and(|message| message.contains("complexity is 3")));
    let division = diagnostics
        .iter()
        .find(|diagnostic| diagnostic["code"] == "TL4071")
        .unwrap();
    assert_eq!(range_text(source, &division["range"]), "1 / -0");

    server.send(did_change_configuration(json!({ "diagnostics": {} })));
    server.send(text_document_diagnostic_request(4, &uri));
    assert!(document_diagnostic_items(server.output(), 4).is_empty());
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_change_configuration_can_enable_jit_guidance() {
    let temp = TempProject::new("configuration-jit-guidance");
    let source = r#"
local player = { hp = 10 }
player.name = "late"
"#;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");

    temp.write("src/main.tua", source);
    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    assert_eq!(last_published_diagnostics(server.output(), &uri).len(), 0);

    server.send(did_change_configuration(json!({
        "jit": {
            "enabled": true
        }
    })));

    let diagnostics = last_published_diagnostics(server.output(), &uri);

    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0]["code"], "TL4033");
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_change_configuration_can_disable_ecs_domain_support() {
    let temp = TempProject::new("configuration-ecs-domain");
    let source = r#"local Position = ECS.component("Position", { x = "number", y = "number" })
local world = ECS.world()
local entity = world:create()
world:add(entity, Position, { x = 1 })
"#;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");

    temp.write("src/main.tua", source);
    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    let initial = last_published_diagnostics(server.output(), &uri);

    assert_eq!(initial.len(), 1);
    assert_eq!(initial[0]["code"], "TL5002");

    server.send(did_change_configuration(json!({
        "ecs": {
            "enabled": false
        }
    })));

    let diagnostics = last_published_diagnostics(server.output(), &uri);

    assert!(diagnostics
        .iter()
        .any(|diagnostic| diagnostic["code"] == "TL2010"));
    assert!(diagnostics
        .iter()
        .all(|diagnostic| diagnostic["code"] != "TL5002"));

    let explicit = r#"local ECS = require("./custom_ecs")
local world = ECS.world()
return world.count
"#;
    temp.write(
        "src/custom_ecs.luau",
        r#"local function world()
    return { count = 0 }
end

return {
    world = world,
}
"#,
    );
    let custom_uri = temp.uri_for("src/custom_ecs.luau");
    server.send(watched_files_changed([(&custom_uri, 1)]));
    server.send(did_change(&uri, explicit, 2));
    assert!(last_published_diagnostics(server.output(), &uri).is_empty());
    server.send(hover_request(2, &uri, explicit, "world.count"));
    assert_hover_contains(server.output(), 2, "number");

    server.send(did_change(&uri, source, 3));
    server.send(did_change_configuration(
        json!({ "ecs": { "enabled": true } }),
    ));
    let diagnostics = last_published_diagnostics(server.output(), &uri);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(diagnostics[0]["code"], "TL5002");
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_change_configuration_can_disable_inline_ignores() {
    let temp = TempProject::new("configuration-inline-ignores");
    let source = r#"-- tua-ignore-next-line TL1100
local value: number = "legacy"
print(value)
"#;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");

    temp.write("src/main.tua", source);
    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    assert_eq!(last_published_diagnostics(server.output(), &uri).len(), 0);

    server.send(did_change_configuration(json!({
        "diagnostics": {
            "inlineIgnores": false
        }
    })));

    let diagnostics = last_published_diagnostics(server.output(), &uri);

    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(diagnostics[0]["code"], "TL1100");
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_change_configuration_null_diagnostics_defer_to_project_config() {
    let temp = TempProject::new("configuration-diagnostic-precedence");
    let source = "local unused = 1\n";

    temp.write(
        "tua.toml",
        r#"language = "luau"
source = "src"

[diagnostics]
rules = false
unused_locals = true
"#,
    );

    temp.write("src/main.tua", source);
    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    assert_eq!(last_published_diagnostics(server.output(), &uri).len(), 1);

    server.send(did_change_configuration(json!({
        "diagnostics": {
            "unusedLocals": null
        }
    })));

    let diagnostics = last_published_diagnostics(server.output(), &uri);

    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0]["code"], "TL4005");

    server.send(did_change_configuration(json!({
        "diagnostics": {
            "unusedLocals": false
        }
    })));

    assert_eq!(last_published_diagnostics(server.output(), &uri).len(), 0);
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_change_configuration_file_associations_index_lua_interop_sources() {
    let temp = TempProject::new("configuration-file-associations");
    let main = "local Legacy = require(\"legacy\")\nreturn Legacy.cl\n";
    let checked =
        "local Legacy = require(\"legacy\")\nlocal hp = Legacy.clamp(12, 0, 10)\nreturn hp\n";
    let legacy = r#"local function clamp(value, low, high)
  return math.min(high, math.max(low, value))
end

return {
  clamp = clamp,
}
"#;

    temp.write(
        "tua.toml",
        "language = \"luau\"\nsource = \"src\"\ntarget = \"luajit\"\n",
    );
    temp.write("src/main.tua", main);
    temp.write("src/legacy.script", legacy);

    let main_uri = temp.uri_for("src/main.tua");
    let legacy_uri = temp.uri_for("src/legacy.script");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&main_uri, main));
    server.send(completion_request(2, &main_uri, main, "Legacy.cl"));
    assert!(!completion_labels(server.output(), 2).contains(&"clamp"));

    server.send(did_change_configuration(json!({
        "fileAssociations": {
            "*.script": "lua"
        }
    })));
    server.send(completion_request(3, &main_uri, main, "Legacy.cl"));

    let completion = completion_with_label(server.output(), 3, "clamp");
    assert_eq!(range_text(main, &completion["textEdit"]["range"]), "cl");
    assert_eq!(completion["textEdit"]["newText"], "clamp($0)");

    server.send(did_change(&main_uri, checked, 2));
    server.send(hover_request(4, &main_uri, checked, "hp\n"));
    assert_hover_contains(server.output(), 4, "number");
    server.send(definition_request(5, &main_uri, checked, "Legacy.clamp", 9));
    assert_definition_text(server.output(), 5, &legacy_uri, legacy, "clamp");

    server.send(completion_request(6, &main_uri, checked, "require(\"leg"));
    assert!(completion_labels(server.output(), 6).contains(&"legacy"));

    server.send(did_open(&legacy_uri, legacy));
    server.send(hover_request(7, &legacy_uri, legacy, "min(high"));
    assert_hover_contains(server.output(), 7, "number");
    server.send(did_change_configuration(json!({"fileAssociations": {}})));
    server.send(did_change(&main_uri, main, 3));
    server.send(completion_request(8, &main_uri, main, "Legacy.cl"));
    assert!(!completion_labels(server.output(), 8).contains(&"clamp"));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn associated_typed_files_use_checked_signal_callback_types() {
    let temp = TempProject::new("configuration-typed-association");
    temp.write("tua.toml", "language = \"luau\"\nsource = \"src\"\n");
    let source = r#"local bus = signal()
bus:emit("damage", 5)
bus:on("damage", function(damage)
  print(damage * 2)
end)
return bus
"#;
    let uri = temp.uri_for("src/main.logic");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_change_configuration(json!({
        "fileAssociations": {"*.logic": "tua"}
    })));
    server.send(did_open(&uri, source));
    assert!(last_published_diagnostics(server.output(), &uri).is_empty());
    server.send(hover_request(2, &uri, source, "damage *"));
    assert_hover_contains(server.output(), 2, "damage: number");
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_change_configuration_ignored_paths_skip_indexing_and_diagnostics() {
    let temp = TempProject::new("configuration-ignored-paths");
    let ignored = r#"local unused = 1

local function makeIgnored()
  return {}
end

return {
  makeIgnored = makeIgnored,
}
"#;
    let main = "local generated = require(\"generated.ignored\")\nreturn generated.makeIgnored\n";

    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\n\n[diagnostics]\nunused_locals = true\n",
    );
    temp.write("src/generated/ignored.luau", ignored);
    temp.write("src/main.tua", main);

    let ignored_uri = temp.uri_for("src/generated/ignored.luau");
    let main_uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_pull_diagnostics(1, temp.uri(), true));
    server.send(did_open(&ignored_uri, ignored));
    server.send(did_open(&main_uri, main));
    server.send(text_document_diagnostic_request(2, &ignored_uri));
    assert_eq!(
        diagnostic_codes(&document_diagnostic_items(server.output(), 2)),
        ["TL4005"]
    );
    server.send(completion_request(3, &main_uri, main, "generated.igno"));
    assert_completion_labels(server.output(), 3, ["generated.ignored"]);

    server.send(did_change_configuration(json!({
        "ignoredPaths": ["src/generated/**"]
    })));
    assert_eq!(diagnostic_refresh_requests(server.output()).len(), 1);
    server.send(text_document_diagnostic_request(4, &ignored_uri));
    server.send(completion_request(5, &main_uri, main, "generated.igno"));
    assert!(document_diagnostic_items(server.output(), 4).is_empty());
    assert_completion_labels(server.output(), 5, []);

    server.send(did_change_configuration(json!({ "ignoredPaths": [] })));
    server.send(text_document_diagnostic_request(6, &ignored_uri));
    server.send(completion_request(7, &main_uri, main, "generated.igno"));
    assert_eq!(
        diagnostic_codes(&document_diagnostic_items(server.output(), 6)),
        ["TL4005"]
    );
    assert_completion_labels(server.output(), 7, ["generated.ignored"]);
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn nested_project_type_aliases_resolve_when_outer_workspace_is_open() {
    let temp = TempProject::new("nested-project-type-aliases");
    let source = r#"local Types = require("types")

local playerFromTuaModule: Types.Player = { hp = 10 }
return playerFromTuaModule.hp
"#;
    let types = r#"export type Player = { hp: number }

return {}
"#;

    temp.write(
        "examples/features/tua.toml",
        "language = 'luau'\nsource = 'src'\n",
    );
    temp.write("examples/features/src/main.tua", source);
    temp.write("examples/features/src/types.luau", types);

    let uri = temp.uri_for("examples/features/src/main.tua");
    let types_uri = temp.uri_for("examples/features/src/types.luau");
    let mut server = TestServer::new();

    server.send(initialize_with_pull_diagnostics(1, temp.uri(), false));
    server.send(did_open(&uri, source));
    server.send(hover_request(2, &uri, source, "hp\n"));
    server.send(definition_request(
        3,
        &uri,
        source,
        "playerFromTuaModule.hp",
        "playerFromTuaModule.".len(),
    ));
    server.send(text_document_diagnostic_request(4, &uri));

    assert!(document_diagnostic_items(server.output(), 4).is_empty());
    assert_hover_contains(server.output(), 2, "hp: number");
    assert_definition_text(server.output(), 3, &types_uri, types, "hp");
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn same_name_modules_stay_in_the_importing_workspace() {
    let a = TempProject::new("module-ownership-a");
    let b = TempProject::new("module-ownership-b");
    for project in [&a, &b] {
        project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    }
    a.write("src/shared.tua", "return { amount = 7 }\n");
    b.write("src/shared.lua", "return { amount = 'seven' }\n");
    let source_a =
        "local shared = require('shared')\nlocal result: number = shared.amount\nprint(result)\n";
    let source_b =
        "local shared = require('shared')\nlocal result: string = shared.amount\nprint(result)\n";
    let uri_a = a.uri_for("src/main.tua");
    let uri_b = b.uri_for("src/main.tua");
    for roots in [[a.uri(), b.uri()], [b.uri(), a.uri()]] {
        let mut server = TestServer::new();
        server.send(initialize_with_workspace_folders(1, roots));
        server.send(did_open(&uri_a, source_a));
        server.send(did_open(&uri_b, source_b));
        server.send(hover_request(2, &uri_a, source_a, "amount"));
        server.send(hover_request(3, &uri_b, source_b, "amount"));
        assert!(hover_contents(server.output(), 2).contains("number"));
        assert!(hover_contents(server.output(), 3).contains("string"));
        server.send(definition_request(4, &uri_a, source_a, "shared.amount", 8));
        server.send(definition_request(5, &uri_b, source_b, "shared.amount", 8));
        let definitions_a = response_with_id(server.output(), 4)["result"].to_string();
        let definitions_b = response_with_id(server.output(), 5)["result"].to_string();
        assert!(
            definitions_a.contains(&a.uri_for("src/shared.tua")),
            "{definitions_a}"
        );
        assert!(
            definitions_b.contains(&b.uri_for("src/shared.lua")),
            "{definitions_b}"
        );
        server.send(text_document_diagnostic_request(6, &uri_a));
        server.send(text_document_diagnostic_request(7, &uri_b));
        assert!(document_diagnostic_items(server.output(), 6).is_empty());
        assert!(document_diagnostic_items(server.output(), 7).is_empty());
    }
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn same_named_generic_aliases_stay_in_their_workspace() {
    let first = TempProject::new("generic-alias-workspace-first");
    let second = TempProject::new("generic-alias-workspace-second");
    for project in [&first, &second] {
        project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    }
    first.write(
        "src/box.tua",
        "export type Box<T> = { value: T }\nreturn {}\n",
    );
    second.write(
        "src/box.luau",
        "export type Box<T> = { value: T? }\nreturn {}\n",
    );
    let source = r#"--!strict
local Types = require("./box")
local box: Types.Box<number> = { value = 1 }
local _observed = box.value
"#;
    let first_uri = first.uri_for("src/main.tua");
    let second_uri = second.uri_for("src/main.tua");

    for roots in [[first.uri(), second.uri()], [second.uri(), first.uri()]] {
        let output = run_messages(vec![
            initialize_with_workspace_folders(1, roots),
            did_open(&first_uri, source),
            did_open(&second_uri, source),
            hover_request(2, &first_uri, source, "observed = box.value"),
            hover_request(3, &second_uri, source, "observed = box.value"),
            text_document_diagnostic_request(4, &first_uri),
            text_document_diagnostic_request(5, &second_uri),
        ]);
        let first_hover = hover_contents(&output, 2);
        let second_hover = hover_contents(&output, 3);
        assert!(first_hover.contains("number"), "{first_hover}");
        assert!(
            !first_hover.contains("nil") && !first_hover.contains("number?"),
            "the first workspace must keep its non-null Box contract: {first_hover}"
        );
        assert!(second_hover.contains("number"), "{second_hover}");
        assert!(
            second_hover.contains("nil") || second_hover.contains("number?"),
            "the second workspace must keep its nullable Box contract: {second_hover}"
        );
        assert!(
            document_diagnostic_items(&output, 4).is_empty(),
            "the first workspace should use its own generic alias: {output:#?}"
        );
        assert!(
            document_diagnostic_items(&output, 5).is_empty(),
            "the second workspace should use its own generic alias: {output:#?}"
        );
    }
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn multi_workspace_type_library_overlays_are_project_local() {
    let first = TempProject::new("type-overlay-first");
    let second = TempProject::new("type-overlay-second");
    let config = "language = 'luau'\nsource = 'src'\n[[type_libraries]]\npath = 'types'\ndeclaration_prefix = 'api'\nruntime_prefix = 'engine'\n";
    let source = "local api = require('engine')\nlocal observed = api.value\nreturn observed\n";
    let number_interface = "---@meta api\nreturn { value = 1 }\n";
    let string_interface = "---@meta api\nreturn { value = 'second' }\n";
    for project in [&first, &second] {
        project.write("tua.toml", config);
    }
    first.write("types/api.lua", number_interface);
    second.write("types/api.lua", string_interface);
    first.write("src/engine.lua", "return { value = 1 }\n");
    second.write("src/engine.lua", "return { value = 'second' }\n");
    first.write("src/main.tua", source);
    second.write("src/main.luau", source);
    let first_uri = first.uri_for("src/main.tua");
    let second_uri = second.uri_for("src/main.luau");
    let output = run_messages(vec![
        initialize_with_workspace_folders(1, [first.uri(), second.uri()]),
        did_open(&first_uri, source),
        did_open(&second_uri, source),
        hover_request(2, &first_uri, source, "observed ="),
        hover_request(3, &second_uri, source, "observed ="),
        definition_request(4, &first_uri, source, "api.value", "api.".len() + 1),
        definition_request(5, &second_uri, source, "api.value", "api.".len() + 1),
        text_document_diagnostic_request(6, &first_uri),
        text_document_diagnostic_request(7, &second_uri),
    ]);
    assert_hover_contains(&output, 2, "observed: number");
    assert_hover_contains(&output, 3, "observed: string");
    assert_definition_text(
        &output,
        4,
        &first.uri_for("types/api.lua"),
        number_interface,
        "value",
    );
    assert_definition_text(
        &output,
        5,
        &second.uri_for("types/api.lua"),
        string_interface,
        "value",
    );
    assert!(document_diagnostic_items(&output, 6).is_empty());
    assert!(document_diagnostic_items(&output, 7).is_empty());
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn warm_malformed_provider_uses_current_members_across_factory_and_service() {
    let temp = TempProject::new("warm-malformed-provider");
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let provider = r#"local function new()
  local agent = { health = 100 }

  function agent.takeDamage(amount: number)
    agent.health -= amount
  end

  return agent
end

return { Agent = { new = new } }
"#;
    let edited_provider = provider
        .replace("health", "shield")
        .replace("100", "50")
        .replace(
            "  return agent",
            "  function agent.guard()\n    agent.shield += 1\n  end\n\n  return agent",
        )
        + "local broken = (\n";
    let factory = r#"local Agent = require("agent").Agent

local function spawn()
  return Agent.new()
end

return { spawn = spawn }
"#;
    let service = r#"local factory = require("factory")

local function current()
  return factory.spawn()
end

return { current = current }
"#;
    let main = r#"local service = require("service")
local agent = service.current()
agent.takeDamage(2)
print(agent.health)
"#;
    let edited_main = main
        .replace("health", "shield")
        .replace("print", "agent.guard()\nprint");
    temp.write("src/agent.luau", provider);
    temp.write("src/factory.tua", factory);
    temp.write("src/service.luau", service);
    temp.write("src/main.tua", main);
    let provider_uri = temp.uri_for("src/agent.luau");
    let main_uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, temp.uri(), false));
    server.send(did_open(&provider_uri, provider));
    server.send(did_open(&main_uri, main));
    server.send(completion_request(2, &main_uri, main, "print(agent."));
    let mut members = completion_labels(server.output(), 2);
    members.sort_unstable();
    assert_eq!(members, ["health", "takeDamage"]);
    assert_eq!(
        completion_with_label(server.output(), 2, "health")["detail"],
        "number"
    );
    server.send(text_document_diagnostic_request(3, &main_uri));
    assert!(document_diagnostic_items(server.output(), 3).is_empty());

    server.send(did_change(&provider_uri, &edited_provider, 2));
    server.send(did_change(&main_uri, &edited_main, 2));
    server.send(completion_request(
        4,
        &main_uri,
        &edited_main,
        "print(agent.",
    ));
    let mut members = completion_labels(server.output(), 4);
    members.sort_unstable();
    assert_eq!(members, ["guard", "shield", "takeDamage"]);
    assert_eq!(
        completion_with_label(server.output(), 4, "shield")["detail"],
        "number"
    );
    server.send(text_document_diagnostic_request(5, &provider_uri));
    assert_eq!(
        diagnostic_codes(&document_diagnostic_items(server.output(), 5)),
        ["TL0001"]
    );
    server.send(definition_request(
        6,
        &main_uri,
        &edited_main,
        "agent.shield",
        "agent.".len(),
    ));
    assert_definition_text(
        server.output(),
        6,
        &provider_uri,
        &edited_provider,
        "shield",
    );
    server.send(definition_request(
        7,
        &main_uri,
        &edited_main,
        "agent.guard()",
        "agent.".len(),
    ));
    assert_definition_text(server.output(), 7, &provider_uri, &edited_provider, "guard");

    server.send(did_change(&provider_uri, provider, 3));
    server.send(did_change(&main_uri, main, 3));
    server.send(completion_request(8, &main_uri, main, "print(agent."));
    let mut members = completion_labels(server.output(), 8);
    members.sort_unstable();
    assert_eq!(members, ["health", "takeDamage"]);
    server.send(text_document_diagnostic_request(9, &provider_uri));
    assert!(document_diagnostic_items(server.output(), 9).is_empty());
}

#[cfg(feature = "luau-migration-spike")]
fn workspace_stats_contract(fields: &str) -> String {
    format!(
        r#"export type Stats = {{ {fields} }}
local function interface(): {{ Stats: Stats }}
  error("analysis-only")
end
return interface()
"#
    )
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn imported_declaration_alias_fields_navigate_through_tua_and_lua_facades() {
    let temp = TempProject::new("declaration-alias-field-provenance");
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let contract = workspace_stats_contract("score: number, lives: number");
    let provider = "type Stats = index<typeof(require(\"./contract\")), \"Stats\">\nlocal function make(): Stats\n  return { score = 3, lives = 2 }\nend\nreturn { make = make }\n";
    let facade = "local Provider = require(\"provider\")\nreturn { make = Provider.make }\n";
    let bridge = "local Facade = require(\"facade\")\nreturn { make = Facade.make }\n";
    let main = "type Stats = index<typeof(require(\"./contract\")), \"Stats\">\nlocal F = require \"bridge\"\nlocal typed: Stats = F.make()\nlocal inferred = F.make()\nprint(typed.score, inferred.score)\n";
    temp.write("src/contract.d.luau", &contract);
    temp.write("src/provider.tua", provider);
    temp.write("src/facade.lua", facade);
    temp.write("src/bridge.lua", bridge);
    temp.write("src/main.tua", main);
    let contract_uri = temp.uri_for("src/contract.d.luau");
    let main_uri = temp.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, temp.uri(), false),
        did_open(&main_uri, main),
        completion_request(2, &main_uri, main, "typed."),
        completion_request(3, &main_uri, main, "inferred."),
        definition_request(4, &main_uri, main, "typed.score", "typed.".len()),
        definition_request(5, &main_uri, main, "inferred.score", "inferred.".len()),
        text_document_diagnostic_request(6, &main_uri),
    ]);
    assert_completion_labels(&output, 2, ["score", "lives"]);
    assert_completion_labels(&output, 3, ["score", "lives"]);
    assert_definition_text(&output, 4, &contract_uri, &contract, "score");
    assert_definition_text(&output, 5, &contract_uri, &contract, "score");
    assert!(document_diagnostic_items(&output, 6).is_empty());
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn imported_declaration_alias_field_definition_stays_in_own_workspace() {
    let first = TempProject::new("declaration-alias-first");
    let second = TempProject::new("declaration-alias-second");
    for project in [&first, &second] {
        project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    }
    let first_contract = workspace_stats_contract("score: number");
    let second_contract = workspace_stats_contract("mana: number");
    let first_main = "type Stats = index<typeof(require(\"./contract\")), \"Stats\">\nlocal stats: Stats = { score = 1 }\nprint(stats.score)\n";
    let second_main = "type Stats = index<typeof(require(\"./contract\")), \"Stats\">\nlocal stats: Stats = { mana = 1 }\nprint(stats.mana)\n";
    first.write("src/contract.d.tua", &first_contract);
    second.write("src/contract.d.luau", &second_contract);
    first.write("src/main.tua", first_main);
    second.write("src/main.tua", second_main);
    let first_main_uri = first.uri_for("src/main.tua");
    let second_main_uri = second.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_workspace_folders(1, [first.uri(), second.uri()]),
        did_open(&first_main_uri, first_main),
        did_open(&second_main_uri, second_main),
        definition_request(
            2,
            &first_main_uri,
            first_main,
            "stats.score",
            "stats.".len(),
        ),
        definition_request(
            3,
            &second_main_uri,
            second_main,
            "stats.mana",
            "stats.".len(),
        ),
        text_document_diagnostic_request(4, &first_main_uri),
        text_document_diagnostic_request(5, &second_main_uri),
    ]);
    assert_definition_text(
        &output,
        2,
        &first.uri_for("src/contract.d.tua"),
        &first_contract,
        "score",
    );
    assert_definition_text(
        &output,
        3,
        &second.uri_for("src/contract.d.luau"),
        &second_contract,
        "mana",
    );
    assert!(document_diagnostic_items(&output, 4).is_empty());
    assert!(document_diagnostic_items(&output, 5).is_empty());
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn forwarded_alias_field_definition_follows_facade_overlay_edits() {
    let temp = TempProject::new("forwarded-alias-overlay");
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let score_contract = workspace_stats_contract("score: number");
    let mana_contract = workspace_stats_contract("mana: number");
    let score_provider = "type Stats = index<typeof(require(\"./score_contract\")), \"Stats\">\nlocal function make(): Stats\n  return { score = 1 }\nend\nreturn { make = make }\n";
    let mana_provider = "type Stats = index<typeof(require(\"./mana_contract\")), \"Stats\">\nlocal function make(): Stats\n  return { mana = 2 }\nend\nreturn { make = make }\n";
    let facade = "local A = require(\"score_provider\")\nlocal B = require(\"mana_provider\")\nreturn { make = A.make }\n";
    let edited_facade = "local A = require(\"score_provider\")\nlocal B = require(\"mana_provider\")\nreturn { make = B.make }\n";
    let main = "local F = require \"facade\"\nlocal stats = F.make()\nprint(stats.score)\n";
    let edited_main = "local F = require \"facade\"\nlocal stats = F.make()\nprint(stats.mana)\n";
    temp.write("src/score_contract.d.tua", &score_contract);
    temp.write("src/mana_contract.d.luau", &mana_contract);
    temp.write("src/score_provider.tua", score_provider);
    temp.write("src/mana_provider.luau", mana_provider);
    temp.write("src/facade.lua", facade);
    temp.write("src/main.tua", main);
    let facade_uri = temp.uri_for("src/facade.lua");
    let main_uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&facade_uri, facade));
    server.send(did_open(&main_uri, main));
    server.send(definition_request(
        2,
        &main_uri,
        main,
        "stats.score",
        "stats.".len(),
    ));
    assert_definition_text(
        server.output(),
        2,
        &temp.uri_for("src/score_contract.d.tua"),
        &score_contract,
        "score",
    );
    assert!(last_published_diagnostics(server.output(), &main_uri).is_empty());

    server.send(did_change(&facade_uri, edited_facade, 2));
    server.send(did_change(&main_uri, edited_main, 2));
    server.send(completion_request(3, &main_uri, edited_main, "stats."));
    assert_completion_labels(server.output(), 3, ["mana"]);
    server.send(definition_request(
        4,
        &main_uri,
        edited_main,
        "stats.mana",
        "stats.".len(),
    ));
    assert_definition_text(
        server.output(),
        4,
        &temp.uri_for("src/mana_contract.d.luau"),
        &mana_contract,
        "mana",
    );
    assert!(last_published_diagnostics(server.output(), &main_uri).is_empty());
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn same_named_local_alias_export_does_not_inherit_forwarded_type_source() {
    let temp = TempProject::new("local-alias-not-forwarded");
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let provider_contract = workspace_stats_contract("score: number");
    let local_contract = workspace_stats_contract("mana: number");
    let provider = "type Stats = index<typeof(require(\"./provider_contract\")), \"Stats\">\nlocal function make(): Stats\n  return { score = 1 }\nend\nreturn { make = make }\n";
    let facade = "type Stats = index<typeof(require(\"./local_contract\")), \"Stats\">\nlocal Provider = require \"provider\"\nlocal function make(): Stats\n  return { mana = 1 }\nend\nreturn { make = make }\n";
    let main = "local F = require \"facade\"\nlocal stats = F.make()\nprint(stats.mana)\n";
    temp.write("src/provider_contract.d.tua", &provider_contract);
    temp.write("src/local_contract.d.tua", &local_contract);
    temp.write("src/provider.tua", provider);
    temp.write("src/facade.tua", facade);
    temp.write("src/main.tua", main);
    let main_uri = temp.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, temp.uri(), false),
        did_open(&main_uri, main),
        definition_request(2, &main_uri, main, "stats.mana", "stats.".len()),
        text_document_diagnostic_request(3, &main_uri),
    ]);
    assert_definition_text(
        &output,
        2,
        &temp.uri_for("src/local_contract.d.tua"),
        &local_contract,
        "mana",
    );
    assert!(document_diagnostic_items(&output, 3).is_empty());
}
