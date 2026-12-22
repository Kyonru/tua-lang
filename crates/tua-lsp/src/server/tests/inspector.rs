use super::*;

const INSPECTOR_PROJECT: &str =
    "language = \"luau\"\nsource = \"src\"\ntarget = \"love11-luajit\"\n";

#[test]
fn inspector_returns_source_linked_behavior_tree_nodes() {
    let temp = TempProject::new("behavior-tree-inspector");
    let source = r#"local tree = BehaviorTree.new()
tree:setRoot(BehaviorTree.selector({
  BehaviorTree.condition(function(actor) return actor.ready end),
  BehaviorTree.sequence({ BehaviorTree.wait(0.2), fallback }),
}))
"#;
    temp.write("tua.toml", INSPECTOR_PROJECT);
    temp.write("src/ai.tua", source);
    let uri = temp.uri_for("src/ai.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, source),
        inspector_request(2, &uri, None),
        inspector_request(3, &uri, Some(lsp_position_after(source, "local tr"))),
    ]);
    let tree = &response_with_id(&output, 2)["result"]["items"][0];
    assert_eq!(tree["kind"], "behaviorTree");
    assert_eq!(tree["name"], "tree");
    assert_eq!(tree["truncated"], false);
    assert_eq!(tree["root"]["kind"], "selector");
    assert_eq!(tree["root"]["children"][0]["kind"], "condition");
    assert_eq!(tree["root"]["children"][1]["kind"], "sequence");
    assert_eq!(
        tree["root"]["children"][1]["children"][1]["kind"],
        "dynamic"
    );
    assert_eq!(tree["root"]["children"][0]["range"]["start"]["line"], 2);
    assert_eq!(
        response_with_id(&output, 3)["result"]["items"][0]["name"],
        "tree"
    );
}

#[test]
fn inspector_returns_compiler_backed_sprite_metadata_and_diagnostics() {
    let temp = TempProject::new("sprite-inspector");
    let source = r#"local Player = spriteSheet({
  image = "assets/player.png",
  frame = { width = 16, height = 16, left = 2, top = 4, border = 1 },
  origin = { x = 8, y = 16 },
  animations = {
    idle = {
      frames = {
        { from = 0, to = 1, row = 1 },
        { from = 0, to = 1, row = 2 },
      },
      origin = { x = 7, y = 15 },
      fps = 8,
      markers = { { frame = 1, name = "step" } },
      metadata = {
        { origin = { x = 7, y = 15 }, sourceWidth = 16, sourceHeight = 16 },
        { origin = { x = 8, y = 14 }, trimX = 1, trimY = 2, sourceWidth = 18, sourceHeight = 20 },
        { origin = { x = 7, y = 15 }, sourceWidth = 16, sourceHeight = 16 },
        { origin = { x = 7, y = 15 }, sourceWidth = 16, sourceHeight = 16 },
      },
    },
    idle = {
      from = 4,
      to = 2,
      frame = { width = 8, height = 12, left = 6, top = 10, border = 2 },
      durations = 0.25,
      onLoop = "pauseAtEnd",
    },
  },
})
local selected = Player
"#;

    temp.write("tua.toml", INSPECTOR_PROJECT);
    temp.write("src/sprites.tua", source);
    temp.write("src/assets/player.png", "placeholder");

    let uri = temp.uri_for("src/sprites.tua");
    let image_uri = temp.uri_for("src/assets/player.png");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, source),
        inspector_request(2, &uri, None),
        inspector_request(3, &uri, Some(lsp_position_after(source, "selected = Pla"))),
    ]);
    let response = response_with_id(&output, 2);
    let sprite = &response["result"]["items"][0];

    assert_eq!(response["result"]["documentVersion"], 1);
    assert!(response["result"]["analysisRevision"].as_u64().is_some());
    assert_eq!(sprite["kind"], "spriteSheet");
    assert_eq!(sprite["name"], "Player");
    assert_eq!(sprite["image"]["path"], "assets/player.png");
    assert_eq!(sprite["image"]["uri"], image_uri);
    assert_eq!(sprite["image"]["status"], "valid");
    assert_eq!(sprite["frame"]["width"], 16);
    assert_eq!(sprite["frame"]["height"], 16);
    assert_eq!(sprite["frame"]["left"], 2);
    assert_eq!(sprite["frame"]["top"], 4);
    assert_eq!(sprite["frame"]["border"], 1);
    assert_eq!(sprite["origin"]["x"], 8);
    assert_eq!(sprite["origin"]["y"], 16);
    assert_eq!(sprite["animations"][0]["name"], "idle");
    assert_eq!(sprite["animations"][0]["fps"], 8.0);
    assert_eq!(sprite["animations"][0]["row"], 1);
    assert_eq!(
        sprite["animations"][0]["frames"].as_array().map(Vec::len),
        Some(2)
    );
    assert_eq!(sprite["animations"][0]["frames"][1]["row"], 2);
    assert_eq!(sprite["animations"][0]["origin"]["x"], 7);
    assert_eq!(sprite["animations"][0]["durationValues"][0], 0.125);
    assert_eq!(sprite["animations"][0]["markers"][0]["name"], "step");
    assert_eq!(sprite["animations"][0]["metadata"][1]["trimX"], 1);
    assert_eq!(sprite["animations"][0]["metadata"][1]["trimY"], 2);
    assert_eq!(sprite["animations"][0]["metadata"][1]["sourceWidth"], 18);
    assert_eq!(sprite["animations"][1]["frame"]["width"], 8);
    assert_eq!(sprite["animations"][1]["frame"]["left"], 6);
    assert_eq!(sprite["animations"][1]["durations"], "0.25");
    assert_eq!(sprite["animations"][1]["onLoop"], "pauseAtEnd");
    assert_eq!(sprite["animations"][1]["loop"], false);

    let messages = sprite["diagnostics"]
        .as_array()
        .expect("sprite diagnostics should be an array")
        .iter()
        .filter_map(|diagnostic| diagnostic["message"].as_str())
        .collect::<Vec<_>>();

    assert!(messages
        .iter()
        .any(|message| message.contains("defined more than once")));
    assert!(messages
        .iter()
        .any(|message| message.contains("invalid frame range")));
    assert_eq!(
        response_with_id(&output, 3)["result"]["items"][0]["name"],
        "Player"
    );
}

#[test]
fn inspector_returns_source_linked_state_machine_graph_metadata() {
    let temp = TempProject::new("state-machine-inspector");
    let source = r#"local flow = stateMachine({
  initial = "idle",
  events = {
    { name = "start", from = "idle", to = "running" },
    { name = "reset", from = { "running", "paused" }, to = "idle" },
    { name = "stop", from = "*", to = "idle" },
  },
})
local selected = flow
"#;

    temp.write("tua.toml", INSPECTOR_PROJECT);
    temp.write("src/flow.tua", source);

    let uri = temp.uri_for("src/flow.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, source),
        inspector_request(2, &uri, None),
        inspector_request(3, &uri, Some(lsp_position_after(source, "selected = flo"))),
    ]);
    let response = response_with_id(&output, 2);
    let machine = response["result"]["items"]
        .as_array()
        .and_then(|items| items.iter().find(|item| item["kind"] == "stateMachine"))
        .expect("state machine inspection");

    assert_eq!(response["result"]["documentVersion"], 1);
    assert_eq!(machine["name"], "flow");
    assert_eq!(machine["initial"], "idle");
    assert_eq!(machine["states"][0]["name"], "idle");
    assert_eq!(machine["states"][0]["initial"], true);
    assert_eq!(machine["transitions"][0]["event"], "start");
    assert_eq!(machine["transitions"][0]["from"][0], "idle");
    assert_eq!(machine["transitions"][0]["to"], "running");
    assert_eq!(machine["transitions"][1]["from"][1], "paused");
    assert_eq!(machine["transitions"][2]["wildcardFrom"], true);
    assert!(machine["transitions"][0]["selectionRange"]["start"]["line"]
        .as_u64()
        .is_some());
    assert_eq!(
        response_with_id(&output, 3)["result"]["items"][0]["name"],
        "flow"
    );
}

#[test]
fn inspector_can_fall_back_to_all_state_machines_in_one_request() {
    let temp = TempProject::new("state-machine-inspector-fallback");
    let source = r#"local sprite = spriteSheet({})
local flow = stateMachine({ initial = "idle", events = {} })
local selected = flow
local unrelated = 42
"#;
    temp.write("tua.toml", INSPECTOR_PROJECT);
    temp.write("src/flow.tua", source);
    let uri = temp.uri_for("src/flow.tua");
    let mut unrelated =
        inspector_request(2, &uri, Some(lsp_position_after(source, "unrelated = 4")));
    unrelated["params"]["kind"] = json!("stateMachine");
    unrelated["params"]["fallbackToAll"] = json!(true);
    let mut selected =
        inspector_request(3, &uri, Some(lsp_position_after(source, "selected = flo")));
    selected["params"]["kind"] = json!("stateMachine");
    selected["params"]["fallbackToAll"] = json!(true);

    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, source),
        unrelated,
        selected,
    ]);
    let fallback = &response_with_id(&output, 2)["result"];
    assert_eq!(fallback["fallbackApplied"], true);
    assert_eq!(fallback["items"].as_array().unwrap().len(), 1);
    assert_eq!(fallback["items"][0]["name"], "flow");
    let focused = &response_with_id(&output, 3)["result"];
    assert_eq!(focused["fallbackApplied"], false);
    assert_eq!(focused["items"][0]["name"], "flow");
}

