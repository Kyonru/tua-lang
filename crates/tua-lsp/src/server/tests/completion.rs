use super::*;

#[test]
#[cfg(feature = "luau-migration-spike")]
fn audio_design_global_completes_and_hovers_without_a_source_import() {
    let project = TempProject::new("audio-design-global");
    let source =
        "local hit = AudioDesign.render({ waveform = \"sine\", duration = 0.1 })\nAudioDesign.\n";
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'love11-luajit'\n",
    );
    project.write("src/main.tua", source);
    let uri = &project.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), false),
        did_open(uri, source),
        completion_request(2, uri, source, "AudioDesign."),
        hover_request(3, uri, source, "AudioDesign.render"),
    ]);
    assert_completion_labels(&output, 2, ["render"]);
    assert_eq!(
        completion_with_label(&output, 2, "render")["detail"],
        "(AudioDesignOptions) -> Source"
    );
    assert_hover_contains(&output, 3, "AudioDesign: AudioDesignModule");
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn colon_completion_keeps_callable_members_and_omits_data_fields() {
    let temp = TempProject::new("colon-callable-members");
    let uri = temp.uri_for("src/main.luau");
    let source = r#"local thing = { value = "ready" }
function thing:call(amount: number)
    print(amount)
end
thing:call(1)
local _value = thing.value
"#;
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.luau", source);
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, source),
        completion_request(2, &uri, source, "\nthing:"),
        completion_request(3, &uri, source, "_value = thing."),
    ]);

    assert_completion_labels(&output, 2, ["call"]);
    let mut labels = completion_labels(&output, 3);
    labels.sort_unstable();
    assert_eq!(labels, ["call", "value"]);
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_returns_inferred_receiver_members_inside_methods() {
    let uri = "file:///tmp/receiver-completion.luau";
    let source = r#"
local function counter()
  local self = { value = 0 }

  function self.add(amount: number)
    self.value += amount
    return self.value
  end

  function self.reset()
    self.
  end

  return self
end

return counter
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        completion_request(2, uri, source, "\n    self."),
    ]);

    let mut labels = completion_labels(&output, 2);
    labels.sort_unstable();
    assert_eq!(labels, ["add", "reset", "value"]);
    assert_eq!(
        completion_with_label(&output, 2, "value")["detail"],
        "number"
    );
}

#[test]
fn hover_and_completion_surface_love_asset_metadata() {
    let temp = TempProject::new("asset-metadata");
    let source = r#"
local player = image "assets/player.png"
local next = image "assets/p"
"#;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", source);
    temp.write("src/assets/player.png", "placeholder");
    temp.write("src/assets/jump.wav", "placeholder");

    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    server.send(hover_request(2, &uri, source, "player.png"));
    server.send(completion_request(
        3,
        &uri,
        source,
        "local next = image \"assets/p",
    ));

    assert_hover_contains(server.output(), 2, "asset `assets/player.png`");
    assert_hover_contains(server.output(), 2, "LOVE type: Image");
    assert_hover_contains(server.output(), 2, "status: valid");
    assert_completion_labels(server.output(), 3, ["assets/player.png"]);

    let completion = completion_with_label(server.output(), 3, "assets/player.png");
    assert_eq!(
        completion["textEdit"],
        json!({
            "range": {
                "start": { "line": 2, "character": 20 },
                "end": { "line": 2, "character": 28 }
            },
            "newText": "assets/player.png"
        })
    );

    server.send(completion_resolve_request(4, completion));

    let resolved = &response_with_id(server.output(), 4)["result"];

    assert_eq!(resolved["detail"], "image asset path -> Image");
    assert!(resolved["documentation"]["value"]
        .as_str()
        .expect("asset completion docs should be markdown")
        .contains("Supported image asset"));
}

#[test]
fn asset_completion_replaces_existing_path_and_omits_generated_roots() {
    let temp = TempProject::new("asset-partial-path");
    let source = "local texture = image \"assets/tiles/stone_floor.png\"\nlocal short = image \"stone_f\"\nlocal empty = image \"\"\n";
    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\nout = 'build'\n",
    );
    temp.write("src/main.tua", source);
    temp.write("src/assets/tiles/stone_floor.png", "placeholder");
    temp.write("build/assets/tiles/generated.png", "placeholder");
    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    server.send(completion_request(2, &uri, source, "assets/tiles/sto"));
    let filename_prefix = "local short = image \"stone_f";
    server.send(completion_request(3, &uri, source, filename_prefix));
    server.send(completion_request(
        4,
        &uri,
        source,
        "local empty = image \"",
    ));
    server.send(trigger_character_completion_request(
        5,
        &uri,
        source,
        filename_prefix,
        "f",
    ));

    for id in [2, 3, 4, 5] {
        assert_completion_labels(server.output(), id, ["assets/tiles/stone_floor.png"]);
    }
    let item = completion_with_label(server.output(), 2, "assets/tiles/stone_floor.png");
    assert_eq!(item["textEdit"]["newText"], "assets/tiles/stone_floor.png");
    let first_line = source.lines().next().unwrap();
    let start = first_line.find("assets/tiles/").unwrap();
    let end = start + "assets/tiles/stone_floor.png".len();
    assert_eq!(item["textEdit"]["range"]["start"]["character"], start);
    assert_eq!(item["textEdit"]["range"]["end"]["character"], end);
    let item = completion_with_label(server.output(), 3, "assets/tiles/stone_floor.png");
    let filename = &item["textEdit"];
    assert_eq!(range_text(source, &filename["range"]), "stone_f");
    assert_eq!(filename["newText"], "assets/tiles/stone_floor.png");
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_replaces_typed_identifier_and_input_source_prefixes() {
    let uri = "file:///tmp/completion-replacement.luau";
    let source = r#"local playerName = 1
local copy = playSuffix
local controls = input({
  controls = {
    fire = { "key:" },
  },
})
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        invoked_completion_request(2, uri, source, "local copy = play"),
        completion_request(3, uri, source, "key:"),
    ]);

    let identifier = completion_with_label(&output, 2, "playerName");
    assert_eq!(
        identifier["textEdit"],
        json!({
            "range": {
                "start": { "line": 1, "character": 13 },
                "end": { "line": 1, "character": 23 }
            },
            "newText": "playerName"
        })
    );

    let input = completion_with_label(&output, 3, "key:a");
    assert_eq!(
        input["textEdit"],
        json!({
            "range": {
                "start": { "line": 4, "character": 13 },
                "end": { "line": 4, "character": 19 }
            },
            "newText": "\"key:a\""
        })
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_change_configuration_can_enable_completion_sequence_ranking() {
    let temp = TempProject::new("configuration-completion-sequence-ranking");
    let source = r#"type Playback = { pause: number, play: number, stop: number }
local stop = 1
print(stop)
local sprite: Playback = { pause = 0, play = 0, stop = 0 }
local current = sprite.
"#;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", source);

    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    server.send(completion_request(2, &uri, source, "sprite."));

    assert_completion_labels(server.output(), 2, ["pause", "play", "stop"]);

    server.send(did_change_configuration(json!({
        "completion": {
            "sequenceRanking": {
                "enabled": true,
                "timeoutMs": 4,
                "maxCandidates": 64
            }
        }
    })));
    server.send(completion_request(3, &uri, source, "sprite."));

    assert_completion_labels(server.output(), 3, ["stop", "pause", "play"]);
    let stop = completion_with_label(server.output(), 3, "stop");
    let pause = completion_with_label(server.output(), 3, "pause");
    assert_eq!(stop["detail"], "number");
    assert_eq!(pause["detail"], "number");
    assert!(stop["sortText"].as_str().unwrap() < pause["sortText"].as_str().unwrap());

    server.send(did_change_configuration(json!({
        "completion": { "sequenceRanking": { "enabled": false } }
    })));
    server.send(completion_request(4, &uri, source, "sprite."));
    assert_completion_labels(server.output(), 4, ["pause", "play", "stop"]);
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_change_configuration_can_enable_multi_token_completion() {
    let temp = TempProject::new("configuration-completion-multi-token");
    let source = "local velocity = \n";

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", source);

    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    server.send(completion_request(2, &uri, source, "local velocity = "));

    assert!(!completion_labels(server.output(), 2).contains(&"vec2(0, 0)"));

    server.send(did_change_configuration(json!({
        "completion": {
            "multiToken": {
                "enabled": true,
                "advanced": true,
                "allowModelIntegration": false,
                "maxSuggestions": 2
            }
        }
    })));
    server.send(completion_request(3, &uri, source, "local velocity = "));

    let item = completion_with_label(server.output(), 3, "vec2(0, 0)");
    assert_eq!(
        item["textEdit"],
        json!({
            "range": {
                "start": { "line": 0, "character": 17 },
                "end": { "line": 0, "character": 17 }
            },
            "newText": "vec2(0, 0)"
        })
    );
    assert!(item.get("data").is_none());

    let comment = "-- local velocity = \n";
    server.send(did_change(&uri, comment, 2));
    server.send(completion_request(4, &uri, comment, "local velocity = "));
    assert!(!completion_labels(server.output(), 4).contains(&"vec2(0, 0)"));
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_returns_type_aliases_and_table_fields() {
    let uri = "file:///tmp/completion.luau";
    let source = r#"type Position = { x: number, y: number }
type Player = { pos: Position, hp: number, alive: boolean? }

local player: Player = {
  pos = { x = 0, y = 0 },
  hp = 10,
}

local typed: Pl = nil
local field = player.hp
"#;
    let output = run_messages(vec![
        initialize_with_completion_label_details(1),
        did_open(uri, source),
        completion_request(2, uri, source, "typed: Pl"),
        completion_request(3, uri, source, "player."),
    ]);

    let alias = completion_with_label(&output, 2, "Player");
    assert_eq!(alias["kind"], 8);
    assert_eq!(alias["detail"], "Player");
    assert_eq!(alias["textEdit"]["newText"], "Player");
    assert_eq!(range_text(source, &alias["textEdit"]["range"]), "Pl");
    assert_eq!(completion_with_label(&output, 2, "SpritePlayer")["kind"], 8);
    assert_completion_labels(&output, 3, ["hp", "alive", "pos"]);
    assert_eq!(completion_with_label(&output, 3, "hp")["detail"], "number");
    assert_eq!(
        completion_with_label(&output, 3, "alive")["detail"],
        "boolean?"
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_preserves_fields_from_a_thousand_field_table() {
    const FIELD_COUNT: usize = 1_000;

    let temp = TempProject::new("wide-table-completion");
    let uri = temp.uri_for("src/main.tua");
    let mut fields = String::with_capacity(FIELD_COUNT * 24);
    let mut values = String::with_capacity(FIELD_COUNT * 20);
    for index in 0..FIELD_COUNT {
        fields.push_str(&format!("    field_{index:04}: number,\n"));
        values.push_str(&format!("    field_{index:04} = {index},\n"));
    }
    let source = format!(
        "type Wide = {{\n{fields}}}\nlocal wide: Wide = {{\n{values}}}\nlocal selected = wide.field_0000\n"
    );
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", &source);
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, &source),
        completion_request(2, &uri, &source, "wide."),
    ]);
    let labels = completion_labels(&output, 2);

    assert_eq!(
        labels
            .iter()
            .filter(|label| label.starts_with("field_"))
            .count(),
        FIELD_COUNT
    );
    assert!(labels.contains(&"field_0000"));
    assert!(labels.contains(&"field_0500"));
    assert!(labels.contains(&"field_0999"));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_uses_persisted_adaptive_stats_and_can_reset_them() {
    let temp = TempProject::new("adaptive-completion-stats");
    let source = r#"type Playback = { pause: number, play: number, stop: number }
local sprite: Playback = { pause = 0, play = 0, stop = 0 }
local current = sprite.pause
print(current)
"#;
    let uri = temp.uri_for("src/main.tua");
    let path = temp.path.join("src/main.tua");
    let file_scope_hash = CompletionAdaptiveStats::file_scope_hash(&path);
    let receiver_hash = CompletionAdaptiveStats::receiver_hash(&["sprite".to_owned()]);
    let stats_path = temp.path.join(".tua/completion-stats.json");
    let now_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time should be after epoch")
        .as_secs();
    let mut server = TestServer::new();

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", source);
    temp.write(
        ".tua/completion-stats.json",
        &format!(
            r#"{{
  "version": 1,
  "updated_at_epoch": {now_epoch},
  "entries": [
    {{
      "file_scope_hash": {file_scope_hash},
      "receiver_hash": {receiver_hash},
      "member": "stop",
      "access_count": 2,
      "call_count": 2,
      "assignment_rhs_count": 0,
      "last_seen_epoch": {now_epoch}
    }},
    {{
      "file_scope_hash": {file_scope_hash},
      "receiver_hash": {receiver_hash},
      "member": "play",
      "access_count": 1,
      "call_count": 1,
      "assignment_rhs_count": 0,
      "last_seen_epoch": {now_epoch}
    }}
  ]
}}
"#
        ),
    );

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    server.send(completion_request(2, &uri, source, "sprite."));

    assert_completion_labels(server.output(), 2, ["stop", "play", "pause"]);

    server.send(reset_completion_stats_request(3));

    assert_eq!(
        response_with_id(server.output(), 3)["result"]["removedFiles"],
        1
    );
    assert!(
        !stats_path.exists(),
        "workspace completion stats file should be removed"
    );

    server.send(completion_request(4, &uri, source, "sprite."));

    assert_completion_labels(server.output(), 4, ["pause", "play", "stop"]);

    let saved = r#"local sprite = { play = 10, pause = 0 }
local selected = sprite.play
local description = [[sprite.fake()]]
print(selected, description)
"#;
    temp.write("src/main.tua", saved);
    server.send(did_change(&uri, saved, 2));
    server.send(json!({
        "jsonrpc": "2.0",
        "method": "textDocument/didSave",
        "params": { "textDocument": { "uri": uri }, "text": saved }
    }));
    let persisted: Value = serde_json::from_str(
        &std::fs::read_to_string(&stats_path).expect("adaptive stats were saved"),
    )
    .expect("adaptive stats use JSON");
    let entries = persisted["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 1, "{entries:#?}");
    assert_eq!(entries[0]["member"], "play");
    assert_eq!(entries[0]["access_count"], 1);
    assert_eq!(entries[0]["assignment_rhs_count"], 1);
    assert_eq!(entries[0]["call_count"], 0);
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_returns_module_label_details() {
    let temp = TempProject::new("module-label-details");
    let source = "local Module = require(\"pla\")\nreturn Module\n";
    let uri = temp.uri_for("src/main.tua");

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", source);
    temp.write("src/player.luau", "return {}\n");

    for with_details in [true, false] {
        let mut init = initialize_with_root(1, temp.uri());
        init["params"]["capabilities"]["textDocument"]["completion"]["completionItem"]
            ["labelDetailsSupport"] = json!(with_details);
        let output = run_messages(vec![
            init,
            did_open(&uri, source),
            completion_request(2, &uri, source, "pla"),
        ]);
        let completion = completion_with_label(&output, 2, "player");
        assert_eq!(completion["kind"], 9);
        assert_eq!(completion["textEdit"]["newText"], r#""player""#);
        assert_eq!(
            range_text(source, &completion["textEdit"]["range"]),
            r#""pla""#
        );
        assert_eq!(
            completion["labelDetails"]["description"].as_str(),
            with_details.then_some("module")
        );
        assert!(completion.get("detail").is_none());
    }
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_indexes_module_paths_from_the_configured_output_root() {
    let temp = TempProject::new("output-module-completion");
    let source = r#"type Runtime = typeof(require("runtime"))
local runtime: Runtime = require("runtime")
return runtime
"#;
    let uri = temp.uri_for("src/main.tua");

    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\nout = 'build'\n",
    );
    temp.write("src/main.tua", source);
    temp.write("build/runtime.lua", "return { hp = 10 }\n");

    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, source),
        completion_request(2, &uri, source, "typeof(require(\"run"),
        completion_request(3, &uri, source, "runtime: Runtime = require(\"run"),
    ]);

    assert_completion_labels(&output, 2, ["runtime"]);
    assert_completion_labels(&output, 3, ["runtime"]);
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn watched_output_modules_update_snapshot_backed_completion_inventory() {
    let temp = TempProject::new("watched-output-module-completion");
    let source = "return require(\"wat\")\n";
    let uri = temp.uri_for("src/main.tua");
    let module_uri = temp.uri_for("build/watched.lua");
    let mut server = TestServer::new();

    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\nout = 'build'\n",
    );
    temp.write("src/main.tua", source);
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    server.send(completion_request(2, &uri, source, "wat"));

    assert_completion_labels(server.output(), 2, []);

    temp.write("build/watched.lua", "return {}\n");
    server.send(watched_files_changed([(&module_uri, 1)]));
    server.send(completion_request(3, &uri, source, "wat"));

    assert_completion_labels(server.output(), 3, ["watched"]);

    temp.remove("build/watched.lua");
    server.send(watched_files_changed([(&module_uri, 3)]));
    server.send(completion_request(4, &uri, source, "wat"));

    assert_completion_labels(server.output(), 4, []);
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn project_import_completion_is_scoped_to_the_active_workspace() {
    let game = TempProject::new("module-completion-game");
    let tools = TempProject::new("module-completion-tools");
    let source = "return require(\"fixture_\")\n";
    let game_uri = game.uri_for("src/main.tua");
    let tools_uri = tools.uri_for("src/main.lua");

    game.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    game.write("src/main.tua", source);
    game.write("src/fixture_player.luau", "return {}\n");
    tools.write("tua.toml", "source = \"src\"\n");
    tools.write("src/main.lua", source);
    tools.write("src/fixture_enemy.lua", "return {}\n");

    let output = run_messages(vec![
        initialize_with_workspace_folders(1, [game.uri(), tools.uri()]),
        did_open(&game_uri, source),
        did_open(&tools_uri, source),
        completion_request(2, &game_uri, source, "fixture_"),
        completion_request(3, &tools_uri, source, "fixture_"),
    ]);

    assert_completion_labels(&output, 2, ["fixture_player"]);
    assert_completion_labels(&output, 3, ["fixture_enemy"]);
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_indexes_sibling_modules_without_a_project_config() {
    let temp = TempProject::new("configless-module-completion");
    let source = "local player = require('pla')\nreturn player\n";
    let uri = temp.uri_for("main.lua");

    temp.write("main.lua", source);
    temp.write("player.lua", "return {}\n");
    temp.write("vendor/deep.lua", "return {}\n");

    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, source),
        completion_request(2, &uri, source, "require('pla"),
    ]);

    assert_completion_labels(&output, 2, ["player"]);
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn configless_completion_indexes_siblings_of_a_nested_open_document() {
    let temp = TempProject::new("configless-nested-module-completion");
    let source = "local player = require('game.player')\nreturn player.health\n";
    let provider = "return { health = 10 }\n";
    let uri = temp.uri_for("game/main.lua");
    let provider_uri = temp.uri_for("game/player.lua");
    let mut server = TestServer::new();

    temp.write("game/main.lua", source);
    temp.write("game/player.lua", provider);
    temp.write("other/deep.lua", "return {}\n");

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    server.send(completion_request(2, &uri, source, "game.pla"));

    assert_completion_labels(server.output(), 2, ["game.player"]);

    server.send(did_change_configuration(json!({})));
    server.send(completion_request(3, &uri, source, "game.pla"));

    assert_completion_labels(server.output(), 3, ["game.player"]);
    server.send(definition_request(4, &uri, source, "player.health", 7));
    assert_definition_text(server.output(), 4, &provider_uri, provider, "health");
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn closing_an_unsaved_document_removes_its_module_completion() {
    let temp = TempProject::new("unsaved-module-close-completion");
    let main_source = r#"local Ghost = require("gho")"#;
    let main_uri = temp.uri_for("src/main.tua");
    let ghost_uri = temp.uri_for("src/ghost.luau");
    let mut server = TestServer::new();

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", main_source);

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&main_uri, main_source));
    server.send(did_open(&ghost_uri, "return {}\n"));
    server.send(completion_request(2, &main_uri, main_source, "gho"));

    assert_completion_labels(server.output(), 2, ["ghost"]);

    server.send(did_close(&ghost_uri));
    server.send(completion_request(3, &main_uri, main_source, "gho"));

    assert_completion_labels(server.output(), 3, []);
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn identifier_completion_reuses_current_file_and_project_facts() {
    let temp = TempProject::new("identifier-completion-fast-path");
    let uri = temp.uri_for("src/main.tua");
    let source = "local outside_function = 1\nprint(ou)\nprint(out)\n";
    let mut server = TestServer::new();

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/other.luau", "return { value = 1 }\n");
    server.send(initialize_with_pull_diagnostics(1, temp.uri(), false));
    server.send(did_open(&uri, source));
    server.send(invoked_completion_request(3, &uri, source, "print(o"));
    server.send(invoked_completion_request(4, &uri, source, "print(out"));
    server.send(cache_stats_request(5));

    let outside_function = completion_with_label(server.output(), 3, "outside_function");
    assert!(
        outside_function.get("filterText").is_none(),
        "stale request positions inside the current identifier should keep label-based client filtering"
    );
    let outside_function = completion_with_label(server.output(), 4, "outside_function");
    assert!(
        outside_function.get("filterText").is_none(),
        "longer plain prefix matches should keep label-based client filtering"
    );

    assert_eq!(outside_function["detail"], "number");
    let cache = &response_with_id(server.output(), 5)["result"]["nativeLuau"]["sessions"];
    let metrics = &cache.as_object().unwrap().values().next().unwrap()["metrics"];
    assert_eq!(metrics["checkedModules"], json!([]));
    assert_eq!(metrics["validatedModules"], 0);
    assert_eq!(metrics["preparedSnapshotReused"], true);
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn triggered_field_completion_checks_only_the_open_document() {
    let temp = TempProject::new("field-completion-fast-path");
    let uri = temp.uri_for("src/main.tua");
    let source = "local value = table.\n";
    let mut server = TestServer::new();

    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'lua51'\n",
    );
    temp.write("src/other.luau", "return { value = 1 }\n");
    server.send(initialize_with_pull_diagnostics(1, temp.uri(), false));
    server.send(did_open(&uri, source));
    server.send(cache_stats_request(2));
    server.send(trigger_character_completion_request(
        3, &uri, source, "table.", ".",
    ));
    server.send(cache_stats_request(4));

    for label in ["concat", "insert", "maxn", "remove", "sort"] {
        completion_with_label(server.output(), 3, label);
    }

    let before = &response_with_id(server.output(), 2)["result"]["nativeLuau"]["sessions"];
    assert_eq!(before, &json!({}));
    let after = &response_with_id(server.output(), 4)["result"]["nativeLuau"]["sessions"];
    let metrics = &after.as_object().unwrap().values().next().unwrap()["metrics"];
    assert_eq!(
        metrics["checkedModules"],
        json!([temp.path.join("src/main.tua")])
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn invoked_structural_completion_survives_an_incomplete_provider_edit() {
    let temp = TempProject::new("contract-incomplete-invoked-completion");
    let main_uri = temp.uri_for("src/main.tua");
    let contracts_uri = temp.uri_for("src/contracts.luau");
    let contracts = "export type Updatable = { update: (Updatable, number) -> () }\nreturn {}\n";
    let broken = "export type Updatable = { update: (Updatable, string) ->\n";
    let valid = r#"local contracts = require("./contracts")
local function tick(value: contracts.Updatable, dt: number)
  value:update(dt)
end
return tick
"#;
    let incomplete = valid.replace("value:update(dt)", "value:up");
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/contracts.luau", contracts);

    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&contracts_uri, contracts));
    server.send(did_open(&main_uri, valid));
    server.send(invoked_completion_request(2, &main_uri, valid, "value:up"));
    server.send(did_change(&contracts_uri, broken, 2));
    server.send(did_change(&main_uri, &incomplete, 2));
    server.send(invoked_completion_request(
        3,
        &main_uri,
        &incomplete,
        "value:up",
    ));
    server.send(completion_request(4, &main_uri, &incomplete, "value:up"));

    assert_completion_labels(server.output(), 4, ["update"]);
    assert_completion_labels(server.output(), 3, ["update"]);
    for id in [2, 3, 4] {
        let item = completion_with_label(server.output(), id, "update");
        assert!(
            item["detail"]
                .as_str()
                .is_some_and(|detail| detail.contains("number")),
            "{item}"
        );
    }
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn imported_type_names_complete_in_annotations_and_incomplete_generic_arguments() {
    let temp = TempProject::new("structural-type-completion");
    let main_uri = temp.uri_for("src/main.tua");
    let bound_uri = temp.uri_for("src/bound.tua");
    let contracts = "export type Readable = { read: (Readable) -> string }\nreturn {}\n";
    let valid = r#"local contracts = require("./contracts")
local box: contracts.Readable = {
  read = function()
    return "box"
  end,
}
return box
"#;
    let incomplete = valid.replace("contracts.Readable", "contracts.Re");
    let incomplete_generic = r#"local contracts = require("./contracts")
type Wrapper<T> = { value: T }
type Box = Wrapper<contracts.Re"#;
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/contracts.luau", contracts);

    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&main_uri, valid));
    server.send(did_change(&main_uri, &incomplete, 2));
    server.send(completion_request(
        2,
        &main_uri,
        &incomplete,
        "local box: contracts.Re",
    ));
    server.send(did_open(&bound_uri, incomplete_generic));
    server.send(completion_request(
        3,
        &bound_uri,
        incomplete_generic,
        "Wrapper<contracts.Re",
    ));

    assert_completion_labels(server.output(), 2, ["Readable"]);
    assert_completion_labels(server.output(), 3, ["Readable"]);
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn generic_structural_constraint_survives_incomplete_function_edits() {
    let temp = TempProject::new("generic-contract-incomplete-completion");
    let main_uri = temp.uri_for("src/main.tua");
    let fresh_uri = temp.uri_for("src/fresh.luau");
    let valid = r#"type Readable = { read: (Readable) -> string }

local function inspect<T>(value: T & Readable)
  local output = value:read()
  return output
end

return inspect
"#;
    let incomplete = r#"type Readable = { read: (Readable) -> string }

local function inspect<T>(value: T & Readable)
  local output = value:
"#;
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");

    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&main_uri, valid));
    server.send(did_change(&main_uri, incomplete, 2));
    server.send(completion_request(
        2,
        &main_uri,
        incomplete,
        "output = value:",
    ));
    server.send(did_open(&fresh_uri, incomplete));
    server.send(completion_request(
        3,
        &fresh_uri,
        incomplete,
        "output = value:",
    ));

    assert_completion_labels(server.output(), 2, ["read"]);
    assert_completion_labels(server.output(), 3, ["read"]);
    for id in [2, 3] {
        assert_eq!(
            completion_with_label(server.output(), id, "read")["detail"],
            "(Readable) -> string"
        );
    }
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_survives_incomplete_colon_after_valid_open() {
    let uri = "file:///tmp/recovered-completion.luau";
    let valid = r#"local Account = {}
Account.__index = Account

function Account.deposit(self: { balance: number }, amount: number): number
  self.balance = self.balance + amount

  return self.balance
end

local account = setmetatable({ balance = 50 }, Account)
"#;
    let invalid = format!("{valid}account:\n");
    let mut server = TestServer::new();

    server.send(did_open(uri, valid));
    server.send(did_change(uri, &invalid, 2));
    server.send(completion_request(3, uri, &invalid, "account:"));

    completion_with_label(server.output(), 3, "deposit");
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn fast_completion_uses_last_valid_facts_while_an_unrelated_edit_is_incomplete() {
    let uri = "file:///tmp/recovered-fast-completion.luau";
    let valid = r#"type Player = {
  hp: number,
  name: string,
}

local player: Player = { hp = 100, name = "Ada" }
"#;
    let invalid = format!("{valid}local unfinished = (\nplayer.\nlocal nextPlayer: Pl\n");
    let mut server = TestServer::new();

    server.send(did_open(uri, valid));
    server.send(did_change(uri, &invalid, 2));
    server.send(trigger_character_completion_request(
        3, uri, &invalid, "player.", ".",
    ));
    server.send(completion_request(4, uri, &invalid, "local nextPlayer: Pl"));

    assert_completion_labels(server.output(), 3, ["hp", "name"]);
    completion_with_label(server.output(), 4, "Player");
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn type_errors_do_not_suppress_completion() {
    let uri = "file:///tmp/type-error-completion.luau";
    let source = r#"type Player = { hp: number }
local player: Player = { hp = "wrong" }
player.
"#;
    let mut server = TestServer::new();

    server.send(did_open(uri, source));
    server.send(trigger_character_completion_request(
        2, uri, source, "player.", ".",
    ));

    assert_completion_labels(server.output(), 2, ["hp"]);
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_returns_lua_doc_tags_types_and_snippets() {
    let uri = "file:///tmp/doc-completion.luau";
    let source = r#"type Player = { hp: number }
---
local function damage(player: Player, amount: number): Player
  return { hp = player.hp - amount }
end
---@p
---@param player PlSuffix
"#;
    let mut document_function = completion_request(4, uri, source, "---\nlocal function damage");
    document_function["params"]["position"] =
        lsp_position_with_offset(source, "---\nlocal function damage", 3);
    let output = run_messages(vec![
        initialize_with_completion_label_details(100),
        did_open(uri, source),
        completion_request(2, uri, source, "---@p"),
        completion_request(3, uri, source, "---@param player Pl"),
        document_function,
    ]);

    for tag in ["param", "type", "deprecated"] {
        completion_with_label(&output, 2, tag);
    }
    for name in ["Player", "SpritePlayer"] {
        let alias = completion_with_label(&output, 3, name);
        assert_eq!(alias["kind"], 8);
        assert_eq!(alias["textEdit"]["newText"], name);
        assert_eq!(range_text(source, &alias["textEdit"]["range"]), "PlSuffix");
    }
    let snippet = completion_with_label(&output, 4, "document function");

    assert_eq!(snippet["kind"], 15);
    assert_eq!(snippet["insertTextFormat"], 2);
    assert_eq!(
        snippet["textEdit"]["newText"],
        "---@param player Player ${1:description}\n---@param amount number ${2:description}\n---@return Player ${3:description}"
    );
}
#[test]
fn lua_doc_annotation_completion_works_for_lua_documents() {
    let uri = "file:///tmp/doc-completion.lua";
    let source = r#"---@alias Player { hp: number }
---@return Pl
local function makePlayer()
end
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        completion_request(2, uri, source, "---@return Pl"),
    ]);

    assert_completion_labels(&output, 2, ["Player", "SpritePlayer"]);
}