#[test]
fn dialogue_preview_uses_current_overlay_and_utf16_navigation() {
    let temp = TempProject::new("dialogue-preview");
    temp.write("tua.toml", "source = 'src'\n");
    let source = "@dialogue 1\n[start]\n// @id greeting\n: Hello %{name}\n// @id proceed\n-> 😀 Go [target:done]\n[done]\n// @id bye\n: Bye (end)\n";
    // Use plain authored text: placeholders require a declared binding.
    let source = source.replace("%{name}", "reader");
    temp.write("src/scene.tdialogue", &source);
    let uri = temp.uri_for("src/scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    let mut open = did_open(&uri, &source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    let request = |id| json!({"jsonrpc":"2.0", "id":id, "method":"tua/dialoguePreview", "params":{"textDocument":{"uri":uri}}});
    server.send(request(2));
    let result = &response_with_id(server.output(), 2)["result"];
    assert_eq!(result["documentVersion"], 1);
    assert_eq!(result["initialView"], "flow");
    assert_eq!(
        result["preview"]["sections"][0]["lines"][0]["text"],
        "Hello reader"
    );
    assert_eq!(result["preview"]["routes"][0]["target"], "done");
    assert_eq!(
        result["preview"]["routes"][0]["range"]["start"],
        json!({"line":5,"character":17})
    );
    server.send(did_change(&uri, "@dialogue 1\n[broken", 2));
    server.send(request(3));
    let result = &response_with_id(server.output(), 3)["result"];
    assert_eq!(result["documentVersion"], 2);
    assert!(result["preview"].is_null());
    server.send(did_change(&uri, &source.replace("Hello", "Welcome"), 3));
    server.send(request(4));
    let result = &response_with_id(server.output(), 4)["result"];
    assert_eq!(result["documentVersion"], 3);
    assert_eq!(
        result["preview"]["sections"][0]["lines"][0]["text"],
        "Welcome reader"
    );
}

#[test]
fn dialogue_preview_mock_is_opt_in_and_invalid_input_clears_results() {
    let temp = TempProject::new("dialogue-preview-mock");
    temp.write("tua.toml", "source = 'src'\n");
    let source = "@dialogue 1\n@context \"context\"\n[gate]\n@branch context.coins > 0 [target:gate] [else:gate]\n";
    temp.write("src/scene.tdialogue", source);
    let uri = temp.uri_for("src/scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    let request = |id, mock: Option<Value>| {
        let mut params = json!({"textDocument":{"uri":uri}});
        if let Some(mock) = mock {
            params["mockContext"] = mock;
        }
        json!({"jsonrpc":"2.0", "id":id, "method":"tua/dialoguePreview", "params":params})
    };
    server.send(request(2, None));
    let preview = &response_with_id(server.output(), 2)["result"]["preview"];
    assert!(preview["mock"].is_null());
    assert_eq!(
        serde_json::from_str::<Value>(preview["defaultMock"].as_str().unwrap()).unwrap(),
        json!({"context":{"coins":null},"locals":{},"args":{}})
    );
    server.send(request(3, Some(json!(r#"{"context":{"coins":2}}"#))));
    let result = &response_with_id(server.output(), 3)["result"];
    assert_eq!(result["preview"]["mock"]["conditions"][0]["value"], true);
    assert_eq!(result["preview"]["routes"].as_array().unwrap().len(), 2);
    server.send(request(4, Some(json!(r#"{"context":{"coins":"two"}}"#))));
    let result = &response_with_id(server.output(), 4)["result"];
    assert_eq!(
        result["preview"]["mock"]["conditions"][0]["error"],
        "ordered comparison needs numbers"
    );
    assert_eq!(
        result["preview"]["mock"]["conditions"][0]["range"]["start"]["line"],
        3
    );
    for (id, input) in [
        (5, json!("{")),
        (6, json!({})),
        (7, json!(" ".repeat(65_537))),
    ] {
        server.send(request(id, Some(input)));
        let result = &response_with_id(server.output(), id)["result"];
        assert!(result["mockError"].is_string());
        assert!(result["preview"]["mock"].is_null());
        assert_eq!(result["preview"]["routes"].as_array().unwrap().len(), 2);
    }
    server.send(request(8, None));
    assert!(response_with_id(server.output(), 8)["result"]["preview"]["mock"].is_null());
}

#[test]
fn dialogue_preview_mock_text_refreshes_and_preserves_authored_source() {
    let temp = TempProject::new("dialogue-preview-mock-text");
    temp.write("tua.toml", "source = 'src'\n");
    let source = "@dialogue 1\n[start]\n// @id hello\n: Hello %{name} (end)\n";
    temp.write("src/scene.tdialogue", source);
    let uri = temp.uri_for("src/scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    let request = |id, input| json!({"jsonrpc":"2.0", "id":id, "method":"tua/dialoguePreview", "params":{"textDocument":{"uri":uri},"mockContext":input}});
    server.send(request(2, r#"{"args":{"name":"Ada"}}"#));
    let result = &response_with_id(server.output(), 2)["result"];
    assert_eq!(
        result["preview"]["mock"]["text"]["texts"][0]["value"],
        "Hello Ada"
    );
    assert_eq!(
        result["preview"]["sections"][0]["lines"][0]["text"],
        "Hello %{name}"
    );
    server.send(did_change(&uri, &source.replace("Hello", "Welcome"), 2));
    server.send(request(3, r#"{"args":{"name":"<script>"}}"#));
    let result = &response_with_id(server.output(), 3)["result"];
    assert_eq!(result["documentVersion"], 2);
    assert_eq!(
        result["preview"]["mock"]["text"]["texts"][0]["value"],
        "Welcome <script>"
    );
    server.send(request(4, r#"{"args":{"name":null}}"#));
    let result = &response_with_id(server.output(), 4)["result"];
    assert!(result["mockError"].is_null());
    assert_eq!(
        serde_json::from_str::<Value>(result["preview"]["defaultMock"].as_str().unwrap()).unwrap(),
        json!({"context":{},"locals":{},"args":{"name":null}})
    );
    assert!(result["preview"]["mock"]["text"]["texts"][0]["value"].is_null());
    assert_eq!(
        result["preview"]["mock"]["text"]["texts"][0]["error"],
        "missing or invalid dialogue argument"
    );
    let bound = source.replace(
        "[start]",
        "@context \"context\"\n@bind name context.name\n[start]",
    );
    server.send(did_change(&uri, &bound, 3));
    server.send(request(5, "{}"));
    let result = &response_with_id(server.output(), 5)["result"];
    assert_eq!(
        result["preview"]["mock"]["text"]["bindingError"]["message"],
        "missing dialogue binding"
    );
    assert_eq!(
        result["preview"]["mock"]["text"]["bindingError"]["range"]["start"]["line"],
        2
    );
}

#[test]
fn dialogue_preview_keeps_overlay_versions_after_disk_deletion_and_recreation() {
    let temp = TempProject::new("dialogue-preview-disk-lifecycle");
    temp.write("tua.toml", "source = 'src'\n");
    let source = "@dialogue 1\n[start]\n// @id greeting\n: Original (end)\n";
    temp.write("src/scene.tdialogue", source);
    let uri = temp.uri_for("src/scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    let request = |id| json!({"jsonrpc":"2.0", "id":id, "method":"tua/dialoguePreview", "params":{"textDocument":{"uri":uri}}});
    temp.remove("src/scene.tdialogue");
    server.send(watched_files_changed([(&*uri, 3)]));
    server.send(did_change(&uri, &source.replace("Original", "Unsaved"), 2));
    server.send(request(2));
    let result = &response_with_id(server.output(), 2)["result"];
    assert_eq!(result["documentVersion"], 2);
    assert_eq!(
        result["preview"]["sections"][0]["lines"][0]["text"],
        "Unsaved"
    );
    temp.write(
        "src/scene.tdialogue",
        &source.replace("Original", "Recreated"),
    );
    server.send(watched_files_changed([(&*uri, 1)]));
    server.send(did_change(
        &uri,
        &source.replace("Original", "Still unsaved"),
        3,
    ));
    server.send(request(3));
    let result = &response_with_id(server.output(), 3)["result"];
    assert_eq!(result["documentVersion"], 3);
    assert_eq!(
        result["preview"]["sections"][0]["lines"][0]["text"],
        "Still unsaved"
    );
    server.send(did_close(&uri));
    server.send(request(4));
    let result = &response_with_id(server.output(), 4)["result"];
    assert!(result["documentVersion"].is_null());
    assert!(result["preview"].is_null());
    let recreated = std::fs::read_to_string(temp.path.join("src/scene.tdialogue")).unwrap();
    let mut reopen = did_open(&uri, &recreated);
    reopen["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(reopen);
    server.send(request(5));
    let result = &response_with_id(server.output(), 5)["result"];
    assert_eq!(result["documentVersion"], 1);
    assert_eq!(
        result["preview"]["sections"][0]["lines"][0]["text"],
        "Recreated"
    );
}

#[test]
fn dialogue_preview_character_literals_expressions_and_rich_mock_use_overlays() {
    let temp = TempProject::new("dialogue-preview-media");
    temp.write("nested/tua.toml", "source = 'src'\n");
    let cast = "local Guide = { name = 'Mara', portrait = 'assets/mara.png', expressions = { happy = { portrait = 'assets/happy.png' } } }\nreturn { Guide = Guide, Courier = { name = 'Ivo', portrait = 'ivo' } }\n";
    temp.write("nested/src/characters.lua", cast);
    let source = "@dialogue 1\n@text rich\n@characters Cast \"characters\"\n[start]\n// @id welcome\nCast.Guide: [em]Hello %{name}[/em][pause=0.2] (end)\n@expression happy\n";
    temp.write("nested/src/scene.tdialogue", source);
    let uri = temp.uri_for("nested/src/scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    assert!(server
        .server
        .analysis
        .is_luau_path(&crate::server::uri::path_from_uri(&uri)));
    let request = |id| json!({"jsonrpc":"2.0", "id":id, "method":"tua/dialoguePreview", "params":{"textDocument":{"uri":uri},"mockContext":r#"{"args":{"name":"[style=warning]<img>[/style]"}}"#}});
    server.send(request(2));
    let result = &response_with_id(server.output(), 2)["result"]["preview"];
    assert_eq!(
        result["sections"][0]["lines"][0]["character"]["name"], "Mara",
        "{result}"
    );
    assert_eq!(
        result["sections"][0]["lines"][0]["character"]["portrait"],
        "assets/happy.png"
    );
    assert_eq!(
        result["mock"]["text"]["texts"][0]["rich"][1]["text"],
        "[style=warning]<img>[/style]"
    );
    assert_eq!(
        result["mock"]["text"]["texts"][0]["rich"][1]["marks"],
        json!(["em"])
    );
    assert_eq!(
        result["sections"][0]["lines"][0]["rich"][2]["annotation"],
        "Pause 0.2s"
    );
    let cast_uri = temp.uri_for("nested/src/characters.lua");
    server.send(did_open(&cast_uri, cast));
    server.send(did_change(
        &cast_uri,
        &cast
            .replace("Mara", "Marina")
            .replace("assets/happy.png", "new.png"),
        2,
    ));
    server.send(request(3));
    let result = &response_with_id(server.output(), 3)["result"]["preview"];
    assert_eq!(
        result["sections"][0]["lines"][0]["character"]["name"],
        "Marina"
    );
    assert_eq!(
        result["sections"][0]["lines"][0]["character"]["portrait"],
        "new.png"
    );
    server.send(did_change(
        &uri,
        &source
            .replace("Cast.Guide", "Cast.Courier")
            .replace("@expression happy\n", ""),
        2,
    ));
    server.send(request(4));
    let result = &response_with_id(server.output(), 4)["result"]["preview"];
    assert_eq!(
        result["sections"][0]["lines"][0]["character"]["name"],
        "Ivo"
    );
    assert_eq!(
        result["sections"][0]["lines"][0]["character"]["portrait"],
        "ivo"
    );
}

#[test]
fn dialogue_presentation_edits_validate_checked_speakers() {
    let project = TempProject::new("dialogue-presentation-edit");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    project.write(
        "src/cast.tua",
        r#"return {
        Guide = {
            name = "Mara",
            portrait = "guide.png",
            expressions = { happy = { portrait = "happy.png" } },
            speech = Dialogue.speechProfile({
                sampleSet = "guide", pitchMin = 0.9, pitchMax = 1.1,
                variation = 0.2, gain = 0.4, minCueInterval = 0.05, cadence = "character",
            }),
        },
        Courier = { name = "Ivo" },
    }"#,
    );
    let source = "@dialogue 1\n@characters Cast \"cast\"\n[start]\n// @id hello\nCast.Guide: Welcome. (end)\n";
    project.write("src/scene.tdialogue", source);
    let uri = project.uri_for("src/scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    server.send(json!({"jsonrpc":"2.0","id":2,"method":"tua/dialoguePreview","params":{"textDocument":{"uri":uri}}}));
    let result = &response_with_id(server.output(), 2)["result"]["preview"];
    let guide = result["authoringSpeakers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == "Cast.Guide")
        .unwrap();
    assert_eq!(guide["speechProfile"]["compatible"], true, "{guide}");
    assert_eq!(guide["expressions"][0]["portrait"], "happy.png");
    let request = |id, speaker, expression, speech| {
        json!({
            "jsonrpc":"2.0","id":id,"method":"tua/dialogueGraphEdit","params":{
                "textDocument":{"uri":uri},"documentVersion":1,
                "edit":{"kind":"writeLine","section":"start","id":"hello","speaker":speaker,"text":"Welcome.",
                    "presentation":{"expression":expression,"speech":speech}}
            }
        })
    };
    server.send(request(3, "Cast.Guide", Some("happy"), Some("character")));
    assert!(
        response_with_id(server.output(), 3)["result"]["proposedText"]
            .as_str()
            .unwrap()
            .contains("@expression happy\n@speech character")
    );
    server.send(request(4, "Cast.Courier", Some("happy"), Some("character")));
    assert!(response_with_id(server.output(), 4)["error"]["message"]
        .as_str()
        .unwrap()
        .contains("checked expression"));
    server.send(request(5, "Cast.Courier", None, Some("character")));
    assert!(response_with_id(server.output(), 5)["error"]["message"]
        .as_str()
        .unwrap()
        .contains("typed speech profile"));
    server.send(request(6, "Cast.Courier", None, Some("off")));
    assert!(
        response_with_id(server.output(), 6)["result"]["proposedText"]
            .as_str()
            .unwrap()
            .contains("Cast.Courier: Welcome. (end)\n@speech off")
    );
    assert_eq!(
        std::fs::read_to_string(project.path.join("src/scene.tdialogue")).unwrap(),
        source
    );
}

#[test]
fn dialogue_voice_library_and_graph_edits_use_project_facts() {
    let project = TempProject::new("dialogue-voice-library");
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'love11-luajit'\n",
    );
    project.write("src/main.tua", "return 1");
    project.write("src/audio.tua", "return audioSystem({ cues = { greeting = { source = love.audio.newSource('assets/voice.wav', 'static') } } })");
    project.write(
        "src/shadow.tua",
        "local function audioSystem(x) return x end\nreturn audioSystem({ cues = { fake = {} } })",
    );
    project.write(
        "nested/tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'love11-luajit'\n",
    );
    project.write("nested/src/audio.tua", "return audioSystem({ cues = { foreign = { source = love.audio.newSource('foreign.wav', 'static') } } })");
    project.write("nested/src/scene.tdialogue", "@dialogue 1\n[start]\n// @id nested.line\n: Elsewhere. (end)\n@voice {\"cue\":\"foreign.voice\",\"sourceLocale\":\"en\",\"fallback\":\"silent\"}\n");
    let source = "@dialogue 1\n[start]\n// @id hello\n: Welcome. (end)\n@voice {\"cue\":\"harbor.greeting\",\"sourceLocale\":\"en\",\"fallback\":\"silent\"}\n";
    project.write("src/scene.tdialogue", source);
    let uri = project.uri_for("src/scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    let library = |id, version| {
        json!({"jsonrpc":"2.0","id":id,"method":"tua/dialogueProject","params":{
            "textDocument":{"uri":uri},"documentVersion":version,"voiceLibrary":{"includeAudio":true}
        }})
    };
    server.send(library(2, 1));
    let result = &response_with_id(server.output(), 2)["result"];
    assert_eq!(
        result["authored"],
        json!([{"cue":"harbor.greeting","sourceLocales":["en"]}])
    );
    assert_eq!(
        result["audio"],
        json!([{"cue":"greeting","asset":"assets/voice.wav"}]),
        "{result}"
    );
    server.send(library(3, 2));
    assert_eq!(
        response_with_id(server.output(), 3)["error"]["code"],
        -32602
    );
    let edit = |id, voice| {
        json!({"jsonrpc":"2.0","id":id,"method":"tua/dialogueGraphEdit","params":{
            "textDocument":{"uri":uri},"documentVersion":1,
            "edit":{"kind":"writeLine","section":"start","id":"hello","speaker":null,"text":"Welcome.",
                "presentation":{"expression":null,"speech":null,"voice":voice}}
        }})
    };
    server.send(edit(
        4,
        json!({"cue":"custom.voice","sourceLocale":"fr","fallback":"source","mixSpeech":true}),
    ));
    assert!(
        response_with_id(server.output(), 4)["result"]["proposedText"]
            .as_str()
            .unwrap()
            .contains("custom.voice")
    );
    server.send(edit(5, json!(null)));
    assert!(
        !response_with_id(server.output(), 5)["result"]["proposedText"]
            .as_str()
            .unwrap()
            .contains("@voice")
    );
    server.send(edit(
        6,
        json!({"cue":"custom.voice","sourceLocale":"fr","fallback":"invalid"}),
    ));
    assert_eq!(
        response_with_id(server.output(), 6)["error"]["code"],
        -32602
    );
}

#[test]
fn dialogue_graph_proposals_use_current_overlay_and_project_ids() {
    let project = TempProject::new("dialogue-graph-edit");
    project.write("tua.toml", "source = 'src'\n");
    let source = "@dialogue 1\n@document harbor\n[start]\n// @id hello\n: Welcome (end)\n";
    project.write("src/scene.tdialogue", source);
    project.write(
        "src/other.tdialogue",
        "@dialogue 1\n[start]\n// @id harbor.dock.line\n: Other (end)\n",
    );
    let uri = project.uri_for("src/scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    let request = |id, version| {
        json!({
            "jsonrpc":"2.0", "id":id, "method":"tua/dialogueGraphEdit", "params":{
                "textDocument":{"uri":uri}, "documentVersion":version,
                "edit":{"kind":"addSection", "label":"dock", "text":"Welcome"}
            }
        })
    };
    server.send(request(2, 1));
    let result = &response_with_id(server.output(), 2)["result"];
    assert!(result["proposedText"]
        .as_str()
        .unwrap()
        .contains("harbor.dock.line.2"));
    assert_eq!(
        std::fs::read_to_string(project.path.join("src/scene.tdialogue")).unwrap(),
        source
    );
    server.send(request(3, 2));
    assert_eq!(
        response_with_id(server.output(), 3)["error"]["code"],
        -32602
    );
}

#[test]
fn dialogue_control_proposals_check_context_and_action_payload_without_mutating_source() {
    let project = TempProject::new("dialogue-control-authoring");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    project.write("src/context.tua", "return Dialogue.context({ actions = require('actions'), facts = Save.shape(Save.record({ ready = Save.boolean(false) })), locals = Save.shape(Save.record({ visits = Save.number(0) })) })\n");
    project.write("src/actions.tua", "return Dialogue.actions({ purchase = { payload = Save.shape(Save.record({ item = Save.string('') })), effect = 'presentation' } })\n");
    let source = "@dialogue 1\n@document story\n@context \"context\"\n@actions \"actions\"\n[start]\n// @id welcome\n: Welcome. (end)\n";
    project.write("src/scene.tdialogue", source);
    let uri = project.uri_for("src/scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    let request = |id, step| {
        json!({"jsonrpc":"2.0","id":id,"method":"tua/dialogueGraphEdit","params":{
            "textDocument":{"uri":uri},"documentVersion":1,"edit":{"kind":"addControlSection","label":"next","step":step}
        }})
    };
    server.send(request(
        2,
        json!({"kind":"branch","condition":"context.ready","yes":"start","no":"next"}),
    ));
    let result = response_with_id(server.output(), 2);
    assert!(
        result["result"]["proposedText"]
            .as_str()
            .is_some_and(|text| text.contains("@branch context.ready")),
        "{result}"
    );
    server.send(request(
        3,
        json!({"kind":"branch","condition":"context.missing","yes":"start","no":"next"}),
    ));
    let invalid = response_with_id(server.output(), 3);
    assert_eq!(invalid["error"]["code"], -32602, "{invalid}");
    server.send(request(4, json!({"kind":"action","name":"purchase","success":"start","failure":"start","payload":{"item":"shell"}})));
    let result = response_with_id(server.output(), 4);
    assert!(
        result["result"]["proposedText"]
            .as_str()
            .is_some_and(|text| text.contains("@action purchase [id:story.next.action]")),
        "{result}"
    );
    server.send(request(5, json!({"kind":"action","name":"purchase","success":"start","failure":"start","payload":{"item":4}})));
    let invalid = response_with_id(server.output(), 5);
    assert_eq!(invalid["error"]["code"], -32602, "{invalid}");
    assert_eq!(
        std::fs::read_to_string(project.path.join("src/scene.tdialogue")).unwrap(),
        source
    );
}

#[test]
fn dialogue_header_proposals_check_contracts_and_binding_types() {
    let project = TempProject::new("dialogue-header-authoring");
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\n[dialogue]\ncontext = 'story'\n",
    );
    project.write("src/story.tua", "return Dialogue.context({ facts = Save.shape(Save.record({ name = Save.string('Ada'), ready = Save.boolean(false) })), locals = Save.shape(Save.record({ visits = Save.number(0) })) })\n");
    project.write("src/alternate.tua", "return require('story')\n");
    let source = "@dialogue 1\n@context \"story\"\n@bind name context.name\n[start]\n// @id hello\n: Hello, %{name}. (end)\n@timing hold 2 fade 0.25\n";
    project.write("src/scene.tdialogue", source);
    let uri = project.uri_for("src/scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    let request = |id, edit| json!({"jsonrpc":"2.0","id":id,"method":"tua/dialogueGraphEdit","params":{"textDocument":{"uri":uri},"documentVersion":1,"edit":edit}});
    server.send(request(
        2,
        json!({"kind":"setBinding","name":"ready","path":"context.ready","fallback":false}),
    ));
    let result = response_with_id(server.output(), 2);
    assert!(
        result["result"]["proposedText"]
            .as_str()
            .is_some_and(|text| text.contains("@bind ready context.ready default false")),
        "{result}"
    );
    server.send(request(
        3,
        json!({"kind":"setBinding","name":"name","path":"context.missing"}),
    ));
    assert_eq!(
        response_with_id(server.output(), 3)["error"]["code"],
        -32602
    );
    server.send(request(
        4,
        json!({"kind":"setContractModule","contract":"context","module":"missing"}),
    ));
    assert_eq!(
        response_with_id(server.output(), 4)["error"]["code"],
        -32602
    );
    server.send(request(
        5,
        json!({"kind":"setBinding","name":"ready","path":"context.ready","fallback":"wrong"}),
    ));
    assert_eq!(
        response_with_id(server.output(), 5)["error"]["code"],
        -32602
    );
    server.send(request(
        6,
        json!({"kind":"setContractModule","contract":"context","module":"alternate"}),
    ));
    let result = response_with_id(server.output(), 6);
    assert!(
        result["result"]["proposedText"]
            .as_str()
            .is_some_and(|text| text.contains("@context \"alternate\"")),
        "{result}"
    );
    server.send(request(
        7,
        json!({"kind":"setBinding","name":"name","path":null}),
    ));
    assert_eq!(
        response_with_id(server.output(), 7)["error"]["code"],
        -32602
    );
    server.send(json!({"jsonrpc":"2.0","id":8,"method":"tua/dialoguePreview","params":{"textDocument":{"uri":uri}}}));
    let result = response_with_id(server.output(), 8);
    let preview = &result["result"]["preview"];
    assert_eq!(preview["authoringSettings"]["context"], "story", "{result}");
    assert_eq!(preview["authoringSettings"]["defaults"]["context"], "story");
    assert_eq!(
        preview["authoringSettings"]["bindings"][0]["path"],
        "context.name"
    );
    assert_eq!(
        preview["sections"][0]["lines"][0]["presentation"]["timing"],
        json!({"hold":2.0,"fade":0.25})
    );
    server.send(request(
        9,
        json!({"kind":"setContractModule","contract":"actions","module":"missing"}),
    ));
    assert_eq!(
        response_with_id(server.output(), 9)["error"]["code"],
        -32602
    );
    server.send(request(
        10,
        json!({"kind":"setContractModule","contract":"events","module":"story"}),
    ));
    assert_eq!(
        response_with_id(server.output(), 10)["error"]["code"],
        -32602
    );
    assert_eq!(
        std::fs::read_to_string(project.path.join("src/scene.tdialogue")).unwrap(),
        source
    );
}

#[test]
fn dialogue_notification_proposals_check_nested_payloads_and_expose_contracts() {
    let project = TempProject::new("dialogue-notification-authoring");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    project.write("src/events.tua", "return Dialogue.events({ reward = Save.shape(Save.record({ coins = Save.number(0), item = Save.record({ id = Save.string('') }), bonus = Save.optional(Save.boolean(false)) })) })\n");
    let source = "@dialogue 1\n@document harbor\n@events \"events\"\n[start]\n// @id hi\n: Hello. (end)\n@emit shown 0 reward [id:harbor.first] {\"coins\":1,\"item\":{\"id\":\"shell\"}}\n";
    project.write("src/scene.tdialogue", source);
    let uri = project.uri_for("src/scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    let request = |id, payload| json!({"jsonrpc":"2.0","id":id,"method":"tua/dialogueGraphEdit","params":{"textDocument":{"uri":uri},"documentVersion":1,"edit":{"kind":"editEvent","section":"start","id":"hi","index":0,"event":{"kind":"typed","name":"reward","id":"harbor.changed","anchor":"revealed","delay":"0.25","payload":payload}}}});
    server.send(request(
        2,
        json!({"coins":3,"item":{"id":"pearl"},"bonus":true}),
    ));
    let result = response_with_id(server.output(), 2);
    assert!(
        result["result"]["proposedText"]
            .as_str()
            .is_some_and(|text| text.contains("@emit revealed 0.25 reward [id:harbor.changed]")),
        "{result}"
    );
    server.send(request(3, json!({"coins":3,"item":{"id":4}})));
    assert_eq!(
        response_with_id(server.output(), 3)["error"]["code"],
        -32602
    );
    server.send(request(
        4,
        json!("{\"coins\":1,\"coins\":2,\"item\":{\"id\":\"shell\"}}"),
    ));
    assert_eq!(
        response_with_id(server.output(), 4)["error"]["code"],
        -32602
    );
    server.send(json!({"jsonrpc":"2.0","id":5,"method":"tua/dialoguePreview","params":{"textDocument":{"uri":uri}}}));
    let result = response_with_id(server.output(), 5);
    let preview = &result["result"]["preview"];
    assert_eq!(preview["authoringContracts"]["hasEvents"], true, "{result}");
    let contract = &preview["authoringContracts"]["events"][0];
    assert_eq!(contract["name"], "reward");
    assert!(contract["fields"]
        .as_array()
        .unwrap()
        .iter()
        .any(|field| field["path"] == "item.id" && field["type"] == "string"));
    assert!(contract["location"]["uri"]
        .as_str()
        .is_some_and(|uri| uri.ends_with("events.tua")));
    let event = &preview["sections"][0]["lines"][0]["events"][0];
    assert_eq!(event["id"], "harbor.first");
    assert_eq!(event["payload"]["item"]["id"], "shell");
    assert_eq!(
        std::fs::read_to_string(project.path.join("src/scene.tdialogue")).unwrap(),
        source
    );
}

#[test]
fn dialogue_choice_rule_proposals_validate_types_and_expose_authored_expressions() {
    let project = TempProject::new("dialogue-choice-rules");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    project.write("src/context.tua", "return Dialogue.context({ facts = Save.shape(Save.record({ ready = Save.boolean(false), coins = Save.number(0) })), locals = Save.shape(Save.record({ visits = Save.number(0) })) })\n");
    let source = "@dialogue 1\n@document story\n@context \"context\"\n[start]\n// @id prompt\n: Choose\n// @id first\n-> Go [target:done]\n[done]\n// @id farewell\n: Bye (end)\n";
    project.write("src/scene.tdialogue", source);
    let uri = project.uri_for("src/scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    let request = |id, visible: &str, enabled: &str, fallback: Option<&str>| {
        json!({
            "jsonrpc":"2.0","id":id,"method":"tua/dialogueGraphEdit","params":{
                "textDocument":{"uri":uri},"documentVersion":1,
                "edit":{"kind":"editChoice","section":"start","id":"first","text":"Go","target":"done",
                        "visible":visible,"enabled":enabled,"reason":"Get more coins","fallback":fallback}
            }
        })
    };
    server.send(request(
        2,
        "context.ready and (locals.visits >= 2)",
        "context.coins >= 10",
        Some("done"),
    ));
    let response = response_with_id(server.output(), 2);
    let proposal = response["result"]["proposedText"]
        .as_str()
        .unwrap_or_else(|| panic!("{response}"))
        .to_owned();
    assert!(proposal.contains("@fallback done"));
    server.send(request(
        3,
        "context.missing",
        "context.coins >= 10",
        Some("done"),
    ));
    assert_eq!(
        response_with_id(server.output(), 3)["error"]["code"],
        -32602
    );
    server.send(request(
        4,
        "context.ready",
        "context.coins == true",
        Some("done"),
    ));
    assert_eq!(
        response_with_id(server.output(), 4)["error"]["code"],
        -32602
    );
    server.send(request(5, "context.ready", "context.coins >= 10", None));
    assert_eq!(
        response_with_id(server.output(), 5)["error"]["code"],
        -32602
    );
    assert_eq!(
        std::fs::read_to_string(project.path.join("src/scene.tdialogue")).unwrap(),
        source
    );
    server.send(did_change(&uri, &proposal, 2));
    server.send(json!({"jsonrpc":"2.0","id":6,"method":"tua/dialoguePreview","params":{"textDocument":{"uri":uri}}}));
    let preview = &response_with_id(server.output(), 6)["result"]["preview"];
    let choice = &preview["sections"][0]["lines"][0]["choices"][0];
    assert_eq!(
        choice["visibleExpression"],
        "context.ready and (locals.visits >= 2)"
    );
    assert_eq!(choice["enabledExpression"], "context.coins >= 10");
    assert_eq!(choice["reasonAuthored"], "Get more coins");
    assert_eq!(choice["fallback"], "done");
}

#[test]
fn dialogue_visual_writing_resolves_unused_imported_characters() {
    let project = TempProject::new("dialogue-visual-writing");
    project.write("tua.toml", "source = 'src'\n");
    project.write("src/cast.tua", "return { Guide = { name = 'Mara' } }\n");
    let source =
        "@dialogue 1\n@characters Cast \"cast\"\n[start]\n// @id welcome\n: Welcome. (end)\n";
    project.write("src/scene.tdialogue", source);
    let uri = project.uri_for("src/scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    server.send(json!({"jsonrpc":"2.0","id":2,"method":"tua/dialoguePreview","params":{"textDocument":{"uri":uri}}}));
    let preview = &response_with_id(server.output(), 2)["result"]["preview"];
    assert_eq!(
        preview["authoringSpeakers"][0]["id"], "Cast.Guide",
        "{preview}"
    );
    let request = |id, speaker| {
        json!({
            "jsonrpc":"2.0","id":id,"method":"tua/dialogueGraphEdit","params":{
                "textDocument":{"uri":uri},"documentVersion":1,
                "edit":{"kind":"addLine","section":"start","before":"welcome","speaker":speaker,"text":"Hello!"}
            }
        })
    };
    server.send(request(3, "Cast.Guide"));
    let result = &response_with_id(server.output(), 3)["result"];
    assert!(
        result["proposedText"]
            .as_str()
            .unwrap()
            .contains("Cast.Guide: Hello!"),
        "{result}"
    );
    assert_eq!(result["layoutChanges"][0]["before"], "line:welcome");
    server.send(request(4, "Cast.Missing"));
    assert_eq!(
        response_with_id(server.output(), 4)["error"]["code"],
        -32602
    );
}

#[test]
fn dialogue_cast_library_discovers_typed_exports_and_reuses_aliases() {
    let project = TempProject::new("dialogue-cast-library");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    project.write(
        "src/characters.tua",
        "return { Guide = { name = 'Mara' } }\n",
    );
    project.write(
        "src/story/cast.luau",
        "return { Captain = { name = 'Captain', color = '#abc123' }, Wrong = { name = 4 } }\n",
    );
    project.write("src/forward.tua", "return require('story.cast')\n");
    project.write(
        "src/unrelated.tua",
        "return { count = 10, config = { name = false } }\n",
    );
    project.write(
        "src/lua_cast.lua",
        "return { Courier = { name = 'Courier' } }\n",
    );
    project.write("src/lua_cast.d.luau", "local function interface(): { Courier: { name: string } } error('analysis-only') end\nreturn interface()\n");
    project.write(
        "src/types_only.d.luau",
        "return { Ghost = { name = 'Ghost' } }\n",
    );
    for index in 0..24 {
        project.write(&format!("src/zzz_module_{index:02}.tua"), "return {}\n");
    }
    project.write(
        "src/zzzz_final_cast.tua",
        "return { Late = { name = 'Late arrival' } }\n",
    );
    let source = "@dialogue 1\n@characters Existing \"characters\"\n[start]\n// @id welcome\n: Hello. (end)\n";
    project.write("src/scene.tdialogue", source);
    let uri = project.uri_for("src/scene.tdialogue");
    let cast_uri = project.uri_for("src/story/cast.luau");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    let library = |id, version| {
        json!({"jsonrpc":"2.0","id":id,"method":"tua/dialogueProject","params":{
            "textDocument":{"uri":uri},"documentVersion":version,"characterLibrary":{"offset":0}
        }})
    };
    let edit = |id, version, operation| {
        json!({"jsonrpc":"2.0","id":id,"method":"tua/dialogueGraphEdit","params":{
            "textDocument":{"uri":uri},"documentVersion":version,"edit":operation
        }})
    };
    server.send(library(2, 1));
    let result = response_with_id(server.output(), 2);
    let casts = result["result"]["casts"]
        .as_array()
        .unwrap_or_else(|| panic!("{result}"));
    let find = |module: &str| {
        casts
            .iter()
            .find(|cast| cast["module"] == module)
            .unwrap_or_else(|| panic!("{casts:?}"))
    };
    assert_eq!(find("characters")["alias"], "Existing");
    assert_eq!(find("story.cast")["characters"][0]["member"], "Captain");
    assert_eq!(find("story.cast")["characterCount"], 1);
    assert_eq!(find("forward")["characters"][0]["member"], "Captain");
    assert!(!casts.iter().any(|cast| cast["module"] == "unrelated"));
    assert_eq!(find("lua_cast")["characters"][0]["member"], "Courier");
    assert!(!casts.iter().any(|cast| cast["module"] == "types_only"));
    let next_offset = result["result"]["nextOffset"].as_u64().unwrap();
    assert_eq!(next_offset, 24);
    let mut more = library(12, 1);
    more["params"]["characterLibrary"]["offset"] = json!(next_offset);
    server.send(more);
    let remainder = response_with_id(server.output(), 12);
    assert!(remainder["result"]["casts"]
        .as_array()
        .unwrap()
        .iter()
        .any(|cast| cast["module"] == "zzzz_final_cast"));
    assert!(remainder["result"]["nextOffset"].is_null());
    let changed = "return { Pilot = { name = 'Ada', color = '#ab1234' } }\n";
    server.send(did_open(&cast_uri, changed));
    server.send(library(3, 1));
    let result = response_with_id(server.output(), 3);
    let casts = result["result"]["casts"]
        .as_array()
        .unwrap_or_else(|| panic!("{result}"));
    for module in ["story.cast", "forward"] {
        let cast = casts.iter().find(|cast| cast["module"] == module).unwrap();
        assert_eq!(cast["characters"][0]["member"], "Pilot");
    }
    server.send(edit(
        4,
        1,
        json!({"kind":"importCast","module":"characters","alias":"Duplicate"}),
    ));
    assert!(response_with_id(server.output(), 4)["error"]["message"]
        .as_str()
        .unwrap()
        .contains("Existing"));
    server.send(edit(
        5,
        1,
        json!({"kind":"importCast","module":"unrelated","alias":"Wrong"}),
    ));
    assert_eq!(
        response_with_id(server.output(), 5)["error"]["code"],
        -32602
    );
    server.send(edit(
        6,
        1,
        json!({"kind":"importCast","module":"story.cast","alias":"Cast"}),
    ));
    let result = response_with_id(server.output(), 6);
    let imported = result["result"]["proposedText"]
        .as_str()
        .unwrap_or_else(|| panic!("{result}"))
        .to_owned();
    assert!(imported.contains("@characters Cast \"story.cast\""));
    server.send(did_change(&uri, &imported, 2));
    server.send(edit(
        7,
        2,
        json!({"kind":"addLocalSpeaker","id":"Herald","name":"The Herald"}),
    ));
    let result = response_with_id(server.output(), 7);
    let local = result["result"]["proposedText"]
        .as_str()
        .unwrap_or_else(|| panic!("{result}"))
        .to_owned();
    assert!(local.contains("@character Herald \"The Herald\""));
    server.send(did_change(&uri, &local, 3));
    server.send(json!({"jsonrpc":"2.0","id":8,"method":"tua/dialoguePreview","params":{"textDocument":{"uri":uri}}}));
    let result = response_with_id(server.output(), 8);
    let speakers = result["result"]["preview"]["authoringSpeakers"]
        .as_array()
        .unwrap_or_else(|| panic!("{result}"));
    assert!(speakers.iter().any(|speaker| speaker["id"] == "Cast.Pilot"));
    assert!(speakers.iter().any(|speaker| speaker["id"] == "Herald"));
    // Confirm the authoring query and all proposals leave disk untouched.
    assert_eq!(
        std::fs::read_to_string(project.path.join("src/scene.tdialogue")).unwrap(),
        source
    );
}

#[test]
fn dialogue_format_draft_checks_overlay_version_and_uses_utf16_selection() {
    let project = TempProject::new("dialogue-format-draft");
    project.write("tua.toml", "source = 'src'\n");
    let source = "@dialogue 1\n@text rich\n[start]\n// @id welcome\n: Welcome. (end)\n";
    project.write("src/scene.tdialogue", source);
    let uri = project.uri_for("src/scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    let request = |id, version, start, end| {
        json!({
            "jsonrpc":"2.0","id":id,"method":"tua/dialogueFormatDraft","params":{
                "textDocument":{"uri":uri},"documentVersion":version,
                "text":"🦆 café %{name}","start":start,"end":end,"format":"emphasis"
            }
        })
    };
    server.send(request(2, 1, 3, 7));
    assert_eq!(
        response_with_id(server.output(), 2)["result"],
        json!({"documentVersion":1,"start":3,"end":7,"text":"[em]café[/em]"})
    );
    server.send(request(3, 2, 3, 7));
    assert_eq!(
        response_with_id(server.output(), 3)["error"]["code"],
        -32602
    );
    server.send(request(4, 1, 10, 14));
    assert_eq!(
        response_with_id(server.output(), 4)["error"]["code"],
        -32602
    );
    server.send(json!({"jsonrpc":"2.0","id":5,"method":"tua/dialoguePreview","params":{"textDocument":{"uri":uri}}}));
    let preview = &response_with_id(server.output(), 5)["result"]["preview"];
    assert_eq!(preview["richText"], true);
    assert_eq!(preview["sections"][0]["lines"][0]["authored"], "Welcome.");
    let mut reason = request(6, 1, 3, 7);
    reason["params"]["field"] = json!("reason");
    server.send(reason);
    assert_eq!(
        response_with_id(server.output(), 6)["result"],
        json!({"documentVersion":1,"start":3,"end":7,"text":"[em]café[/em]"})
    );
    let mut draft = request(7, 1, 0, 14);
    draft["params"]["text"] = json!("[em]Hello[/em]");
    draft["params"]["preview"] = json!(true);
    server.send(draft);
    let result = &response_with_id(server.output(), 7)["result"];
    assert_eq!(result["activeFormats"], json!(["emphasis"]));
    assert_eq!(result["runs"][0]["text"], "Hello");
    assert_eq!(result["runs"][0]["marks"], json!(["em"]));
    assert_eq!(
        std::fs::read_to_string(project.path.join("src/scene.tdialogue")).unwrap(),
        source
    );
}

#[test]
fn dialogue_character_color_and_literal_edit_are_source_owned() {
    let project = TempProject::new("dialogue-color-edit");
    project.write("tua.toml", "source = 'src'\n");
    let cast =
        "return { Guide = { name = 'Mara', color = '#8a5ac1' }, Courier = { name = 'Ivo' } }\n";
    project.write("src/cast.tua", cast);
    let source = "@dialogue 1\n@characters Cast \"cast\"\n[start]\n// @id hello\nCast.Guide: Welcome.\n// @id bye\nCast.Courier: Bye. (end)\n";
    project.write("src/scene.tdialogue", source);
    let uri = project.uri_for("src/scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    server.send(json!({"jsonrpc":"2.0", "id":2, "method":"tua/dialogueColors", "params":{"textDocument":{"uri":uri}}}));
    let result = &response_with_id(server.output(), 2)["result"];
    assert_eq!(result["colors"][0]["color"], "#8a5ac1", "{result}");
    assert_eq!(result["colors"][0]["range"]["start"]["line"], 4);
    for (id, speaker, expected) in [
        (3, "Cast.Guide", "\"#123456\""),
        (4, "Cast.Courier", " color = \"#123456\","),
    ] {
        server.send(json!({"jsonrpc":"2.0", "id":id, "method":"tua/dialogueColorEdit", "params":{"textDocument":{"uri":uri},"documentVersion":1,"speaker":speaker,"color":"#123456"}}));
        let result = &response_with_id(server.output(), id)["result"];
        assert_eq!(result["uri"], project.uri_for("src/cast.tua"));
        assert_eq!(result["source"], cast);
        assert_eq!(result["edit"]["newText"], expected, "{result}");
    }
}

#[test]
fn dialogue_project_links_resolve_overlays_and_rename_qualified_entries() {
    let project = TempProject::new("dialogue-project-links");
    project.write("tua.toml", "source = 'src'\n");
    project.write("src/cast.tua", "return { Guide = { name = 'Mara' } }\n");
    let first = "@dialogue 1\n@document harbor\n@characters Cast \"cast\"\n[start]\n// @id first.hello\nCast.Guide: Hello\n// @id first.next\n-> é🦆 Go [target:light#arrival]\n";
    let second = "@dialogue 1\n@document light\n@characters Cast \"cast\"\n@entry arrival\n[start]\n// @id second.start\n: Closed (end)\n[arrival]\n// @id second.hello\nCast.Guide: Welcome\n// @id second.next\n-> Return [target:harbor#start]\n";
    project.write("src/first.tdialogue", first);
    project.write("src/second.tdialogue", second);
    let first_uri = project.uri_for("src/first.tdialogue");
    let second_uri = project.uri_for("src/second.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(&first_uri, first));
    server.send(did_open(&second_uri, second));
    server.send(json!({"jsonrpc":"2.0","id":2,"method":"tua/dialogueProject","params":{"textDocument":{"uri":first_uri}}}));
    let graph = &response_with_id(server.output(), 2)["result"];
    assert_eq!(graph["documents"].as_array().unwrap().len(), 2, "{graph}");
    assert_eq!(graph["documents"][0]["routes"][0]["targetUri"], second_uri);
    assert_eq!(graph["documents"][0]["routes"][0]["targetLabel"], "arrival");
    server.send(json!({"jsonrpc":"2.0","id":3,"method":"tua/dialogueProject","params":{"textDocument":{"uri":first_uri},"inspectUri":first_uri}}));
    let contracts = &response_with_id(server.output(), 3)["result"];
    assert_eq!(
        contracts["characters"]["Cast"]["Guide"]["name"], "Mara",
        "{contracts}"
    );
    server.send(rename_request(
        4,
        &first_uri,
        first,
        "light#arrival",
        7,
        "welcome",
    ));
    let edits = &response_with_id(server.output(), 4)["result"]["changes"];
    assert_eq!(edits[&first_uri][0]["newText"], "welcome", "{edits}");
    assert_eq!(edits[&second_uri].as_array().unwrap().len(), 2);
    server.send(rename_request(
        5,
        &first_uri,
        first,
        "light#arrival",
        2,
        "tower",
    ));
    let edits = &response_with_id(server.output(), 5)["result"]["changes"];
    assert_eq!(edits[&first_uri][0]["newText"], "tower", "{edits}");
    assert_eq!(edits[&second_uri][0]["newText"], "tower");
    let incomplete = first.replace("light#arrival", "light#");
    server.send(did_change(&first_uri, &incomplete, 2));
    server.send(completion_request(6, &first_uri, &incomplete, "light#"));
    let completion = completion_with_label(server.output(), 6, "light#arrival");
    assert_eq!(completion["textEdit"]["newText"], "light#arrival");
    let changed = second.replace("@entry arrival\n", "");
    server.send(did_change(&second_uri, &changed, 2));
    server.send(did_change(&first_uri, first, 3));
    server.send(json!({"jsonrpc":"2.0","id":7,"method":"tua/dialogueProject","params":{"textDocument":{"uri":first_uri}}}));
    let graph = &response_with_id(server.output(), 7)["result"];
    assert!(graph["documents"][0]["routes"][0]["error"]
        .as_str()
        .unwrap()
        .contains("public entry"));
}

#[test]
fn dialogue_visual_entries_and_repair_use_project_identities_and_current_overlays() {
    let project = TempProject::new("dialogue-visual-entries");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let source = "@dialogue 1\n@document harbor\n[start]\n// @id question\n: Choose\n// @id first\n-> Go [target:tower#arrival]\n// @id second\n-> Other [target:missing#entry]\n";
    let target = "@dialogue 1\n[start]\n// @id closed\n: Closed (end)\n[arrival]\n// @id arrived\n: Arrived (end)\n";
    project.write("src/harbor.tdialogue", source);
    project.write("src/tower.tdialogue", target);
    let source_uri = project.uri_for("src/harbor.tdialogue");
    let target_uri = project.uri_for("src/tower.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    for (uri, text) in [(&source_uri, source), (&target_uri, target)] {
        let mut open = did_open(uri, text);
        open["params"]["textDocument"]["languageId"] = json!("tdialogue");
        server.send(open);
    }
    let edit = |id, uri: &str, version, operation| json!({"jsonrpc":"2.0","id":id,"method":"tua/dialogueGraphEdit","params":{"textDocument":{"uri":uri},"documentVersion":version,"edit":operation}});
    let preview = |id, uri: &str| json!({"jsonrpc":"2.0","id":id,"method":"tua/dialoguePreview","params":{"textDocument":{"uri":uri}}});
    server.send(preview(2, &target_uri));
    let result = response_with_id(server.output(), 2);
    assert_eq!(
        result["result"]["preview"]["sections"][1]["unreachable"],
        true
    );
    server.send(edit(
        3,
        &target_uri,
        1,
        json!({"kind":"setDocumentId","id":"harbor"}),
    ));
    assert_eq!(
        response_with_id(server.output(), 3)["error"]["code"],
        -32602
    );
    // The unresolved incoming link already exists. Adding the identity and then
    // declaring the entry is allowed to repair it, even with unrelated issues.
    server.send(edit(
        4,
        &target_uri,
        1,
        json!({"kind":"setDocumentId","id":"tower"}),
    ));
    let result = response_with_id(server.output(), 4);
    let named = result["result"]["proposedText"]
        .as_str()
        .unwrap_or_else(|| panic!("{result}"))
        .to_owned();
    server.send(did_change(&target_uri, &named, 2));
    server.send(edit(
        5,
        &target_uri,
        2,
        json!({"kind":"setEntry","section":"arrival","public":true}),
    ));
    let result = response_with_id(server.output(), 5);
    let published = result["result"]["proposedText"]
        .as_str()
        .unwrap_or_else(|| panic!("{result}"))
        .to_owned();
    server.send(did_change(&target_uri, &published, 3));
    server.send(preview(6, &target_uri));
    let result = response_with_id(server.output(), 6);
    assert_eq!(result["result"]["preview"]["sections"][1]["entry"], true);
    assert_eq!(
        result["result"]["preview"]["sections"][1]["unreachable"],
        false
    );
    assert_eq!(result["result"]["preview"]["sections"][1]["linked"], true);
    server.send(preview(7, &source_uri));
    let result = response_with_id(server.output(), 7);
    assert_eq!(
        result["result"]["preview"]["routes"][0]["external"]["uri"],
        target_uri
    );
    assert_eq!(
        result["result"]["preview"]["routes"][0]["external"]["label"],
        "arrival"
    );
    assert!(
        result["result"]["preview"]["routes"][1]["external"]["error"]
            .as_str()
            .unwrap()
            .contains("Unknown dialogue")
    );
    server.send(edit(
        8,
        &target_uri,
        3,
        json!({"kind":"setEntry","section":"arrival","public":false}),
    ));
    assert_eq!(
        response_with_id(server.output(), 8)["error"]["code"],
        -32602
    );
    server.send(edit(
        9,
        &source_uri,
        1,
        json!({"kind":"editRoute","route":1,"target":"tower#start"}),
    ));
    let result = response_with_id(server.output(), 9);
    assert!(result["result"]["proposedText"]
        .as_str()
        .unwrap()
        .contains("tower#start"));
    // A syntactically valid local choice with a missing label must report its
    // actual compiler diagnostic even when there is no renderable preview.
    let invalid = source.replace("tower#arrival", "absent");
    server.send(did_change(&source_uri, &invalid, 2));
    server.send(preview(10, &source_uri));
    let result = response_with_id(server.output(), 10);
    assert!(result["result"]["preview"].is_null());
    assert!(result["result"]["issues"]
        .as_array()
        .unwrap()
        .iter()
        .any(|issue| issue["message"]
            .as_str()
            .is_some_and(|message| message.contains("absent"))));
    // Duplicate document identities are visible as ambiguous references and
    // are excluded from the destination picker, including unsaved overlays.
    let duplicate_uri = project.uri_for("src/duplicate.tdialogue");
    let duplicate = "@dialogue 1\n@document tower\n[start]\n// @id duplicate\n: Duplicate (end)\n";
    project.write("src/duplicate.tdialogue", duplicate);
    let mut open = did_open(&duplicate_uri, duplicate);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    server.send(did_change(&source_uri, source, 3));
    server.send(preview(11, &source_uri));
    let result = response_with_id(server.output(), 11);
    assert!(
        result["result"]["preview"]["routes"][0]["external"]["error"]
            .as_str()
            .unwrap()
            .contains("Ambiguous dialogue")
    );
    assert!(!result["result"]["preview"]["projectEntries"]
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| entry
            .as_str()
            .is_some_and(|entry| entry.starts_with("tower#"))));
}

#[test]
fn dialogue_playtest_uses_typed_overlays_runtime_choices_actions_and_locale() {
    let project = TempProject::new("dialogue-playtest");
    let example =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/dialogue/playtest");
    project.write(
        "tua.toml",
        &std::fs::read_to_string(example.join("tua.toml")).unwrap(),
    );
    for file in [
        "scene.tdialogue",
        "story.tua",
        "actions.tua",
        "events.tua",
        "locales/en.lua",
        "locales/fr.lua",
    ] {
        project.write(
            &format!("src/{file}"),
            &std::fs::read_to_string(example.join("src").join(file)).unwrap(),
        );
    }
    let source = std::fs::read_to_string(example.join("src/scene.tdialogue")).unwrap();
    let uri = project.uri_for("src/scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(&uri, &source));
    let read = |id, locale: &str, mock: Option<&str>| {
        json!({"jsonrpc":"2.0","id":id,"method":"tua/dialoguePreview","params":{
            "textDocument":{"uri":uri},"locale":locale,"mockContext":mock}})
    };
    server.send(read(20, "fr", None));
    let result = &response_with_id(server.output(), 20)["result"]["preview"];
    assert_eq!(
        serde_json::from_str::<Value>(result["defaultMock"].as_str().unwrap()).unwrap(),
        json!({"context":{"name":null,"open":null},"locals":{"visits":null},"args":{}})
    );
    let localized = &result["localization"]["fields"];
    assert_eq!(
        localized["play.hello"]["value"],
        "Bonjour, %{name}. Visites : %{visits}."
    );
    assert_eq!(localized["play.buy"]["value"], "Suivre le guide.");
    assert_eq!(
        localized["play.reason.buy"]["value"],
        "Visitez une première fois."
    );
    assert_eq!(
        result["sections"][1]["lines"][0]["text"],
        "Hello, %{name}. Visits: %{visits}."
    );
    server.send(read(
        21,
        "fr",
        Some(r#"{"context":{"name":"Ada","open":true},"locals":{"visits":0}}"#),
    ));
    assert_eq!(
        response_with_id(server.output(), 21)["result"]["preview"]["localization"]["fields"]
            ["play.hello"]["value"],
        "Bonjour, Ada. Visites : 0."
    );
    server.send(read(22, "", None));
    assert_eq!(
        response_with_id(server.output(), 22)["result"]["preview"]["localization"]["fields"],
        json!({})
    );
    // An unsaved Lua catalog is authoritative in both reader and playtest.
    let fr_path = example.join("src/locales/fr.lua");
    let fr_source = std::fs::read_to_string(fr_path).unwrap();
    let fr_uri = project.uri_for("src/locales/fr.lua");
    let mut open = did_open(&fr_uri, &fr_source);
    open["params"]["textDocument"]["languageId"] = json!("lua");
    server.send(open);
    server.send(did_change(
        &fr_uri,
        &fr_source.replace("Bonjour", "Salut"),
        2,
    ));
    server.send(read(23, "fr", None));
    assert_eq!(
        response_with_id(server.output(), 23)["result"]["preview"]["localization"]["fields"]
            ["play.hello"]["value"],
        "Salut, %{name}. Visites : %{visits}."
    );
    let without_buy = fr_source.replace("      buy = \"Suivre le guide.\",", "");
    assert_ne!(without_buy, fr_source, "remove the authored French choice");
    // Exercise the fallback with CRLF catalog overlays on every host.
    let without_buy = without_buy.replace("\r\n", "\n").replace('\n', "\r\n");
    server.send(did_change(&fr_uri, &without_buy, 3));
    server.send(read(24, "fr", None));
    let fallback = &response_with_id(server.output(), 24)["result"]["preview"]["localization"]
        ["fields"]["play.buy"];
    assert_eq!(fallback["value"], "Follow the guide.");
    assert_eq!(fallback["locale"], "en");
    server.send(did_change(&fr_uri, &fr_source, 4));
    server.send(
        json!({"jsonrpc":"2.0","id":2,"method":"tua/dialoguePlaytest","params":{
        "textDocument":{"uri":uri},"documentVersion":1,"describe":true}}),
    );
    let described = response_with_id(server.output(), 2);
    assert!(
        described["result"]["description"]["hasContext"]
            .as_bool()
            .unwrap_or(false),
        "{described}"
    );
    assert_eq!(
        serde_json::from_str::<Value>(
            described["result"]["description"]["defaultMock"]
                .as_str()
                .unwrap()
        )
        .unwrap(),
        json!({"context":{"name":"","open":false},"locals":{"visits":0},"args":{}})
    );
    let revision = described["result"]["analysisRevision"].clone();
    let mock = r#"{"context":{"name":"Ada","open":true},"locals":{"visits":0},"args":{}}"#;
    let input = |steps: Value| json!({"locale":"fr","mock":mock,"steps":steps});
    let request = |id, steps: Value| {
        json!({"jsonrpc":"2.0","id":id,"method":"tua/dialoguePlaytest","params":{
        "textDocument":{"uri":uri},"documentVersion":1,"analysisRevision":revision,"input":input(steps)}})
    };
    server.send(request(3, json!([])));
    let result = &response_with_id(server.output(), 3)["result"];
    assert_eq!(
        result["playtest"]["snapshot"]["node"]["text"], "Bonjour, Ada. Visites : 0.",
        "{result}"
    );
    assert_eq!(
        result["playtest"]["snapshot"]["node"]["voice"]["cue"],
        "harbor.greeting"
    );
    server.send(request(
        4,
        json!([{"kind":"tick","seconds":0,"revealed":false},{"kind":"advance"}]),
    ));
    let result = &response_with_id(server.output(), 4)["result"];
    assert_eq!(
        result["playtest"]["snapshot"]["node"]["options"][0]["enabled"], false,
        "{result}"
    );
    assert_eq!(result["playtest"]["events"][0]["name"], "greeting");
    let steps = json!([{"kind":"advance"},{"kind":"locals","value":{"visits":1}},{"kind":"choose","id":"play.buy"},
        {"kind":"tick","seconds":0.25,"revealed":false}]);
    server.send(request(5, steps.clone()));
    let result = &response_with_id(server.output(), 5)["result"];
    assert_eq!(
        result["playtest"]["snapshot"]["state"], "waiting",
        "{result}"
    );
    assert_eq!(
        result["playtest"]["snapshot"]["wait"]["remaining"].as_f64(),
        Some(0.25)
    );
    let mut steps = steps.as_array().unwrap().clone();
    steps.extend([
        json!({"kind":"tick","seconds":0.25,"revealed":false}),
        json!({"kind":"action","outcome":"pending"}),
        json!({"kind":"action","outcome":"failure"}),
    ]);
    server.send(request(6, json!(steps)));
    let result = &response_with_id(server.output(), 6)["result"];
    assert_eq!(
        result["playtest"]["snapshot"]["node"]["text"], "Revenez plus tard.",
        "{result}"
    );
    assert_eq!(result["playtest"]["actions"][0]["outcome"], "pending");
    assert_eq!(result["playtest"]["actions"][1]["outcome"], "failure");
    // Independent replay starts with the original context and history.
    server.send(request(7, json!([])));
    assert_eq!(
        response_with_id(server.output(), 7)["result"]["playtest"]["snapshot"]["node"]["text"],
        "Bonjour, Ada. Visites : 0."
    );
    server.send(did_change(
        &uri,
        &source.replace("Come back later.", "Return later."),
        2,
    ));
    server.send(request(8, json!([])));
    assert!(response_with_id(server.output(), 8)["error"].is_object());
}

#[test]
fn dialogue_playtest_keeps_authored_text_and_ignores_unchanged_overlay_openings() {
    let project = TempProject::new("dialogue-playtest-input-identity");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let source = "@dialogue 1\n[start]\n// @id plain.first\n: %%{literal}\n// @id plain.second\n: Bye (end)\n";
    let other = "@dialogue 1\n[start]\n// @id other.line\n: Other (end)\n";
    project.write("src/scene.tdialogue", source);
    project.write("src/other.tdialogue", other);
    let uri = project.uri_for("src/scene.tdialogue");
    let other_uri = project.uri_for("src/other.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(&uri, source));
    let request = |id, version, steps: Value| json!({"jsonrpc":"2.0","id":id,"method":"tua/dialoguePlaytest","params":{"textDocument":{"uri":uri},"documentVersion":version,"input":{"mock":"{}","steps":steps}}});
    server.send(request(2, 1, json!([])));
    let start = response_with_id(server.output(), 2)["result"].clone();
    assert_eq!(
        start["playtest"]["snapshot"]["node"]["text"], "%%{literal}",
        "{start}"
    );
    let revision = start["analysisRevision"].clone();
    server.send(did_open(&other_uri, other));
    let mut next = request(3, 1, json!([{"kind":"advance"}]));
    next["params"]["analysisRevision"] = revision.clone();
    server.send(next);
    let state = response_with_id(server.output(), 3)["result"].clone();
    assert_eq!(
        state["playtest"]["snapshot"]["node"]["text"], "Bye",
        "{state}"
    );
    assert_eq!(state["analysisRevision"], revision);
    server.send(did_change(&uri, &source.replace("Bye", "Goodbye"), 2));
    let mut stale = request(4, 2, json!([{"kind":"advance"}]));
    stale["params"]["analysisRevision"] = revision;
    server.send(stale);
    assert!(response_with_id(server.output(), 4)["error"].is_object());
}

#[test]
fn dialogue_playtest_follows_linked_documents_and_source_locations() {
    let project = TempProject::new("dialogue-playtest-linked");
    project.write("tua.toml", "source = 'src'\n");
    let example = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/dialogue/project/src");
    for file in [
        "harbor.tdialogue",
        "lighthouse.tdialogue",
        "story.tua",
        "characters.tua",
        "actions.tua",
        "events.tua",
    ] {
        project.write(
            &format!("src/{file}"),
            &std::fs::read_to_string(example.join(file)).unwrap(),
        );
    }
    let source = std::fs::read_to_string(example.join("harbor.tdialogue")).unwrap();
    let uri = project.uri_for("src/harbor.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(&uri, &source));
    let mock = r#"{"context":{"name":"Ada"},"locals":{"visited":true}}"#;
    let steps = json!([{"kind":"advance"},{"kind":"choose","id":"harbor.leave"},{"kind":"tick","seconds":0.5,"revealed":false}]);
    server.send(
        json!({"jsonrpc":"2.0","id":2,"method":"tua/dialoguePlaytest","params":{
        "textDocument":{"uri":uri},"documentVersion":1,"input":{"mock":mock,"steps":steps}}}),
    );
    let result = &response_with_id(server.output(), 2)["result"];
    assert_eq!(
        result["playtest"]["snapshot"]["documentId"], "story.lighthouse",
        "{result}"
    );
    assert_eq!(
        result["playtest"]["snapshot"]["node"]["text"],
        "The lantern is lit, Ada."
    );
    assert_eq!(result["playtest"]["locals"]["visited"], true);
    assert_eq!(
        result["activeSource"]["uri"],
        project.uri_for("src/lighthouse.tdialogue")
    );
    assert_eq!(result["playtest"]["speakerColor"], "#467da8");
    let mut steps = steps.as_array().unwrap().clone();
    steps.extend([
        json!({"kind":"advance"}),
        json!({"kind":"choose","id":"lighthouse.return"}),
        json!({"kind":"action","outcome":"success"}),
    ]);
    server.send(
        json!({"jsonrpc":"2.0","id":3,"method":"tua/dialoguePlaytest","params":{
        "textDocument":{"uri":uri},"documentVersion":1,"input":{"mock":mock,"steps":steps}}}),
    );
    let result = &response_with_id(server.output(), 3)["result"];
    assert_eq!(
        result["playtest"]["snapshot"]["documentId"], "story.harbor",
        "{result}"
    );
    assert_eq!(result["playtest"]["snapshot"]["nodeId"], "start");
    assert_eq!(
        result["playtest"]["actions"][0]["documentId"],
        "story.lighthouse"
    );
}