#[cfg(feature = "luau-migration-spike")]
#[test]
fn native_annotation_tags_use_current_comment_tokens_during_incomplete_edits() {
    let source = "local text = [=[\n---@ge\n---@cast phantom string\n]=]\n\
                  ---@para\n---@param amount\nlocal function hit(amount)\n";
    for suffix in ["tua", "luau", "lua"] {
        let project = TempProject::new("native-editor-annotation-tags");
        project.write("tua.toml", "language = \"luau\"\nsource = \"src\"\n");
        let path = format!("src/annotations.{suffix}");
        project.write(&path, source);
        let uri = project.uri_for(&path);
        let output = run_messages(vec![
            initialize_with_root(1, project.uri()),
            did_open(&uri, source),
            completion_request(2, &uri, source, "---@para"),
            hover_request(3, &uri, source, "param amount"),
            completion_request(4, &uri, source, "---@ge"),
            hover_request(5, &uri, source, "cast phantom"),
        ]);
        let param = completion_with_label(&output, 2, "param");
        assert_eq!(
            param["textEdit"],
            json!({"range":{"start":{"line":4,"character":4},
                           "end":{"line":4,"character":8}},"newText":"param"})
        );
        assert!(param["documentation"]["value"].is_string());
        assert_hover_contains(&output, 3, "---@param");
        assert_completion_labels(&output, 4, []);
        let string_hover = response_with_id(&output, 5);
        assert!(string_hover.get("error").is_none(), "{string_hover}");
        assert!(
            !string_hover["result"]["contents"]["value"]
                .as_str()
                .is_some_and(|contents| contents.contains("---@cast")),
            "{string_hover}"
        );
    }
}

#[cfg(feature = "luau-migration-spike")]
#[test]
fn adopted_stock_lua_doc_completion_uses_current_authored_alias_names() {
    let project = TempProject::new("native-editor-annotation-types");
    project.write("tua.toml", "language = \"luau\"\nsource = \"src\"\n");
    let source = "--[=[\n---@alias Planet number\n]=]\n\
                  ---@alias Player { hp: number }\n---@return Pl\nlocal function make()\nend\n";
    let edited = source.replace("Player {", "Playable {");
    project.write("src/types.lua", source);
    let uri = project.uri_for("src/types.lua");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send_without_drain(did_open(&uri, source));
    server.send_without_drain(completion_request(2, &uri, source, "---@return Pl"));
    server.send_without_drain(did_change(&uri, &edited, 2));
    server.send_without_drain(completion_request(3, &uri, &edited, "---@return Pl"));
    let output = server.output();
    for id in [2, 3] {
        let reply = response_with_id(output, id);
        assert!(reply["result"]["items"].is_array(), "{reply}");
    }
    assert_completion_labels(output, 2, ["Player", "SpritePlayer"]);
    assert_completion_labels(output, 3, ["Playable", "SpritePlayer"]);
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_is_quiet_for_any_and_unknown_field_receivers() {
    let temp = TempProject::new("quiet-field-completion");
    let uri = temp.uri_for("src/main.tua");
    let source = r#"local payload: any = {}
local any_field = payload.value
local unknown_field = missing.value
"#;
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", source);
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, source),
        completion_request(2, &uri, source, "payload."),
        completion_request(3, &uri, source, "missing."),
    ]);

    assert_completion_labels(&output, 2, []);
    assert_completion_labels(&output, 3, []);
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_returns_lua_and_love_items() {
    let uri = "file:///tmp/lua-completion.luau";
    let source = r#"local player = image "assets/player.png"
local value = math.si
local draw = love.graphics.pr
player:setFilter("")
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        completion_request(2, uri, source, "math.si"),
        completion_request(3, uri, source, "love.graphics.pr"),
        completion_request(4, uri, source, "setFilter(\""),
    ]);

    assert_completion_labels(&output, 4, ["linear", "nearest"]);
    for name in ["sin", "sign", "asin"] {
        let math = completion_with_label(&output, 2, name);
        assert_eq!(math["kind"], 3);
        assert_eq!(range_text(source, &math["textEdit"]["range"]), "si");
        assert_eq!(math["textEdit"]["newText"], name);
    }
    for name in ["print", "printf", "present", "newSpriteBatch"] {
        let graphics = completion_with_label(&output, 3, name);
        assert_eq!(graphics["kind"], 3);
        assert_eq!(range_text(source, &graphics["textEdit"]["range"]), "pr");
        assert_eq!(graphics["textEdit"]["newText"], name);
    }
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_returns_love_function_call_snippets_from_signatures() {
    let project = TempProject::new("love-function-snippet");
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'love11-luajit'\n",
    );
    let uri = project.uri_for("src/main.luau");
    let source = "local drawCircle = love.graphics.cir\n";
    project.write("src/main.luau", source);
    let mut server = TestServer::new();

    server.send(initialize_with_root_and_completion_label_details(
        1,
        project.uri(),
    ));
    server.send(did_open(&uri, source));
    server.send(completion_request(2, &uri, source, "love.graphics.cir"));

    let matching = completion_labels(server.output(), 2)
        .into_iter()
        .filter(|label| label.starts_with("cir"))
        .collect::<Vec<_>>();
    assert_eq!(matching, ["circle"]);
    let circle = completion_with_label(server.output(), 2, "circle");

    assert_eq!(circle["kind"], 3);
    assert_eq!(
        circle["labelDetails"]["description"],
        "function love.graphics.circle(mode: DrawMode, x: number, y: number, radius: number)"
    );
    assert_eq!(circle["insertTextFormat"], 2);
    assert_eq!(
        circle["textEdit"]["newText"],
        r#"circle("${1|fill,line|}", ${2:x}, ${3:y}, ${4:radius})$0"#
    );
    assert_eq!(range_text(source, &circle["textEdit"]["range"]), "cir");

    server.send(completion_resolve_request(3, circle));
    let resolved = &response_with_id(server.output(), 3)["result"];

    assert!(resolved["documentation"]["value"]
        .as_str()
        .expect("documentation should be a string")
        .contains("[Open LOVE wiki](https://love2d.org/wiki/love.graphics.circle)"));

    let shadowed = r#"local love = { graphics = { circle = function(radius: number) return radius end } }
local drawCircle = love.graphics.cir
"#;
    server.send(did_change(&uri, shadowed, 2));
    server.send(completion_request(4, &uri, shadowed, "love.graphics.cir"));
    let circle = completion_with_label(server.output(), 4, "circle");
    assert!(circle.get("labelDetails").is_none());
    assert_eq!(circle["textEdit"]["newText"], "circle($0)");
    server.send(completion_resolve_request(5, circle));
    assert!(response_with_id(server.output(), 5)["result"]
        .get("documentation")
        .is_none());

    let existing_call = "love.graphics.cir(\"fill\", 1, 2, 3)\n";
    server.send(did_change(&uri, existing_call, 3));
    server.send(completion_request(
        6,
        &uri,
        existing_call,
        "love.graphics.cir",
    ));
    let circle = completion_with_label(server.output(), 6, "circle");
    assert_eq!(circle["textEdit"]["newText"], "circle");
    assert!(circle.get("insertTextFormat").is_none());
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_recovers_love_enum_values_for_typoed_string_arguments() {
    let project = TempProject::new("love-draw-mode-completion");
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'love11-luajit'\n",
    );
    let uri = project.uri_for("src/main.tua");
    let source = r#"function love.update(dt)
  love.graphics.circle(
    "fillter",
    100,
    100,
    2
  )
end
"#;
    project.write("src/main.tua", source);
    let output = run_messages(vec![
        initialize_with_root(1, project.uri()),
        did_open(&uri, source),
        completion_request(2, &uri, source, "\"fillter"),
    ]);

    assert_completion_labels(&output, 2, ["fill", "line"]);
    let fill = completion_with_label(&output, 2, "fill");
    assert_eq!(fill["filterText"], "\"fillter\"");
    assert_eq!(fill["textEdit"]["newText"], "\"fill\"");
    assert_eq!(
        range_text(source, &fill["textEdit"]["range"]),
        "\"fillter\""
    );
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_returns_signal_event_names_in_string_arguments() {
    let project = TempProject::new("adopted-signal-event-completion");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let source = r#"
local events = signal()
events:on("player.hit", function() end)
events:emit("pla")
"#;
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, project.uri()),
        did_open(&uri, source),
        completion_request(2, &uri, source, "events:emit(\"pla"),
    ]);

    assert_completion_labels(&output, 2, ["player.hit"]);
    let edit = &completion_with_label(&output, 2, "player.hit")["textEdit"];
    assert_eq!(range_text(source, &edit["range"]), "pla");
    assert_eq!(edit["newText"], "player.hit");
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_returns_generated_love_api_enum_and_type_items() {
    let uri = "file:///tmp/generated-love-api-completion.luau";
    let source = r#"local file = love.filesystem.newFile("save.txt")
local method = file.op
love.graphics.setBlendMode("scr")
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        completion_request(2, uri, source, "file.op"),
        completion_request(3, uri, source, "\"scr"),
    ]);

    for label in ["open", "isOpen"] {
        let method = completion_with_label(&output, 2, label);
        assert_eq!(method["kind"], 3);
        assert_eq!(method["textEdit"]["newText"], label);
        assert_eq!(range_text(source, &method["textEdit"]["range"]), "op");
    }
    let screen = completion_with_label(&output, 3, "screen");
    assert_eq!(screen["textEdit"]["newText"], "\"screen\"");
    assert_eq!(range_text(source, &screen["textEdit"]["range"]), "\"scr\"");
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_sort_text_preserves_server_ranking() {
    let uri = "file:///tmp/ranked-completion.luau";
    let source = r#"local rankFar = 1
local rankNear = 2
local value = ra
local angle = math.si
return value, angle
"#;
    let output = run_messages(vec![
        initialize_with_completion_label_details(100),
        did_open(uri, source),
        invoked_completion_request(2, uri, source, "local value = ra"),
        completion_request(3, uri, source, "math.si"),
    ]);
    let labels = completion_labels(&output, 2);
    assert_eq!(&labels[..2], ["rankNear", "rankFar"]);
    let near = completion_with_label(&output, 2, "rankNear");
    let far = completion_with_label(&output, 2, "rankFar");
    assert!(near["sortText"].as_str().unwrap() < far["sortText"].as_str().unwrap());
    assert_eq!(near["detail"], "number");
    assert_eq!(far["detail"], "number");
    assert_eq!(range_text(source, &near["textEdit"]["range"]), "ra");
    let sin = completion_with_label(&output, 3, "sin");
    assert_eq!(sin["kind"], 3);
    assert_eq!(sin["insertTextFormat"], 2);
    assert_eq!(sin["textEdit"]["newText"], "sin($0)");
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_returns_love_callback_snippet_and_conf_fields() {
    let temp = TempProject::new("love-callback-completion");
    temp.write(
        "tua.toml",
        "language = \"luau\"\nsource = \"src\"\ntarget = \"love11-luajit\"\n",
    );
    let callback_uri = temp.uri_for("src/main.tua");
    let callback_source = "function love.up\n";
    let generated_callback_uri = temp.uri_for("src/drag.luau");
    let generated_callback_source = "function love.file\n";
    let conf_uri = temp.uri_for("src/conf.tua");
    let conf_source = r#"function love.conf(t)
  local title = t.window.ti
end
"#;
    let mut server = TestServer::new();
    server.send(initialize_with_root_and_completion_label_details(
        100,
        temp.uri(),
    ));
    for message in [
        did_open(&callback_uri, callback_source),
        did_open(&generated_callback_uri, generated_callback_source),
        did_open(&conf_uri, conf_source),
        completion_request(2, &callback_uri, callback_source, "love.up"),
        completion_request(
            3,
            &generated_callback_uri,
            generated_callback_source,
            "love.file",
        ),
        completion_request(4, &conf_uri, conf_source, "t.window.ti"),
    ] {
        server.send(message);
    }
    let callback = completion_with_label(server.output(), 2, "update");
    let edit = &callback["textEdit"];
    assert_eq!(edit["newText"], "update(dt)\n  $0\nend");
    assert_eq!(range_text(callback_source, &edit["range"]), "up");
    assert_eq!(callback["insertTextFormat"], 2);
    let filedropped = completion_with_label(server.output(), 3, "filedropped");
    let edit = &filedropped["textEdit"];
    assert_eq!(edit["newText"], "filedropped(file)\n  $0\nend");
    assert_eq!(
        range_text(generated_callback_source, &edit["range"]),
        "file"
    );
    assert_eq!(filedropped["insertTextFormat"], 2);
    let title = completion_with_label(server.output(), 4, "title");
    assert_eq!(title["detail"], "string?");
    assert_eq!(range_text(conf_source, &title["textEdit"]["range"]), "ti");

    server.send(completion_resolve_request(5, filedropped));
    assert!(
        response_with_id(server.output(), 5)["result"]["documentation"]["value"]
            .as_str()
            .unwrap_or_default()
            .contains("The unopened File object")
    );

    let existing = "function love.up(dt)\n  print(dt)\nend\n";
    server.send(did_change(&callback_uri, existing, 2));
    server.send(completion_request(6, &callback_uri, existing, "love.up"));
    let callback = completion_with_label(server.output(), 6, "update");
    assert_eq!(callback["textEdit"]["newText"], "update");
    assert!(callback["insertTextFormat"].is_null());

    let bare = "function love.\n";
    server.send(did_change(&callback_uri, bare, 3));
    server.send(completion_request(7, &callback_uri, bare, "love."));
    let callback = completion_with_label(server.output(), 7, "update");
    assert_eq!(callback["insertText"], "update(dt)\n  $0\nend");

    let shadowed = "local love = {}\nfunction love.up\n";
    server.send(did_change(&callback_uri, shadowed, 4));
    server.send(completion_request(8, &callback_uri, shadowed, "love.up"));
    assert!(!completion_labels(server.output(), 8).contains(&"update"));

    let partial_arguments = "function love.up(\n";
    server.send(did_change(&callback_uri, partial_arguments, 5));
    server.send(completion_request(
        9,
        &callback_uri,
        partial_arguments,
        "love.up",
    ));
    let callback = completion_with_label(server.output(), 9, "update");
    assert_eq!(callback["textEdit"]["newText"], "update");
    assert!(callback["insertTextFormat"].is_null());
}
#[cfg(feature = "luau-migration-spike")]
#[test]
fn adopted_stock_member_prefix_preserves_diagnostics_and_resolves_completion() {
    let project = TempProject::new("adopted-stock-member-prefix");
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'lua51'\n",
    );
    let source = "local value = math.si\nreturn value\n";
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(&uri, source));
    server.send(completion_request(2, &uri, source, "math.si"));
    let sin = completion_with_label(server.output(), 2, "sin");
    assert_eq!(range_text(source, &sin["textEdit"]["range"]), "si");
    assert_eq!(sin["textEdit"]["newText"], "sin");
    server.send(completion_resolve_request(3, sin));
    let resolved = &response_with_id(server.output(), 3)["result"];
    assert_eq!(resolved["label"], "sin");
    assert!(resolved["detail"]
        .as_str()
        .is_some_and(|detail| detail.contains("number")));

    server.send(text_document_diagnostic_request(4, &uri));
    let diagnostics = &response_with_id(server.output(), 4)["result"]["items"];
    assert!(
        diagnostics.as_array().unwrap().iter().any(|diagnostic| {
            diagnostic["code"] == "TL2010" && range_text(source, &diagnostic["range"]) == "si"
        }),
        "{diagnostics}"
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_items_can_be_resolved_for_documentation() {
    let uri = "file:///tmp/resolve-completion.luau";
    let source = "local value = math.si\n";
    let mut server = TestServer::new();

    server.send(initialize_with_completion_label_details(1));
    server.send(did_open(uri, source));
    server.send(completion_request(2, uri, source, "math.si"));

    let sin = completion_with_label(server.output(), 2, "sin");
    assert_eq!(sin["data"]["uri"], uri);
    assert_eq!(sin["data"]["label"], "sin");
    assert_eq!(sin["data"]["tuaNativeCompletion"], true);
    assert_eq!(sin["kind"], 3);
    assert_eq!(sin["detail"], "@checked (number) -> number");
    assert!(sin.get("documentation").is_none());
    assert!(sin["data"].get("documentation").is_none());

    server.send(completion_resolve_request(3, sin.clone()));
    let resolved = &response_with_id(server.output(), 3)["result"];
    for field in ["label", "detail", "sortText", "textEdit", "data"] {
        assert_eq!(resolved[field], sin[field]);
    }
    assert_eq!(
        resolved["documentation"],
        json!({
            "kind": "markdown",
            "value": "Returns the sine."
        })
    );
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_resolve_uses_latest_snapshot_after_edits() {
    let uri = "file:///tmp/resolve-after-edit.luau";
    let source = "--- First description.\nlocal function damage(amount: number)\n  return amount\nend\nlocal call = dam\n";
    let edited = source.replace("First description.", "Updated description.");
    let mut server = TestServer::new();

    server.send(did_open(uri, source));
    server.send(completion_request(2, uri, source, "call = dam"));
    let old = completion_with_label(server.output(), 2, "damage");
    server.send(did_change(uri, &edited, 2));
    server.send(completion_resolve_request(3, old));
    assert_eq!(
        response_with_id(server.output(), 3)["error"]["code"],
        -32801
    );

    server.send(completion_request(4, uri, &edited, "call = dam"));
    let fresh = completion_with_label(server.output(), 4, "damage");
    server.send(completion_resolve_request(5, fresh));
    let resolved = &response_with_id(server.output(), 5)["result"];
    assert_eq!(resolved["documentation"]["value"], "Updated description.");
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_resolve_enriches_project_symbols_and_snippets() {
    let uri = "file:///tmp/resolve-project-symbols.luau";
    let source = r#"type Player = { hp: number }
local score = 1

--- Apply damage to the player.
local function damage(player: Player): Player
  return player
end

local typed: Pl = nil
local value = sco
local call = dam
---
local function heal(player: Player, amount: number): (Player, number)
  return player, amount
end
"#;
    let mut server = TestServer::new();

    server.send(initialize_with_completion_label_details(1));
    server.send(did_open(uri, source));
    server.send(completion_request(2, uri, source, "typed: Pl"));
    server.send(completion_request(3, uri, source, "value = sco"));
    server.send(completion_request(4, uri, source, "call = dam"));
    let mut document_function = completion_request(5, uri, source, "---\nlocal function heal");
    document_function["params"]["position"] =
        lsp_position_with_offset(source, "---\nlocal function heal", 3);
    server.send(document_function);

    let alias = completion_with_label(server.output(), 2, "Player");
    let local = completion_with_label(server.output(), 3, "score");
    let function = completion_with_label(server.output(), 4, "damage");
    let snippet = completion_with_label(server.output(), 5, "document function");

    assert_eq!(alias["kind"], 8);
    assert_eq!(local["kind"], 6);
    assert_eq!(function["kind"], 3);
    assert_eq!(snippet["kind"], 15);
    assert_eq!(range_text(source, &snippet["textEdit"]["range"]), "---");
    assert_eq!(
        snippet["textEdit"]["newText"],
        concat!(
            "---@param player Player ${1:description}\n",
            "---@param amount number ${2:description}\n",
            "---@return Player, number ${3:description}",
        )
    );
    assert!(function.get("documentation").is_none());
    assert!(snippet.get("documentation").is_none());

    server.send(completion_resolve_request(6, alias));
    server.send(completion_resolve_request(7, local));
    server.send(completion_resolve_request(8, function));
    server.send(completion_resolve_request(9, snippet));

    let alias = response_with_id(server.output(), 6);
    let local = response_with_id(server.output(), 7);
    let function = response_with_id(server.output(), 8);
    let snippet = response_with_id(server.output(), 9);

    assert_eq!(alias["result"]["detail"], "Player");
    assert_eq!(local["result"]["detail"], "number");
    assert_eq!(function["result"]["detail"], "(Player) -> Player");
    assert_eq!(
        function["result"]["documentation"]["value"],
        "Apply damage to the player."
    );
    assert_eq!(snippet["result"]["detail"], "LuaDoc function documentation");
    assert_eq!(snippet["result"]["insertTextFormat"], 2);
    assert!(snippet["result"]["documentation"]["value"]
        .as_str()
        .expect("snippet documentation should be a string")
        .contains("description placeholders"));
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_returns_auto_imported_exported_functions() {
    let temp = TempProject::new("auto-import-completion");
    let main = "local made = make\n";
    let player = r#"local function createPlayer(name: string)
  return { name = name }
end

local function makePrivate()
  return false
end

return {
  makePlayer = createPlayer,
  hidden = makePrivate(),
}
"#;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/player.tua", player);

    let main_uri = temp.uri_for("src/main.tua");
    let module_path = tua_core::normalize_path(temp.path.join("src/player.tua"));
    let mut server = TestServer::new();

    server.send(initialize_with_root_and_completion_label_details(
        1,
        temp.uri(),
    ));
    server.send(did_open(&main_uri, main));
    server.send(completion_request(2, &main_uri, main, "make"));

    let completion = completion_with_label(server.output(), 2, "makePlayer");
    assert!(!completion_labels(server.output(), 2).contains(&"makePrivate"));

    assert_eq!(completion["kind"], 3);
    assert_eq!(completion["textEdit"]["newText"], "Player.makePlayer");
    assert_eq!(completion["data"]["sourceModule"], "player");
    assert_eq!(
        completion["data"]["modulePath"],
        module_path.to_string_lossy().as_ref()
    );
    assert_eq!(
        completion["labelDetails"]["description"],
        "auto import from player: (name: string) -> { name: string }"
    );
    assert!(completion.get("detail").is_none());
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_auto_imports_exported_types_in_type_positions() {
    let temp = TempProject::new("type-auto-import-completion");
    let main = "local player: Pla = { name = \"Ada\", health = 100 }\nreturn player\n";

    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'lua51'\n",
    );
    temp.write("src/main.tua", main);
    temp.write(
        "src/types.d.tua",
        r#"export type Player = { name: string, health: number }
local function interface(): { Player: Player }
  error("analysis-only")
end
return interface()
"#,
    );
    temp.write(
        "src/player.tua",
        "local function PlayerFactory()\n  return {}\nend\nreturn { PlayerFactory = PlayerFactory }\n",
    );

    let main_uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_root_and_completion_label_details(
        1,
        temp.uri(),
    ));
    server.send(did_open(&main_uri, main));
    server.send(completion_request(2, &main_uri, main, "Pla"));

    let completion = completion_with_label(server.output(), 2, "Player");
    let labels = completion_labels(server.output(), 2);
    assert!(!labels.contains(&"PlayerFactory"));
    assert_eq!(completion["textEdit"]["newText"], "Player");
    assert_eq!(range_text(main, &completion["textEdit"]["range"]), "Pla");
    assert_eq!(completion["data"]["sourceModule"], "./types");
    assert_eq!(
        completion["labelDetails"]["description"],
        "Import type from ./types"
    );

    server.send(completion_resolve_request(3, completion));
    let resolved = &response_with_id(server.output(), 3)["result"];
    assert_eq!(
        resolved["additionalTextEdits"][0]["newText"],
        "type Player = index<typeof(require(\"./types\")), \"Player\">\n"
    );
    assert_eq!(
        resolved["additionalTextEdits"][0]["range"],
        json!({
            "start": { "line": 0, "character": 0 },
            "end": { "line": 0, "character": 0 }
        })
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_extends_or_reuses_existing_type_imports() {
    let temp = TempProject::new("type-auto-import-existing");
    let named = r#"type Room = index<typeof(require("./rooms")), "Room">
local room: Room = { number = 7 }
local player: Pla = { name = "Ada" }
return room, player
"#;
    let namespaced = r#"local Shared = require("./models")
local player: Pla = { name = "Ada" }
return Shared.version, player
"#;

    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'lua51'\n",
    );
    temp.write(
        "src/rooms.d.luau",
        "export type Room = { number: number }\nlocal function interface(): { Room: Room }\n  error('analysis-only')\nend\nreturn interface()\n",
    );
    temp.write(
        "src/types.d.tua",
        "export type Player = { name: string }\nlocal function interface(): { Player: Player }\n  error('analysis-only')\nend\nreturn interface()\n",
    );
    temp.write(
        "src/models.luau",
        "export type Player = { name: string }\nreturn { version = 1 }\n",
    );
    temp.write("src/named.tua", named);
    temp.write("src/namespaced.tua", namespaced);

    let named_uri = temp.uri_for("src/named.tua");
    let namespace_uri = temp.uri_for("src/namespaced.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&named_uri, named));
    server.send(completion_request(2, &named_uri, named, "Pla"));
    let named_completion = completion_with_label(server.output(), 2, "Player");
    server.send(completion_resolve_request(3, named_completion));
    let named_resolved = &response_with_id(server.output(), 3)["result"];
    assert_eq!(named_resolved["textEdit"]["newText"], "Player");
    assert_eq!(
        named_resolved["additionalTextEdits"][0]["newText"],
        "type Player = index<typeof(require(\"./types\")), \"Player\">\n"
    );

    server.send(did_open(&namespace_uri, namespaced));
    server.send(completion_request(4, &namespace_uri, namespaced, "Pla"));
    let reply = &response_with_id(server.output(), 4)["result"]["items"];
    let namespace_completion = reply
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["label"] == "Player" && item["textEdit"]["newText"] == "Shared.Player")
        .unwrap()
        .clone();
    server.send(completion_resolve_request(5, namespace_completion));
    let namespace_resolved = &response_with_id(server.output(), 5)["result"];
    assert_eq!(namespace_resolved["textEdit"]["newText"], "Shared.Player");
    assert_eq!(
        range_text(namespaced, &namespace_resolved["textEdit"]["range"]),
        "Pla"
    );
    assert!(namespace_resolved.get("additionalTextEdits").is_none());
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_auto_imports_reexported_type_aliases() {
    let temp = TempProject::new("type-auto-import-reexport");
    let main = "local player: Her = { name = \"Ada\" }\nreturn player\n";

    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'lua51'\n",
    );
    temp.write("src/main.tua", main);
    temp.write(
        "src/models.d.tua",
        r#"export type Player = { name: string }
local function interface(): { Player: Player }
  error("analysis-only")
end
return interface()
"#,
    );
    temp.write(
        "src/api.d.tua",
        r#"export type Hero = index<typeof(require("./models")), "Player">
local function interface(): { Hero: Hero }
  error("analysis-only")
end
return interface()
"#,
    );

    let main_uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&main_uri, main));
    server.send(completion_request(2, &main_uri, main, "Her"));

    let completion = completion_with_label(server.output(), 2, "Hero");
    assert_eq!(completion["data"]["sourceModule"], "./api");
    server.send(completion_resolve_request(3, completion));
    let resolved = &response_with_id(server.output(), 3)["result"];
    assert_eq!(resolved["textEdit"]["newText"], "Hero");
    assert_eq!(range_text(main, &resolved["textEdit"]["range"]), "Her");
    assert_eq!(
        resolved["additionalTextEdits"][0]["newText"],
        "type Hero = index<typeof(require(\"./api\")), \"Hero\">\n"
    );
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_skips_auto_imports_for_single_character_prefixes() {
    let temp = TempProject::new("auto-import-short-prefix");
    let main = "local made = m\n";
    let player = r#"local function makePlayer(name: string)
  return { name = name }
end

return {
  makePlayer = makePlayer,
}
"#;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/player.tua", player);

    let main_uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root_and_completion_label_details(
        1,
        temp.uri(),
    ));
    server.send(did_open(&main_uri, main));
    server.send(completion_request(2, &main_uri, main, "m"));

    let labels = completion_labels(server.output(), 2);

    assert!(
        !labels.contains(&"makePlayer"),
        "single-character prefixes should not include auto-import candidates: {labels:?}"
    );
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_resolve_adds_child_import_once() {
    let temp = TempProject::new("auto-import-resolve");
    let main = r#"--!strict
local Setup = require("./setup")

local Player = Setup
local made = make
return Player, made
"#
    .replace('\n', "\r\n");
    let player = r#"---Creates a player.
local function makePlayer(name: string)
  return { name = name }
end

return {
  makePlayer = makePlayer,
}
"#;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", &main);
    temp.write("src/player.tua", player);
    temp.write("src/setup.luau", "return {}\n");

    let main_uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&main_uri, &main));
    server.send(completion_request(2, &main_uri, &main, "make"));

    let completion = completion_with_label(server.output(), 2, "makePlayer");

    server.send(completion_resolve_request(3, completion));

    let resolved = &response_with_id(server.output(), 3)["result"];

    assert_eq!(resolved["textEdit"]["newText"], "PlayerModule.makePlayer");
    assert_eq!(range_text(&main, &resolved["textEdit"]["range"]), "make");
    assert_eq!(
        resolved["detail"],
        "auto import from player: (name: string) -> { name: string }"
    );
    assert_eq!(resolved["additionalTextEdits"].as_array().unwrap().len(), 1);
    assert_eq!(
        resolved["additionalTextEdits"][0]["newText"],
        "local PlayerModule = require(\"./player\")\r\n"
    );
    assert_eq!(
        resolved["additionalTextEdits"][0]["range"],
        json!({
            "start": { "line": 2, "character": 0 },
            "end": { "line": 2, "character": 0 }
        })
    );
    assert_eq!(resolved["documentation"]["value"], "Creates a player.");
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_resolve_uses_project_import_for_parent_modules() {
    let temp = TempProject::new("auto-import-parent-module");
    let main = "local made = make\n";
    let player = r#"local function makePlayer(name: string)
  return { name = name }
end

return {
  makePlayer = makePlayer,
}
"#;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/player.tua", player);

    let main_uri = temp.uri_for("src/systems/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&main_uri, main));
    server.send(completion_request(2, &main_uri, main, "make"));

    let completion = completion_with_label(server.output(), 2, "makePlayer");

    server.send(completion_resolve_request(3, completion));

    let resolved = &response_with_id(server.output(), 3)["result"];

    assert_eq!(
        resolved["additionalTextEdits"][0]["newText"],
        "local Player = require(\"player\")\n"
    );
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_reuses_existing_require_alias_for_auto_import() {
    let temp = TempProject::new("auto-import-existing-alias");
    let main = r#"local Functions = require("./player")

local made = make("Ada")
return made
"#;
    let player = r#"local function makePlayer(name: string)
  return { name = name }
end

return {
  makePlayer = makePlayer,
  version = 1,
}
"#;

    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'lua51'\n",
    );
    temp.write("src/main.tua", main);
    temp.write("src/player.luau", player);

    let main_uri = temp.uri_for("src/main.tua");
    let provider_uri = temp.uri_for("src/player.luau");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&main_uri, main));
    server.send(completion_request(2, &main_uri, main, "make"));

    let completion = completion_with_label(server.output(), 2, "makePlayer");

    assert_eq!(completion["textEdit"]["newText"], "Functions.makePlayer");
    assert_eq!(range_text(main, &completion["textEdit"]["range"]), "make");
    assert_eq!(completion["kind"], 3);

    server.send(completion_resolve_request(3, completion));

    let resolved = &response_with_id(server.output(), 3)["result"];

    assert_eq!(resolved["textEdit"]["newText"], "Functions.makePlayer");
    assert!(resolved.get("additionalTextEdits").is_none());

    let shadowed = r#"local Functions = require("./player")
do
  local Functions = { ignored = true }
  local made = make("Ada")
  print(Functions, made)
end
return Functions
"#;
    server.send(did_change(&main_uri, shadowed, 2));
    server.send(completion_request(4, &main_uri, shadowed, "make"));
    assert!(!completion_labels(server.output(), 4).contains(&"makePlayer"));

    let reassigned = main.replace("\n\nlocal made", "\nFunctions = {}\n\nlocal made");
    server.send(did_change(&main_uri, &reassigned, 3));
    server.send(completion_request(5, &main_uri, &reassigned, "make"));
    assert!(!completion_labels(server.output(), 5).contains(&"makePlayer"));

    server.send(did_open(&provider_uri, player));
    let updated = player.replace("makePlayer", "makeEnemy");
    server.send(did_change(&provider_uri, &updated, 2));
    server.send(did_change(&main_uri, main, 4));
    server.send(completion_request(6, &main_uri, main, "make"));
    assert!(!completion_labels(server.output(), 6).contains(&"makePlayer"));
    let enemy = completion_with_label(server.output(), 6, "makeEnemy");
    assert_eq!(enemy["textEdit"]["newText"], "Functions.makeEnemy");

    let narrowed = main.replace(
        "local Functions =",
        "local Functions: { version: number } =",
    );
    server.send(did_change(&main_uri, &narrowed, 5));
    server.send(completion_request(7, &main_uri, &narrowed, "make"));
    assert!(!completion_labels(server.output(), 7).contains(&"makeEnemy"));
}
#[test]
#[cfg(not(feature = "luau-migration-spike"))]
fn completion_reuses_existing_import_alias_for_auto_import() {
    let temp = TempProject::new("auto-import-existing-import-alias");
    let main = r#"local Functions = import("./player")

local made = make
"#;
    let player = r#"local function makePlayer(name: string)
  return { name = name }
end

return {
  makePlayer = makePlayer,
}
"#;

    temp.write("tua.toml", "source = \"src\"\n");
    temp.write("src/player.tua", player);

    let main_uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&main_uri, main));
    server.send(completion_request(2, &main_uri, main, "make"));

    let completion = completion_with_label(server.output(), 2, "makePlayer");

    assert_eq!(completion["insertText"], "Functions.makePlayer");

    server.send(completion_resolve_request(3, completion));

    let resolved = &response_with_id(server.output(), 3)["result"];

    assert_eq!(resolved["insertText"], "Functions.makePlayer");
    assert!(resolved.get("additionalTextEdits").is_none());
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_returns_fields_from_required_modules() {
    let temp = TempProject::new("required-module-completion");
    let source = r#"local audio = require("audio")
return audio.play("effect.ogg")
"#;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", source);
    let provider = r#"---@deprecated use newPlay
---@param source string audio source
---@return boolean success flag
local function play(source)
    return true
end

return {
    play = play,
    volume = 1,
}
"#;
    temp.write("src/audio.lua", provider);

    let uri = temp.uri_for("src/main.tua");
    let provider_uri = temp.uri_for("src/audio.lua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    server.send(completion_request(2, &uri, source, "audio."));

    let mut labels = completion_labels(server.output(), 2);
    labels.sort_unstable();
    assert_eq!(labels, ["play", "volume"]);
    let play = completion_with_label(server.output(), 2, "play");
    assert_eq!(play["detail"], "(string) -> boolean");
    assert!(play.get("documentation").is_none());
    assert_eq!(play["tags"], json!([1]));

    server.send(completion_resolve_request(3, play));
    let resolved = &response_with_id(server.output(), 3)["result"];
    assert_eq!(resolved["detail"], "(string) -> boolean");
    assert_eq!(resolved["kind"], 3);
    assert_eq!(resolved["tags"], json!([1]));
    let documentation = resolved["documentation"]["value"]
        .as_str()
        .expect("documentation should be a string");
    for text in ["use newPlay", "audio source", "success flag"] {
        assert!(documentation.contains(text), "{documentation}");
    }
    server.send(definition_request(4, &uri, source, "audio.play", 6));
    assert_definition_text(server.output(), 4, &provider_uri, provider, "play");

    server.send(did_open(&provider_uri, provider));
    let edited_provider = provider.replace("audio source", "sound asset path");
    server.send(did_change(&provider_uri, &edited_provider, 2));
    server.send(completion_request(5, &uri, source, "audio."));
    let play = completion_with_label(server.output(), 5, "play");
    server.send(completion_resolve_request(6, play));
    let documentation = response_with_id(server.output(), 6)["result"]["documentation"]["value"]
        .as_str()
        .unwrap();
    assert!(documentation.contains("sound asset path"));
    assert!(!documentation.contains("audio source"));

    let local_source = "local audio = { play = function() return true end }\nreturn audio.play()\n";
    server.send(did_change(&uri, local_source, 2));
    server.send(completion_request(7, &uri, local_source, "audio."));
    let play = completion_with_label(server.output(), 7, "play");
    assert!(play.get("tags").is_none());
    server.send(completion_resolve_request(8, play));
    let resolved = &response_with_id(server.output(), 8)["result"];
    assert!(resolved.get("documentation").is_none());
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn triggered_required_module_completion_uses_open_export_snapshot() {
    let temp = TempProject::new("open-required-module-completion");
    let main = "local audio = require(\"audio\")\nlocal value = audio.\n";
    let disk_audio = "return { play = function() end }\n";
    let open_audio = "return { play = function() end, pause = function() end }\n";
    let main_uri = temp.uri_for("src/main.tua");
    let audio_uri = temp.uri_for("src/audio.luau");
    let mut server = TestServer::new();

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", main);
    temp.write("src/audio.luau", disk_audio);
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&audio_uri, open_audio));
    server.send(did_open(&main_uri, main));
    server.send(trigger_character_completion_request(
        2, &main_uri, main, "audio.", ".",
    ));

    let mut labels = completion_labels(server.output(), 2);
    labels.sort_unstable();
    assert_eq!(labels, ["pause", "play"]);
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_and_local_hover_use_project_types_in_incomplete_documents() {
    let temp = TempProject::new("project-type-completion-incomplete");
    let source = r#"local LuaDocTypes = require("lua_doc_types")

local enemyFromLuaDocModule: LuaDocTypes.Enemy = {
  h
}

local a = enemyFromLuaDocModule
a.
local copied = enemyFromLuaDocModule
"#;
    let lua_doc_types = r#"---@class Enemy
---@field hp number
---@field name string
---@field type 'friendly' | 'mad'
local Enemy = {}

return {
  Enemy = Enemy,
}
"#;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", source);
    temp.write("src/lua_doc_types.lua", lua_doc_types);

    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    server.send(completion_request(2, &uri, source, "  h"));
    server.send(completion_request(3, &uri, source, "a."));
    server.send(hover_request(4, &uri, source, "enemyFromLuaDocModule\n"));

    let key = completion_with_label(server.output(), 2, "hp");
    assert_eq!(completion_labels(server.output(), 2)[0], "hp");
    assert_eq!(range_text(source, &key["textEdit"]["range"]), "h");
    assert_eq!(key["detail"], "number");
    assert_completion_labels(server.output(), 3, ["hp", "name", "type"]);
    assert_hover_contains(server.output(), 4, "enemyFromLuaDocModule: Enemy");
    for (member, expected) in [
        ("hp", "number"),
        ("name", "string"),
        ("type", "\"friendly\" | \"mad\""),
    ] {
        assert_eq!(
            completion_with_label(server.output(), 3, member)["detail"],
            expected
        );
    }
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_and_definition_use_imported_function_return_alias_fields() {
    let fixture = Fixture::parse(
        r#"-- file: tua.toml
language = "luau"
source = "src"
-- file: src/main.tua
local Functions = require("functions")

local makePlayer = Functions.makePlayer
local player = makePlayer("static import")
local direct = Functions.makePlayer("direct import")
local hp = player.h
local directHp = direct.h
local usage = player.hp
-- file: src/functions.luau
type Player = {
  name: string,
  hp: number,
  alive: boolean?,
}

local function makePlayer(name: string): Player
  return {
    name = name,
    hp = 100,
    alive = true,
  }
end

return {
  makePlayer = makePlayer,
}
"#,
    );
    let temp = fixture
        .write_to_temp("imported-return-alias-fields")
        .expect("fixture should write");
    let main = fixture.source("src/main.tua");
    let functions = fixture.source("src/functions.luau");

    let main_uri = path_uri(&temp.join("src/main.tua"));
    let functions_uri = path_uri(&temp.join("src/functions.luau"));
    let output = run_messages(vec![
        initialize_with_root(1, path_uri(temp.path())),
        did_open(&main_uri, main),
        completion_request(2, &main_uri, main, "player."),
        completion_request(3, &main_uri, main, "direct."),
        definition_request(4, &main_uri, main, "player.hp", "player.".len()),
    ]);

    assert_eq!(completion_with_label(&output, 2, "hp")["detail"], "number");
    assert_eq!(
        completion_with_label(&output, 2, "name")["detail"],
        "string"
    );
    assert_eq!(completion_with_label(&output, 3, "hp")["detail"], "number");
    assert_definition_text(&output, 4, &functions_uri, functions, "hp");
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_recovers_imported_function_return_alias_fields_while_typing() {
    let fixture = Fixture::parse(
        r#"-- file: tua.toml
language = "luau"
source = "src"
-- file: src/main.tua
local Functions = require("functions")

local makePlayer = Functions.makePlayer
local player = makePlayer("static import")
local hp = player.
-- file: src/functions.luau
type Player = {
  name: string,
  hp: number,
}

local function makePlayer(name: string): Player
  return {
    name = name,
    hp = 100,
  }
end

return {
  makePlayer = makePlayer,
}
"#,
    );
    let temp = fixture
        .write_to_temp("imported-return-alias-fields-recovery")
        .expect("fixture should write");
    let main = fixture.source("src/main.tua");

    let main_uri = path_uri(&temp.join("src/main.tua"));
    let output = run_messages(vec![
        initialize_with_root(1, path_uri(temp.path())),
        did_open(&main_uri, main),
        completion_request(2, &main_uri, main, "player."),
    ]);

    assert_eq!(completion_with_label(&output, 2, "hp")["detail"], "number");
    assert_eq!(
        completion_with_label(&output, 2, "name")["detail"],
        "string"
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_uses_exported_ecs_component_payloads_for_world_get() {
    let fixture = Fixture::parse(
        r#"-- file: tua.toml
language = "luau"
source = "src"

[ecs]
enabled = true
-- file: src/main.tua
local ECS = require("ecs_state")
local velocity = ECS.world:get(ECS.player, ECS.VelocityComponent)
if velocity then
  local speed = velocity.
end
-- file: src/ecs_state.tua
local VelocityComponent = ecs.component("Velocity", { x = "number", y = "number" })
local world = ecs.world()
local player = world:create()

return {
  world = world,
  player = player,
  VelocityComponent = VelocityComponent,
}
"#,
    );
    let temp = fixture
        .write_to_temp("exported-ecs-component-payload-completion")
        .expect("fixture should write");
    let main = fixture.source("src/main.tua");
    let uri = path_uri(&temp.join("src/main.tua"));
    for guarded in [
        main.to_owned(),
        main.replace("if velocity then", "if false then\nelseif velocity then"),
        main.replace("if velocity then", "while velocity do"),
    ] {
        let mut server = LspServer::default();
        let output: Vec<_> = vec![
            initialize_with_root(1, path_uri(temp.path())),
            did_open(&uri, main),
            did_change(&uri, &guarded, 2),
            completion_request(2, &uri, &guarded, "velocity."),
            hover_request(3, &uri, &guarded, "velocity ="),
            did_change(&uri, &guarded.replace("velocity.", "velocity.x"), 3),
            did_change(&uri, &guarded, 4),
            completion_request(4, &uri, &guarded, "velocity."),
        ]
        .into_iter()
        .flat_map(|message| server.handle_message(message).unwrap_or_default())
        .collect();
        assert_completion_labels(&output, 2, ["x", "y"]);
        assert_hover_contains(&output, 3, "velocity: { x: number, y: number }?");
        assert_completion_labels(&output, 4, ["x", "y"]);
    }
    let unguarded = main.replace("if velocity then", "if velocity then\nelse");
    let output = run_messages(vec![
        initialize_with_root(1, path_uri(temp.path())),
        did_open(&uri, &unguarded),
        completion_request(2, &uri, &unguarded, "velocity."),
    ]);
    assert_completion_labels(&output, 2, []);
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_uses_inferred_unannotated_lua_factory_returns() {
    let fixture = Fixture::parse(
        r#"-- file: tua.toml
language = "luau"
source = "src"
-- file: src/main.tua
local Player = require("player")
local player = Player.new("Ada")
local value = player.
-- file: src/player.lua
local Player = {}
Player.__index = Player

function Player.new(name)
  return setmetatable({ name = name, x = 0, active = true }, Player)
end

function Player:update(dt)
  self.x = self.x + dt
end

return Player
"#,
    );
    let temp = fixture
        .write_to_temp("inferred-lua-factory-completion")
        .expect("fixture should write");
    let main = fixture.source("src/main.tua");
    let uri = path_uri(&temp.join("src/main.tua"));
    let complete = main.replace("local value = player.", "local value = player.x");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(
        1,
        path_uri(temp.path()),
        false,
    ));
    server.send(did_open(&uri, main));
    server.send(completion_request(2, &uri, main, "player."));
    server.send(did_change(&uri, &complete, 2));
    server.send(hover_request(3, &uri, &complete, "value ="));

    let mut labels = completion_labels(server.output(), 2);
    labels.sort_unstable();
    assert_eq!(labels, ["__index", "active", "name", "new", "update", "x"]);
    assert_hover_contains(server.output(), 3, "value: number");
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn inferred_factory_forwarder_keeps_record_members_across_files_and_edits() {
    let fixture = Fixture::parse(
        r#"-- file: tua.toml
language = "luau"
source = "src"
-- file: src/agent.luau
local Agent = {}

function Agent.new()
  local agent = { health = 100 }

  function agent.takeDamage(amount: number)
    agent.health -= amount
  end

  return agent
end

return { Agent = Agent }
-- file: src/factory.tua
local Agent = require("agent").Agent
local function spawn()
  return Agent.new()
end
return { spawn = spawn }
-- file: src/service.luau
local factory = require("./factory")
local function current()
  return factory.spawn()
end
return { current = current }
-- file: src/main.tua
local service = require("./service")
local agent = service.current()
agent.
"#,
    );
    let temp = fixture
        .write_to_temp("inferred-record-forwarder-lsp")
        .expect("fixture should write");
    let main = fixture.source("src/main.tua");
    let agent = fixture.source("src/agent.luau");
    let updated_agent = agent.replace("health = 100", "health = 100, name = \"pilot\"");
    let main_uri = path_uri(&temp.join("src/main.tua"));
    let agent_uri = path_uri(&temp.join("src/agent.luau"));
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, path_uri(temp.path())));
    server.send(did_open(&agent_uri, agent));
    server.send(did_open(&main_uri, main));
    server.send(hover_request(2, &main_uri, main, "agent ="));
    server.send(completion_request(3, &main_uri, main, "agent."));
    assert_hover_contains(server.output(), 2, "health: number");
    let mut initial = completion_labels(server.output(), 3);
    initial.sort_unstable();
    assert_eq!(initial, ["health", "takeDamage"]);

    server.send(did_change(&agent_uri, &updated_agent, 2));
    server.send(completion_request(4, &main_uri, main, "agent."));
    let after_edit = completion_labels(server.output(), 4);
    for member in ["health", "name", "takeDamage"] {
        assert!(after_edit.contains(&member), "{after_edit:?}");
    }
    assert_eq!(
        completion_with_label(server.output(), 4, "name")["detail"],
        "string"
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn imported_module_completion_keeps_numeric_fields_inside_callback() {
    let fixture = Fixture::parse(
        r#"-- file: tua.toml
language = "luau"
source = "src"
target = "love11-luajit"
-- file: src/world.luau
local WIDTH = 2400
local HEIGHT = 1600
local M = { width = WIDTH, height = HEIGHT, stars = {}, meteors = {}, spawnTimer = 0 }
function M.reset()
  M.stars = {}
  M.meteors = {}
  M.spawnTimer = 0
end
function M.update(dt: number)
  M.spawnTimer -= dt
end
return M
-- file: src/main.tua
local world = require("world")
function love.load()
  world.reset()
end
print(world.width)
"#,
    );
    let temp = fixture
        .write_to_temp("imported-numeric-fields-lsp")
        .unwrap();
    let main = fixture.source("src/main.tua");
    let edited = main.replace("world.reset()", "world.");
    let main_uri = path_uri(&temp.join("src/main.tua"));
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, path_uri(temp.path())));
    let world = fixture.source("src/world.luau");
    let world_uri = path_uri(&temp.join("src/world.luau"));
    server.send(did_open(&world_uri, world));
    server.send(did_open(&main_uri, main));
    server.send(did_change(&main_uri, &edited, 2));
    server.send(completion_request(2, &main_uri, &edited, "world."));
    let mut labels = completion_labels(server.output(), 2);
    labels.sort_unstable();
    assert_eq!(
        labels,
        [
            "height",
            "meteors",
            "reset",
            "spawnTimer",
            "stars",
            "update",
            "width",
        ],
    );
    for field in ["height", "spawnTimer", "width"] {
        assert_eq!(
            completion_with_label(server.output(), 2, field)["detail"],
            "number"
        );
    }
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_recovers_unsaved_event_callback_member_inside_call() {
    let fixture = Fixture::parse(
        r#"-- file: tua.toml
language = "luau"
source = "src"
-- file: src/events.tua
return { combat = signal() }
-- file: src/emitter.luau
local Events = require("events")
Events.combat:emit("hit", { amount = 12 })
-- file: src/main.tua
local Events = require("events")
Events.combat:on("hit", function(payload)
  print(payload.amount)
end)
"#,
    );
    let temp = fixture.write_to_temp("event-edit-completion").unwrap();
    let main = fixture.source("src/main.tua");
    let edited = main.replace("payload.amount", "payload.");
    let uri = path_uri(&temp.join("src/main.tua"));
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, path_uri(temp.path())));
    server.send(did_open(&uri, main));
    server.send(did_change(&uri, &edited, 2));
    server.send(completion_request(2, &uri, &edited, "payload."));
    assert_completion_labels(server.output(), 2, ["amount"]);
    assert_eq!(
        completion_with_label(server.output(), 2, "amount")["detail"],
        "number"
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_uses_declared_record_payload_after_two_hop_import_and_edit() {
    let fixture = Fixture::parse(
        r#"-- file: tua.toml
language = "luau"
source = "src"
-- file: src/events.tua
local bus = signal()
bus:declare("hit", function(payload: { position: { x: number, y: number } }) end)
return { bus = bus }
-- file: src/facade.tua
local Events = require("events")
return Events
-- file: src/main.tua
local Events = require("facade")
Events.bus:on("hit", function(payload)
  print(payload.position.x)
end)
"#,
    );
    let temp = fixture
        .write_to_temp("declared-event-payload-completion")
        .unwrap();
    let main = fixture.source("src/main.tua");
    let edited = main.replace("payload.position.x", "payload.");
    let uri = path_uri(&temp.join("src/main.tua"));
    let output = run_messages(vec![
        initialize_with_root(1, path_uri(temp.path())),
        did_open(&uri, main),
        did_change(&uri, &edited, 2),
        completion_request(2, &uri, &edited, "payload."),
    ]);
    assert_completion_labels(&output, 2, ["position"]);
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn devex_event_field_hover_and_empty_body_edit_preserve_context() {
    let fixture = Fixture::parse(
        r#"-- file: tua.toml
language = "luau"
source = "src"
-- file: src/events.tua
return { combat = signal() }
-- file: src/emitter.tua
local Events = require("events")
Events.combat:emit("hit", { amount = 12 })
-- file: src/main.tua
local Events = require("events")
Events.combat:on("hit", function(payload)
  print(payload.amount)
end)
"#,
    );
    let temp = fixture.write_to_temp("devex-empty-callback").unwrap();
    let main = fixture.source("src/main.tua");
    let edited = main.replace("print(payload.amount)", "payload.");
    let uri = path_uri(&temp.join("src/main.tua"));
    let output = run_messages(vec![
        initialize_with_root(1, path_uri(temp.path())),
        did_open(&uri, main),
        hover_request(2, &uri, main, "amount)"),
    ]);
    assert_hover_contains(&output, 2, "amount: number");
    let range = &response_with_id(&output, 2)["result"]["range"];
    assert_eq!(range_text(main, range), "amount");
    let output = run_messages(vec![
        initialize_with_root(1, path_uri(temp.path())),
        did_open(&uri, main),
        did_change(&uri, &edited, 2),
        completion_request(3, &uri, &edited, "payload."),
    ]);
    assert_completion_labels(&output, 3, ["amount"]);
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn structural_parameter_completion_survives_unsaved_partial_access() {
    let uri = "file:///tmp/structural-parameter.luau";
    let source = r#"type Item = { dead: boolean }

local function inspect(item: Item)
  print(item.dead)
end

return inspect
"#;
    let edited = source.replace("item.dead", "item.");
    let output = run_messages(vec![
        did_open(uri, source),
        did_change(uri, &edited, 2),
        completion_request(2, uri, &edited, "item."),
    ]);
    assert_completion_labels(&output, 2, ["dead"]);
    assert_eq!(
        completion_with_label(&output, 2, "dead")["detail"],
        "boolean"
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn completion_recovers_indexed_record_receivers_in_unsaved_buffers() {
    let project = TempProject::new("standalone-indexed-record-completion");
    let workspace = TempProject::new("standalone-indexed-record-unrelated-workspace");
    let initial = "local items = { { speed = 7 } }\nprint(items[1].speed)\n";
    let source = initial.replace(".speed", ".");
    project.write("main.luau", initial);
    let uri = project.uri_for("main.luau");
    let output = run_messages(vec![
        initialize_with_root(1, workspace.uri()),
        did_open(&uri, initial),
        did_change(&uri, &source, 2),
        completion_request(2, &uri, &source, "items[1]."),
    ]);
    assert_completion_labels(&output, 2, ["speed"]);
    assert_eq!(
        completion_with_label(&output, 2, "speed")["detail"],
        "number"
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn invoked_completion_keeps_project_autoimports_and_resolve_edits() {
    let temp = TempProject::new("invoked-auto-import-parity");
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write(
        "src/player.luau",
        "local function makePlayer(): number\n  return 7\nend\nreturn { makePlayer = makePlayer }\n",
    );
    let source = "local made = make()\nreturn made\n";
    temp.write("src/main.tua", source);
    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    for (id, trigger) in [(2, None), (3, Some(1)), (4, Some(3))] {
        let mut request = completion_request(id, &uri, source, "make");
        if let Some(trigger) = trigger {
            request["params"]["context"] = json!({ "triggerKind": trigger });
        }
        server.send(request);
        let item = completion_with_label(server.output(), id, "makePlayer");
        assert_eq!(item["textEdit"]["newText"], "Player.makePlayer");
        assert_eq!(range_text(source, &item["textEdit"]["range"]), "make");
        server.send(completion_resolve_request(id + 10, item));
        let resolved = &response_with_id(server.output(), id + 10)["result"];
        let edits = resolved["additionalTextEdits"].as_array().unwrap();
        assert_eq!(edits.len(), 1);
        assert_eq!(
            edits[0]["newText"],
            "local Player = require(\"./player\")\n"
        );
    }
}

#[test]
fn completion_negotiates_snippets_on_initial_and_resolved_items() {
    let project = TempProject::new("adopted-snippet-capability");
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'love11-luajit'\n",
    );
    let source = "love.graphics.rec\n";
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    for support in [None, Some(false), Some(true)] {
        let mut server = TestServer::new();
        let mut init = initialize_with_root_and_completion_label_details(1, project.uri());
        init["params"]["capabilities"]["textDocument"]["completion"]["completionItem"]
            .as_object_mut()
            .unwrap()
            .remove("snippetSupport");
        if let Some(support) = support {
            init["params"]["capabilities"]["textDocument"]["completion"]["completionItem"]
                ["snippetSupport"] = json!(support);
        }
        server.send(init);
        server.send(did_open(&uri, source));
        server.send(completion_request(2, &uri, source, "love.graphics.rec"));
        let item = completion_with_label(server.output(), 2, "rectangle");
        if support == Some(true) {
            assert_eq!(item["insertTextFormat"], 2);
        } else {
            assert!(item.get("insertTextFormat").is_none());
            assert_eq!(item["textEdit"]["newText"], "rectangle");
        }
        server.send(completion_resolve_request(3, item));
        let resolved = &response_with_id(server.output(), 3)["result"];
        assert_eq!(
            resolved.get("insertTextFormat").is_some(),
            support == Some(true)
        );
    }
}
